use crate::Api;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{
    collections::{HashMap, HashSet},
    thread,
    time::SystemTime,
};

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
        "all" | "series" => Ok(None),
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
        let mut counts = inventory(row);
        if !known {
            // Lookup can use zero as a placeholder before Sonarr loads episodes.
            counts
                .as_object_mut()?
                .retain(|_, count| number(&count["total"]) > 0);
        }
        if known || counts.as_object().is_some_and(|counts| !counts.is_empty()) {
            card["inventory"] = counts;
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
fn local_cards(api: &impl Api, k: Kind, include: impl Fn(&V) -> bool) -> Result<Vec<V>> {
    let reply = api.get(k.service(), k.route())?;
    Ok(rows(&reply)?
        .iter()
        .filter(|row| number(&row["id"]) > 0 && include(row))
        .filter_map(|row| details(k, row))
        .collect())
}
// Exact titles already in the library. Nothing here asks an outside service.
fn local(api: &impl Api, k: Kind, term: &str) -> Result<Vec<V>> {
    let folded = term.to_lowercase();
    local_cards(api, k, |row| title(row).trim().to_lowercase() == folded)
}
fn library(api: &impl Api) -> Result<V> {
    let (movies, shows) = thread::scope(|s| {
        let movies = s.spawn(|| local_cards(api, Kind::Movie, |_| true));
        let shows = local_cards(api, Kind::Show, |_| true);
        (movies.join().unwrap(), shows)
    });
    let mut results = movies?;
    results.extend(shows?);
    results.sort_by_cached_key(|card| (title(card).to_lowercase(), number(&card["year"])));
    Ok(json!({"results":results}))
}

// One snapshot per refresh. Include uploads after import in the totals, and
// count a season pack only once even when Sonarr lists every episode.
#[derive(Default)]
struct Transfers {
    measured_at: Option<u64>,
    totals: V,
    // None marks a hash that appears more than once in Transmission.
    by_id: HashMap<String, Option<Transfer>>,
}

struct Transfer {
    rates: V,
    paused: Option<bool>,
    bytes: DownloadBytes,
    elapsed: Option<u64>,
    priority: Option<i64>,
}

#[derive(Clone, Copy, Default)]
struct DownloadBytes {
    size: Option<u64>,
    remaining: Option<u64>,
}
impl DownloadBytes {
    fn read(size: &V, remaining: &V) -> Self {
        // The managers can serialize a byte count as a decimal.
        fn count(value: &V) -> Option<u64> {
            value.as_u64().or_else(|| {
                value
                    .as_f64()
                    .filter(|n| *n >= 0. && *n < u64::MAX as f64 && n.fract() == 0.)
                    .map(|n| n as u64)
            })
        }
        let size = count(size);
        let remaining = count(remaining).filter(|left| size.is_none_or(|size| *left <= size));
        Self { size, remaining }
    }

    fn add_to(self, row: &mut V) {
        row["size"] = json!(self.size);
        row["remaining"] = json!(self.remaining);
        let percent = self
            .size
            .zip(self.remaining)
            .and_then(|(size, left)| (u128::from(size - left) * 100).checked_div(u128::from(size)));
        row["percent"] = json!(percent);
    }
}

fn bandwidth_priority(value: &V) -> Option<i64> {
    value
        .as_i64()
        .filter(|priority| (-1..=1).contains(priority))
}

fn transfers(api: &impl Api) -> Result<Transfers> {
    let measured_at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let data = api.get("transmission", "rates")?;
    let mut snapshot = Transfers {
        measured_at: Some(measured_at.as_millis().try_into()?),
        ..Transfers::default()
    };
    let (mut down, mut up) = (0u64, 0u64);
    let mut duplicate = false;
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
        snapshot
            .by_id
            .entry(id)
            .and_modify(|seen| {
                *seen = None;
                duplicate = true;
            })
            .or_insert_with(|| {
                Some(Transfer {
                    rates: json!({"down":d,"up":u,"eta":eta}),
                    paused: item["status"].as_u64().map(|status| status == 0),
                    bytes: DownloadBytes::read(&item["sizeWhenDone"], &item["leftUntilDone"]),
                    elapsed: item["secondsDownloading"].as_u64(),
                    priority: bandwidth_priority(&item["bandwidthPriority"]),
                })
            });
    }
    if !duplicate {
        snapshot.totals = json!({"down":down,"up":up});
    }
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
        let episode_number = if k.movie() {
            None
        } else {
            ep["episodeNumber"].as_u64()
        };
        let episode = match episode_number {
            Some(n) => format!("S{:02} · E{n:02}", number(&ep["seasonNumber"])),
            _ => String::new(),
        };
        let mut name = title(item);
        if name.is_empty() {
            name = if k.movie() { "Movie" } else { "Series" }.into()
        }
        let mut row = json!({"kind":k.name(),"id":item[k.id()],"season":r.get("seasonNumber").unwrap_or(&ep["seasonNumber"]),
 "downloadId":r["downloadId"],"title":name,"year":item["year"],"episode":episode,"episodeNumber":episode_number,"status":status});
        DownloadBytes::read(&r["size"], &r["sizeleft"]).add_to(&mut row);
        result.push(row);
    }
    let count = data["totalRecords"].as_u64().context("count")?;
    let complete = count <= result.len() as u64;
    Ok((result, count, complete))
}
fn hash(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Default)]
struct QueueTransfer {
    // Index within this queue snapshot only. Never used to authorize changes.
    index: usize,
    target: Option<[V; 3]>,
    episodes: Vec<Option<u64>>,
    token: Option<String>,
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
    let mut targets: HashMap<&str, QueueTransfer> = HashMap::new();
    for (index, (row, id)) in list.iter().zip(&ids).enumerate() {
        if id.is_empty() {
            continue;
        }
        let target = ["kind", "id", "season"].map(|key| row[key].clone());
        let group = targets.entry(id).or_default();
        if group.episodes.is_empty() {
            group.index = index;
            let selected = identify(row).is_ok_and(|(k, _)| {
                if k.movie() {
                    row["season"].is_null()
                } else {
                    row["season"].is_u64()
                }
            });
            group.target = selected.then_some(target);
        } else if group.target.as_ref() != Some(&target) {
            group.target = None;
        }
        group.episodes.push(row["episodeNumber"].as_u64());
    }
    let mut controls = HashMap::new();
    for (&id, group) in &mut targets {
        let Some(target) = &group.target else {
            continue;
        };
        if !(all_movies
            && all_shows
            && hash(id)
            && totals
                .by_id
                .get(id)
                .and_then(Option::as_ref)
                .is_some_and(|t| t.paused.is_some()))
        {
            continue;
        }
        // Bind approval to the visible scope, even if the torrent hash stays the same.
        group.episodes.sort_unstable();
        let identity = json!(["transfer", id, target, group.episodes]);
        let token = crate::sha256_hex(identity.to_string().as_bytes())[..32].to_owned();
        controls.insert(token.clone(), id.to_owned());
        group.token = Some(token);
    }
    for (row, id) in list.iter_mut().zip(&ids) {
        let group = targets.get(id.as_str());
        let count = group.map_or(1, |group| group.episodes.len());
        let transfer = totals.by_id.get(id).and_then(Option::as_ref);
        row["group"] = json!(group.map(|g| g.index));
        row["sharedCount"] = json!(count);
        row["priority"] = json!(transfer.and_then(|t| t.priority));
        row["elapsed"] = json!(transfer.and_then(|t| t.elapsed));
        if let Some(transfer) = transfer {
            row["rates"] = transfer.rates.clone();
        }
        let bytes = transfer.map_or_else(DownloadBytes::default, |t| t.bytes);
        // Manager sizes on pack rows are not reliable as either episode or pack sizes.
        if count > 1 || bytes.size.is_some() || bytes.remaining.is_some() {
            bytes.add_to(row);
        }
        let (Some(token), Some(paused)) = (
            group.and_then(|g| g.token.as_ref()),
            transfer.and_then(|t| t.paused),
        ) else {
            continue;
        };
        let waiting = ["Downloading", "Queued", "Pending", "Waiting"];
        if paused && waiting.iter().any(|s| row["status"] == *s) {
            row["status"] = json!("Paused");
        } else if !paused && row["status"] == "Paused" {
            row["status"] = json!("Pending");
        }
        row["transfer"] = json!(token);
        row["paused"] = json!(paused);
        // A manual restart can override a completed torrent's seeding limit.
        // Only Transmission can confirm there is still data to download.
        row["canResume"] = json!(paused && bytes.remaining.is_some_and(|left| left > 0));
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
        "torrent-set" => {
            fields.len() == 2 && bandwidth_priority(&arguments["bandwidthPriority"]).is_some()
        }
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
        Some("priority") => "torrent-set",
        _ => bail!("invalid operation"),
    };
    let priority = if method == "torrent-set" {
        Some(bandwidth_priority(&msg["priority"]).context("invalid priority")?)
    } else {
        None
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
        r["transfer"] == wanted
            && r["kind"] == k.name()
            && r["id"] == id
            && r["season"] == *season
            && (method != "torrent-start" || r["canResume"] == true)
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
    if let Some(priority) = priority {
        arguments["bandwidthPriority"] = json!(priority);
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
struct EpisodeSelection {
    season: Option<u64>,
    numbers: Option<HashSet<u64>>,
}

impl EpisodeSelection {
    fn parse(msg: &V) -> Result<Self> {
        let season = match msg["scope"].as_str() {
            Some("series") => None,
            Some(value) if value.starts_with("season:") => scope(&msg["scope"])?,
            _ => bail!("invalid episode scope"),
        };
        let numbers = if let Some(value) = msg.get("episodeNumbers") {
            let entries = rows(value)?;
            ensure!(
                season.is_some() && !entries.is_empty(),
                "invalid episode selection"
            );
            let numbers: HashSet<_> = entries.iter().map(number).collect();
            ensure!(
                numbers.len() == entries.len() && numbers.iter().all(|n| (1..1 << 31).contains(n)),
                "invalid episode numbers"
            );
            Some(numbers)
        } else {
            None
        };
        Ok(Self { season, numbers })
    }
}

struct Episode {
    id: u64,
    season: u64,
    number: u64,
    title: String,
    have: bool,
    aired: bool,
}

fn episode_inventory(api: &impl Api, record: &V, season: Option<u64>) -> Result<Vec<Episode>> {
    let series = number(&record["id"]);
    ensure!(series > 0, "series id");
    let mut route = format!("episode?seriesId={series}");
    if let Some(n) = season {
        route.push_str(&format!("&seasonNumber={n}"));
    }
    let list = api.get("sonarr", &route)?;
    let now = SystemTime::now();
    let mut episodes = Vec::new();
    let mut ids = HashSet::new();
    let mut positions = HashSet::new();
    for row in rows(&list)? {
        let n = number(&row["seasonNumber"]);
        if row["seriesId"] != series || n == 0 || season.is_some_and(|wanted| wanted != n) {
            continue;
        }
        let id = number(&row["id"]);
        let episode = number(&row["episodeNumber"]);
        ensure!(
            id > 0 && episode > 0 && ids.insert(id) && positions.insert((n, episode)),
            "invalid episode inventory"
        );
        episodes.push(Episode {
            id,
            season: n,
            number: episode,
            title: title(row),
            have: row["hasFile"].as_bool().context("episode file state")?,
            aired: row["airDateUtc"]
                .as_str()
                .and_then(|date| plist::Date::from_xml_format(date).ok())
                .is_some_and(|date| SystemTime::from(date) <= now),
        });
    }
    episodes.sort_unstable_by_key(|ep| (ep.season, ep.number));
    Ok(episodes)
}

fn season_episodes(api: &impl Api, msg: &V) -> Result<V> {
    let (kind, id) = identify(msg)?;
    ensure!(!kind.movie(), "show required");
    let selection = EpisodeSelection::parse(msg)?;
    ensure!(
        selection.season.is_some() && selection.numbers.is_none(),
        "season required"
    );
    let record = existing(api, kind, id)?.context("show unavailable")?;
    ensure!(matches_card(kind, &record, msg), "selection changed");
    let episodes: Vec<_> = episode_inventory(api, &record, selection.season)?
        .into_iter()
        .map(|ep| json!({"number":ep.number,"title":ep.title,"have":ep.have,"aired":ep.aired}))
        .collect();
    Ok(json!({"episodes":episodes}))
}

fn episode_queued(row: &V, record: &V, episode: &Episode) -> bool {
    let entry = &row["episode"];
    if let Some(id) = row["episodeId"]
        .as_u64()
        .filter(|&id| id != 0)
        .or_else(|| entry["id"].as_u64().filter(|&id| id != 0))
    {
        return id == episode.id;
    }
    let unrelated = |value: &V, target: &V| number(value) > 0 && value != target;
    if unrelated(&row["seriesId"], &record["id"])
        || unrelated(&entry["seriesId"], &record["id"])
        || unrelated(&row["series"]["tvdbId"], &record["tvdbId"])
    {
        return false;
    }
    // When a pack has no episode mapping, protect every candidate in its season.
    row["seasonNumber"]
        .as_u64()
        .or_else(|| entry["seasonNumber"].as_u64())
        .is_none_or(|n| n == episode.season)
        && entry["episodeNumber"]
            .as_u64()
            .is_none_or(|n| n == episode.number)
}

fn inventory_pending(prefix: &str) -> V {
    json!({"notice":format!("{prefix}Episode inventory is unavailable or has changed. Refresh the show and retry. No search sent.")})
}

// Check current files and queued episodes before sending the exact search.
fn missing_episodes(
    api: &impl Api,
    record: &V,
    selection: &EpisodeSelection,
    prefix: &str,
) -> Result<V> {
    let Ok(episodes) = episode_inventory(api, record, selection.season) else {
        return Ok(inventory_pending(prefix));
    };
    let incomplete = if let Some(numbers) = &selection.numbers {
        episodes
            .iter()
            .filter(|ep| numbers.contains(&ep.number))
            .count()
            != numbers.len()
    } else {
        record["seasons"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|season| {
                let n = number(&season["seasonNumber"]);
                n > 0
                    && selection.season.is_none_or(|wanted| wanted == n)
                    && number(&season["statistics"]["totalEpisodeCount"])
                        > episodes.iter().filter(|ep| ep.season == n).count() as u64
            })
    };
    if episodes.is_empty() || incomplete {
        return Ok(inventory_pending(prefix));
    }
    let mut eligible = episodes
        .iter()
        .filter(|ep| {
            ep.aired
                && !ep.have
                && selection
                    .numbers
                    .as_ref()
                    .is_none_or(|ns| ns.contains(&ep.number))
        })
        .peekable();
    if eligible.peek().is_none() {
        return Ok(
            json!({"notice":format!("{prefix}No missing aired episodes in this selection. No search sent.")}),
        );
    }
    let activity = api
        .get(
            "sonarr",
            "queue?pageSize=1000&includeSeries=true&includeMovie=true&includeEpisode=true",
        )
        .and_then(|data| {
            ensure!(
                data["totalRecords"].as_u64() == Some(rows(&data["records"])?.len() as u64),
                "incomplete queue"
            );
            Ok(data)
        });
    let Ok(activity) = activity else {
        return Ok(
            json!({"notice":format!("{prefix}Could not confirm the queue. Check Activity and retry. No search sent.")}),
        );
    };
    let queue = rows(&activity["records"])?;
    let ids: Vec<_> = eligible
        .filter(|ep| !queue.iter().any(|r| episode_queued(r, record, ep)))
        .map(|ep| ep.id)
        .collect();
    if ids.is_empty() {
        return Ok(
            json!({"notice":format!("{prefix}The missing aired episodes may already be queued. Check Activity. No search sent.")}),
        );
    }
    api.write(
        "sonarr",
        "command",
        "POST",
        &json!({"name":"EpisodeSearch","episodeIds":ids}),
    )?;
    let count = ids.len();
    let label = if count == 1 { "episode" } else { "episodes" };
    Ok(
        json!({"notice":format!("{prefix}Searching for {count} missing aired {label}. Check Activity for matches.")}),
    )
}
fn submit(api: &impl Api, msg: &V) -> Result<V> {
    let (k, id) = identify(msg)?;
    let app = k.service();
    ensure!(
        msg["rightsConfirmed"] == true && msg.get("automatic").is_none(),
        "permission required"
    );
    let missing = if msg["missingOnly"] == true {
        ensure!(!k.movie(), "show required");
        Some(EpisodeSelection::parse(msg)?)
    } else {
        ensure!(
            msg.get("missingOnly").is_none_or(|v| v == false)
                && msg.get("episodeNumbers").is_none(),
            "invalid episode selection"
        );
        None
    };
    let season = if let Some(selection) = &missing {
        selection.season
    } else if k.movie() {
        ensure!(msg.get("scope").is_none_or(|v| v == ""), "unexpected scope");
        None
    } else {
        Some(scope(&msg["scope"])?.context("one season required")?)
    };
    let local_record = existing(api, k, id)?;
    if let Some(selection) = &missing {
        if let Some(record) = &local_record {
            ensure!(matches_card(k, record, msg), "selection changed");
            if let Some(n) = selection.season.filter(|_| selection.numbers.is_none()) {
                let counts = &inventory(record)[n.to_string()];
                if number(&counts["total"]) > 0 && counts["have"] == counts["total"] {
                    return Ok(json!({"notice":"Season complete. No request sent."}));
                }
            }
            return missing_episodes(api, record, selection, "");
        }
        // A removed show must never be added again by a stale library button.
        ensure!(
            msg["extend"] == false
                || (msg.get("extend").is_none()
                    && (season.is_none() || selection.numbers.is_some())),
            "show removed"
        );
    }
    if let Some(mut record) = local_record {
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
    record["monitored"] = json!(missing.is_none());
    if k.movie() {
        record["minimumAvailability"] = json!("released");
        record["addOptions"] = json!({"searchForMovie":true});
    } else {
        let seasons = record["seasons"].as_array_mut().context("seasons")?;

        for s in seasons {
            let n = number(&s["seasonNumber"]);
            s["monitored"] = json!(missing.is_none() && n > 0 && season == Some(n));
        }
        let monitor = match (missing.is_some(), season) {
            (true, _) => "none",
            (false, Some(1)) => "firstSeason",
            _ => "skip",
        };
        record["seasonFolder"] = json!(true);
        record["monitorNewItems"] = json!("none");
        record["addOptions"] =
            json!({"monitor":monitor,"searchForMissingEpisodes":missing.is_none()});
    }
    let result = api.write(app, route, "POST", &record)?;
    ensure!(number(&result["id"]) > 0, "unconfirmed");
    let warning = if fallback {
        "Selected audio unsupported. Preferring English. "
    } else {
        ""
    };
    if let Some(selection) = missing {
        let prefix = format!("{warning}Added {}. ", title(&record));
        let Ok(Some(current)) = existing(api, k, id) else {
            return Ok(inventory_pending(&prefix));
        };
        if current["id"] != result["id"] || !matches_card(k, &current, msg) {
            return Ok(inventory_pending(&prefix));
        }
        return missing_episodes(api, &current, &selection, &prefix);
    }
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
        Some("episodes") => season_episodes(api, msg),
        Some("library") => library(api),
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
