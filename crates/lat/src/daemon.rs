//! Local daemon: serves repo queries over localhost TCP as JSON lines.
//! Requests: {"cmd": "ping" | "status" | "log" | "why" | "shutdown", ...}.

use anyhow::{bail, Context, Result};
use lattice_core::repo::{describe_op, Repo};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn state_path(root: &Path) -> std::path::PathBuf {
    root.join(".lat").join("daemon.json")
}

/// Run the daemon in the foreground until a shutdown request arrives.
pub fn run(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::fs::write(
        state_path(&repo.root),
        serde_json::to_vec(&json!({"port": port, "pid": std::process::id()}))?,
    )?;
    println!("lat daemon listening on 127.0.0.1:{port}");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        match handle(&repo, stream) {
            Ok(shutdown) if shutdown => break,
            Ok(_) => {}
            Err(e) => eprintln!("daemon: request failed: {e}"),
        }
    }
    std::fs::remove_file(state_path(&repo.root)).ok();
    println!("lat daemon stopped");
    Ok(())
}

fn handle(repo: &Repo, stream: TcpStream) -> Result<bool> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let request: Value = serde_json::from_str(line.trim()).unwrap_or(json!({}));
    let cmd = request["cmd"].as_str().unwrap_or("");
    let (response, shutdown) = match cmd {
        "ping" => (json!({"ok": true, "service": "lat-daemon"}), false),
        "shutdown" => (json!({"ok": true, "stopping": true}), true),
        "status" => {
            let report = repo.status()?;
            (
                json!({
                    "ok": true,
                    "added": report.added,
                    "modified": report.modified,
                    "deleted": report.deleted,
                    "ops": report.inferred_ops.iter().map(describe_op).collect::<Vec<_>>(),
                }),
                false,
            )
        }
        "log" => {
            let mut entries = Vec::new();
            for id in repo.log_ids()?.into_iter().rev() {
                let change = repo.get_change(&id)?;
                entries.push(json!({
                    "id": id.0,
                    "goal": change.intent.goal,
                    "author": change.provenance.author,
                    "runtime": change.provenance.runtime,
                    "when_unix": change.provenance.when_unix,
                }));
            }
            (json!({"ok": true, "changes": entries}), false)
        }
        "why" => {
            let symbol = request["symbol"].as_str().unwrap_or("");
            match repo.why(symbol) {
                Ok(hits) => (
                    json!({
                        "ok": true,
                        "changes": hits.iter().map(|(id, change, touches)| json!({
                            "id": id.0,
                            "goal": change.intent.goal,
                            "touches": touches,
                        })).collect::<Vec<_>>(),
                    }),
                    false,
                ),
                Err(e) => (json!({"ok": false, "error": e.to_string()}), false),
            }
        }
        other => (json!({"ok": false, "error": format!("unknown cmd: {other}")}), false),
    };
    let mut stream = stream;
    stream.write_all(serde_json::to_string(&response)?.as_bytes())?;
    stream.write_all(b"\n")?;
    Ok(shutdown)
}

fn read_state(root: &Path) -> Result<(u16, u32)> {
    let bytes = std::fs::read(state_path(root)).context("daemon is not running (no state file)")?;
    let value: Value = serde_json::from_slice(&bytes)?;
    Ok((
        value["port"].as_u64().unwrap_or(0) as u16,
        value["pid"].as_u64().unwrap_or(0) as u32,
    ))
}

/// Send one JSON request to the running daemon and return its reply.
pub fn request(root: &Path, payload: Value) -> Result<Value> {
    let (port, _) = read_state(root)?;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).context("daemon not reachable")?;
    stream.write_all(serde_json::to_string(&payload)?.as_bytes())?;
    stream.write_all(b"\n")?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(serde_json::from_str(line.trim())?)
}

/// Spawn the daemon as a detached background process.
pub fn start(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    if let Ok(reply) = request(&repo.root, json!({"cmd": "ping"})) {
        if reply["ok"].as_bool() == Some(true) {
            bail!("daemon already running");
        }
    }
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["daemon", "run"])
        .current_dir(&repo.root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .stdin(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn()?;
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Ok(reply) = request(&repo.root, json!({"cmd": "ping"})) {
            if reply["ok"].as_bool() == Some(true) {
                println!("daemon started");
                return Ok(());
            }
        }
    }
    bail!("daemon did not come up within 5s")
}

/// Report daemon liveness.
pub fn status(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    match request(&repo.root, json!({"cmd": "ping"})) {
        Ok(reply) if reply["ok"].as_bool() == Some(true) => {
            let (port, pid) = read_state(&repo.root)?;
            println!("daemon running (pid {pid}, port {port})");
        }
        _ => println!("daemon not running"),
    }
    Ok(())
}

/// Ask the daemon to shut down.
pub fn stop(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    let reply = request(&repo.root, json!({"cmd": "shutdown"}))?;
    if reply["stopping"].as_bool() == Some(true) {
        std::fs::remove_file(state_path(&repo.root)).ok();
        println!("daemon stopping");
        Ok(())
    } else {
        bail!("unexpected reply: {reply}")
    }
}
