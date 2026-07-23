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

/// Shared presence table: agent -> (action, paths, expires_unix).
type Presence = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, (String, Vec<String>, u64)>>>;

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Run the daemon in the foreground until a shutdown request arrives.
/// One thread per connection: subscribers hold their connection open and
/// receive pushed events (no client polling).
pub fn run(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    let root = repo.root.clone();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::fs::write(
        state_path(&root),
        serde_json::to_vec(&json!({"port": port, "pid": std::process::id()}))?,
    )?;
    println!("lat daemon listening on 127.0.0.1:{port}");
    let presence: Presence = Default::default();
    let shutdown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for stream in listener.incoming() {
        if shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let root = root.clone();
        let presence = presence.clone();
        let shutdown_t = shutdown.clone();
        std::thread::spawn(move || {
            let Ok(repo) = Repo::open(&root) else { return };
            match handle(&repo, stream, &presence, &shutdown_t) {
                Ok(_) => {}
                Err(e) => eprintln!("daemon: request failed: {e}"),
            }
        });
        if shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
    }
    std::fs::remove_file(state_path(&root)).ok();
    println!("lat daemon stopped");
    Ok(())
}

fn handle(
    repo: &Repo,
    stream: TcpStream,
    presence: &Presence,
    shutdown: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<bool> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let request: Value = serde_json::from_str(line.trim()).unwrap_or(json!({}));
    let cmd = request["cmd"].as_str().unwrap_or("");
    if cmd == "subscribe" {
        handle_subscribe(repo, stream, &request, shutdown)?;
        return Ok(false);
    }
    let (response, is_shutdown) = match cmd {
        "ping" => (json!({"ok": true, "service": "lat-daemon"}), false),
        "shutdown" => (json!({"ok": true, "stopping": true}), true),
        "events" => {
            let filter: lattice_core::events::EventFilter =
                serde_json::from_value(request["filter"].clone()).unwrap_or_default();
            let events = lattice_core::events::read_events(repo, Some(&filter))?;
            (json!({"ok": true, "events": events}), false)
        }
        "presence-set" => {
            // §4.9: a signal, not a lock — expires on its own.
            let agent = request["agent"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| std::env::var("LAT_SESSION").unwrap_or_else(|_| "-".into()));
            let action = request["action"].as_str().unwrap_or("working").to_string();
            let paths: Vec<String> = request["paths"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let ttl = request["ttl_secs"].as_u64().unwrap_or(300);
            presence
                .lock()
                .unwrap()
                .insert(agent.clone(), (action, paths, now_unix() + ttl));
            (json!({"ok": true, "agent": agent}), false)
        }
        "presence" => {
            let mut table = presence.lock().unwrap();
            let now = now_unix();
            table.retain(|_, (_, _, expires)| *expires > now);
            let list: Vec<Value> = table
                .iter()
                .map(|(agent, (action, paths, expires))| {
                    json!({"agent": agent, "action": action, "paths": paths, "expires_unix": expires})
                })
                .collect();
            (json!({"ok": true, "presence": list}), false)
        }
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
    if is_shutdown {
        shutdown.store(true, std::sync::atomic::Ordering::SeqCst);
        // Unblock the accept loop with a dummy connection.
        if let Ok((port, _)) = read_state(&repo.root) {
            TcpStream::connect(("127.0.0.1", port)).ok();
        }
    }
    Ok(is_shutdown)
}

fn handle_subscribe(
    repo: &Repo,
    mut stream: TcpStream,
    request: &Value,
    shutdown: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<()> {
    let filter: lattice_core::events::EventFilter =
        serde_json::from_value(request["filter"].clone()).unwrap_or_default();
    let mut last_seq = request["filter"]["since_seq"].as_u64().unwrap_or(0);
    // Push the matching backlog first, then stream new events as they land.
    stream.write_all(b"{\"ok\": true, \"streaming\": true}\n")?;
    loop {
        if shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        let events = lattice_core::events::read_events(repo, Some(&filter))?;
        for event in &events {
            if event.seq <= last_seq {
                continue;
            }
            last_seq = event.seq;
            if stream
                .write_all(format!("{}\n", serde_json::to_string(event)?).as_bytes())
                .is_err()
            {
                return Ok(()); // client went away
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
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
