#[path = "../src/bin/tools/agent.rs"]
mod agent;
use agent::Mac;
use anyhow::{Result, bail};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
};
use tempfile::TempDir;

fn fixture() -> Result<(TempDir, Mac)> {
    let temp = tempfile::tempdir()?;
    let base = temp.path().canonicalize()?;
    let mac = Mac {
        home: base.join("home"),
        root: base.join("source"),
        system: base.join("Applications"),
    };
    fs::create_dir_all(mac.system.join("Plex Media Server.app"))?;
    fs::create_dir_all(mac.root.join("skills/beer-volcano"))?;
    fs::write(mac.root.join("skills/beer-volcano/SKILL.md"), "fixture")?;
    Ok((temp, mac))
}
fn bundle(app: &Path) -> Result<()> {
    fs::create_dir_all(app.join("Contents/MacOS"))?;
    fs::copy("app/Info.plist", app.join("Contents/Info.plist"))?;
    fs::write(app.join("Contents/MacOS/BeerVolcano"), "")?;
    Ok(())
}
fn fake(cmd: &mut Command, _: u64) -> Result<Vec<u8>> {
    let args: Vec<_> = cmd.get_args().map(Path::new).collect();
    match cmd.get_program().to_str().unwrap() {
        "bash" if args == [Path::new("scripts/doctor.sh")] => {}
        "bash" if args == [Path::new("scripts/setup.sh")] => {
            let root = cmd.get_current_dir().unwrap();
            let app = root.join("build/test/Beer Volcano.app");
            assert!(!app.exists());
            bundle(&app)?;
            fs::write(root.join("build/latest"), app.to_str().unwrap())?;
        }
        "/usr/bin/ditto" => {
            assert!(args[0].exists());
            bundle(args[1])?
        }
        "/usr/bin/codesign" => assert!(args.last().unwrap().is_dir()),
        "/usr/bin/open" => {
            let app = args.iter().find(|p| p.is_dir()).unwrap();
            fs::write(app.join("opened"), args.last().unwrap().to_str().unwrap())?;
        }
        executable if executable.ends_with("Contents/MacOS/BeerVolcano") => {
            assert_eq!(args, [Path::new("--action"), Path::new("status")]);
            let app = Path::new(executable).ancestors().nth(3).unwrap();
            let status = fs::read_to_string(app.join("state")).unwrap_or("setup".into());
            if let Some(state) = status.strip_prefix("own:") {
                return Ok(serde_json::to_vec(&serde_json::json!({
                    "state":state, "connection":"self-managed"
                }))?);
            }
            return Ok(serde_json::to_vec(&serde_json::json!({"state":status}))?);
        }
        _ => panic!("unexpected command"),
    }
    Ok(vec![])
}
#[test]
fn setup_then_repeat() -> Result<()> {
    let (_tmp, mac) = fixture()?;
    assert_eq!(mac.guide("check", fake)?["state"], "missing");
    let app = mac.home.join("Applications/Beer Volcano.app");
    assert!(!app.exists());
    assert_eq!(mac.guide("setup", fake)?["state"], "setup");
    assert_eq!(fs::read_to_string(app.join("opened"))?, "--setup");
    fs::write(app.join("state"), "off")?;
    assert_eq!(mac.guide("setup", fake)?["state"], "off");
    assert_eq!(fs::read_to_string(app.join("opened"))?, "--menu-only");
    for state in ["own:on", "own:off"] {
        fs::write(app.join("state"), state)?;
        let result = mac.guide("check", fake)?;
        assert_eq!(result["connection"], "self-managed");
        assert!(
            !result["next"]
                .as_str()
                .unwrap()
                .contains("protected session")
        );
    }
    for parent in [".agents", ".claude"] {
        assert!(
            mac.home
                .join(parent)
                .join("skills/beer-volcano/SKILL.md")
                .is_file()
        );
    }
    Ok(())
}
#[test]
fn existing_installation_and_skill() -> Result<()> {
    let (_tmp, mac) = fixture()?;
    let app = mac.system.join("Beer Volcano.app");
    bundle(&app)?;
    fs::write(app.join("state"), "on")?;
    let skill = mac.home.join(".agents/skills/beer-volcano");
    fs::create_dir_all(&skill)?;
    fs::write(skill.join("SKILL.md"), "keep")?;
    assert!(mac.guide("setup", fake)?.get("preserved").is_some());
    assert_eq!(fs::read_to_string(skill.join("SKILL.md"))?, "keep");
    assert!(!app.join("opened").exists() && !mac.root.join("build").exists());
    Ok(())
}
#[test]
fn missing_tools_and_ambiguous_installations() -> Result<()> {
    let (_tmp, mac) = fixture()?;
    assert!(mac.guide("setup", |_, _| bail!("missing")).is_err());
    for parent in [mac.system.clone(), mac.home.join("Applications")] {
        let app = parent.join("Renamed.app");
        bundle(&app)?;
        let res = app.join("Contents/Resources");
        fs::create_dir_all(&res)?;
        fs::write(res.join("requests_bridge.py"), "")?;
        fs::write(res.join("panel.html"), "")?;
        assert!(
            mac.guide("setup", |_, _| panic!())
                .unwrap_err()
                .to_string()
                .starts_with("Earlier installation")
        );
        fs::rename(app, parent.join("Renamed.saved"))?;
    }
    let app = mac.system.join("Beer Volcano.app");
    bundle(&app)?;
    fs::write(app.join("Contents/Info.plist"), "<plist><dict/></plist>")?;
    assert!(mac.guide("check", |_, _| panic!()).is_err());
    symlink(&app, mac.home.join("Applications/Beer Volcano.app"))?;
    assert!(
        mac.guide("setup", |_, _| panic!())
            .unwrap_err()
            .to_string()
            .starts_with("Two copies")
    );
    Ok(())
}
#[test]
fn short_command() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    fs::copy("setup", tmp.path().join("setup"))?;
    fs::create_dir(tmp.path().join("scripts"))?;
    let bv = tmp.path().join("scripts/bv");
    fs::write(
        &bv,
        "#!/bin/bash\n[[ $# == 2 && $1 == setup && $2 == --human ]] || exit 1\necho Ready.\n",
    )?;
    fs::set_permissions(bv, fs::Permissions::from_mode(0o700))?;
    let result = Command::new(tmp.path().join("setup")).output()?;
    assert!(result.status.success());
    assert_eq!(result.stdout, b"Ready.\n");
    assert!(
        !Command::new(tmp.path().join("setup"))
            .arg("start")
            .output()?
            .status
            .success()
    );
    Ok(())
}

#[test]
fn installer_checks_command_status() -> Result<()> {
    assert_eq!(
        agent::execute(Command::new("/bin/echo").arg("ready"), 3)?,
        b"ready\n"
    );
    assert!(agent::execute(&mut Command::new("false"), 3).is_err());
    Ok(())
}
