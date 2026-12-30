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

impl Services {
    fn curl(&self) -> Command {
        #[cfg(windows)]
        let (docker, user) = (
            r"C:\Program Files\Docker\Docker\resources\bin\docker.exe",
            "1000:1000".to_owned(),
        );
        #[cfg(not(windows))]
        let docker = if cfg!(target_os = "macos") {
            "/Applications/Docker.app/Contents/Resources/bin/docker"
        } else {
            "/usr/bin/docker"
        };
        #[cfg(not(windows))]
        let user = format!("{}:{}", unsafe { libc::getuid() }, unsafe {
            libc::getgid()
        });
        let mut cmd = Command::new(docker);
        cmd.args([
            "exec",
            "-i",
            "--user",
            &user,
            &self.container,
            "curl",
            "-q",
            "--silent",
            "--noproxy",
            "*",
            "--max-time",
            "12",
            "--globoff",
        ]);
        cmd
    }

    // Read only the fields needed by Activity and its controls.
    fn rates(&self) -> Result<Value> {
        let body = json!({
            "method": "torrent-get",
            "arguments": {"fields": [
                "hashString", "status", "rateDownload", "rateUpload", "eta",
                "bandwidthPriority", "leftUntilDone", "sizeWhenDone", "secondsDownloading"
            ]}
        });
        let mut result = self.rpc(&body)?;
        ensure!(result["arguments"]["torrents"].is_array(), "rates");
        Ok(result["arguments"]["torrents"].take())
    }

    // The RPC challenge lives for one request only and travels on stdin like
    // the manager headers.
    fn rpc(&self, body: &Value) -> Result<Value> {
        let url = "http://127.0.0.1:9091/transmission/rpc";
        let challenge = pipe(
            self.curl().args([
                "--output",
                "/dev/null",
                "--write-out",
                "%header{x-transmission-session-id}",
                "--url",
                url,
            ]),
            b"",
            16,
        )?;
        ensure!(
            !challenge.is_empty() && challenge.iter().all(u8::is_ascii_alphanumeric),
            "RPC challenge"
        );
        let session = std::str::from_utf8(&challenge)?;
        let input = format!(
            "header = \"X-Transmission-Session-Id: {session}\"\ndata-raw = {}\n",
            serde_json::to_string(&body.to_string())?
        );
        let bytes = pipe(
            self.curl().args([
                "--fail",
                "--header",
                "Content-Type: application/json",
                "--config",
                "-",
                "--url",
                url,
            ]),
            input.as_bytes(),
            16,
        )?;
        let result: Value = serde_json::from_slice(&bytes)?;
        ensure!(result["result"] == "success", "transfer service");
        Ok(result)
    }
}

impl Api for Services {
    fn call(
        &self,
        service: &str,
        route: &str,
        method: &str,
        data: Option<&Value>,
    ) -> Result<Value> {
        if service == "transmission" && route == "rates" && method == "GET" {
            return self.rates();
        }
        if service == "transmission" && method == "POST" {
            let body = requests::transfer_rpc(route, data.context("transfer request")?)?;
            self.rpc(&body)?;
            return Ok(json!({}));
        }
        let (port, version, kind) = match service {
            "radarr" => (7878, 3, "movie"),
            "sonarr" => (8989, 3, "show"),
            "bazarr" if self.config.is_some() => (6767, 0, ""),
            "prowlarr" if self.config.is_some() => (9696, 1, ""),
            _ => bail!("service"),
        };
        let key = match &self.config {
            Some(root) if service == "bazarr" => {
                let config = std::fs::read_to_string(root.join("bazarr/config/config.yaml"))?;
                config
                    .lines()
                    .skip_while(|line| line.trim_end() != "auth:")
                    .skip(1)
                    .take_while(|line| line.starts_with(' ') || line.is_empty())
                    .find_map(|line| line.strip_prefix("  apikey:"))
                    .context("subtitle settings")?
                    .trim()
                    .trim_matches(['\'', '"'])
                    .to_owned()
            }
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
        let form = service == "bazarr";
        if let Some(body) = data
            && form
        {
            ensure!(
                method == "POST" && route == "system/settings",
                "subtitle settings"
            );
            let profiles = body["languages-profiles"].to_string();
            input.push_str(&format!(
                "data-urlencode = {}\n",
                serde_json::to_string(&format!("languages-profiles={profiles}"))?
            ));
            for code in body["languages-enabled"].as_array().context("languages")? {
                let code = code.as_str().context("language")?;
                ensure!(
                    code.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-'),
                    "language"
                );
                input.push_str(&format!("data-urlencode = \"languages-enabled={code}\"\n"));
            }
        } else if let Some(body) = data {
            input.push_str(&format!(
                "data-raw = {}\n",
                serde_json::to_string(&body.to_string())?
            ));
        }
        let url = if form {
            format!("http://127.0.0.1:{port}/api/{route}")
        } else {
            format!("http://127.0.0.1:{port}/api/v{version}/{route}")
        };
        let result = pipe(
            self.curl().args([
                "--fail",
                "--request",
                method,
                "--header",
                if form {
                    "Content-Type: application/x-www-form-urlencoded"
                } else {
                    "Content-Type: application/json"
                },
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
        if body.is_empty() || (form && method == "POST") {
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
        "languages" => {
            let root = PathBuf::from(args.next().context("config")?);
            let code = args.next().context("subtitles")?;
            api.config = Some(root);
            beer_volcano::languages::subtitles(&api, &code)?;
        }
        #[cfg(debug_assertions)]
        "language-test" if project.starts_with("beervolcanotest") => {
            let root = PathBuf::from(args.next().context("config")?);
            api.config = Some(root);
            use std::time::{Duration, Instant};
            let deadline = Instant::now() + Duration::from_secs(75);
            for service in ["radarr", "sonarr", "bazarr"] {
                let route = if service == "bazarr" {
                    "system/languages"
                } else {
                    "language"
                };
                while api.get(service, route).is_err() {
                    ensure!(Instant::now() < deadline, "services not ready");
                    std::thread::sleep(Duration::from_secs(2));
                }
            }
            for name in ["radarr", "sonarr"] {
                for audio in ["English", "French", "French", "Unsupported"] {
                    let (_, fallback) = beer_volcano::languages::audio(&api, name, audio)
                        .with_context(|| format!("{name} audio"))?;
                    ensure!(fallback == (audio == "Unsupported"), "audio fallback");
                }
            }
            for code in ["fr", "fr", "en"] {
                beer_volcano::languages::subtitles(&api, code)?;
            }
        }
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
            if project.starts_with("beervolcanotest") {
                ensure!(
                    queue["rates"]["up"].is_u64() && queue["rates"]["down"].is_u64(),
                    "offline transfer stats"
                );
            }
        }
        "desktop-request" => {
            api.config = Some(PathBuf::from(args.next().context("config")?));
            let msg: Value = serde_json::from_reader(io::stdin().lock().take(65536))?;
            let result = requests::dispatch(&api, &msg)
                .unwrap_or_else(|_| json!({"error":"Check Downloads before retrying."}));
            println!("{result}");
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
    if let Err(_issue) = run() {
        #[cfg(debug_assertions)]
        if env::args().nth(1).as_deref() == Some("language-test") {
            eprintln!("Offline language test: {_issue:#}");
        }
        eprintln!("Beer Volcano could not complete the service check.");
        std::process::exit(1)
    }
}
