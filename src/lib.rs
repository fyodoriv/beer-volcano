use anyhow::{Result, bail, ensure};
use serde_json::Value;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

pub mod languages;
pub mod requests;
pub mod setup;

/// Lowercase SHA-256 in the same format as sha256sum.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;

    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
    }
    hex
}

pub trait Api: Sync {
    fn call(&self, service: &str, route: &str, method: &str, data: Option<&Value>)
    -> Result<Value>;
    fn get(&self, service: &str, route: &str) -> Result<Value> {
        self.call(service, route, "GET", None)
    }
    fn write(&self, service: &str, route: &str, method: &str, data: &Value) -> Result<Value> {
        self.call(service, route, method, Some(data))
    }
}

// Do not inherit terminal input or expose service errors, keys or replies in diagnostics.
pub fn pipe(command: &mut Command, input: &[u8], seconds: u64) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW for background Docker checks.
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut writer = child.stdin.take().unwrap();
    let reader = child.stdout.take().unwrap();
    thread::scope(|scope| {
        let sent = scope.spawn(move || writer.write_all(input));
        let read = scope.spawn(move || {
            let mut data = Vec::new();
            reader.take(32 * 1024 * 1024 + 1).read_to_end(&mut data)?;
            ensure!(data.len() <= 32 * 1024 * 1024, "reply too large");
            Ok(data)
        });
        let Some(status) = child.wait_timeout(Duration::from_secs(seconds))? else {
            let _ = child.kill();
            let _ = child.wait();
            bail!("operation timed out")
        };
        ensure!(status.success(), "command failed");
        sent.join().unwrap()?;
        read.join().unwrap()
    })
}
