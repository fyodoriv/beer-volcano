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
    ambiguous: bool,
    imported: bool,
}
impl Api for Fake {
    fn call(&self, app: &str, path: &str, method: &str, data: Option<&V>) -> Result<V> {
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
                json!({"records":[{"movie":{"tmdbId":9,"title":"Sample"},"status":"downloading","size":40,"sizeleft":10}],"totalRecords":1})
            } else {
                json!({"records":[{"series":{"tvdbId":7},"episode":{"episodeNumber":1,"seasonNumber":1},"status":"downloading","size":100,"sizeleft":2},{"series":{"tvdbId":7},"episode":{"episodeNumber":2,"seasonNumber":2},"status":"downloading","size":100,"sizeleft":80}],"totalRecords":2})
            });
        }
        if path.contains("lookup?") {
            if self.ambiguous && movie {
                return Ok(
                    json!([{"title":"Sample","year":1990,"tmdbId":9},{"title":"Sample","year":1990,"tmdbId":10}]),
                );
            }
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
fn direct_requires_complete_exact_match() -> Result<()> {
    let mut api = Fake::default();
    let mut msg = json!({"action":"search","term":"Sample","year":1990});
    assert!(dispatch(&api, &msg)?["direct"].is_null());
    msg["fromTitle"] = json!(true);
    assert_eq!(dispatch(&api, &msg)?["direct"]["id"], 9);
    for year in [json!(1991), json!(null), json!("1990")] {
        msg["year"] = year;
        assert!(dispatch(&api, &msg)?["direct"].is_null())
    }
    msg["year"] = json!(1990);
    api.ambiguous = true;
    assert!(dispatch(&api, &msg)?["direct"].is_null());
    api.ambiguous = false;
    api.partial = true;
    assert!(dispatch(&api, &msg)?["direct"].is_null());
    assert!(api.writes.lock().unwrap().is_empty());
    Ok(())
}
