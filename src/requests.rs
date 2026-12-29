use crate::Api;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{collections::HashMap, thread, time::SystemTime};

#[derive(Clone, Copy)]
enum Kind {
    Movie,
    Show,
}
impl Kind {
    fn parse(v: &V) -> Result<Self> {
        match v.as_str() {
            Some("movie") => Ok(Self::Movie),
            Some("show") => Ok(Self::Show),
            _ => bail!("invalid kind"),
        }
    }
    fn movie(self) -> bool {
        matches!(self, Self::Movie)
    }
    fn name(self) -> &'static str {
        if self.movie() { "movie" } else { "show" }
    }
    fn service(self) -> &'static str {
        if self.movie() { "radarr" } else { "sonarr" }
    }
    fn route(self) -> &'static str {
        if self.movie() { "movie" } else { "series" }
    }
    fn id(self) -> &'static str {
        if self.movie() { "tmdbId" } else { "tvdbId" }
    }
    fn card(self, row: &V) -> V {
        json!({"kind":self.name(),"id":row[self.id()],"title":title(row),"year":number(&row["year"])})
    }
}
fn title(v: &V) -> String {
    v["title"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(140)
        .collect()
}
fn number(v: &V) -> u64 {
    v.as_u64().unwrap_or_default()
}
fn rows(v: &V) -> Result<&[V]> {
    Ok(v.as_array().context("missing list")?)
}
fn scope(s: &V) -> Result<Option<u64>> {
    match s.as_str().context("scope")? {
        "all" => Ok(None),
        "firstSeason" => Ok(Some(1)),
        value => {
            let n = value.strip_prefix("season:").context("season")?;
            ensure!(
                n.len() <= 4 && !n.starts_with('0') && n.bytes().all(|x| x.is_ascii_digit()),
                "invalid season"
            );
            Ok(Some(n.parse()?))
        }
    }
}
fn query(term: &str) -> String {
    let mut result = String::new();
    for b in term.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            result.push(b as char)
        } else {
            result.push_str(&format!("%{b:02X}"))
        }
    }
    result
}
fn search(api: &impl Api, k: Kind, term: &str) -> Result<Vec<V>> {
    let reply = api.get(
        k.service(),
        &format!("{}/lookup?term={}", k.route(), query(term)),
    )?;
    let mut found = Vec::new();
    for row in rows(&reply)? {
        let mut card = k.card(row);
        if number(&card["id"]) == 0 {
            continue;
        }
        let known = number(&row["id"]) > 0;
        if !k.movie() {
            let mut seasons = Vec::new();
            let mut monitored = Vec::new();
            for season in row["seasons"].as_array().into_iter().flatten() {
                let n = number(&season["seasonNumber"]);
                if n == 0 {
                    continue;
                }
                seasons.push(n);
                if known && season["monitored"] == true {
                    monitored.push(n)
                }
            }
            seasons.sort_unstable();
            card["seasons"] = json!(seasons);
            card["monitored"] = json!(monitored);
        }
        if known {
            let files = number(&row["statistics"]["episodeFileCount"]);
            card["state"] = if row["hasFile"] == true {
                json!("Imported")
            } else if files > 0 {
                json!(format!("{files} episodes imported"))
            } else {
                json!("Already added")
            };
        }
        found.push(card)
    }
    Ok(found)
}

// One snapshot per refresh. Include uploads after import in the totals, and
// count a season pack only once even when Sonarr lists every episode.
#[derive(Default)]
struct Transfers {
    measured_at: Option<u64>,
    totals: V,
    by_id: HashMap<String, V>,
}
fn transfers(api: &impl Api) -> Result<Transfers> {
    let measured_at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let data = api.get("transmission", "rates")?;
    let mut snapshot = Transfers {
        measured_at: Some(measured_at.as_millis().try_into()?),
        ..Transfers::default()
    };
    let (mut down, mut up) = (0u64, 0u64);
    for item in rows(&data)? {
        let id = item["hashString"]
            .as_str()
            .filter(|id| !id.is_empty())
            .context("transfer")?;
        let d = item["rateDownload"].as_u64().context("download")?;
        let u = item["rateUpload"].as_u64().context("upload")?;
        down = down.saturating_add(d);
        up = up.saturating_add(u);
        let eta = item["eta"].as_u64().filter(|_| d > 0);
        snapshot
            .by_id
            .insert(id.to_ascii_lowercase(), json!({"down":d,"up":u,"eta":eta}));
    }
    snapshot.totals = json!({"down":down,"up":up});
    Ok(snapshot)
}
fn queue(api: &impl Api, k: Kind) -> Result<(Vec<V>, u64)> {
    let data = api.get(
        k.service(),
        "queue?pageSize=250&includeSeries=true&includeMovie=true&includeEpisode=true",
    )?;
    let mut result = Vec::new();
    for r in rows(&data["records"])? {
        let item = &r[k.route()];
        let ep = &r["episode"];
        let pct = match (r["size"].as_f64(), r["sizeleft"].as_f64()) {
            (Some(size), Some(left)) if size > 0. => {
                Some((100. * (size - left) / size).clamp(0., 100.) as u64)
            }
            _ => None,
        };
        let status = if matches!(
            r["trackedDownloadStatus"].as_str(),
            Some("error" | "warning")
        ) {
            "Needs attention"
        } else {
            match r["status"].as_str().unwrap_or_default() {
                "downloading" => "Downloading",
                "queued" => "Queued",
                "paused" => "Paused",
                "completed" => "Importing",
                "delay" => "Waiting",
                "failed" => "Failed",
                _ => "Pending",
            }
        };
        let episode = match ep["episodeNumber"].as_u64() {
            Some(n) if !k.movie() => format!("S{:02} · E{n:02}", number(&ep["seasonNumber"])),
            _ => String::new(),
        };
        let mut name = title(item);
        if name.is_empty() {
            name = if k.movie() { "Movie" } else { "Series" }.into()
        }
        result.push(json!({"kind":k.name(),"id":item[k.id()],"season":r.get("seasonNumber").unwrap_or(&ep["seasonNumber"]),
 "downloadId":r["downloadId"],"title":name,"year":item["year"],"episode":episode,"percent":pct,"status":status}));
    }
    Ok((result, data["totalRecords"].as_u64().context("count")?))
}
fn identify(msg: &V) -> Result<(Kind, u64)> {
    let k = Kind::parse(&msg["kind"])?;
    let id = number(&msg["id"]);
    ensure!((1..1 << 31).contains(&id), "invalid id");
    Ok((k, id))
}
fn existing(api: &impl Api, k: Kind, id: u64) -> Result<Option<V>> {
    let list = api.get(k.service(), &format!("{}?{}={id}", k.route(), k.id()))?;
    Ok(rows(&list)?.iter().find(|x| x[k.id()] == id).cloned())
}
fn progress(api: &impl Api, item: &V, entries: &[V]) -> Result<V> {
    let (k, id) = identify(item)?;
    let season = if k.movie() || item.get("scope").is_none() {
        None
    } else {
        scope(&item["scope"])?
    };
    if let Some(active) = entries
        .iter()
        .filter(|r| {
            r["kind"] == k.name() && r["id"] == id && season.is_none_or(|s| r["season"] == s)
        })
        .min_by_key(|r| r["status"] != "Downloading")
    {
        return Ok(
            json!({"rates":active["rates"],"status":active["status"],"percent":active["percent"],"episode":active["episode"]}),
        );
    }
    let Some(record) = existing(api, k, id)? else {
        return Ok(json!({"status":"Not added"}));
    };
    if k.movie() && record["hasFile"] == true {
        return Ok(json!({"status":"Imported"}));
    }
    if !k.movie() {
        let count: u64 = record["seasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| {
                number(&s["seasonNumber"]) > 0 && season.is_none_or(|n| s["seasonNumber"] == n)
            })
            .map(|s| number(&s["statistics"]["episodeFileCount"]))
            .sum();
        if count > 0 {
            return Ok(
                json!({"status":format!("{count} episode{} imported",if count==1{""}else{"s"})}),
            );
        }
    }
    Ok(json!({"status":"Waiting for a release"}))
}
fn matches_card(k: Kind, record: &V, msg: &V) -> bool {
    let card = k.card(record);
    card["title"] == msg["title"] && card["year"] == msg["year"]
}
fn submit(api: &impl Api, msg: &V) -> Result<V> {
    let (k, id) = identify(msg)?;
    let app = k.service();
    ensure!(
        msg["rightsConfirmed"] == true && msg.get("automatic").is_none(),
        "permission required"
    );
    let season = if k.movie() {
        ensure!(msg.get("scope").is_none_or(|v| v == ""), "unexpected scope");
        None
    } else {
        Some(scope(&msg["scope"])?.context("one season required")?)
    };
    if let Some(mut record) = existing(api, k, id)? {
        if !k.movie() && msg["extend"] == true {
            let n = season.context("season required")?;
            ensure!(matches_card(k, &record, msg), "selection changed");
            let monitored = record["monitored"] == true;
            let target = record["seasons"]
                .as_array_mut()
                .context("series")?
                .iter_mut()
                .find(|s| s["seasonNumber"] == n)
                .context("season")?;
            if monitored && target["monitored"] != true {
                target["monitored"] = json!(true);
                let series = record["id"].as_u64().context("series id")?;
                api.write(app, &format!("series/{series}"), "PUT", &record)?;
                api.write(
                    app,
                    "command",
                    "POST",
                    &json!({"name":"SeasonSearch","seriesId":series,"seasonNumber":n}),
                )?;
                return Ok(json!({"notice":"Season added. Searching for a release."}));
            }
        }
        return Ok(json!({"notice":"Already added. No duplicate download."}));
    }
    let route = k.route();
    let provider = if k.movie() { "tmdb" } else { "tvdb" };
    let options = api.get(app, &format!("{route}/lookup?term={provider}%3A{id}"))?;
    let mut record = rows(&options)?
        .iter()
        .find(|x| x[k.id()] == id)
        .context("selection")?
        .clone();
    ensure!(
        number(&record["id"]) == 0 && matches_card(k, &record, msg),
        "selection changed"
    );
    let root = if k.movie() { "/movies" } else { "/tv" };
    ensure!(
        rows(&api.get(app, "rootfolder")?)?
            .iter()
            .any(|r| r["path"] == root),
        "media root"
    );
    if let Some(n) = season {
        ensure!(
            rows(&record["seasons"])?
                .iter()
                .any(|s| number(&s["seasonNumber"]) == n),
            "season unavailable"
        );
    }
    let (selected, fallback) = if let Some(audio) = msg["preferredAudio"].as_str() {
        match crate::languages::audio(api, app, audio) {
            Ok(selection) => selection,
            Err(_) => {
                return Ok(
                    json!({"error":"Could not apply audio preferences. Check the quality profile in Advanced tools. No title added."}),
                );
            }
        }
    } else {
        let profiles = api.get(app, "qualityprofile")?;
        let profile = rows(&profiles)?
            .iter()
            .find(|x| x["name"] == crate::setup::PROFILE)
            .context("profile")?;
        (profile["id"].as_u64().context("profile id")?, false)
    };
    record["qualityProfileId"] = json!(selected);
    record["rootFolderPath"] = json!(root);
    record["monitored"] = json!(true);
    if k.movie() {
        record["minimumAvailability"] = json!("released");
        record["addOptions"] = json!({"searchForMovie":true});
    } else {
        let seasons = record["seasons"].as_array_mut().context("seasons")?;

        for s in seasons {
            let n = number(&s["seasonNumber"]);
            s["monitored"] = json!(n > 0 && season.is_none_or(|requested| n == requested));
        }
        let monitor = match season {
            Some(1) => "firstSeason",
            _ => "skip",
        };
        record["seasonFolder"] = json!(true);
        record["monitorNewItems"] = json!("none");
        record["addOptions"] = json!({"monitor":monitor,"searchForMissingEpisodes":true});
    }
    let result = api.write(app, route, "POST", &record)?;
    ensure!(number(&result["id"]) > 0, "unconfirmed");
    let warning = if fallback {
        "Selected audio unsupported. Preferring English. "
    } else {
        ""
    };
    Ok(json!({"notice":format!("{warning}Added {}. Searching for a release.",title(&record))}))
}
pub fn dispatch(api: &impl Api, msg: &V) -> Result<V> {
    match msg["action"].as_str() {
        Some("add") => submit(api, msg),
        Some("queue") => thread::scope(|s| {
            let stats = s.spawn(|| transfers(api).unwrap_or_default());
            let movies = s.spawn(|| queue(api, Kind::Movie));
            let shows = queue(api, Kind::Show);
            let (mut list, a) = movies.join().unwrap()?;
            let (tv, b) = shows?;
            list.extend(tv);
            list.sort_by_key(|r| r["status"] != "Downloading");
            let stats = stats.join().unwrap();
            for row in &mut list {
                // Keep the manager's private transfer identifier out of both web views.
                let id = row
                    .as_object_mut()
                    .unwrap()
                    .remove("downloadId")
                    .unwrap_or_default();
                if let Some(rates) = id
                    .as_str()
                    .and_then(|id| stats.by_id.get(&id.to_ascii_lowercase()))
                {
                    row["rates"] = rates.clone();
                }
            }
            let mut result = json!({"count":a+b,"rates":stats.totals,"measuredAt":stats.measured_at});
            if let Some(item) = msg.get("track").filter(|t| !t.is_null()) {
                result["progress"] = progress(api, item, &list)?;
            }
            result["rows"] = V::Array(list);
            Ok(result)
        }),
        Some("search") => {
            let term = msg["term"].as_str().context("term")?.trim();
            ensure!((1..=140).contains(&term.chars().count()), "invalid term");
            let (a, b) = thread::scope(|s| {
                let movies = s.spawn(|| search(api, Kind::Movie, term));
                let shows = search(api, Kind::Show, term);
                (movies.join().unwrap(), shows)
            });
            let partial = a.is_err() || b.is_err();
            ensure!(a.is_ok() || b.is_ok(), "no results");
            let mut list = a.unwrap_or_default();
            list.extend(b.unwrap_or_default());
            let folded = term.to_lowercase();
            list.sort_by_key(|r| (title(r).to_lowercase() != folded, r["year"] != msg["year"]));

            list.truncate(12);
            Ok(json!({"results":list,"partial":partial}))
        }
        _ => bail!("unknown action"),
    }
}
