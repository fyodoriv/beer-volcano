use anyhow::Result;
use beer_volcano::sha256_hex;
use regex::bytes::Regex;
use std::{collections::BTreeSet, fs, path::Path, process::Command};

#[test]
fn public_inventory() -> Result<()> {
    let allowed="
.github/workflows/ci.yml .github/dependabot.yml .gitignore AGENTS.md Agentfile.yaml CONTRIBUTING.md INSTALL.md PLAN.md README.md VISION.md
Cargo.toml Cargo.lock app/Info.plist app/PlexWindow.swift app/Session.swift app/main.swift art/BeerVolcano.png
commands/beer-volcano.md resources/Guide.html resources/Requests.html resources/PlexTitle.js resources/Dockerfile resources/panel.html LICENSE NOTICE.md SECURITY.md scripts/update.sh docs/proof/metrics.json docs/screenshots/session.png docs/screenshots/review.png docs/screenshots/activity.png tests/delivery.rs src/bin/tools/update.rs
scripts/build.sh scripts/bv scripts/check.sh scripts/core.sh scripts/doctor.sh scripts/history.sh scripts/offline.sh scripts/setup.sh
setup.ps1 windows/BeerVolcano.csproj windows/packages.lock.json windows/Dialogs.cs windows/Program.cs windows/Session.cs windows/check.ps1 windows/tests/Checks.csproj windows/tests/Program.cs
scripts/land.sh scripts/pull-image.sh
setup skills/beer-volcano/SKILL.md src/bin/bv-core.rs src/bin/bv-tools.rs src/bin/tools/agent.rs src/bin/tools/package.rs
src/lib.rs src/languages.rs src/requests.rs src/setup.rs tests/main.swift tests/privacy.rs tests/onboarding.rs tests/requests.rs
evals/run.rs evals/policy.rs evals/README.md evals/results.jsonl";
    let git = Command::new("git").args(["ls-files", "-z"]).output()?;
    assert!(git.status.success());
    let listing = String::from_utf8(git.stdout)?;
    let files = listing.split_terminator('\0').collect::<BTreeSet<_>>();
    assert_eq!(files, allowed.split_whitespace().collect());
    let home = std::env::var("HOME")?;
    let private = Regex::new(
        r"(?-u)gh[pousr]_[a-zA-Z0-9]{34,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+[.][a-zA-Z]{2,}",
    )?;
    for file in files {
        let path = Path::new(file);
        assert!(path.is_file() && !path.is_symlink());
        let data = fs::read(path)?;
        let text = String::from_utf8_lossy(&data);
        assert!(
            !text.contains(&home)
                && !text.contains(&["Library/Application Support/", "Plex", "VPN"].concat())
                && !private.is_match(&data),
            "private input in {file}"
        );
        if file.starts_with("docs/screenshots/") {
            assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
            let mut pos = 8;
            loop {
                let length = u32::from_be_bytes(data[pos..pos + 4].try_into()?) as usize;
                let chunk = &data[pos + 4..pos + 8];
                assert!(matches!(
                    chunk,
                    b"IHDR" | b"IDAT" | b"IEND" | b"iCCP" | b"cHRM" | b"sRGB" | b"gAMA" | b"pHYs"
                ));
                pos += length + 12;
                if chunk == b"IEND" {
                    break;
                }
            }
            assert_eq!(pos, data.len());
            assert!(fs::read_to_string("README.md")?.contains(file));
        }
    }
    Ok(())
}
#[test]
fn identity_and_pins() -> Result<()> {
    let info = plist::Value::from_file("app/Info.plist")?;
    for (key, value) in [
        ("CFBundleIdentifier", "dev.fyodoriv.BeerVolcano"),
        ("CFBundleDisplayName", "Beer Volcano"),
        ("CFBundleName", "Beer Volcano"),
        ("CFBundleExecutable", "BeerVolcano"),
        ("CFBundleIconFile", "BeerVolcano.icns"),
        ("CFBundleShortVersionString", env!("CARGO_PKG_VERSION")),
    ] {
        assert_eq!(info.as_dictionary().unwrap()[key].as_string(), Some(value))
    }
    let logo = "art/BeerVolcano.png";
    assert_eq!(
        sha256_hex(&fs::read(logo)?),
        "fe79a97f8d1577beec1b22b99d42372e6dc3681fe2fe93114d4e725dec2ae64f"
    );
    for page in ["README.md", "resources/Guide.html", "resources/panel.html"] {
        assert_eq!(fs::read_to_string(page)?.matches(logo).count(), 1)
    }
    let pins = Command::new(env!("CARGO_BIN_EXE_bv-tools"))
        .arg("pins")
        .output()?;
    assert!(pins.status.success());
    let data: serde_json::Value = serde_json::from_slice(&pins.stdout)?;
    assert_eq!(data.as_object().unwrap().len(), 6);
    let prompt = "Clone https://github.com/fyodoriv/beer-volcano and follow its AGENTS.md to set up Beer Volcano on this computer.";
    let mac =
        "git clone https://github.com/fyodoriv/beer-volcano.git && cd beer-volcano && ./setup";
    let windows = r"git clone https://github.com/fyodoriv/beer-volcano.git; if ($?) { Set-Location beer-volcano; .\setup.ps1 }";
    for page in ["README.md", "INSTALL.md"] {
        let text = fs::read_to_string(page)?;
        assert!(
            text.contains("doctor")
                && text.contains("/beer-volcano")
                && (text.contains("INSTALL.md") || text.contains("Install or update"))
        );
        assert_eq!(text.matches(prompt).count(), 1);
        assert!(
            text.find(prompt).unwrap() < text.find(mac).unwrap()
                && text.find(mac).unwrap() < text.find(windows).unwrap()
                && !text.contains("/archive/refs/heads/")
        )
    }
    for page in ["INSTALL.md", "resources/Guide.html"] {
        let text = fs::read_to_string(page)?;
        assert!(text.contains("Use built-in VPN") && text.contains("Use VPN outside Beer Volcano"));
        assert!(text.contains("VPN outside Beer Volcano") && text.contains("Save connection"));
    }
    assert!(fs::read_to_string("skills/beer-volcano/SKILL.md")?.contains("~/Applications"));
    for page in ["AGENTS.md", "skills/beer-volcano/SKILL.md"] {
        let text = fs::read_to_string(page)?;
        assert!(text.contains("./setup") && text.contains(r".\setup.ps1"));
    }
    Ok(())
}
