use anyhow::{Context, Result, bail, ensure};
use beer_volcano::pipe;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

const NAME: &str = "Beer Volcano.app";
const ENTRY: &str = "Contents/MacOS/BeerVolcano";

pub struct Mac {
    pub home: PathBuf,
    pub system: PathBuf,
    pub root: PathBuf,
}
pub type Runner = fn(&mut Command, u64) -> Result<Vec<u8>>;
pub fn execute(cmd: &mut Command, timeout: u64) -> Result<Vec<u8>> {
    pipe(cmd, &[], timeout)
}
impl Mac {
    fn installed(&self) -> Result<Option<PathBuf>> {
        let mut selected = None;
        for location in [&self.system, &self.home.join("Applications")] {
            if !location.try_exists()? {
                continue;
            }
            for entry in fs::read_dir(location)? {
                let app = entry?.path();
                if app.file_name().unwrap() == NAME {
                    ensure!(
                        selected.is_none(),
                        "Two copies found. Keep the one you use and review the other before setup."
                    );
                    selected = Some(app);
                } else if app.extension().is_some_and(|e| e == "app") {
                    let resources = app.join("Contents/Resources");
                    if resources.join("panel.html").is_file()
                        && (app.join("Contents/MacOS/bv-core").is_file()
                            || resources.join("requests_bridge.py").is_file())
                    {
                        bail!(
                            "Earlier installation found. Follow the upgrade section of INSTALL.md first."
                        )
                    }
                }
            }
        }
        Ok(selected)
    }
    fn validate(&self, app: &Path, run: Runner) -> Result<()> {
        ensure!(
            !app.is_symlink() && app.join(ENTRY).is_file(),
            "Check the existing application. It was left unchanged."
        );
        let info = plist::Value::from_file(app.join("Contents/Info.plist"))?;
        let info = info.as_dictionary().context("bundle")?;
        ensure!(
            info.get("CFBundleIdentifier")
                .and_then(plist::Value::as_string)
                == Some("dev.fyodoriv.BeerVolcano")
                && info
                    .get("CFBundleExecutable")
                    .and_then(plist::Value::as_string)
                    == Some("BeerVolcano"),
            "Another edition or app is installed. Use its existing setup. No files were replaced."
        );
        run(
            Command::new("/usr/bin/codesign")
                .args(["--verify", "--strict", "--deep"])
                .arg(app),
            20,
        )?;
        Ok(())
    }
    fn install(&self, run: Runner) -> Result<PathBuf> {
        run(
            Command::new("bash")
                .current_dir(&self.root)
                .arg("scripts/setup.sh"),
            900,
        )
        .context("Build failed. Check the build tools and steps in INSTALL.md.")?;
        let source = PathBuf::from(fs::read_to_string(self.root.join("build/latest"))?.trim())
            .canonicalize()?;
        ensure!(
            source.file_name().is_some_and(|n| n == NAME)
                && source.parent().and_then(Path::parent)
                    == Some(self.root.join("build").canonicalize()?.as_path()),
            "Unexpected build location."
        );
        self.validate(&source, run)?;
        let folder = self.home.join("Applications");
        fs::create_dir_all(&folder)?;
        let staging = tempfile::Builder::new()
            .prefix(".beer-volcano-")
            .tempdir_in(&folder)?;
        let dest = staging.path().join(NAME);
        run(Command::new("/usr/bin/ditto").arg(source).arg(&dest), 90)?;
        self.validate(&dest, run)?;
        ensure!(
            self.installed()?.is_none(),
            "An installation appeared during setup. Check it before continuing."
        );
        let final_path = folder.join(NAME);
        fs::rename(dest, &final_path)?;
        Ok(final_path)
    }
    fn shortcuts(&self) -> Result<Vec<&'static str>> {
        let source = self.root.join("skills/beer-volcano");
        let mut conflicts = vec![];
        for name in [".agents", ".claude"] {
            let parent = self.home.join(name);
            let path = parent.join("skills/beer-volcano");
            if path.canonicalize().is_ok_and(|p| p == source) {
                continue;
            }
            if path.exists()
                || path.is_symlink()
                || parent.join("commands/beer-volcano.md").exists()
            {
                conflicts.push(name);
                continue;
            }
            fs::create_dir_all(path.parent().unwrap())?;
            symlink(&source, path)?;
        }
        Ok(conflicts)
    }
    pub fn guide(&self, mode: &str, run: Runner) -> Result<Value> {
        ensure!(matches!(mode, "check" | "setup" | "open"), "Unknown mode.");
        let installed = self.installed()?;
        if mode == "setup" || installed.is_none() {
            run(
                Command::new("bash")
                    .current_dir(&self.root)
                    .arg("scripts/doctor.sh"),
                20,
            )
            .context("Check Docker Desktop and the source tools with bash scripts/doctor.sh.")?;
            ensure!(
                self.system.join("Plex Media Server.app").is_dir(),
                "Install Plex Media Server in Applications first. See INSTALL.md."
            );
        }
        let app = match installed {
            Some(app) => app,
            None if mode == "setup" => self.install(run)?,
            None => {
                return Ok(
                    json!({"state":"missing","next":"This Mac is ready to build. Ask for setup."}),
                );
            }
        };
        self.validate(&app, run)?;
        let mut state: Value = serde_json::from_slice(&run(
            Command::new(app.join(ENTRY)).args(["--action", "status"]),
            20,
        )?)?;
        let own = state["connection"] == "self-managed";
        let (next, flag) = match state["state"].as_str() {
            Some("off") if own => (
                "Transfers are off. You use your own network. Check that your VPN covers Docker before you start.",
                Some("--menu-only"),
            ),
            Some("on") if own => (
                "Media apps are running on your own network. Beer Volcano does not check your VPN.",
                None,
            ),
            Some("setup") => (
                "First, choose your VPN setup on your Mac. The built-in VPN is the default. Use your own network only if you accept unchecked transfers. Then choose languages. Leave transfers off.",
                Some("--setup"),
            ),
            Some("off") => (
                "Ready. Open Plex for playback. Transfers stay off until requested.",
                Some("--menu-only"),
            ),
            Some("on") => (
                "Beer Volcano is ready. Your protected session is unchanged.",
                None,
            ),
            _ => bail!("Check the menu status before continuing."),
        };
        if mode == "setup" {
            let kept = self.shortcuts()?;
            if !kept.is_empty() {
                state["preserved"] = json!(format!(
                    "Existing agent shortcuts kept in {}",
                    kept.join(", ")
                ))
            }
            if let Some(arg) = flag {
                let mut open = Command::new("/usr/bin/open");
                if arg == "--menu-only" {
                    open.arg("-gj");
                }
                run(open.arg(app).args(["--args", arg]), 20)?;
            }
        } else if mode == "open" {
            run(Command::new("/usr/bin/open").arg(app), 20)?;
        }
        state["next"] = json!(next);
        Ok(state)
    }
}
