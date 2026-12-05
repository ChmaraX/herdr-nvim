//! A small client for herdr-core's API through `hc connect` (JSON-RPC 2.0,
//! one message per line).
//!
//! The `hc` CLI covers most of what the app host needs, but not two things:
//! a terminal's labels in a listing (`terminal.list`) and the app's layout
//! document (`doc.get`, where spaces and tabs live).

use std::{
    env,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

/// The `hc` binary: `HERDR_NVIM_HC`, else the one beside the app's
/// `herdr-app` (`HERDR_APP_BIN`; the macOS bundle has it there), else `hc`
/// on PATH (which includes `~/.local/bin`, and on Windows the registry's
/// PATH, where the core's installer adds its folder; see `path::augment_path`).
pub(crate) fn hc_bin() -> std::ffi::OsString {
    if let Some(hc) = env::var_os("HERDR_NVIM_HC").filter(|hc| !hc.is_empty()) {
        return hc;
    }
    super::env::app_bin_from_env()
        .map(|app| app.with_file_name(format!("hc{}", env::consts::EXE_SUFFIX)))
        .filter(|hc| hc.is_file())
        .map_or_else(|| "hc".into(), Into::into)
}

/// Whether `hc` runs at all (`hc --version`): checked before an install
/// changes anything, so a missing core CLI stops it with nothing changed.
pub(crate) fn check_hc() -> Result<()> {
    let output = hc()
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("cannot run {}", hc_bin().to_string_lossy()))?;
    if !output.status.success() {
        bail!(
            "{} --version failed: {}",
            hc_bin().to_string_lossy(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// A `hc` command for the CLI paths (`hc read`, `hc send`, `hc events`).
pub(crate) fn hc() -> Command {
    Command::new(hc_bin())
}

/// Line-mode connection: requests and replies are JSON lines.
pub(crate) struct Rpc {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    next_id: u64,
    /// The connection itself failed (not a call the core refused).
    broken: bool,
}

impl Rpc {
    pub(crate) fn connect() -> Result<Self> {
        let mut child = hc()
            .arg("connect")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("cannot run `hc connect`: is herdr-core installed?")?;
        let stdin = child.stdin.take().context("hc connect: no stdin")?;
        let reader = BufReader::new(child.stdout.take().context("hc connect: no stdout")?);
        let mut rpc = Self {
            child,
            stdin,
            reader,
            next_id: 1,
            broken: false,
        };
        rpc.call("hello", json!({}))?;
        Ok(rpc)
    }

    pub(crate) fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let sent = writeln!(self.stdin, "{request}").and_then(|()| self.stdin.flush());
        if let Err(error) = sent {
            self.broken = true;
            return Err(error).with_context(|| format!("{method}: herdr-core is gone"));
        }
        loop {
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    self.broken = true;
                    bail!("{method}: herdr-core closed the connection");
                }
                Ok(_) => {}
            }
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            return reply(method, message);
        }
    }
}

impl Drop for Rpc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn reply(method: &str, message: Value) -> Result<Value> {
    if let Some(error) = message.get("error") {
        let kind = error
            .pointer("/data/kind")
            .and_then(Value::as_str)
            .unwrap_or("error");
        let text = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        bail!("{method} failed: {kind} {text}");
    }
    Ok(message.get("result").cloned().unwrap_or(Value::Null))
}

thread_local! {
    /// This command's connection: one `hc connect` for all its calls (a
    /// toggle makes several). It ends with the process (its stdin closes).
    static CONNECTION: std::cell::RefCell<Option<Rpc>> = const { std::cell::RefCell::new(None) };
}

/// Ends this command's connection now (`hc connect` exits and is waited
/// for), e.g. before the process becomes another program, which would
/// leave it a zombie.
pub(crate) fn disconnect() {
    CONNECTION.with(|slot| drop(slot.borrow_mut().take()));
}

/// One call on this command's connection, made on first use (and again
/// once if the core dropped it).
pub(crate) fn call(method: &str, params: Value) -> Result<Value> {
    CONNECTION.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(rpc) = slot.as_mut() {
            match rpc.call(method, params.clone()) {
                // A call the core refused is its answer; a broken line is
                // made again.
                Err(_) if rpc.broken => *slot = None,
                result => return result,
            }
        }
        let rpc = slot.insert(Rpc::connect()?);
        rpc.call(method, params)
    })
}
