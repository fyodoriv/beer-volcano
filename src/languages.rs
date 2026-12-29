// Language choices are per Mac user. Profiles belong to the local services.
use crate::{Api, setup::PROFILE};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};

fn list(v: &V) -> Result<&[V]> {
    Ok(v.as_array().context("list")?)
}
fn named<'a>(v: &'a V, name: &str) -> Result<&'a V> {
    list(v)?.iter().find(|x| x["name"] == name).context("name")
}
fn id(v: &V) -> Result<u64> {
    v["id"].as_u64().context("id")
}

// Keep the original profile for existing titles. Only positive scores are added.
pub fn audio(api: &impl Api, app: &str, preferred: &str) -> Result<(u64, bool)> {
    ensure!(
        !preferred.is_empty()
            && preferred.len() < 48
            && preferred
                .bytes()
                .all(|c| c.is_ascii_alphabetic() || c == b' '),
        "language"
    );
    let languages = api.get(app, "language")?;
    let fallback = named(&languages, preferred).is_err();
    let preferred = if fallback { "English" } else { preferred };
    let formats = api.get(app, "customformat")?;
    let mut scores = Vec::new();
    let order = if preferred == "English" {
        vec![("English", 100)]
    } else {
        vec![(preferred, 100), ("English", 25)]
    };
    for (name, points) in order {
        let language = id(named(&languages, name)?)?;
        let label = format!("Beer Volcano · Audio · {name}");
        let format = match list(&formats)?.iter().find(|x| x["name"] == label) {
            Some(f) => f.clone(),
            None => {
                let rule = json!({
                    "name":name, "implementation":"LanguageSpecification",
                    "negate":false, "required":true,
                    "fields":[{"name":"value","value":language},{"name":"exceptLanguage","value":false}]
                });
                let body = json!({"name":label,"includeCustomFormatWhenRenaming":false,"specifications":[rule]});
                api.write(app, "customformat", "POST", &body)?
            }
        };
        let specs = list(&format["specifications"])?;
        ensure!(
            specs.len() == 1
                && specs[0]["implementation"] == "LanguageSpecification"
                && specs[0]["negate"] == false,
            "language rule"
        );
        let fields = &specs[0]["fields"];
        ensure!(
            named(fields, "value")?["value"] == language
                && !list(fields)?
                    .iter()
                    .any(|x| x["name"] == "exceptLanguage" && x["value"] == true),
            "rule value"
        );
        scores.push((id(&format)?, points));
    }
    // Managers append score slots when a new custom format is created.
    let profiles = api.get(app, "qualityprofile")?;
    let base = named(&profiles, PROFILE)?;
    let label = format!("Beer Volcano · 4K first · {preferred}");
    let mut expected = base.clone();
    expected.as_object_mut().context("profile")?.remove("id");
    expected["name"] = json!(label);
    if app == "radarr" {
        expected["language"] = json!({"name":"Any","id":named(&languages,"Any")?["id"]});
    }
    for item in expected["formatItems"]
        .as_array_mut()
        .context("format scores")?
    {
        for (key, points) in &scores {
            if item["format"] == *key {
                item["score"] = json!(points)
            }
        }
    }
    let profile = match list(&profiles)?.iter().find(|x| x["name"] == label) {
        Some(p) => p.clone(),
        None => api.write(app, "qualityprofile", "POST", &expected)?,
    };
    let actual = list(&profile["formatItems"])?;
    ensure!(
        scores.iter().all(|(key, points)| actual
            .iter()
            .any(|x| x["format"] == *key && x["score"] == *points)),
        "audio scores"
    );
    ensure!(
        profile["items"] == base["items"]
            && profile["cutoff"] == base["cutoff"]
            && (app != "radarr" || profile["language"]["name"] == "Any"),
        "quality"
    );
    Ok((id(&profile)?, fallback))
}

fn profile(api: &impl Api) -> Result<V> {
    let profiles = api.get("bazarr", "system/languages/profiles")?;
    let p = &profiles[0];
    ensure!(
        list(&profiles)?.len() == 1
            && p["profileId"] == 1
            && p["profileType"] == "basic"
            && ["mustContain", "mustNotContain"].iter().all(|key| p
                .get(key)
                .is_none_or(|v| v.is_null() || v.as_array().is_some_and(Vec::is_empty)))
            && p.get("tag").is_none_or(|v| v.is_null() || v == "")
            && p.get("originalFormat").is_none_or(|v| v == 0 || v == false),
        "custom profile"
    );
    let items = list(&p["items"])?;
    ensure!(
        match items {
            [_] => p["name"] == "English" && p["cutoff"] == 1,
            [_, extra] => {
                let lang = extra["language"].as_str().context("additional language")?;
                lang.len() == 2
                    && p["name"] == format!("Beer Volcano · English + {lang}")
                    && p["cutoff"].is_null()
            }
            _ => false,
        } && items.iter().enumerate().all(|(i, x)| x["id"] == i + 1)
            && items[0]["language"] == "en"
            && items
                .iter()
                .all(|x| ["forced", "hi", "audio_exclude", "audio_only_include"]
                    .iter()
                    .all(|k| x.get(k).is_none_or(|v| v == "False" || v == false))),
        "custom items"
    );
    Ok(p.clone())
}
pub fn subtitles(api: &impl Api, code: &str) -> Result<()> {
    ensure!(
        code.len() == 2 && code.bytes().all(|c| c.is_ascii_lowercase()),
        "language"
    );
    let mut p = profile(api)?;
    let languages = api.get("bazarr", "system/languages")?;
    let mut enabled = Vec::new();
    for row in list(&languages)? {
        if row["enabled"] == true || row["enabled"] == 1 {
            enabled.push(row["code2"].as_str().context("language code")?)
        }
    }
    let mut changed = false;
    let mut items = Vec::new();
    for lang in if code == "en" {
        vec!["en"]
    } else {
        vec!["en", code]
    } {
        ensure!(
            list(&languages)?.iter().any(|x| x["code2"] == lang),
            "unsupported subtitle language"
        );
        if !enabled.contains(&lang) {
            enabled.push(lang);
            changed = true
        }
        items.push(json!({"id":items.len()+1,"language":lang,"forced":"False","hi":"False","audio_exclude":"False","audio_only_include":"False"}))
    }
    let items = V::Array(items);
    let cutoff = if code == "en" { json!(1) } else { V::Null };
    if !changed && p["items"] == items && p["cutoff"] == cutoff {
        return Ok(());
    }
    p["cutoff"] = cutoff.clone();
    p["items"] = json!(items);
    p["name"] = if code == "en" {
        json!("English")
    } else {
        json!(format!("Beer Volcano · English + {code}"))
    };
    api.write(
        "bazarr",
        "system/settings",
        "POST",
        &json!({"languages-profiles":[p],"languages-enabled":enabled}),
    )?;
    let saved = profile(api)?;
    let after = api.get("bazarr", "system/languages")?;
    let codes = list(&after)?;
    ensure!(
        enabled.iter().all(|code| codes
            .iter()
            .any(|x| x["code2"] == *code && (x["enabled"] == true || x["enabled"] == 1))),
        "enabled languages not confirmed"
    );
    ensure!(
        saved["items"] == items && saved["cutoff"] == cutoff,
        "subtitle profile not confirmed"
    );
    Ok(())
}
