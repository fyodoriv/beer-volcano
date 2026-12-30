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
    library: Option<u64>,
    queued: bool,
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
        if let Some(have) = self.library.filter(|_| !movie) {
            if path.starts_with("queue?") {
                return Ok(if self.queued {
                    json!({"totalRecords":1,"records":[{"series":{"tvdbId":7},"seasonNumber":2}]})
                } else {
                    json!({"totalRecords":0,"records":[]})
                });
            }
            if path == "episode?seriesId=13&seasonNumber=2" {
                return Ok(json!([
                    {"seriesId":13,"seasonNumber":1,"episodeNumber":1,"id":11,"hasFile":false,"airDateUtc":"2000-01-01T00:00:00Z"},
                    {"seriesId":13,"seasonNumber":2,"episodeNumber":1,"id":21,"hasFile":true,"airDateUtc":"2000-01-01T00:00:00Z"},
                    {"seriesId":13,"seasonNumber":2,"episodeNumber":2,"id":22,"hasFile":false,"airDateUtc":"2000-01-01T00:00:00Z"},
                    {"seriesId":13,"seasonNumber":2,"episodeNumber":3,"id":23,"hasFile":false,"airDateUtc":"2999-01-01T00:00:00Z"}
                ]));
            }
            return Ok(
                json!([{"tvdbId":7,"title":"Show","year":1990,"id":13,"monitored":true,
                "seasons":[{"seasonNumber":2,"monitored":true,"statistics":{"episodeFileCount":have,"totalEpisodeCount":3,"episodeCount":1}}]}]),
            );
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

const MOVIE_HASH: &str = "1111111111111111111111111111111111111111";
const PACK_HASH: &str = "2222222222222222222222222222222222222222";
const MIXED_HASH: &str = "3333333333333333333333333333333333333333";

struct Library {
    writes: Mutex<Vec<(String, String, V)>>,
    reads: Mutex<Vec<String>>,
    torrents: Mutex<V>,
    pack_episodes: Mutex<Vec<u64>>,
    incomplete_queue: bool,
    down: &'static str,
}
impl Default for Library {
    fn default() -> Self {
        let torrent = |hash: &str, status: u64| {
            json!({"hashString":hash,"status":status,"rateDownload":5,"rateUpload":1,"eta":9,
                "bandwidthPriority":-1,"leftUntilDone":20,"sizeWhenDone":80,"secondsDownloading":60})
        };
        Self {
            writes: Mutex::default(),
            reads: Mutex::default(),
            torrents: Mutex::new(json!([
                torrent(MOVIE_HASH, 4),
                torrent(PACK_HASH, 0),
                torrent(MIXED_HASH, 4)
            ])),
            pack_episodes: Mutex::new(vec![1, 2]),
            incomplete_queue: false,
            down: "",
        }
    }
}
impl Api for Library {
    fn call(&self, app: &str, path: &str, method: &str, data: Option<&V>) -> Result<V> {
        if let Some(v) = data {
            assert_eq!(method, "POST");
            self.writes
                .lock()
                .unwrap()
                .push((app.into(), path.into(), v.clone()));
            return Ok(json!({}));
        }
        self.reads.lock().unwrap().push(format!("{app} {path}"));
        if app == self.down {
            bail!("unavailable")
        }
        if app == "transmission" {
            return Ok(self.torrents.lock().unwrap().clone());
        }
        let movie = app == "radarr";
        if path.starts_with("queue?") {
            let episode = |hash: &str, season: u64, n: u64| json!({"downloadId":hash,"series":{"tvdbId":7,"title":"Show"},"episode":{"episodeNumber":n,"seasonNumber":season},"status":"downloading","size":10,"sizeleft":5});
            let records = if movie {
                vec![
                    json!({"downloadId":MOVIE_HASH,"movie":{"tmdbId":9,"title":"Sample"},"status":"downloading","size":10,"sizeleft":5}),
                ]
            } else {
                let mut pack: Vec<_> = self
                    .pack_episodes
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|&n| episode(PACK_HASH, 2, n))
                    .collect();
                pack.extend([episode(MIXED_HASH, 3, 1), episode(MIXED_HASH, 4, 1)]);
                pack
            };
            let count = records.len() + usize::from(self.incomplete_queue && !movie);
            return Ok(json!({"totalRecords":count,"records":records}));
        }
        assert!(!path.contains("lookup"), "remote lookup");
        Ok(if movie {
            json!([{"id":1,"tmdbId":9,"title":"Sample","year":1990,"hasFile":true},
                   {"id":2,"tmdbId":10,"title":"Sample Returns","year":1992}])
        } else {
            json!([{"id":3,"tvdbId":7,"title":"Show","year":1990,"statistics":{"episodeFileCount":5},"seasons":[
                {"seasonNumber":0,"statistics":{"episodeFileCount":9}},
                {"seasonNumber":2,"monitored":true,"statistics":{"episodeFileCount":2}},
                {"seasonNumber":1,"monitored":false,"statistics":{"episodeFileCount":3}}]}])
        })
    }
}
fn control(api: &Library, row: usize, operation: &str) -> Result<V> {
    let row = dispatch(api, &json!({"action":"queue"}))?["rows"][row].clone();
    Ok(
        json!({"action":"transfer","operation":operation,"kind":row["kind"],"id":row["id"],"season":row["season"],"transfer":row["transfer"],"confirmed":true}),
    )
}

#[test]
fn queue_offers_controls_only_for_unambiguous_transfers() -> Result<()> {
    let api = Library::default();
    let q = dispatch(&api, &json!({"action":"queue"}))?;
    let rows = q["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    let with = |season: V| rows.iter().find(|r| r["season"] == season).unwrap();
    assert!(with(V::Null)["transfer"].is_string());
    assert_eq!(with(V::Null)["paused"], false);
    assert_eq!(with(json!(2))["paused"], true);
    assert_eq!(with(json!(2))["status"], "Paused");
    let pack: Vec<_> = rows.iter().filter(|r| r["season"] == 2).collect();
    assert!(pack[0]["transfer"].is_string());
    assert_eq!(pack[0]["transfer"], pack[1]["transfer"]);
    for (index, row) in pack.iter().enumerate() {
        assert_eq!(row["episodeNumber"], index + 1);
        assert_eq!(row["sharedCount"], 2);
        assert_eq!(row["remaining"], 20);
        assert_eq!(row["size"], 80);
        assert_eq!(row["percent"], 75);
        assert_eq!(row["elapsed"], 60);
        assert_eq!(row["priority"], -1);
    }
    assert_eq!(q["rates"], json!({"down":15,"up":3}));
    assert!(with(json!(3))["group"].is_u64());
    assert_eq!(with(json!(3))["group"], with(json!(4))["group"]);
    assert_ne!(with(json!(3))["group"], pack[0]["group"]);
    for season in [3, 4] {
        assert!(with(json!(season))["transfer"].is_null());
        assert!(with(json!(season))["paused"].is_null());
    }
    for hash in [MOVIE_HASH, PACK_HASH, MIXED_HASH] {
        assert!(!q.to_string().contains(hash));
    }
    let offline = Library {
        down: "transmission",
        ..Default::default()
    };
    let q = dispatch(&offline, &json!({"action":"queue"}))?;
    assert!(!q.to_string().contains("\"transfer\""));
    let rows = q["rows"].as_array().unwrap();
    assert_eq!(rows[0]["size"], 10);
    assert_eq!(rows[0]["remaining"], 5);
    for field in [
        "size",
        "remaining",
        "percent",
        "priority",
        "elapsed",
        "rates",
    ] {
        assert!(rows[1][field].is_null(), "{field}");
    }
    Ok(())
}

#[test]
fn confirmed_controls_touch_only_the_selected_transfer() -> Result<()> {
    for (operation, method) in [
        ("pause", "torrent-stop"),
        ("stop", "torrent-stop"),
        ("resume", "torrent-start"),
        ("delete", "torrent-remove"),
    ] {
        let api = Library::default();
        let index = if operation == "resume" {
            api.torrents.lock().unwrap()[0]["status"] = json!(0);
            dispatch(&api, &json!({"action":"queue"}))?["rows"]
                .as_array()
                .unwrap()
                .iter()
                .position(|row| row["kind"] == "movie")
                .unwrap()
        } else {
            0
        };
        let request = control(&api, index, operation)?;
        assert_eq!(dispatch(&api, &request)?, json!({"ok":true}));
        let mut arguments = json!({"ids":[MOVIE_HASH]});
        if operation == "delete" {
            arguments["delete-local-data"] = json!(true);
        }
        assert_eq!(
            *api.writes.lock().unwrap(),
            [("transmission".into(), method.into(), arguments)]
        );
    }
    Ok(())
}

#[test]
fn confirmed_priority_controls_require_current_pack_and_integer_priority() -> Result<()> {
    let api = Library::default();
    let q = dispatch(&api, &json!({"action":"queue"}))?;
    let pack = q["rows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|r| r["season"] == 2)
        .unwrap();
    let mut request = control(&api, pack, "priority")?;
    for priority in [
        V::Null,
        json!(2),
        json!(-2),
        json!("1"),
        json!(1.0),
        json!(true),
    ] {
        request["priority"] = priority;
        assert!(dispatch(&api, &request).is_err());
    }
    request["priority"] = json!(1);
    request["confirmed"] = json!(false);
    assert!(dispatch(&api, &request).is_err());
    request["confirmed"] = json!(true);
    let incomplete = Library {
        incomplete_queue: true,
        ..Default::default()
    };
    assert!(dispatch(&incomplete, &request)?["error"].is_string());
    assert!(incomplete.writes.lock().unwrap().is_empty());
    {
        let original = api.torrents.lock().unwrap().clone();
        let mut duplicate = original.clone();
        duplicate.as_array_mut().unwrap().push(original[1].clone());
        *api.torrents.lock().unwrap() = duplicate;
        assert!(dispatch(&api, &request)?["error"].is_string());
        *api.torrents.lock().unwrap() = original;
    }
    *api.pack_episodes.lock().unwrap() = vec![1, 3];
    assert!(dispatch(&api, &request)?["error"].is_string());
    assert!(api.writes.lock().unwrap().is_empty());

    request = control(&api, pack, "priority")?;
    *api.pack_episodes.lock().unwrap() = vec![3, 1];
    for priority in [-1, 0, 1] {
        request["priority"] = json!(priority);
        assert_eq!(dispatch(&api, &request)?, json!({"ok":true}));
    }
    let expected = [-1, 0, 1].map(|priority| {
        (
            "transmission".into(),
            "torrent-set".into(),
            json!({"ids":[PACK_HASH],"bandwidthPriority":priority}),
        )
    });
    assert_eq!(*api.writes.lock().unwrap(), expected);
    Ok(())
}

#[test]
fn wrong_stale_or_unconfirmed_controls_write_nothing() -> Result<()> {
    let api = Library::default();
    let good = control(&api, 0, "delete")?;
    for (field, value) in [
        ("confirmed", json!(false)),
        ("confirmed", json!("true")),
        ("confirmed", V::Null),
        ("automatic", json!(true)),
        ("operation", json!("remove")),
        ("operation", V::Null),
        ("kind", json!("show")),
        ("kind", json!("file")),
        ("id", json!(10)),
        ("id", json!("9")),
        ("season", json!(1)),
        ("season", json!("")),
        ("transfer", json!(MOVIE_HASH)),
        ("transfer", json!("0".repeat(32))),
        ("transfer", V::Null),
    ] {
        let mut request = good.clone();
        request[field] = value;
        let reply = dispatch(&api, &request);
        assert!(
            reply.map_or(true, |r| r["error"].is_string() && r["ok"].is_null()),
            "{field}"
        );
    }
    let original = api.torrents.lock().unwrap().clone();
    let mut duplicated = original.clone();
    duplicated.as_array_mut().unwrap().push(original[0].clone());
    for torrents in [json!([]), duplicated] {
        *api.torrents.lock().unwrap() = torrents;
        assert!(dispatch(&api, &good)?["error"].is_string());
    }
    for down in ["transmission", "radarr", "sonarr"] {
        let api = Library {
            down,
            ..Default::default()
        };
        let reply = dispatch(&api, &good);
        assert!(reply.map_or(true, |r| r["error"].is_string()), "{down}");
        assert!(api.writes.lock().unwrap().is_empty());
    }
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}

#[test]
fn transfer_rpc_never_widens_the_target() {
    use beer_volcano::requests::transfer_rpc;
    let one = json!({"ids":[MOVIE_HASH]});
    assert_eq!(
        transfer_rpc("torrent-stop", &one).unwrap(),
        json!({"method":"torrent-stop","arguments":one})
    );
    assert!(
        transfer_rpc(
            "torrent-remove",
            &json!({"ids":[MOVIE_HASH],"delete-local-data":true})
        )
        .is_ok()
    );
    // Transmission reads missing or empty ids as every torrent.
    for arguments in [
        json!({}),
        json!({"ids":[]}),
        json!({"ids":"all"}),
        json!({"ids":[1]}),
        json!({"ids":["recently-active"]}),
        json!({"ids":[MOVIE_HASH, PACK_HASH]}),
        json!({"ids":[MOVIE_HASH],"location":"/movies"}),
    ] {
        for method in [
            "torrent-stop",
            "torrent-start",
            "torrent-remove",
            "torrent-set",
        ] {
            assert!(transfer_rpc(method, &arguments).is_err(), "{arguments}");
        }
    }
    for priority in [-1, 0, 1] {
        let args = json!({"ids":[MOVIE_HASH],"bandwidthPriority":priority});
        assert_eq!(
            transfer_rpc("torrent-set", &args).unwrap(),
            json!({"method":"torrent-set","arguments":args})
        );
    }
    for args in [
        json!({"ids":[],"bandwidthPriority":1}),
        json!({"ids":[1],"bandwidthPriority":1}),
        json!({"ids":[MOVIE_HASH,PACK_HASH],"bandwidthPriority":1}),
        json!({"ids":[MOVIE_HASH]}),
        json!({"ids":[MOVIE_HASH],"bandwidthPriority":2}),
        json!({"ids":[MOVIE_HASH],"bandwidthPriority":1.0}),
        json!({"ids":[MOVIE_HASH],"bandwidthPriority":"1"}),
        json!({"ids":[MOVIE_HASH],"bandwidthPriority":true}),
        json!({"ids":[MOVIE_HASH],"bandwidthPriority":1,"files-unwanted":[0]}),
    ] {
        assert!(transfer_rpc("torrent-set", &args).is_err(), "{args}");
    }
    assert!(transfer_rpc("torrent-remove", &one).is_err());
    assert!(transfer_rpc("torrent-set-location", &one).is_err());
}

#[test]
fn progress_reports_library_availability_beside_downloads() -> Result<()> {
    let api = Library::default();
    let track = |item: V| -> Result<V> {
        Ok(dispatch(&api, &json!({"action":"queue","track":item}))?["progress"].clone())
    };
    let movie = track(json!({"kind":"movie","id":9}))?;
    assert_eq!(movie["status"], "Downloading");
    assert_eq!(movie["available"], true);
    assert!(movie.get("episodes").is_none());
    let season = track(json!({"kind":"show","id":7,"scope":"season:2"}))?;
    assert_eq!(season["available"], true);
    assert_eq!(season["episodes"], 2);
    assert_eq!(track(json!({"kind":"show","id":7}))?["episodes"], 5);
    let empty = track(json!({"kind":"show","id":7,"scope":"season:5"}))?;
    assert_eq!(empty["available"], false);
    assert_eq!(empty["episodes"], 0);
    assert_eq!(empty["status"], "Waiting for a release");
    let missing = track(json!({"kind":"movie","id":99}))?;
    assert_eq!(missing, json!({"status":"Not added","available":false}));
    Ok(())
}

#[test]
fn local_matches_exact_titles_without_remote_lookup() -> Result<()> {
    let api = Library::default();
    let found = dispatch(
        &api,
        &json!({"action":"local","term":" sample ","year":1990}),
    )?;
    assert_eq!(
        found,
        json!({"results":[{"kind":"movie","id":9,"title":"Sample","year":1990,"state":"Imported"}],"partial":false})
    );
    let found = dispatch(&api, &json!({"action":"local","term":"Show"}))?;
    assert_eq!(found["results"][0]["seasons"], json!([1, 2]));
    assert_eq!(found["results"][0]["monitored"], json!([2]));
    assert_eq!(found["results"][0]["state"], "5 episodes imported");
    let reads = api.reads.lock().unwrap().clone();
    assert!(
        reads
            .iter()
            .all(|r| r == "radarr movie" || r == "sonarr series")
    );
    let half = Library {
        down: "sonarr",
        ..Default::default()
    };
    let found = dispatch(&half, &json!({"action":"local","term":"Sample"}))?;
    assert_eq!(found["partial"], true);
    assert!(dispatch(&api, &json!({"action":"local","term":" "})).is_err());
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}

#[test]
fn finish_only_missing_episodes() -> Result<()> {
    let mut api = Fake {
        library: Some(1),
        ..Default::default()
    };
    let mut msg = show();
    msg["extend"] = json!(true);
    msg["missingOnly"] = json!(true);
    for action in ["local", "search"] {
        let found = dispatch(&api, &json!({"action":action,"term":"Show"}))?;
        assert_eq!(
            found["results"][0]["inventory"]["2"],
            json!({"have":1,"total":3})
        );
    }
    let q = dispatch(&api, &json!({"action":"queue","track":msg}))?;
    assert_eq!(q["progress"]["inventory"]["2"]["have"], 1);
    msg["rightsConfirmed"] = json!(false);
    assert!(dispatch(&api, &msg).is_err());
    msg["rightsConfirmed"] = json!(true);
    api.library = None;
    assert!(dispatch(&api, &msg).is_err());
    api.library = Some(3);
    dispatch(&api, &msg)?;
    api.library = Some(1);
    api.queued = true;
    dispatch(&api, &msg)?;
    api.queued = false;
    assert!(api.writes.lock().unwrap().is_empty());
    dispatch(&api, &msg)?;
    assert_eq!(
        *api.writes.lock().unwrap(),
        vec![(
            "command".into(),
            "POST".into(),
            json!({"name":"EpisodeSearch","episodeIds":[22]})
        )]
    );
    Ok(())
}

struct EpisodeRequests {
    registered: Mutex<bool>,
    episodes: V,
    queue: V,
    writes: Mutex<Vec<(String, V)>>,
}

impl EpisodeRequests {
    fn new(registered: bool) -> Self {
        let episode = |id, season, number, have, date| {
            json!({"id":id,"seriesId":13,"seasonNumber":season,"episodeNumber":number,
                   "hasFile":have,"title":format!("Episode {number}"),"airDateUtc":date})
        };
        let past = "2000-01-01T00:00:00Z";
        Self {
            registered: Mutex::new(registered),
            episodes: json!([
                episode(23, 2, 3, false, past),
                episode(21, 2, 1, false, past),
                episode(22, 2, 2, true, past),
                episode(24, 2, 4, false, "2999-01-01T00:00:00Z"),
                episode(25, 2, 5, false, past),
                episode(10, 0, 1, false, past),
                episode(11, 1, 1, false, past)
            ]),
            queue: json!({"totalRecords":1,"records":[{"seriesId":13,"episodeId":25,"seasonNumber":2}]}),
            writes: Mutex::default(),
        }
    }
}

impl Api for EpisodeRequests {
    fn call(&self, app: &str, path: &str, method: &str, data: Option<&V>) -> Result<V> {
        if app == "radarr" && path == "movie/lookup?term=Show" && method == "GET" {
            return Ok(json!([]));
        }
        assert_eq!(app, "sonarr");
        let series = json!({"tvdbId":7,"title":"Show","year":1990,"monitored":false,"seasons":[
            {"seasonNumber":0},{"seasonNumber":1,"statistics":{"totalEpisodeCount":1}},
            {"seasonNumber":2,"statistics":{"totalEpisodeCount":5}}]});
        if let Some(data) = data {
            assert_eq!(method, "POST");
            self.writes
                .lock()
                .unwrap()
                .push((path.into(), data.clone()));
            if path == "series" {
                assert!(!std::mem::replace(
                    &mut *self.registered.lock().unwrap(),
                    true
                ));
            }
            return Ok(json!({"id":13}));
        }
        Ok(match path {
            "series?tvdbId=7" if *self.registered.lock().unwrap() => {
                let mut row = series;
                row["id"] = json!(13);
                json!([row])
            }
            "series?tvdbId=7" => json!([]),
            "series/lookup?term=tvdb%3A7" | "series/lookup?term=Show" => json!([series]),
            "rootfolder" => json!([{"path":"/tv"}]),
            "qualityprofile" => json!([{"id":1,"name":PROFILE}]),
            "episode?seriesId=13" | "episode?seriesId=13&seasonNumber=2" => self.episodes.clone(),
            path if path.starts_with("queue?") => self.queue.clone(),
            _ => bail!("unexpected request {path}"),
        })
    }
}

#[test]
fn library_lists_all_local_cards_without_lookup() -> Result<()> {
    let api = Library::default();
    let result = dispatch(&api, &json!({"action":"library"}))?;
    let cards = result["results"].as_array().unwrap();
    assert_eq!(cards.len(), 3);
    assert!(cards.iter().any(|r| r["title"] == "Sample Returns"));
    assert!(cards.iter().any(|r| r["inventory"]["1"]["have"] == 3));
    let mut reads = api.reads.lock().unwrap().clone();
    reads.sort();
    assert_eq!(reads, ["radarr movie", "sonarr series"]);
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}

#[test]
fn episodes_lists_the_selected_local_season() -> Result<()> {
    let api = EpisodeRequests::new(true);
    let mut request = show();
    request["action"] = json!("episodes");
    let reply = dispatch(&api, &request)?;
    assert_eq!(
        reply["episodes"],
        json!([
            {"number":1,"title":"Episode 1","have":false,"aired":true},
            {"number":2,"title":"Episode 2","have":true,"aired":true},
            {"number":3,"title":"Episode 3","have":false,"aired":true},
            {"number":4,"title":"Episode 4","have":false,"aired":false},
            {"number":5,"title":"Episode 5","have":false,"aired":true}
        ])
    );
    request["year"] = json!(2020);
    assert!(dispatch(&api, &request).is_err());
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}

#[test]
fn episode_requests_search_only_the_confirmed_scope() -> Result<()> {
    let api = EpisodeRequests::new(true);
    let mut request = show();
    request["missingOnly"] = json!(true);
    request["episodeNumbers"] = json!([1, 3]);
    dispatch(&api, &request)?;
    request["episodeNumbers"] = json!([2, 4, 5]);
    dispatch(&api, &request)?;
    request["scope"] = json!("series");
    assert!(dispatch(&api, &request).is_err());
    request.as_object_mut().unwrap().remove("episodeNumbers");
    dispatch(&api, &request)?;
    request["scope"] = json!("all");
    assert!(dispatch(&api, &request).is_err());

    assert_eq!(
        *api.writes.lock().unwrap(),
        vec![
            (
                "command".into(),
                json!({"name":"EpisodeSearch","episodeIds":[21,23]})
            ),
            (
                "command".into(),
                json!({"name":"EpisodeSearch","episodeIds":[11,21,23]})
            )
        ]
    );
    Ok(())
}

#[test]
fn episode_requests_wait_for_inventory_before_searching() -> Result<()> {
    let mut api = EpisodeRequests::new(false);
    let mut request = show();
    request["missingOnly"] = json!(true);
    request["episodeNumbers"] = json!([1, 3]);
    let ready = std::mem::replace(&mut api.episodes, json!([]));
    let lookup = dispatch(&api, &json!({"action":"search","term":"Show"}))?;
    assert_eq!(lookup["results"][0]["inventory"]["2"]["total"], 5);
    let reply = dispatch(&api, &request)?;
    assert!(reply["notice"].as_str().unwrap().contains("retry"));
    {
        let writes = api.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].0, "series");
        assert_eq!(writes[0].1["monitored"], false);
        assert_eq!(writes[0].1["monitorNewItems"], "none");
        assert_eq!(writes[0].1["addOptions"]["searchForMissingEpisodes"], false);
        assert!(
            writes[0].1["seasons"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["monitored"] == false)
        );
    }
    api.episodes = ready;
    dispatch(&api, &request)?;
    let writes = api.writes.lock().unwrap();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        writes[1],
        (
            "command".into(),
            json!({"name":"EpisodeSearch","episodeIds":[21,23]})
        )
    );
    Ok(())
}

#[test]
fn episode_requests_reject_invalid_or_unclear_selections() -> Result<()> {
    let mut api = EpisodeRequests::new(true);
    let mut request = show();
    request["missingOnly"] = json!(true);
    for numbers in [
        json!([]),
        json!([0]),
        json!([1, "3"]),
        json!([1, 1]),
        json!(null),
    ] {
        request["episodeNumbers"] = numbers;
        assert!(dispatch(&api, &request).is_err());
    }
    request["episodeNumbers"] = json!([1, 99]);
    assert!(dispatch(&api, &request)?.get("notice").is_some());
    request["episodeNumbers"] = json!([1, 3]);
    request["missingOnly"] = json!(false);
    assert!(dispatch(&api, &request).is_err());
    request["missingOnly"] = json!(true);
    request["rightsConfirmed"] = json!(false);
    assert!(dispatch(&api, &request).is_err());
    request["rightsConfirmed"] = json!(true);
    api.queue["totalRecords"] = json!(2);
    assert!(dispatch(&api, &request)?.get("notice").is_some());
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}

#[test]
fn whole_season_skips_present_queued_and_future_on_unmonitored_series() -> Result<()> {
    for existing in [true, false] {
        let api = EpisodeRequests::new(existing);
        let mut request = show();
        request["missingOnly"] = json!(true);
        request["extend"] = json!(existing);
        dispatch(&api, &request)?;
        let writes = api.writes.lock().unwrap();
        assert_eq!(writes.len(), if existing { 1 } else { 2 });
        if !existing {
            assert_eq!(writes[0].0, "series");
            assert_eq!(writes[0].1["monitored"], false);
            assert_eq!(writes[0].1["addOptions"]["searchForMissingEpisodes"], false);
        }
        let search = writes.last().unwrap();
        assert_eq!(search.0, "command");
        assert_eq!(
            search.1,
            json!({"name":"EpisodeSearch","episodeIds":[21,23]})
        );
    }
    Ok(())
}

#[test]
fn resume_never_reenables_seeding_on_a_finished_transfer() -> Result<()> {
    let api = Library::default();
    api.torrents.lock().unwrap()[0]["status"] = json!(0);
    let queue = dispatch(&api, &json!({"action":"queue"}))?;
    let index = queue["rows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| row["kind"] == "movie")
        .unwrap();
    let request = control(&api, index, "resume")?;
    for left in [json!(0), V::Null] {
        api.torrents.lock().unwrap()[0]["leftUntilDone"] = left;
        let reply = dispatch(&api, &request)?;
        assert!(reply["error"].is_string());
        assert!(api.writes.lock().unwrap().is_empty());
    }
    Ok(())
}
