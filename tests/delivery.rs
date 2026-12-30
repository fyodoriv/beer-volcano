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
fn land_gate() -> Result<()> {
    let script = include_str!("../scripts/land.sh");
    let list = script.split_once("\nrequired='").unwrap().1;
    let required: Vec<String> = serde_json::from_str(list.split_once('\'').unwrap().0)?;
    let jobs: Vec<_> = CI
        .split_once("\n  publish:\n")
        .unwrap()
        .0
        .lines()
        .filter_map(|l| l.strip_prefix("    name: "))
        .collect();
    assert_eq!(required, jobs);

    let alias = ["bot", "users.noreply.github.com"].join("@");
    let real = ["person", "example.com"].join("@");
    for case in [
        "dry run",
        "lands",
        "failed check",
        "pending check",
        "missing check",
        "failed status",
        "other app",
        "skipped job",
        "closed",
        "draft",
        "other base",
        "moved branch",
        "pushed after review",
        "not fast-forward",
        "merge commit",
        "author email",
        "committer email",
        "empty committer",
        "double at",
    ] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let work = root.join("work");
        fs::create_dir_all(work.join("scripts"))?;
        fs::write(work.join("scripts/land.sh"), script)?;
        let isolated = |command: &mut Command| {
            command
                .current_dir(&work)
                .env("HOME", root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1");
        };
        let git = |args: &[&str], author: &str, committer: &str| -> Result<String> {
            let mut command = Command::new("git");
            isolated(&mut command);
            let output = command
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", author)
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", committer)
                .output()?;
            assert!(output.status.success(), "{case}: git {args:?}");
            Ok(String::from_utf8(output.stdout)?.trim().to_string())
        };
        let run = |args: &[&str]| git(args, &alias, &alias);
        let commit = ["commit", "--quiet", "--allow-empty", "-m", "c"];
        run(&["init", "--quiet", "--bare", "../origin.git"])?;
        run(&["init", "--quiet"])?;
        run(&["symbolic-ref", "HEAD", "refs/heads/main"])?;
        run(&["remote", "add", "origin", "../origin.git"])?;
        run(&commit)?;
        run(&["push", "--quiet", "origin", "main"])?;
        run(&["checkout", "--quiet", "-b", "topic"])?;
        let double = [real.as_str(), "users.noreply.github.com"].join("@");
        match case {
            "author email" => git(&commit, &real, &alias)?,
            "committer email" => git(&commit, &alias, &real)?,
            "empty committer" => git(&commit, &alias, "")?,
            "double at" => git(&commit, &double, &alias)?,
            _ => run(&commit)?,
        };
        if case == "merge commit" {
            run(&["checkout", "--quiet", "-b", "side", "main"])?;
            run(&["commit", "--quiet", "--allow-empty", "-m", "side"])?;
            run(&["checkout", "--quiet", "topic"])?;
            run(&["merge", "--quiet", "--no-ff", "-m", "m", "side"])?;
        }
        let mut head = run(&["rev-parse", "HEAD"])?;
        let reviewed = head.clone();
        run(&["push", "--quiet", "origin", "topic:refs/pull/7/head"])?;
        // A new commit arrives after the review, and its checks pass too.
        if case == "pushed after review" {
            run(&commit)?;
            head = run(&["rev-parse", "HEAD"])?;
            run(&["push", "--quiet", "origin", "topic:refs/pull/7/head"])?;
        }
        if case == "not fast-forward" {
            run(&["checkout", "--quiet", "main"])?;
            run(&["commit", "--quiet", "--allow-empty", "-m", "newer"])?;
            run(&["push", "--quiet", "origin", "main"])?;
        }
        // A local tag must stay local even when the person pushes tags by default.
        run(&["config", "push.followTags", "true"])?;
        run(&["tag", "-a", "-m", "local", "local-only", &head])?;
        let before = run(&["ls-remote", "origin", "refs/heads/main"])?;

        let mut checks: Vec<_> = required
            .iter()
            .map(|name| {
                serde_json::json!({"name": name, "status": "completed",
                    "conclusion": "success", "app": {"slug": "github-actions"}})
            })
            .collect();
        match case {
            "failed check" => checks[2]["conclusion"] = "failure".into(),
            "pending check" => checks[2]["status"] = "in_progress".into(),
            "missing check" => drop(checks.remove(2)),
            "other app" => checks[2]["app"]["slug"] = "another-app".into(),
            "skipped job" => checks[2]["conclusion"] = "skipped".into(),
            _ => {}
        }
        let listed = if case == "moved branch" {
            "0".repeat(40)
        } else {
            head.clone()
        };
        let state = if case == "closed" { "CLOSED" } else { "OPEN" };
        let pr = serde_json::json!({"state": state, "isDraft": case == "draft",
            "baseRefName": if case == "other base" { "dev" } else { "main" },
            "headRefOid": listed});
        let failed = case == "failed status";
        let status = serde_json::json!({"total_count": u8::from(failed),
            "state": if failed { "failure" } else { "pending" }});
        let runs = serde_json::json!({ "check_runs": checks });
        fs::write(root.join("pr.json"), pr.to_string())?;
        fs::write(root.join("runs.json"), runs.to_string())?;
        fs::write(root.join("status.json"), status.to_string())?;
        fake_command(
            root,
            "gh",
            r#"case "$*" in
  "pr view 7 "*) cat "$FIXTURE/pr.json" ;;
  *"/check-runs?"*) cat "$FIXTURE/runs.json" ;;
  *"/status") cat "$FIXTURE/status.json" ;;
  *) exit 2 ;;
esac
"#,
        )?;
        let mut command = Command::new("/bin/bash");
        isolated(&mut command);
        command.arg("scripts/land.sh");
        if case == "dry run" {
            command.arg("--dry-run");
        }
        let path = std::env::var("PATH")?;
        let output = command
            .arg("7")
            .arg(if case == "pushed after review" {
                &reviewed
            } else {
                &listed
            })
            .env_remove("BASH_ENV")
            .env("PATH", format!("{}:{path}", root.display()))
            .env("FIXTURE", root)
            .output()?;
        let error = String::from_utf8_lossy(&output.stderr);
        let allowed = matches!(case, "dry run" | "lands");
        assert_eq!(output.status.success(), allowed, "{case}: {error}");
        assert!(allowed || error.contains("Refused: "), "{case}: {error}");
        let after = run(&["ls-remote", "origin", "refs/heads/main"])?;
        if case == "lands" {
            assert!(after.starts_with(&head), "{case}");
            assert_eq!(run(&["ls-remote", "--tags", "origin"])?, "", "{case}");
        } else {
            assert_eq!(after, before, "{case}");
        }
    }
    Ok(())
}
#[test]
fn history_gate() -> Result<()> {
    let script = include_str!("../scripts/history.sh");
    let alias = ["bot", "users.noreply.github.com"].join("@");
    let real = ["person", "example.com"].join("@");
    // Which refs hold a commit with a private email, and whether the gate passes.
    // "missing object" breaks a checkpoint commit instead, which only fsck sees.
    for (place, ok) in [
        ("nowhere", true),
        ("refs/orca/checkpoints/a/b", true),
        ("refs/heads/topic", false),
        ("refs/tags/v1", false),
        ("HEAD", false),
        ("refs/orca/other", false),
        ("refs/orca/checkpoints-old/a", false),
        ("refs/heads/orca/checkpoints/x", false),
        ("refs/orca/checkpoints/a/b refs/heads/topic", false),
        ("missing object", false),
    ] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("scripts"))?;
        fs::write(root.join("scripts/history.sh"), script)?;
        let isolated = |command: &mut Command, email: &str| {
            command
                .current_dir(root)
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .env("HOME", root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", email)
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", email);
        };
        let git = |args: &[&str], email: &str| -> Result<String> {
            let mut command = Command::new("git");
            isolated(&mut command, email);
            let output = command.args(args).output()?;
            assert!(output.status.success(), "{place}: git {args:?}");
            Ok(String::from_utf8(output.stdout)?.trim().to_string())
        };
        git(&["init", "--quiet"], &alias)?;
        git(&["commit", "--quiet", "--allow-empty", "-m", "c"], &alias)?;
        let broken = place == "missing object";
        if broken {
            fs::write(root.join("lost"), "lost")?;
            git(&["add", "lost"], &alias)?;
            let blob = git(&["rev-parse", ":lost"], &alias)?;
            let tree = git(&["write-tree"], &alias)?;
            let commit = git(&["commit-tree", &tree, "-p", "HEAD", "-m", "p"], &alias)?;
            git(
                &["update-ref", "refs/orca/checkpoints/a/b", &commit],
                &alias,
            )?;
            git(&["rm", "--quiet", "--cached", "lost"], &alias)?;
            let (folder, file) = blob.split_at(2);
            fs::remove_file(root.join(".git/objects").join(folder).join(file))?;
        } else if place != "nowhere" {
            let commit = ["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "p"];
            let private = git(&commit, &real)?;
            for name in place.split(' ') {
                git(&["update-ref", "--no-deref", name, &private], &alias)?;
            }
        }
        // The secret scan is a fake that records what it was asked to read.
        fake_command(root, "gitleaks", "echo \"$*\" > scan\n")?;
        let mut command = Command::new("/bin/bash");
        isolated(&mut command, &alias);
        let path = std::env::var("PATH")?;
        let output = command
            .arg("scripts/history.sh")
            .env_remove("BASH_ENV")
            .env_remove("GITHUB_EVENT_NAME")
            .env("PATH", format!("{}:{path}", root.display()))
            .output()?;
        let printed = String::from_utf8(output.stdout)?;
        assert_eq!(output.status.success(), ok, "{place}: {printed}");
        let left_out = u8::from(place.starts_with("refs/orca/checkpoints/"));
        let notice = format!("Email rule left out {left_out} refs under refs/orca/checkpoints/.");
        // A failed fsck stops the script before the email rule.
        assert!(broken || printed.contains(&notice), "{place}: {printed}");
        if ok {
            let scan = fs::read_to_string(root.join("scan"))?;
            assert!(
                scan.contains("--log-opts=--all HEAD --full-history "),
                "{scan}"
            );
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
