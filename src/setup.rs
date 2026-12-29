use crate::Api;
#[cfg(not(windows))]
use crate::pipe;
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
#[cfg(not(windows))]
use std::process::Command;
use std::{
    fs,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

pub const PROFILE: &str = "4K first - 1080p fallback";
pub fn key(root: &Path, app: &str) -> Result<String> {
    let xml = fs::read_to_string(root.join(app).join("config.xml"))?;
    let value = xml
        .split_once("<ApiKey>")
        .and_then(|(_, tail)| tail.split_once("</ApiKey>"))
        .context("service key")?
        .0;
    ensure!(
        !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "service key"
    );
    Ok(value.into())
}

fn update(api: &impl Api, app: &str, route: &str, record: &V) -> Result<()> {
    let id = record["id"].as_u64().context("settings id")?;
    api.write(app, &format!("{route}/{id}"), "PUT", record)?;
    Ok(())
}
fn fields(model: &mut V, values: V) -> Result<()> {
    for f in model["fields"].as_array_mut().context("fields")? {
        if let Some(value) = values.get(f["name"].as_str().context("name")?) {
            f["value"] = value.clone()
        }
    }
    Ok(())
}
fn allowed(item: &V) -> bool {
    let q = &item["quality"];
    matches!(q["resolution"].as_u64(), Some(1080 | 2160))
        && !matches!(q["name"].as_str(), Some("Raw-HD" | "BR-DISK"))
}
pub fn quality(profile: &mut V) -> Result<()> {
    profile["name"] = json!(PROFILE);
    profile["upgradeAllowed"] = json!(true);
    profile["cutoff"] = json!(16);
    let items = profile["items"].as_array_mut().context("qualities")?;
    for item in &mut *items {
        let accept = if let Some(sub) = item["items"].as_array_mut().filter(|v| !v.is_empty()) {
            let yes = sub.iter().all(allowed);
            for q in sub {
                q["allowed"] = json!(yes)
            }
            yes
        } else {
            allowed(item)
        };
        item["allowed"] = json!(accept);
    }
    items.sort_by_key(|i| {
        if i["allowed"] == true {
            i["items"].get(0).unwrap_or(i)["quality"]["resolution"]
                .as_u64()
                .unwrap_or_default()
        } else {
            0
        }
    });
    Ok(())
}
fn schema(api: &impl Api, service: &str, route: &str, kind: &str) -> Result<V> {
    api.get(service, route)?
        .as_array()
        .context("schema")?
        .iter()
        .find(|x| {
            x["implementation"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(kind))
        })
        .cloned()
        .context("implementation")
}
#[cfg(windows)]
fn subtitles_ready(database: &Path) -> bool {
    use rusqlite::{Connection, OpenFlags};
    Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|db| {
            db.prepare("SELECT profileId FROM table_languages_profiles LIMIT 0")?;
            db.query_row(
                "SELECT 1 FROM table_settings_languages WHERE code2='en' LIMIT 1",
                [],
                |_| Ok(()),
            )
        })
        .is_ok()
}

#[cfg(not(windows))]
fn subtitles_ready(database: &Path) -> bool {
    // Bazarr creates the file before it finishes migrating and seeding the tables.
    // Only read here. Apply the profile after the isolated services have stopped.
    database.is_file()
        && pipe(
            Command::new("/usr/bin/sqlite3")
                .args(["-readonly", "-batch", "-bail", "-init", "/dev/null"])
                .arg(database),
            b"SELECT profileId FROM table_languages_profiles LIMIT 0;
          SELECT 1 FROM table_settings_languages WHERE code2='en' LIMIT 1;",
            3,
        )
        .is_ok_and(|output| output == b"1\n")
}

pub fn connect(api: &impl Api, root: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(95);
    while !subtitles_ready(&root.join("bazarr/db/bazarr.db"))
        || !["sonarr", "radarr", "prowlarr"]
            .iter()
            .all(|app| api.get(app, "system/status").is_ok())
    {
        ensure!(Instant::now() < deadline, "startup timeout");
        sleep(Duration::from_secs(2));
    }
    for (app, name, port, folder, cap) in [
        ("radarr", "Radarr", 7878, "/movies", 100),
        ("sonarr", "Sonarr", 8989, "/tv", 20),
    ] {
        if api
            .get(app, "rootfolder")?
            .as_array()
            .context("folders")?
            .is_empty()
        {
            api.write(app, "rootfolder", "POST", &json!({"path":folder}))?;
        }
        let mut settings = api.get(app, "config/indexer")?;
        settings["maximumSize"] = json!(cap * 1024);
        update(api, app, "config/indexer", &settings)?;
        let mut profile = api.get(app, "qualityprofile/1")?;
        quality(&mut profile)?;
        update(api, app, "qualityprofile", &profile)?;
        if api
            .get(app, "downloadclient")?
            .as_array()
            .context("clients")?
            .is_empty()
        {
            let mut client = schema(api, app, "downloadclient/schema", "Transmission")?;
            client["name"] = json!("Transmission");
            client["enable"] = json!(true);
            client["priority"] = json!(1);
            fields(
                &mut client,
                json!({"host":"127.0.0.1","port":9091,"movieCategory":app,"tvCategory":app,"movieDirectory":"","tvDirectory":"","addPaused":false}),
            )?;
            api.write(app, "downloadclient", "POST", &client)?;
        }
        if !api
            .get("prowlarr", "applications")?
            .as_array()
            .context("applications")?
            .iter()
            .any(|r| r["name"] == name)
        {
            let mut model = schema(api, "prowlarr", "applications/schema", app)?;
            model["name"] = json!(name);
            model["syncLevel"] = json!("fullSync");
            fields(
                &mut model,
                json!({"prowlarrUrl":"http://127.0.0.1:9696","baseUrl":format!("http://127.0.0.1:{port}"),"apiKey":key(root,app)?}),
            )?;
            api.write("prowlarr", "applications", "POST", &model)?;
        }
        ensure!(
            api.get(app, "config/indexer")?["maximumSize"] == cap * 1024
                && api.get(app, "downloadclient")?[0]["enable"] == true
                && api.get(app, "qualityprofile/1")?["name"] == PROFILE,
            "settings not confirmed"
        );
    }
    Ok(())
}

// Bazarr has stopped before this operation. Keep its unrelated configuration intact.
pub fn subtitles(root: &Path) -> Result<()> {
    let settings: V = serde_json::from_slice(&fs::read(root.join("transmission/settings.json"))?)?;
    let setting = |k: &str| {
        settings
            .get(k)
            .or_else(|| settings.get(k.replace('-', "_")))
    };
    ensure!(
        setting("ratio-limit-enabled") == Some(&V::Bool(true))
            && setting("ratio-limit").and_then(V::as_f64) == Some(0.),
        "ratio"
    );
    let path = root.join("bazarr/config/config.yaml");
    let mut changes = json!({
    "analytics":{"enabled":false},"radarr":{"apikey":key(root,"radarr")?},"sonarr":{"apikey":key(root,"sonarr")?},
    "general":{"use_radarr":true,"use_sonarr":true,"enabled_providers":["embeddedsubtitles"],"serie_default_enabled":true,"movie_default_enabled":true,"serie_default_profile":"1","movie_default_profile":"1"}
    });
    let text = fs::read_to_string(&path)?;
    let mut out = String::new();
    let mut section = "";
    for line in text.lines() {
        let field = line.split(':').next().unwrap_or_default();
        if line.starts_with(char::is_alphabetic) {
            section = field
        }
        let replacement = field
            .strip_prefix("  ")
            .and_then(|k| changes.get_mut(section)?.as_object_mut()?.remove(k));
        if let Some(value) = replacement {
            out.push_str(&format!("{field}: {value}"))
        } else {
            out.push_str(line)
        }
        out.push('\n');
    }
    ensure!(
        changes
            .as_object()
            .unwrap()
            .values()
            .all(|s| s.as_object().unwrap().is_empty()),
        "subtitle fields"
    );
    let database = root.join("bazarr/db/bazarr.db");
    ensure!(database.is_file(), "database");
    let sql = r#"BEGIN IMMEDIATE;
UPDATE table_settings_languages SET enabled=1 WHERE code2='en';
INSERT OR IGNORE INTO table_languages_profiles ("profileId",cutoff,"originalFormat",items,name,"mustContain","mustNotContain",tag)
VALUES (1,1,0,'[{"id":1,"language":"en","forced":"False","hi":"False","audio_exclude":"False"}]','English','[]','[]','');
CREATE TEMP TABLE verify_language (ok INTEGER NOT NULL CHECK (ok=1));
INSERT INTO verify_language SELECT EXISTS(SELECT 1 FROM table_languages_profiles WHERE profileId=1 AND name='English') AND EXISTS(SELECT 1 FROM table_settings_languages WHERE code2='en' AND enabled=1);
COMMIT;
"#;
    #[cfg(windows)]
    rusqlite::Connection::open_with_flags(&database, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?
        .execute_batch(sql)?;
    #[cfg(not(windows))]
    pipe(
        Command::new("/usr/bin/sqlite3")
            .args(["-batch", "-bail", "-init", "/dev/null"])
            .arg(database),
        sql.as_bytes(),
        12,
    )?;
    fs::write(path, out)?;
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn subtitle_readiness() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("bazarr.db");
    assert!(!subtitles_ready(&db));
    assert!(!db.exists());
    fs::File::create(&db)?;
    assert!(!subtitles_ready(&db), "an empty file is not ready");
    let sql = |statement: &str| {
        pipe(
            Command::new("/usr/bin/sqlite3")
                .args(["-batch", "-bail", "-init", "/dev/null"])
                .arg(&db),
            statement.as_bytes(),
            3,
        )
    };
    sql("CREATE TABLE table_settings_languages (code2 TEXT, enabled INTEGER);")?;
    assert!(!subtitles_ready(&db));
    sql("CREATE TABLE table_languages_profiles (profileId INTEGER);")?;
    assert!(!subtitles_ready(&db));
    sql("INSERT INTO table_settings_languages VALUES ('en', 0);")?;
    assert!(subtitles_ready(&db));
    assert_eq!(
        sql("SELECT enabled FROM table_settings_languages;")?,
        b"0\n"
    );
    Ok(())
}

#[cfg(all(test, windows))]
#[test]
fn windows_subtitle_readiness() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("test file.db");
    assert!(!subtitles_ready(&db));
    assert!(!db.exists());
    let conn = rusqlite::Connection::open(&db)?;
    conn.execute_batch("CREATE TABLE table_settings_languages(code2 TEXT); CREATE TABLE table_languages_profiles(profileId INTEGER);")?;
    assert!(!subtitles_ready(&db));
    conn.execute_batch("INSERT INTO table_settings_languages VALUES ('en');")?;
    assert!(subtitles_ready(&db));
    Ok(())
}
