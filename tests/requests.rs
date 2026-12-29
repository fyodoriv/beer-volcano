use anyhow::{Result, bail};
use beer_volcano::{
    Api,
    requests::dispatch,
    setup::{PROFILE, quality},
};
use serde_json::{Value as V, json};
use std::sync::Mutex;

#[derive(Default)]
struct Fake {
    writes: Mutex<Vec<(String, String, V)>>,
    movie: bool,
    show: bool,
    partial: bool,
    imported: bool,
    rates: bool,
}
impl Api for Fake {
    fn call(&self, app: &str, path: &str, method: &str, data: Option<&V>) -> Result<V> {
        if app == "transmission" {
            if !self.rates {
                bail!("transfer stats unavailable")
            }
            return Ok(json!([
                {"hashString":"abc","rateDownload":8000000,"rateUpload":124000,"eta":121},
                {"hashString":"def","rateDownload":0,"rateUpload":0,"eta":-2},
                {"hashString":"seed","rateDownload":0,"rateUpload":45000,"eta":900}
            ]));
        }
        if let Some(v) = data {
            self.writes
                .lock()
                .unwrap()
                .push((path.to_string(), method.to_string(), v.clone()));
            return Ok(json!({"id":3}));
        }
        let movie = app == "radarr";
        if self.partial && !movie {
            bail!("service unavailable")
        }
        if path.starts_with("queue?") {
            return Ok(if movie {
                json!({"records":[{"downloadId":"ABC","movie":{"tmdbId":9,"title":"Sample"},"status":"downloading","size":40,"sizeleft":10}],"totalRecords":1})
            } else {
                json!({"records":[{"series":{"tvdbId":7},"episode":{"episodeNumber":1,"seasonNumber":1},"status":"downloading","size":100,"sizeleft":2},{"downloadId":"DEF","series":{"tvdbId":7},"episode":{"episodeNumber":2,"seasonNumber":2},"status":"downloading","size":100,"sizeleft":80}],"totalRecords":2})
            });
        }
        if path.contains("lookup?") {
            return Ok(
                json!([{"title":if movie{"Sample"}else{"Show"},"year":1990,"tmdbId":9,"tvdbId":7,"seasons":[{"seasonNumber":0},{"seasonNumber":1},{"seasonNumber":2}]}]),
            );
        }
        if path == "qualityprofile" {
            return Ok(json!([{"name":PROFILE,"id":2}]));
        }
        if path == "rootfolder" {
            return Ok(json!([{"path":"/movies"},{"path":"/tv"}]));
        }
        if movie && self.movie {
            return Ok(json!([{"tmdbId":9}]));
        }
        if movie && self.imported {
            return Ok(json!([{"tmdbId":14,"hasFile":true}]));
        }
        if !movie && self.show {
            return Ok(
                json!([{"tvdbId":7,"id":13,"title":"Show","year":1990,"monitored":true,"seasons":[{"seasonNumber":1,"monitored":true},{"seasonNumber":2,"monitored":false},{"seasonNumber":3,"monitored":false}]}]),
            );
        }
        Ok(json!([]))
    }
}
fn movie() -> V {
    json!({"action":"add","kind":"movie","id":9,"title":"Sample","year":1990,"rightsConfirmed":true})
}
fn show() -> V {
    json!({"action":"add","kind":"show","scope":"season:2","id":7,"title":"Show","year":1990,"rightsConfirmed":true})
}
#[test]
fn read_only_and_progress() -> Result<()> {
    let api = Fake {
        imported: true,
        ..Default::default()
    };
    let q = dispatch(&api, &json!({"action":"queue","track":show()}))?;
    assert_eq!(q["count"], 3);
    assert_eq!(q["rows"][0]["percent"], 75);
    assert_eq!(q["progress"]["percent"], 20);
    assert_eq!(q["progress"]["episode"], "S02 · E02");
    let q = dispatch(
        &api,
        &json!({"action":"queue","track":{"kind":"movie","id":14}}),
    )?;
    assert_eq!(q["progress"]["status"], "Imported");
    assert_eq!(
        dispatch(&api, &json!({"action":"search","term":"Sample"}))?["results"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for msg in [
        json!({"action":"stop"}),
        json!({"action":"search","term":" "}),
        json!({"action":"search","term":"x".repeat(141)}),
    ] {
        assert!(dispatch(&api, &msg).is_err());
    }
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}
#[test]
fn movie_duplicate_and_profile() -> Result<()> {
    let mut api = Fake::default();
    dispatch(&api, &movie())?;
    api.movie = true;
    dispatch(&api, &movie())?;
    let writes = api.writes.lock().unwrap();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].2["qualityProfileId"], 2);
    assert_eq!(writes[0].2["addOptions"]["searchForMovie"], true);
    Ok(())
}
#[test]
fn validate_selection() {
    let api = Fake::default();
    for s in [
        json!(null),
        json!(1),
        json!("season:0"),
        json!("season:9"),
        json!("season:01"),
        json!("season:12345"),
    ] {
        let mut m = show();
        m["scope"] = s;
        assert!(dispatch(&api, &m).is_err())
    }
    for (field, val) in [
        ("kind", json!("file")),
        ("year", json!(1992)),
        ("title", json!("Mismatch")),
        ("id", json!(-1)),
        ("id", json!(true)),
        ("id", json!(2147483648u64)),
    ] {
        let mut m = movie();
        m[field] = val;
        assert!(dispatch(&api, &m).is_err())
    }
    assert!(api.writes.lock().unwrap().is_empty());
}
#[test]
fn selected_season_and_extension() -> Result<()> {
    let mut api = Fake::default();
    let mut first = show();
    first["scope"] = json!("firstSeason");
    dispatch(&api, &first)?;
    dispatch(&api, &show())?;
    api.show = true;
    let mut msg = show();
    msg["extend"] = json!(true);
    dispatch(&api, &msg)?;
    let w = api.writes.lock().unwrap();
    assert_eq!(w.len(), 4);
    for (i, flags) in [
        [false, true, false],
        [false, false, true],
        [true, true, false],
    ]
    .iter()
    .enumerate()
    {
        for (n, expected) in flags.iter().enumerate() {
            assert_eq!(w[i].2["seasons"][n]["monitored"], *expected)
        }
    }
    assert_eq!(w[2].0, "series/13");
    assert_eq!(w[2].1, "PUT");
    assert_eq!(
        w[3].2,
        json!({"name":"SeasonSearch","seriesId":13,"seasonNumber":2})
    );
    Ok(())
}
#[test]
fn quality_priority() -> Result<()> {
    let mut p = json!({"items":[{"quality":{"name":"UHD","resolution":2160}},{"quality":{"name":"Raw-HD","resolution":1080}},{"items":[{"quality":{"name":"HD","resolution":1080}}]},{"quality":{"name":"BR-DISK","resolution":2160}},{"quality":{"resolution":720}}]});
    quality(&mut p)?;
    assert_eq!(p["cutoff"], 16);
    assert_eq!(p["upgradeAllowed"], true);
    for i in 0..5 {
        assert_eq!(p["items"][i]["allowed"], i >= 3);
    }
    assert_eq!(p["items"][3]["items"][0]["allowed"], true);
    assert_eq!(p["items"][4]["quality"]["resolution"], 2160);
    Ok(())
}

#[test]
fn permission_and_saved_counts() -> Result<()> {
    let mut api = Fake::default();
    let matches = dispatch(
        &api,
        &json!({"action":"search","term":"Sample","fromTitle":true,"year":1990}),
    )?;
    assert!(matches.get("direct").is_none());
    let searches = api.writes.lock().unwrap().len();
    for item in [movie(), show()] {
        for extra in [
            json!({}),
            json!({"rightsConfirmed":false}),
            json!({"rightsConfirmed":"true"}),
            json!({"rightsConfirmed":1}),
            json!({"rightsConfirmed":true,"automatic":true}),
            json!({"rightsConfirmed":true,"scope":"all"}),
        ] {
            let mut m = item.clone();
            m.as_object_mut().unwrap().remove("rightsConfirmed");
            m.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            assert!(dispatch(&api, &m).is_err());
        }
    }
    let unconfirmed = api.writes.lock().unwrap().len() - searches;
    dispatch(&api, &movie())?;
    dispatch(&api, &show())?;
    let confirmed = api.writes.lock().unwrap().len() - unconfirmed - searches;
    api.movie = true;
    dispatch(&api, &movie())?;
    let duplicate = api.writes.lock().unwrap().len() - searches - unconfirmed - confirmed;
    assert_eq!((searches, unconfirmed, confirmed, duplicate), (0, 0, 2, 0));
    let metrics: V = serde_json::from_str(include_str!("../docs/proof/metrics.json"))?;
    assert_eq!(
        metrics["writes"],
        json!({"search":searches,"unconfirmed":unconfirmed,"confirmed":confirmed,"duplicate":duplicate})
    );
    let readme = include_str!("../README.md");
    let block = readme
        .split_once("<!-- proof:start -->")
        .unwrap()
        .1
        .split_once("<!-- proof:end -->")
        .unwrap()
        .0;
    let counts: Vec<_> = block
        .lines()
        .filter(|l| l.starts_with("| "))
        .skip(2)
        .map(|line| {
            line.split('|')
                .nth(3)
                .unwrap()
                .trim()
                .parse::<usize>()
                .unwrap()
        })
        .collect();
    assert_eq!(counts, [searches, unconfirmed, confirmed, duplicate]);
    assert!(
        block.contains(metrics["date"].as_str().unwrap())
            && block.matches(metrics["kind"].as_str().unwrap()).count() == 4
    );
    Ok(())
}

#[test]
fn audio_changes_wait_for_permission_and_valid_selection() {
    let api = Fake::default();
    for mut request in [movie(), show()] {
        request["preferredAudio"] = json!("French");
        request["rightsConfirmed"] = json!(false);
        assert!(dispatch(&api, &request).is_err());
        request["rightsConfirmed"] = json!(true);
        request["year"] = json!(2001);
        assert!(dispatch(&api, &request).is_err());
    }
    assert!(api.writes.lock().unwrap().is_empty());
}

#[test]
fn custom_subtitle_rules_are_preserved() {
    struct Custom(V);
    impl Api for Custom {
        fn call(&self, app: &str, path: &str, method: &str, _: Option<&V>) -> Result<V> {
            assert_eq!(app, "bazarr");
            assert_eq!(method, "GET");
            assert_eq!(path, "system/languages/profiles");
            Ok(json!([self.0]))
        }
    }
    for (key, value) in [
        ("name", json!("Personal")),
        ("mustContain", json!(["dub"])),
        (
            "items",
            json!([{"id":1,"language":"en"},{"id":2,"language":"es"}]),
        ),
        ("items", json!([{"id":1,"language":"en","forced":"True"}])),
        ("cutoff", json!(null)),
    ] {
        let mut profile = json!({"name":"English","profileId":1,"profileType":"basic","items":[{"id":1,"language":"en"}],"cutoff":1});
        profile[key] = value;
        assert!(beer_volcano::languages::subtitles(&Custom(profile), "fr").is_err());
    }
}

#[test]
fn confirm_both_subtitle_settings_before_reporting_success() {
    struct PartialSave(Mutex<V>);
    impl Api for PartialSave {
        fn call(&self, _: &str, path: &str, _: &str, data: Option<&V>) -> Result<V> {
            match path {
                "system/languages/profiles" => Ok(self.0.lock().unwrap().clone()),
                "system/languages" => Ok(json!([
                    {"code2":"it","enabled":true},{"code2":"en","enabled":true},{"code2":"fr","enabled":false}
                ])),
                "system/settings" => {
                    let body = data.unwrap();
                    assert_eq!(body["languages-enabled"], json!(["it", "en", "fr"]));
                    let items = &body["languages-profiles"][0]["items"];
                    assert_eq!(items[0]["language"], "en");
                    assert_eq!(items[1]["language"], "fr");
                    *self.0.lock().unwrap() = body["languages-profiles"].clone();
                    Ok(json!({}))
                }
                _ => panic!("Unexpected operation"),
            }
        }
    }
    let api = PartialSave(Mutex::new(
        json!([{"name":"English","profileId":1,"profileType":"basic","items":[{"id":1,"language":"en"}],"cutoff":1}]),
    ));
    assert!(beer_volcano::languages::subtitles(&api, "fr").is_err());
    assert_eq!(api.0.lock().unwrap()[0]["items"][1]["language"], "fr");
}

#[test]
fn live_transfer_rates() -> Result<()> {
    let api = Fake {
        rates: true,
        ..Default::default()
    };
    let request = json!({"action":"queue","track":movie()});
    let q = dispatch(&api, &request)?;
    assert!(q["measuredAt"].as_u64().is_some_and(|ms| ms > 0));
    assert_eq!(q["rates"], json!({"down":8000000,"up":169000}));
    for row in [&q["rows"][0], &q["progress"]] {
        assert_eq!(row["rates"], json!({"down":8000000,"up":124000,"eta":121}));
    }
    assert!(q["rows"][1]["rates"].is_null());
    assert_eq!(q["rows"][2]["rates"], json!({"down":0,"up":0,"eta":null}));
    assert!(!q.to_string().contains("ABC"));
    assert!(api.writes.lock().unwrap().is_empty());
    let q = dispatch(&Fake::default(), &request)?;
    assert_eq!(q["count"], 3);
    assert!(q["rates"].is_null() && q["progress"]["rates"].is_null());
    Ok(())
}
