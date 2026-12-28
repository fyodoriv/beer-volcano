#[path = "tools/agent.rs"]
mod agent;
#[path = "tools/package.rs"]
mod package;
#[path = "tools/update.rs"]
mod update;
use anyhow::{Result, bail, ensure};
use std::{env, path::Path};
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("check") {
        "verify" if args.len() == 5 => {
            update::verify(Path::new(&args[1]), &args[2], Path::new(&args[3]), &args[4])
        }
        "icons" if args.len() == 2 => package::icons(Path::new(&args[1])),
        "pins" => {
            println!("{}", package::pins()?);
            Ok(())
        }
        "package" => package::package(),
        mode @ ("setup" | "check" | "open") => {
            let human = args.get(1).is_some_and(|v| v == "--human");
            ensure!(
                args.len() <= 1 || (args.len() == 2 && human),
                "invalid arguments"
            );
            let mac = agent::Mac {
                home: env::var("HOME")?.into(),
                system: "/Applications".into(),
                root: env::current_dir()?,
            };
            let answer = mac.guide(mode, agent::execute);
            let failed = answer.is_err();
            let reply = answer.unwrap_or_else(|err| {
                let next = if err.is::<std::io::Error>()
                    || err.is::<serde_json::Error>()
                    || err.is::<plist::Error>()
                    || err.to_string() == "command failed"
                {
                    "Check the app signature, Docker Desktop and menu status. See INSTALL.md."
                        .into()
                } else {
                    err.to_string()
                };
                serde_json::json!({"state":"blocked","next":next})
            });
            if human {
                if let Some(note) = reply["preserved"].as_str() {
                    println!("{note}")
                }
                println!("{}", reply["next"].as_str().unwrap());
            } else {
                println!("{reply}")
            }
            if failed {
                std::process::exit(1)
            }
            Ok(())
        }
        _ => bail!("invalid command"),
    }
}
fn main() {
    unsafe { libc::umask(0o077) };
    if let Err(e) = run() {
        eprintln!("Beer Volcano: {e}");
        std::process::exit(1)
    }
}
