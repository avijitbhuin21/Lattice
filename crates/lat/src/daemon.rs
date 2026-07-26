//! Local daemon: serves repo queries over localhost TCP as JSON lines.
//! Requests: {"cmd": "ping" | "status" | "log" | "why" | "shutdown", ...}.

use anyhow::{bail, Context, Result};
use lattice_core::repo::{describe_op, Repo};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn state_path(root: &Path) -> std::path::PathBuf {
    root.join(".lat").join("daemon.json")
}

/// Shared presence table: agent -> (action, paths, expires_unix).
type Presence = std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, (String, Vec<String>, u64)>>>;

/// Wakeup shared by the event-log watcher and every subscriber thread: the
/// daemon sleeps until the log actually changes instead of re-reading it on a
/// timer. Events are appended by other processes, so the trigger has to come
/// from the filesystem rather than from an in-process channel.
#[derive(Default)]
struct EventSignal {
    generation: std::sync::Mutex<u64>,
    changed: std::sync::Condvar,
}

impl EventSignal {
    fn bump(&self) {
        *self.generation.lock().unwrap() += 1;
        self.changed.notify_all();
    }

    fn now(&self) -> u64 {
        *self.generation.lock().unwrap()
    }

    /// Block until the log changes or `timeout` elapses. The timeout is a
    /// liveness backstop (missed watcher event, shutdown), not a poll.
    fn wait(&self, seen: u64, timeout: std::time::Duration) -> u64 {
        let guard = self.generation.lock().unwrap();
        if *guard != seen {
            return *guard;
        }
        let (guard, _) = self.changed.wait_timeout(guard, timeout).unwrap();
        *guard
    }
}

/// Watch `.lat` for event-log appends; the returned watcher must stay alive.
fn watch_events(
    lat_dir: &Path,
    signal: std::sync::Arc<EventSignal>,
) -> Result<notify::RecommendedWatcher> {
    use notify::Watcher;
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            if event
                .paths
                .iter()
                .any(|p| p.file_name().is_some_and(|n| n == "events.jsonl"))
            {
                signal.bump();
            }
        }
    })?;
    watcher.watch(lat_dir, notify::RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Largest request line accepted before authentication. The pre-auth read
/// happens before any token check, so without a cap a local process can stream
/// bytes with no newline until the daemon exhausts memory (SEC-4).
const MAX_REQUEST_BYTES: u64 = 64 * 1024;

/// How long an unauthenticated peer may hold a connection without completing
/// a request. Without this a connection that opens and sends nothing pins a
/// worker thread forever (SEC-5).
const PRE_AUTH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Concurrent connection ceiling. One OS thread per connection with no bound
/// is a pre-auth thread-exhaustion sink (SEC-5).
const MAX_CONNECTIONS: usize = 128;

/// Decrements the live-connection count when a handler thread ends, however
/// it ends.
struct ConnectionSlot(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Run the daemon in the foreground until a shutdown request arrives.
/// One thread per connection: subscribers hold their connection open and
/// receive pushed events (no client polling).
pub fn run(cwd: &Path) -> Result<()> {
    let repo = Repo::open(cwd)?;
    let root = repo.root.clone();
    let token = lattice_core::authtoken::load_or_create(&repo.lat_dir())?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::fs::write(
        state_path(&root),
        serde_json::to_vec(&json!({"port": port, "pid": std::process::id()}))?,
    )?;
    println!("lat daemon listening on 127.0.0.1:{port}");
    let presence: Presence = Default::default();
    let shutdown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let signal: std::sync::Arc<EventSignal> = Default::default();
    let live = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let _watcher = watch_events(&repo.lat_dir(), signal.clone())?;
    for stream in listener.incoming() {
        if shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        // Timeouts are armed before the peer can say anything, so an idle or
        // slow pre-auth client cannot hold the slot indefinitely.
        stream.set_read_timeout(Some(PRE_AUTH_TIMEOUT)).ok();
        stream.set_write_timeout(Some(PRE_AUTH_TIMEOUT)).ok();

        let taken = live.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let slot = ConnectionSlot(live.clone());
        if taken >= MAX_CONNECTIONS {
            let mut stream = stream;
            stream.write_all(b"{\"ok\": false, \"error\": \"server busy\"}\n").ok();
            drop(slot);
            continue;
        }

        let root = root.clone();
        let presence = presence.clone();
        let shutdown_t = shutdown.clone();
        let token = token.clone();
        let signal = signal.clone();
        std::thread::spawn(move || {
            let _slot = slot;
            let Ok(repo) = Repo::open(&root) else { return };
            match handle(&repo, stream, &presence, &shutdown_t, &token, &signal) {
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
    token: &str,
    signal: &std::sync::Arc<EventSignal>,
) -> Result<bool> {
    let mut reader = BufReader::new(stream.try_clone()?).take(MAX_REQUEST_BYTES);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if reader.limit() == 0 && !line.ends_with('\n') {
        let mut stream = stream;
        stream.write_all(b"{\"ok\": false, \"error\": \"request too large\"}\n")?;
        return Ok(false);
    }
    let request: Value = serde_json::from_str(line.trim()).unwrap_or(json!({}));
    if !lattice_core::authtoken::matches(token, request["token"].as_str().unwrap_or("")) {
        let mut stream = stream;
        stream.write_all(b"{\"ok\": false, \"error\": \"unauthorized\"}\n")?;
        return Ok(false);
    }
    // Authenticated: subscribers legitimately hold the connection open for a
    // long time, so the pre-auth read deadline is lifted now that we know who
    // this is.
    stream.set_read_timeout(None).ok();
    stream.set_write_timeout(None).ok();
    let cmd = request["cmd"].as_str().unwrap_or("");
    if cmd == "subscribe" {
        handle_subscribe(repo, stream, &request, shutdown, signal)?;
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
                .unwrap_or_else(|| lattice_core::identity::current().session_label());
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
                    "workdir_drift": report.workdir_drift,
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
        signal.bump();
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
    signal: &std::sync::Arc<EventSignal>,
) -> Result<()> {
    let filter: lattice_core::events::EventFilter =
        serde_json::from_value(request["filter"].clone()).unwrap_or_default();
    let mut last_seq = request["filter"]["since_seq"].as_u64().unwrap_or(0);
    // Push the matching backlog first, then sleep until the log changes.
    stream.write_all(b"{\"ok\": true, \"streaming\": true}\n")?;
    let mut seen = signal.now();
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
        seen = signal.wait(seen, std::time::Duration::from_secs(30));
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

/// Send one JSON request to the running daemon and return its reply. The
/// repository token is attached here, so callers never handle it.
pub fn request(root: &Path, payload: Value) -> Result<Value> {
    let (port, _) = read_state(root)?;
    let token = lattice_core::authtoken::load(&root.join(".lat"))?;
    let mut payload = payload;
    if let Some(map) = payload.as_object_mut() {
        map.insert("token".into(), Value::String(token));
    }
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
