use anyhow::{Context, Result, bail, ensure};
use beer_volcano::{Api, pipe, requests, setup};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read},
    path::PathBuf,
    process::Command,
};

struct Services {
    container: String,
    config: Option<PathBuf>,
    keys: Value,
}

impl Api for Services {
    fn call(
        &self,
        service: &str,
        route: &str,
        method: &str,
        data: Option<&Value>,
    ) -> Result<Value> {
        let (port, version, kind) = match service {
            "radarr" => (7878, 3, "movie"),
            "sonarr" => (8989, 3, "show"),
            "prowlarr" if self.config.is_some() => (9696, 1, ""),
            _ => bail!("service"),
        };
        let key = match &self.config {
            Some(root) => setup::key(root, service)?,
            None => self.keys[kind].as_str().context("key")?.to_owned(),
        };
        ensure!(
            !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "key"
        );
        // Only fixed loopback URLs inside the worker network. Disable curl config files,
        // redirects and proxies. Send headers and JSON on stdin, never on the command line.
        let mut input = format!("header = \"X-Api-Key: {key}\"\n");
        if let Some(body) = data {
            input.push_str(&format!(
                "data-raw = {}\n",
                serde_json::to_string(&body.to_string())?
            ));
        }
        let user = format!("{}:{}", unsafe { libc::getuid() }, unsafe {
            libc::getgid()
        });
        let url = format!("http://127.0.0.1:{port}/api/v{version}/{route}");
        let result = pipe(
            Command::new("/Applications/Docker.app/Contents/Resources/bin/docker").args([
                "exec",
                "-i",
                "--user",
                &user,
                &self.container,
                "curl",
                "-q",
                "--silent",
                "--fail",
                "--noproxy",
                "*",
                "--max-time",
                "12",
                "--globoff",
                "--request",
                method,
                "--header",
                "Content-Type: application/json",
                "--config",
                "-",
                "--write-out",
                "%{http_code}",
                "--url",
                &url,
            ]),
            input.as_bytes(),
            16,
        )?;
        let (body, code) = result.split_at(result.len().checked_sub(3).context("status")?);
        ensure!(code[0] == b'2', "service error");
        if body.is_empty() {
            return Ok(json!({}));
        }
        Ok(serde_json::from_slice(body)?)
    }
}
fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let mode = args.next().context("mode")?;
    let project = args.next().context("project")?;
    ensure!(
        project.starts_with("beervolcano") && project.bytes().all(|c| c.is_ascii_alphanumeric()),
        "project"
    );
    let mut api = Services {
        container: format!("{project}-radarr-1"),
        config: None,
        keys: Value::Null,
    };
    match mode.as_str() {
        "connect" | "subtitles" => {
            let root = PathBuf::from(args.next().context("config")?);
            if mode == "subtitles" {
                return setup::subtitles(&root);
            }
            api.config = Some(root.clone());
            setup::connect(&api, &root)?;
            // A fresh offline project has no real titles. Exercise the same queue transport as the app.
            let queue = requests::dispatch(&api, &json!({"action":"queue"}))?;
            ensure!(queue["rows"].is_array(), "queue");
        }
        "request" => {
            let payload: Value = serde_json::from_reader(io::stdin().lock().take(65536))?;
            api.keys = payload["keys"].clone();
            let result=requests::dispatch(&api,&payload["message"]).unwrap_or_else(|_|json!({"error":"Could not confirm the result. Check Downloads before retrying."}));
            println!("{result}");
        }
        _ => bail!("invalid mode"),
    }
    Ok(())
}
fn main() {
    if run().is_err() {
        eprintln!("Beer Volcano could not complete the service check.");
        std::process::exit(1)
    }
}
