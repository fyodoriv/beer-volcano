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
fn fake_command(dir: &std::path::Path, name: &str, body: &str) -> Result<()> {
    fs::write(dir.join(name), format!("#!/bin/bash\n{body}"))?;
    fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o700))?;
    Ok(())
}
#[test]
fn image_retry() -> Result<()> {
    assert_eq!(CI.matches("scripts/pull-image.sh").count(), 2);
    assert!(!CI.contains("docker pull"));
    let digest = "@sha256:fixture";
    let lscr = format!("lscr.io/linuxserver/bazarr{digest}");
    let hub = format!("docker.io/linuxserver/bazarr{digest}");
    let other = format!("qmcgaw/gluetun{digest}");
    // case, image, failed pulls, architecture, pinned name found, success, pulls
    for (case, image, busy, arch, found, ok, pulls) in [
        ("first try", &lscr, 0, "arm64", "yes", true, 1),
        ("busy then ok", &lscr, 2, "arm64", "yes", true, 3),
        ("busy always", &lscr, 9, "arm64", "yes", false, 4),
        ("wrong architecture", &lscr, 0, "amd64", "yes", false, 1),
        ("no fallback", &other, 1, "arm64", "yes", true, 2),
        ("pinned name lost", &lscr, 1, "arm64", "no", false, 2),
    ] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fake_command(
            root,
            "docker",
            r#"echo "$*" >> "$LOG"
case "$1 $2" in
  "pull "*) (( $(grep -c '^pull ' "$LOG") > BUSY )) ;;
  "image inspect") if [[ $4 == --format ]]; then echo "$ARCH"; else test "$FOUND" = yes; fi ;;
  "tag "*) ;;
  *) exit 2 ;;
esac
"#,
        )?;
        fake_command(root, "sleep", "echo \"sleep $1\" >> \"$LOG\"\n")?;
        let output = Command::new("/bin/bash")
            .args(["scripts/pull-image.sh", "--as-pinned", "arm64", image])
            .env_remove("BASH_ENV")
            .env("PATH", format!("{}:/usr/bin:/bin", root.display()))
            .env("LOG", root.join("log"))
            .env("BUSY", busy.to_string())
            .env("ARCH", arch)
            .env("FOUND", found)
            .output()?;
        assert_eq!(output.status.success(), ok, "{case}");
        let log = fs::read_to_string(root.join("log"))?;
        let pulled: Vec<_> = log
            .lines()
            .filter(|l| l.starts_with("pull "))
            .map(|l| l.rsplit(' ').next().unwrap())
            .collect();
        assert_eq!(pulled.len(), pulls, "{case}");
        // Only the registry may change, and only for LinuxServer images.
        assert_eq!(pulled[0], image.as_str(), "{case}");
        let retry = if *image == lscr { &hub } else { image };
        assert!(pulled[1..].iter().all(|p| p == retry), "{case}");
        let waits: Vec<_> = log
            .lines()
            .filter_map(|l| l.strip_prefix("sleep "))
            .collect();
        assert_eq!(waits, ["5", "15", "45"][..pulls - 1], "{case}");
        if ok {
            let printed = String::from_utf8(output.stdout)?;
            assert_eq!(Some(&printed.trim()), pulled.last(), "{case}");
        }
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
