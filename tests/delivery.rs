use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use beer_volcano::sha256_hex;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, os::unix::fs::PermissionsExt, process::Command};
use zip::{ZipWriter, write::SimpleFileOptions};

const CI: &str = include_str!("../.github/workflows/ci.yml");

#[test]
fn release_boundary() {
    let (checks, publish) = CI.split_once("\n  publish:\n").unwrap();
    assert!(!checks.contains(": write") && !CI.contains("pull_request_target"));
    assert!(
        publish.contains("needs: [privacy, mac, services, windows, desktop-services]")
            && publish.contains("github.event_name == 'push' && github.ref == 'refs/heads/main'")
    );
    let action = Regex::new(r"^actions/(checkout|attest|upload-artifact)@[0-9a-f]{40}$").unwrap();
    for line in CI
        .lines()
        .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses: "))
    {
        let reference = line.split_once(" #").map_or(line, |(name, _)| name).trim();
        assert!(action.is_match(reference))
    }
    assert_eq!(
        CI.matches("actions/checkout@").count(),
        CI.matches("persist-credentials: false").count()
    );
    for text in [
        publish,
        include_str!("../scripts/update.sh"),
        include_str!("../INSTALL.md"),
    ] {
        assert!(text.contains("Beer-Volcano-$tag-source.zip"))
    }
}
#[test]
fn pin_validation() -> Result<()> {
    let good = include_str!("../resources/Dockerfile");
    let first = good.lines().find(|l| l.starts_with("FROM")).unwrap();
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("resources"))?;
    for bad in [
        good.replace(first, ""),
        format!("{good}\n{first}\n"),
        good.replace(first, "FROM example:latest"),
        good.replace("gluetun", "other"),
        good.replace(
            first,
            &format!("{} AS vpn", first.split('@').next().unwrap()),
        ),
    ] {
        fs::write(dir.path().join("resources/Dockerfile"), bad)?;
        assert!(
            !Command::new(env!("CARGO_BIN_EXE_bv-tools"))
                .current_dir(dir.path())
                .arg("pins")
                .output()?
                .status
                .success()
        );
    }
    Ok(())
}
#[test]
fn image_retry() -> Result<()> {
    let code = CI
        .split_once("\n  services:\n")
        .unwrap()
        .1
        .split_once("for ref in ")
        .unwrap()
        .1
        .split_once("; do\n")
        .unwrap()
        .1
        .split_once("\n          done")
        .unwrap()
        .0;
    let fixture = r#"set -euo pipefail
ref=lscr.io/linuxserver/bazarr@sha256:fixture
attempts=0
sleep() { true; }
docker() {
 if [[ $1 == pull ]]; then
  attempts=$((attempts+1))
  if [[ $limit == -1 && "$*" != *docker.io/linuxserver/bazarr@sha256:fixture ]]; then return 1; fi
  if ((attempts <= limit)); then return 1; fi
 elif [[ $1 == image ]]; then echo arm64
 else return 1; fi
}
"#;
    for n in [0, 2, 10, -1] {
        let result = Command::new("bash")
            .args(["-c", &format!("{fixture}{code}")])
            .env("limit", n.to_string())
            .output()?;
        assert_eq!(result.status.success(), n != 10);
    }
    Ok(())
}
#[test]
fn verified_extraction() -> Result<()> {
    for fault in [
        "checksum",
        "commit",
        "path",
        "attestation",
        "asset",
        "symlink",
        "none",
    ] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let asset = "Beer-Volcano-v1.0.0-build.1-source.zip";
        let mut zip = ZipWriter::new(fs::File::create(root.join(asset))?);
        zip.set_comment(if fault == "commit" { "b" } else { "a" }.repeat(40))?;
        if fault == "symlink" {
            zip.add_symlink("alias", "../escape", SimpleFileOptions::default())?;
        } else {
            zip.start_file(
                if fault == "path" {
                    "../escape"
                } else {
                    "README.md"
                },
                SimpleFileOptions::default(),
            )?;
            zip.write_all(b"fixture")?;
        }
        zip.finish()?;
        let digest = if fault == "checksum" {
            "0".repeat(64)
        } else {
            sha256_hex(&fs::read(root.join(asset))?)
        };
        fs::write(root.join("SHA256SUMS"), format!("{digest}  {asset}\n"))?;
        fs::write(
            root.join("gh"),
            r#"#!/bin/bash
case "$1 $2" in
  "api "*/latest) echo v1.0.0-build.1 ;;
  "api "*/commits/*) printf '%040d' 0 | tr 0 a ;;
  "release download") cp "$FIXTURE"/*.zip "$FIXTURE"/SHA256SUMS "$7/" ;;
  "release verify-asset") test "$FAULT" != asset ;;
  "attestation verify") test "$FAULT" != attestation ;;
  *) exit 2 ;;
esac
"#,
        )?;
        fs::set_permissions(root.join("gh"), fs::Permissions::from_mode(0o700))?;
        fs::copy("scripts/update.sh", root.join("update.sh"))?;
        fs::write(root.join("bv"), "exec \"$TOOLS\" \"$@\"\n")?;
        let output = Command::new("/bin/bash")
            .env_clear()
            .arg(root.join("update.sh"))
            .arg(root)
            .env("TOOLS", env!("CARGO_BIN_EXE_bv-tools"))
            .env("HOME", root)
            .env("FIXTURE", root)
            .env("FAULT", fault)
            .env("PATH", format!("{}:/usr/bin:/bin", root.display()))
            .output()?;
        assert_eq!(
            output.status.success(),
            fault == "none",
            "case {fault}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            root.join("Beer-Volcano-v1.0.0-build.1/README.md").exists(),
            fault == "none"
        );
        assert!(!root.join("escape").exists());
    }
    Ok(())
}
#[test]
fn guide_and_links() -> Result<()> {
    let guide = include_str!("../resources/Guide.html");
    let script = guide
        .split_once("<script>")
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(guide.matches("<script>").count(), 1);
    let digest = STANDARD.encode(Sha256::digest(script.as_bytes()));
    for token in [
        "default-src 'none'",
        "form-action 'none'",
        &format!("script-src 'sha256-{digest}'"),
        "id=\"community\"",
        "id=\"message\"",
        "beer-volcano-invitation.txt",
    ] {
        assert!(guide.contains(token))
    }
    let links = Regex::new(r#"(?:\]\(|(?:href|src)=")([^")\s]+)"#)?;
    for entry in fs::read_dir(".")? {
        let file = entry?.path();
        if !file.extension().is_some_and(|v| v == "md") {
            continue;
        }
        for m in links.captures_iter(&fs::read_to_string(&file)?) {
            let link = &m[1];
            if link.contains("://") {
                continue;
            }
            let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
            let target = if path.is_empty() {
                file.clone()
            } else {
                path.into()
            };
            assert!(target.is_file(), "broken link {link}");
            if !anchor.is_empty() {
                assert!(
                    fs::read_to_string(target)?
                        .lines()
                        .filter(|l| l.starts_with('#'))
                        .any(|l| l
                            .trim_start_matches('#')
                            .trim()
                            .to_lowercase()
                            .replace(' ', "-")
                            == anchor),
                    "heading {link}"
                );
            }
        }
    }
    Ok(())
}
