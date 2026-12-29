use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use beer_volcano::pipe;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub fn pins() -> Result<Value> {
    parse(&fs::read_to_string("resources/Dockerfile")?)
}
pub fn parse(source: &str) -> Result<Value> {
    let mut data = serde_json::json!({});
    let from = Regex::new(r"^FROM ([a-z./]+):latest@(sha256:[0-9a-f]{64}) AS ([a-z]+)$")?;
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let m = from.captures(line).context("invalid service mapping")?;
        ensure!(data.get(&m[3]).is_none(), "duplicate service");
        data[&m[3]] = Value::String(format!("{}@{}", &m[1], &m[2]));
    }
    let expected = Regex::new(r"@sha256:[0-9a-f]{64}$")?;
    ensure!(data.as_object().context("pins")?.len() == 6, "services");
    for name in [
        "vpn",
        "radarr",
        "sonarr",
        "prowlarr",
        "bazarr",
        "transmission",
    ] {
        let repo = if name == "vpn" {
            "qmcgaw/gluetun".to_owned()
        } else {
            format!("lscr.io/linuxserver/{name}")
        };
        let reference = data[name].as_str().context("missing service")?;
        ensure!(
            reference.starts_with(&format!("{repo}@"))
                && expected.is_match(reference)
                && reference.len() == repo.len() + 72,
            "invalid pin"
        );
    }
    Ok(data)
}

pub fn icons(resources: &Path) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let images = tmp.path().join("BeerVolcano.iconset");
    let check = tmp.path().join("check.iconset");
    fs::create_dir(&images)?;
    for size in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let pixels = size * scale;
            let output = images.join(format!("icon_{size}x{size}{suffix}.png"));
            pipe(
                Command::new("/usr/bin/sips")
                    .args(["-Z", &pixels.to_string(), "art/BeerVolcano.png", "--out"])
                    .arg(&output),
                &[],
                30,
            )?;
            let png = fs::read(output)?;
            ensure!(
                png.get(16..20) == Some(&pixels.to_be_bytes()[..])
                    && png.get(20..24) == png.get(16..20),
                "icon size"
            );
        }
    }
    let badge = STANDARD.encode(fs::read(images.join("icon_256x256.png"))?);
    for name in ["Guide.html", "panel.html"] {
        let dest = resources.join(name);
        let html = fs::read_to_string(&dest)?;
        ensure!(html.matches("../art/BeerVolcano.png").count() == 1, "logo");
        fs::write(
            dest,
            html.replace(
                "../art/BeerVolcano.png",
                &format!("data:image/png;base64,{badge}"),
            ),
        )?;
    }
    let target = resources.join("BeerVolcano.icns");
    for (kind, from, to) in [("icns", &images, &target), ("iconset", &target, &check)] {
        pipe(
            Command::new("/usr/bin/iconutil")
                .args(["-c", kind, "-o"])
                .arg(to)
                .arg(from),
            &[],
            30,
        )?;
    }
    for file in fs::read_dir(images)? {
        ensure!(check.join(file?.file_name()).is_file(), "round trip")
    }
    println!("PASS Finder icon round trip at ten sizes");
    Ok(())
}
fn inventory(path: &Path, files: &mut BTreeSet<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let p = entry?.path();
        ensure!(!p.is_symlink(), "symlink");
        if p.is_dir() {
            inventory(&p, files)?
        } else {
            ensure!(p.is_file(), "unexpected entry");
            files.insert(p);
        }
    }
    Ok(())
}
fn verify_signature(app: &Path) -> Result<()> {
    pipe(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "--deep"])
            .arg(app),
        &[],
        30,
    )?;
    Ok(())
}
pub fn package() -> Result<()> {
    let app = PathBuf::from(fs::read_to_string("build/latest")?.trim());
    ensure!(
        app.file_name().is_some_and(|n| n == "Beer Volcano.app") && !app.is_symlink(),
        "invalid bundle"
    );
    let contents = app.join("Contents");
    let mut files = BTreeSet::new();
    inventory(&app, &mut files)?;
    let expected = [
        "Info.plist",
        "MacOS/BeerVolcano",
        "MacOS/bv-core",
        "_CodeSignature/CodeResources",
        "Resources/BeerVolcano.icns",
        "Resources/LICENSE",
        "Resources/NOTICE.md",
        "Resources/panel.html",
        "Resources/Guide.html",
        "Resources/images.json",
        "Resources/Requests.html",
        "Resources/PlexTitle.js",
    ];
    ensure!(
        files == expected.iter().map(|n| contents.join(n)).collect(),
        "unexpected bundle contents"
    );
    let badge = Regex::new(r"data:image/png;base64,([A-Za-z0-9+/=]+)")?;
    for path in &files {
        let name = path.file_name().unwrap().to_str().context("filename")?;
        if name == "images.json" {
            ensure!(
                serde_json::from_slice::<Value>(&fs::read(path)?)? == pins()?,
                "service images"
            )
        } else if matches!(name, "Guide.html" | "panel.html" | "Requests.html" | "PlexTitle.js") {
            let mut text = fs::read_to_string(path)?;
            if matches!(name, "Guide.html" | "panel.html") {
                let captures = badge.captures(&text).context("badge")?;
                ensure!(
                    STANDARD.decode(&captures[1])?.starts_with(b"\x89PNG"),
                    "badge"
                );
                text = badge.replace(&text, "../art/BeerVolcano.png").into_owned();
            }
            ensure!(
                text == fs::read_to_string(Path::new("resources").join(name))?,
                "resource changed"
            );
        }
    }
    verify_signature(&app)?;
    let plist = plist::Value::from_file(contents.join("Info.plist"))?;
    let version = plist
        .as_dictionary()
        .and_then(|d| d.get("CFBundleShortVersionString"))
        .and_then(plist::Value::as_string)
        .context("version")?;
    ensure!(version == env!("CARGO_PKG_VERSION"), "version mismatch");
    let name = format!("Beer-Volcano-{version}-beta-arm64.zip");
    let dist = Path::new("dist");
    fs::create_dir_all(dist)?;
    let tmp = tempfile::tempdir_in(dist)?;
    let archive = tmp.path().join(&name);
    let mut zip = ZipWriter::new(File::create(&archive)?);
    let private = regex::bytes::Regex::new(
        r"(?-u)/Users/[^/\s\x00]+/|-----BEGIN [A-Z ]*PRIVATE KEY-----|github_pat_[A-Za-z0-9_]+|ghp_[A-Za-z0-9]{30,}|X-Plex-Token=.",
    )?;
    let home = std::env::var("HOME")?;
    for path in &files {
        let data = fs::read(path)?;
        ensure!(
            !private.is_match(&data) && !data.windows(home.len()).any(|s| s == home.as_bytes()),
            "private bundle input"
        );
        let mode = if path.starts_with(contents.join("MacOS")) {
            0o755
        } else {
            0o644
        };
        zip.start_file(
            path.strip_prefix(app.parent().unwrap())?.to_string_lossy(),
            SimpleFileOptions::default().unix_permissions(mode),
        )?;
        zip.write_all(&data)?;
    }
    zip.start_file("Start Here.html", SimpleFileOptions::default())?;
    zip.write_all(&fs::read(contents.join("Resources/Guide.html"))?)?;
    zip.finish()?;
    let mut packed = ZipArchive::new(File::open(&archive)?)?;
    ensure!(packed.len() == files.len() + 1, "entry count");
    for i in 0..packed.len() {
        std::io::copy(&mut packed.by_index(i)?, &mut std::io::sink())?;
    }
    pipe(
        Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&archive)
            .arg(tmp.path()),
        &[],
        60,
    )?;
    let restored = tmp.path().join("Beer Volcano.app");
    verify_signature(&restored)?;
    for name in ["LICENSE", "NOTICE.md"] {
        let original = fs::read(name)?;
        ensure!(
            !original.is_empty()
                && fs::read(restored.join("Contents/Resources").join(name))? == original,
            "packaged {name} differs from the repository"
        );
    }
    let bin = restored.join("Contents/MacOS/BeerVolcano");
    let actions: Value = serde_json::from_slice(&pipe(
        Command::new(&bin).args(["--action", "actions"]),
        &[],
        20,
    )?)?;
    for verb in ["setup", "start", "stop", "status", "help", "library"] {
        ensure!(actions.get(verb).is_some(), "action")
    }
    for file in [&bin, &bin.with_file_name("bv-core")] {
        let output = pipe(Command::new("/usr/bin/otool").arg("-L").arg(file), &[], 20)?;
        ensure!(
            !String::from_utf8(output)?
                .lines()
                .skip(1)
                .any(|s| s.contains("/Users/")),
            "local dependency"
        );
    }
    for arg in ["--check-ui", "--check-requests"] {
        let status = Command::new(&bin).arg(arg).status()?;
        ensure!(status.success(), "packaged UI");
    }
    fs::rename(archive, dist.join(&name))?;
    println!(
        "PASS extracted ZIP, signature, registry, packaged paths and privacy checks\ndist/{name}"
    );
    Ok(())
}
