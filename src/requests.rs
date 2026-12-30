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
// episodeCount can exclude unmonitored episodes. Only the full catalog
// count can establish that the season is complete.
fn inventory(record: &V) -> V {
    let mut result = json!({});
    for season in record["seasons"].as_array().into_iter().flatten() {
        let n = number(&season["seasonNumber"]);
        if n > 0 {
            let stats = &season["statistics"];
            result[n.to_string()] = json!({"have":stats["episodeFileCount"].as_u64(),"total":stats["totalEpisodeCount"].as_u64()});
        }
    }
    result
}
fn details(k: Kind, row: &V) -> Option<V> {
    let mut card = k.card(row);
    if number(&card["id"]) == 0 {
        return None;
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
        if known {
            card["inventory"] = inventory(row);
        }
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
    Some(card)
}
fn search(api: &impl Api, k: Kind, term: &str) -> Result<Vec<V>> {
    let reply = api.get(
        k.service(),
        &format!("{}/lookup?term={}", k.route(), query(term)),
    )?;
    Ok(rows(&reply)?
        .iter()
        .filter_map(|row| details(k, row))
        .collect())
}
// Exact titles already in the library. Nothing here asks an outside service.
fn local(api: &impl Api, k: Kind, term: &str) -> Result<Vec<V>> {
    let reply = api.get(k.service(), k.route())?;
    let folded = term.to_lowercase();
    Ok(rows(&reply)?
        .iter()
        .filter(|row| number(&row["id"]) > 0 && title(row).trim().to_lowercase() == folded)
        .filter_map(|row| details(k, row))
        .collect())
}

// One snapshot per refresh. Include uploads after import in the totals, and
// count a season pack only once even when Sonarr lists every episode.
#[derive(Default)]
struct Transfers {
    measured_at: Option<u64>,
    totals: V,
    by_id: HashMap<String, V>,
    // Paused state by hash. None marks a hash that cannot be controlled.
    paused: HashMap<String, Option<bool>>,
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
        let id = id.to_ascii_lowercase();
        let paused = item["status"].as_u64().map(|status| status == 0);
        snapshot
            .paused
            .entry(id.clone())
            .and_modify(|seen| *seen = None)
            .or_insert(paused);
        snapshot
            .by_id
            .insert(id, json!({"down":d,"up":u,"eta":eta}));
    }
    snapshot.totals = json!({"down":down,"up":up});
    Ok(snapshot)
}
fn queue(api: &impl Api, k: Kind) -> Result<(Vec<V>, u64, bool)> {
    let data = api.get(
        k.service(),
        "queue?pageSize=1000&includeSeries=true&includeMovie=true&includeEpisode=true",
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
    let count = data["totalRecords"].as_u64().context("count")?;
    let complete = count <= result.len() as u64;
    Ok((result, count, complete))
}
fn hash(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn token(hash: &str) -> String {
    crate::sha256_hex(format!("transfer:{hash}").as_bytes())[..32].to_owned()
}

struct Downloads {
    rows: Vec<V>,
    count: u64,
    totals: Transfers,
    // Opaque token to private hash. Never serialized.
    controls: HashMap<String, String>,
}
fn downloads(api: &impl Api) -> Result<Downloads> {
    let (totals, movies, shows) = thread::scope(|s| {
        let stats = s.spawn(|| transfers(api).unwrap_or_default());
        let movies = s.spawn(|| queue(api, Kind::Movie));
        let shows = queue(api, Kind::Show);
        (stats.join().unwrap(), movies.join().unwrap(), shows)
    });
    let (mut list, a, all_movies) = movies?;
    let (tv, b, all_shows) = shows?;
    list.extend(tv);
    // Keep the manager's private transfer identifier out of both web views.
    let ids: Vec<String> = list
        .iter_mut()
        .map(|row| {
            let id = row.as_object_mut().unwrap().remove("downloadId");
            id.as_ref()
                .and_then(V::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase()
        })
        .collect();
    // One transfer must mean one title and season. A hidden queue page or a
    // pack shared by several targets would make pause or delete wider than shown.
    let mut targets: HashMap<&str, Option<[V; 3]>> = HashMap::new();
    for (row, id) in list.iter().zip(&ids) {
        let target = ["kind", "id", "season"].map(|key| row[key].clone());
        targets
            .entry(id)
            .and_modify(|seen| {
                if seen.as_ref() != Some(&target) {
                    *seen = None
                }
            })
            .or_insert(Some(target));
    }
    let mut controls = HashMap::new();
    for (row, id) in list.iter_mut().zip(&ids) {
        if let Some(rates) = totals.by_id.get(id) {
            row["rates"] = rates.clone();
        }
        let selected = identify(row).is_ok_and(|(k, _)| k.movie() || row["season"].is_u64());
        let unique = targets.get(id.as_str()).is_some_and(Option::is_some);
        let Some(paused) = totals.paused.get(id).copied().flatten() else {
            continue;
        };
        if !(all_movies && all_shows && hash(id) && selected && unique) {
            continue;
        }
        let waiting = ["Downloading", "Queued", "Pending", "Waiting"];
        if paused && waiting.iter().any(|s| row["status"] == *s) {
            row["status"] = json!("Paused");
        } else if !paused && row["status"] == "Paused" {
            row["status"] = json!("Pending");
        }
        let token = token(id);
        row["transfer"] = json!(token);
        row["paused"] = json!(paused);
        controls.insert(token, id.clone());
    }
    list.sort_by_key(|r| r["status"] != "Downloading");
    Ok(Downloads {
        rows: list,
        count: a + b,
        totals,
        controls,
    })
}
/// The only Transmission changes Beer Volcano sends: one named transfer.
/// Transmission treats a missing or empty id list as every torrent.
pub fn transfer_rpc(method: &str, arguments: &V) -> Result<V> {
    let fields = arguments.as_object().context("arguments")?;
    let one = arguments["ids"]
        .as_array()
        .is_some_and(|ids| ids.len() == 1 && ids[0].as_str().is_some_and(hash));
    let exact = match method {
        "torrent-stop" | "torrent-start" => fields.len() == 1,
        "torrent-remove" => fields.len() == 2 && arguments["delete-local-data"] == true,
        _ => false,
    };
    ensure!(one && exact, "transfer request");
    Ok(json!({"method":method,"arguments":arguments}))
}
fn control(api: &impl Api, msg: &V) -> Result<V> {
    ensure!(
        msg["confirmed"] == true && msg.get("automatic").is_none(),
        "confirmation required"
    );
    let method = match msg["operation"].as_str() {
        Some("pause" | "stop") => "torrent-stop",
        Some("resume") => "torrent-start",
        Some("delete") => "torrent-remove",
        _ => bail!("invalid operation"),
    };
    let (k, id) = identify(msg)?;
    let season = &msg["season"];
    ensure!(
        if k.movie() {
            season.is_null()
        } else {
            season.is_u64()
        },
        "invalid season"
    );
    let wanted = msg["transfer"].as_str().context("transfer")?;
    ensure!(
        wanted.len() == 32 && wanted.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid transfer"
    );
    // Match again against what the managers and Transmission report now.
    let current = downloads(api)?;
    let shown = current.rows.iter().any(|r| {
        r["transfer"] == wanted && r["kind"] == k.name() && r["id"] == id && r["season"] == *season
    });
    let Some(hash) = current.controls.get(wanted).filter(|_| shown) else {
        return Ok(
            json!({"error":"That download changed or is unavailable. Refresh Downloads. Nothing was changed."}),
        );
    };
    let mut arguments = json!({"ids":[hash]});
    if method == "torrent-remove" {
        arguments["delete-local-data"] = json!(true);
    }
    api.write("transmission", method, "POST", &arguments)?;
    Ok(json!({"ok":true}))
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
    let active = entries
        .iter()
        .filter(|r| {
            r["kind"] == k.name() && r["id"] == id && season.is_none_or(|s| r["season"] == s)
        })
        .min_by_key(|r| r["status"] != "Downloading");
    // What is already in the library, whether or not something is downloading.
    let record = existing(api, k, id);
    let record = if active.is_some() {
        record.unwrap_or_default()
    } else {
        record?
    };
    let episodes = record.as_ref().filter(|_| !k.movie()).map(|record| {
        record["seasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| {
                number(&s["seasonNumber"]) > 0 && season.is_none_or(|n| s["seasonNumber"] == n)
            })
            .map(|s| number(&s["statistics"]["episodeFileCount"]))
            .sum::<u64>()
    });
    let imported = k.movie() && record.as_ref().is_some_and(|r| r["hasFile"] == true);
    let count = episodes.unwrap_or_default();
    let mut result = if let Some(active) = active {
        json!({"rates":active["rates"],"status":active["status"],"percent":active["percent"],"episode":active["episode"]})
    } else if record.is_none() {
        json!({"status":"Not added"})
    } else if imported {
        json!({"status":"Imported"})
    } else if count > 0 {
        json!({"status":format!("{count} episode{} imported",if count==1{""}else{"s"})})
    } else {
        json!({"status":"Waiting for a release"})
    };
    result["available"] = json!(imported || count > 0);
    if let Some(episodes) = episodes {
        result["episodes"] = json!(episodes);
        if let Some(show) = &record {
            result["inventory"] = inventory(show);
            result["monitored"] = details(k, show).context("show")?["monitored"].take();
        }
    }
    Ok(result)
}
fn matches_card(k: Kind, record: &V, msg: &V) -> bool {
    let card = k.card(record);
    card["title"] == msg["title"] && card["year"] == msg["year"]
}
// Re-read both sources after confirmation. Never turn a missing-only
// request into a new series, a season search or a monitoring change.
fn missing_episodes(api: &impl Api, record: &V, n: u64) -> Result<V> {
    let series = record["id"].as_u64().context("series id")?;
    let season = &inventory(record)[n.to_string()];
    ensure!(season.is_object(), "season unavailable");
    if season["total"]
        .as_u64()
        .is_some_and(|t| t > 0 && season["have"] == t)
    {
        return Ok(json!({"notice":"Season complete. No request sent."}));
    }
    let (activity, _, complete) = queue(api, Kind::Show)?;
    if !complete
        || activity.iter().any(|r| {
            r["id"].is_null()
                || (r["id"] == record["tvdbId"] && (r["season"].is_null() || r["season"] == n))
        })
    {
        return Ok(
            json!({"notice":"Check Activity before requesting this season again. No request sent."}),
        );
    }
    let list = api.get(
        "sonarr",
        &format!("episode?seriesId={series}&seasonNumber={n}"),
    )?;
    let now = SystemTime::now();
    let mut ids = Vec::new();
    for ep in rows(&list)? {
        if ep["seriesId"] != series || ep["seasonNumber"] != n || ep["hasFile"] != false {
            continue;
        }
        let aired = ep["airDateUtc"]
            .as_str()
            .and_then(|s| plist::Date::from_xml_format(s).ok());
        if aired.is_some_and(|date| SystemTime::from(date) <= now) {
            ids.push(ep["id"].as_u64().filter(|i| *i > 0).context("episode id")?);
        }
    }
    if ids.is_empty() {
        return Ok(json!({"notice":"No missing episodes with a past air date. No request sent."}));
    }
    api.write(
        "sonarr",
        "command",
        "POST",
        &json!({"name":"EpisodeSearch","episodeIds":ids}),
    )?;
    Ok(
        json!({"notice":format!("Searching for missing episodes in Season {n}. Check Activity for matches.")}),
    )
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
    let existing = existing(api, k, id)?;
    if msg["missingOnly"] == true {
        let record = existing.as_ref().context("show removed")?;
        ensure!(
            msg["extend"] == true && matches_card(k, record, msg),
            "selection changed"
        );
        return missing_episodes(api, record, season.context("season required")?);
    }
    if let Some(mut record) = existing {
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
            if number(&target["statistics"]["episodeFileCount"]) > 0 {
                return Ok(
                    json!({"notice":"Season changed. Check progress before requesting missing episodes."}),
                );
            }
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
type Found = Result<Vec<V>>;
fn both<A: Api>(api: &A, msg: &V, find: fn(&A, Kind, &str) -> Found) -> Result<(Found, Found)> {
    let term = msg["term"].as_str().context("term")?.trim();
    ensure!((1..=140).contains(&term.chars().count()), "invalid term");
    Ok(thread::scope(|s| {
        let movies = s.spawn(|| find(api, Kind::Movie, term));
        let shows = find(api, Kind::Show, term);
        (movies.join().unwrap(), shows)
    }))
}
fn listed(a: Found, b: Found, msg: &V) -> Result<V> {
    let partial = a.is_err() || b.is_err();
    ensure!(a.is_ok() || b.is_ok(), "no results");
    let mut list = a.unwrap_or_default();
    list.extend(b.unwrap_or_default());
    let folded = msg["term"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    list.sort_by_key(|r| (title(r).to_lowercase() != folded, r["year"] != msg["year"]));
    list.truncate(12);
    Ok(json!({"results":list,"partial":partial}))
}
pub fn dispatch(api: &impl Api, msg: &V) -> Result<V> {
    match msg["action"].as_str() {
        Some("add") => submit(api, msg),
        Some("queue") => {
            let current = downloads(api)?;
            let mut result = json!({"count":current.count,"rates":current.totals.totals,"measuredAt":current.totals.measured_at});
            if let Some(item) = msg.get("track").filter(|t| !t.is_null()) {
                result["progress"] = progress(api, item, &current.rows)?;
            }
            result["rows"] = V::Array(current.rows);
            Ok(result)
        }
        Some("transfer") => control(api, msg),
        Some("local") => {
            let (a, b) = both(api, msg, local)?;
            listed(a, b, msg)
        }
        Some("search") => {
            let (a, b) = both(api, msg, search)?;
            listed(a, b, msg)
        }
        _ => bail!("unknown action"),
    }
}
