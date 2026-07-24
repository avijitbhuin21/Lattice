//! End-to-end CLI tests driving the compiled `lat` binary, including the
//! daemon lifecycle.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn lat(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lat"))
        .current_dir(dir)
        .args(args)
        .env("LAT_AUTHOR", "cli-test")
        .env("LAT_SESSION", "session-cli-test")
        .output()
        .expect("lat binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
fn cli_full_flow() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { work(); }\n").unwrap();

    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init failed: {out}");
    assert!(out.contains("Initialized"));

    let (ok, out) = lat(root, &["status"]);
    assert!(ok, "status failed: {out}");
    assert!(out.contains("clean"), "expected clean status: {out}");

    fs::write(root.join("src/lib.rs"), "fn omega() { work(); }\n").unwrap();
    let (ok, out) = lat(root, &["status"]);
    assert!(ok);
    assert!(out.contains("modified: src/lib.rs"), "status: {out}");
    assert!(out.contains("renamed"), "status should infer rename op: {out}");

    let (ok, out) = lat(root, &["land", "-m", "Rename alpha to omega"]);
    assert!(ok, "land failed: {out}");
    assert!(out.contains("landed"));
    assert!(out.contains("mirror"), "land should export the mirror: {out}");

    let (ok, out) = lat(root, &["log"]);
    assert!(ok);
    assert!(out.contains("Rename alpha to omega"));
    assert!(out.contains("cli-test"), "provenance author in log: {out}");

    let (ok, out) = lat(root, &["log", "--full"]);
    assert!(ok);
    assert!(out.contains("-fn alpha"), "unified diff in full log: {out}");

    let (ok, out) = lat(root, &["why", "omega"]);
    assert!(ok, "why failed: {out}");
    assert!(out.contains("renamed"), "why output: {out}");

    let (ok, out) = lat(root, &["mirror", "--verify"]);
    assert!(ok, "mirror verify failed: {out}");
    assert!(out.contains("byte-identical"), "verify: {out}");
}

/// Full agent-session flow driven through the CLI exactly as two concurrent
/// LLM agents would: parallel workspaces, a typed compose (rename vs body
/// edit), primary-workdir auto-sync, then a true divergence resolved through
/// the first-class resolve flow.
#[test]
fn multi_agent_divergence_session_end_to_end() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn work() -> u32 { 1 }\n\npub fn driver() -> u32 { work() }\n",
    )
    .unwrap();
    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init failed: {out}");

    // Two agents get O(1) workspaces and edit concurrently.
    for name in ["agent-a", "agent-b"] {
        let (ok, out) = lat(root, &["ws", "new", name]);
        assert!(ok, "ws new failed: {out}");
        let (ok, out) = lat(root, &["ws", "open", name]);
        assert!(ok, "ws open failed: {out}");
    }
    let tree = |name: &str| root.join(".lat").join("workspaces").join(name).join("tree");
    // Agent A renames work -> run (updating its caller); agent B edits work's body.
    fs::write(
        tree("agent-a").join("src/lib.rs"),
        "pub fn run() -> u32 { 1 }\n\npub fn driver() -> u32 { run() }\n",
    )
    .unwrap();
    fs::write(
        tree("agent-b").join("src/lib.rs"),
        "pub fn work() -> u32 { 42 }\n\npub fn driver() -> u32 { work() }\n",
    )
    .unwrap();

    let (ok, out) = lat(root, &["ws", "land", "agent-a", "-m", "Rename work to run"]);
    assert!(ok && out.contains("landed"), "agent-a land: {out}");
    let (ok, out) = lat(root, &["ws", "land", "agent-b", "-m", "Set work result to 42"]);
    assert!(ok && out.contains("landed"), "rename+body edit should compose: {out}");
    assert!(out.contains("workdir:"), "primary workdir auto-sync reported: {out}");

    // The primary working dir followed HEAD without a manual checkout.
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(lib.contains("fn run"), "workdir has the rename: {lib}");
    assert!(lib.contains("42"), "workdir has the body edit: {lib}");
    assert!(!lib.contains("work"), "no stale old name in workdir: {lib}");

    // Round 2: a true semantic conflict on the same declaration body.
    for name in ["agent-c", "agent-d"] {
        let (ok, out) = lat(root, &["ws", "new", name]);
        assert!(ok, "ws new failed: {out}");
        let (ok, out) = lat(root, &["ws", "open", name]);
        assert!(ok, "ws open failed: {out}");
    }
    fs::write(
        tree("agent-c").join("src/lib.rs"),
        "pub fn run() -> u32 { 100 }\n\npub fn driver() -> u32 { run() }\n",
    )
    .unwrap();
    fs::write(
        tree("agent-d").join("src/lib.rs"),
        "pub fn run() -> u32 { 200 }\n\npub fn driver() -> u32 { run() }\n",
    )
    .unwrap();

    let (ok, out) = lat(root, &["ws", "land", "agent-c", "-m", "Set run result to 100"]);
    assert!(ok && out.contains("landed"), "agent-c land: {out}");
    let (ok, out) = lat(root, &["ws", "land", "agent-d", "-m", "Set run result to 200"]);
    assert!(ok && out.contains("DIVERGED"), "same-body edits must diverge: {out}");
    let div_id = out
        .lines()
        .find(|l| l.contains("DIVERGED"))
        .and_then(|l| l.rsplit(' ').next())
        .expect("divergence id in output")
        .trim()
        .to_string();

    let (ok, out) = lat(root, &["div", "list"]);
    assert!(ok && out.contains("open"), "divergence listed open: {out}");

    // The resolve flow: materialize conflicts, merge both intents, land.
    let (ok, out) = lat(root, &["resolve", &div_id]);
    assert!(ok, "resolve open failed: {out}");
    let resolve_dir = out
        .lines()
        .find(|l| l.contains("conflicts materialized in "))
        .map(|l| l.trim_start_matches("conflicts materialized in ").trim().to_string())
        .expect("resolve dir in output");
    let intents = fs::read_to_string(Path::new(&resolve_dir).join("INTENTS.txt")).unwrap();
    assert!(intents.contains("Set run result to 100") && intents.contains("Set run result to 200"));
    fs::write(
        Path::new(&resolve_dir).join("src/lib.rs"),
        "pub fn run() -> u32 { 100 + 200 }\n\npub fn driver() -> u32 { run() }\n",
    )
    .unwrap();
    let (ok, out) = lat(root, &["resolve", &div_id, "--done", "-m", "resolve: combine both results"]);
    assert!(ok && out.contains("landed"), "resolution should land: {out}");

    // Workdir followed the resolution; divergence is closed.
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(lib.contains("100 + 200"), "workdir synced to resolution: {lib}");
    let (ok, out) = lat(root, &["div", "list"]);
    assert!(ok && out.contains("resolved"), "divergence marked resolved: {out}");
}

/// `lat mirror --push` exports and pushes the mirror to a remote in one step.
#[test]
fn mirror_push_to_local_remote() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() {}\n").unwrap();
    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init failed: {out}");

    let bare = TempDir::new().unwrap();
    let status = Command::new("git")
        .args(["init", "--bare", "--quiet"])
        .current_dir(bare.path())
        .status()
        .unwrap();
    assert!(status.success(), "git init --bare failed");

    let bare_path = bare.path().to_string_lossy().to_string();
    let (ok, out) = lat(root, &["mirror", "--push", &bare_path]);
    assert!(ok, "mirror push failed: {out}");
    assert!(out.contains("mirror pushed to origin"), "push output: {out}");

    let count = Command::new("git")
        .args(["rev-list", "--count", "HEAD"])
        .current_dir(bare.path())
        .output()
        .unwrap();
    let n: u32 = String::from_utf8_lossy(&count.stdout).trim().parse().unwrap();
    assert!(n >= 1, "remote received the mirrored commit(s), got {n}");

    // Idempotent: pushing again with the stored remote succeeds.
    let (ok, out) = lat(root, &["mirror", "--push"]);
    assert!(ok, "second push failed: {out}");
}

/// Run `lat` without capturing pipes: a detached daemon inherits pipe
/// handles on Windows, which would deadlock `Command::output`.
fn lat_nocapture(dir: &Path, args: &[&str]) -> bool {
    Command::new(env!("CARGO_BIN_EXE_lat"))
        .current_dir(dir)
        .args(args)
        .env("LAT_AUTHOR", "cli-test")
        .env("LAT_SESSION", "session-cli-test")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("lat binary runs")
        .success()
}

#[test]
fn cli_phase2_workspace_and_tx_flow() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { a(); }\n\nfn beta() { b(); }\n").unwrap();
    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init: {out}");

    // Workspace flow: create -> open -> edit -> status -> land (structural merge).
    let (ok, out) = lat(root, &["ws", "new", "feat"]);
    assert!(ok, "ws new: {out}");
    let (ok, out) = lat(root, &["ws", "open", "feat"]);
    assert!(ok, "ws open: {out}");
    let ws_tree = root.join(".lat/workspaces/feat/tree");
    fs::write(ws_tree.join("src/lib.rs"), "fn alpha() { a(); }\n\nfn beta() { b_ws(); }\n").unwrap();
    let (ok, out) = lat(root, &["ws", "status", "feat"]);
    assert!(ok && out.contains("changed: src/lib.rs"), "ws status: {out}");

    // Main advances concurrently on the other function.
    fs::write(root.join("src/lib.rs"), "fn alpha() { a_main(); }\n\nfn beta() { b(); }\n").unwrap();
    let (ok, out) = lat(root, &["land", "-m", "Main edits alpha"]);
    assert!(ok, "land: {out}");

    let (ok, out) = lat(root, &["ws", "land", "feat", "-m", "WS edits beta"]);
    assert!(ok && out.contains("landed"), "ws land should merge structurally: {out}");
    assert!(root.join(".lat/mirror/src/lib.rs").is_file());

    // Divergence flow via conflicting edit.
    let (ok, out) = lat(root, &["ws", "new", "conflict"]);
    assert!(ok, "{out}");
    lat(root, &["ws", "open", "conflict"]);
    let ws2 = root.join(".lat/workspaces/conflict/tree");
    fs::write(ws2.join("src/lib.rs"), "fn alpha() { a_ws2(); }\n\nfn beta() { b_ws(); }\n").unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { a_main2(); }\n\nfn beta() { b_ws(); }\n").unwrap();
    let (ok, out) = lat(root, &["land", "-m", "Main edits alpha again"]);
    assert!(ok, "{out}");
    let (ok, out) = lat(root, &["ws", "land", "conflict", "-m", "WS2 edits alpha"]);
    assert!(ok && out.contains("DIVERGED"), "expected divergence: {out}");
    let (ok, out) = lat(root, &["div", "list"]);
    assert!(ok && out.contains("open"), "div list: {out}");

    // Tx flow: begin, edit, abort restores.
    let (ok, out) = lat(root, &["tx", "begin"]);
    assert!(ok, "{out}");
    fs::write(root.join("src/lib.rs"), "garbage").unwrap();
    let (ok, out) = lat(root, &["tx", "abort"]);
    assert!(ok && out.contains("restored"), "tx abort: {out}");
    assert!(fs::read_to_string(root.join("src/lib.rs")).unwrap().contains("a_main2"));

    // Command capture.
    let (ok, out) = lat(root, &["run", "--", "echo", "captured>", "notes.txt"]);
    assert!(ok && out.contains("lower-confidence"), "run: {out}");
}

#[test]
fn daemon_lifecycle() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::write(root.join("a.txt"), "hello\n").unwrap();
    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init failed: {out}");

    let ok = lat_nocapture(root, &["daemon", "start"]);
    assert!(ok, "daemon start failed");

    let state: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join(".lat/daemon.json")).unwrap()).unwrap();
    let port = state["port"].as_u64().unwrap() as u16;
    let ask = |payload: &str| -> serde_json::Value {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(payload.as_bytes()).unwrap();
        stream.write_all(b"\n").unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        serde_json::from_str(line.trim()).unwrap()
    };
    let reply = ask("{\"cmd\":\"log\"}");
    assert_eq!(reply["ok"], true, "daemon log reply: {reply}");
    assert!(!reply["changes"].as_array().unwrap().is_empty());

    // Presence signals (§4.9): set, then observe.
    let reply = ask("{\"cmd\":\"presence-set\",\"agent\":\"agent-b\",\"action\":\"editing\",\"paths\":[\"a.txt\"],\"ttl_secs\":60}");
    assert_eq!(reply["ok"], true, "presence-set: {reply}");
    let reply = ask("{\"cmd\":\"presence\"}");
    let list = reply["presence"].as_array().unwrap();
    assert_eq!(list.len(), 1, "presence: {reply}");
    assert_eq!(list[0]["agent"], "agent-b");

    // Event backlog through the daemon (init landed at least one change).
    let reply = ask("{\"cmd\":\"events\",\"filter\":{\"kind\":\"land\"}}");
    assert_eq!(reply["ok"], true);
    assert!(!reply["events"].as_array().unwrap().is_empty(), "land events: {reply}");

    // Filtered push subscription: connect, then observe streamed backlog.
    let mut sub = TcpStream::connect(("127.0.0.1", port)).unwrap();
    sub.write_all(b"{\"cmd\":\"subscribe\",\"filter\":{\"kind\":\"land\"}}\n").unwrap();
    sub.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    let mut sub_reader = BufReader::new(sub);
    let mut header = String::new();
    sub_reader.read_line(&mut header).unwrap();
    assert!(header.contains("streaming"), "subscribe header: {header}");
    let mut first_event = String::new();
    sub_reader.read_line(&mut first_event).unwrap();
    let event: serde_json::Value = serde_json::from_str(first_event.trim()).unwrap();
    assert_eq!(event["kind"], "land", "pushed event: {event}");

    let (ok, out) = lat(root, &["daemon", "status"]);
    assert!(ok);
    assert!(out.contains("running"), "daemon status: {out}");

    let (ok, out) = lat(root, &["daemon", "stop"]);
    assert!(ok, "daemon stop failed: {out}");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let (ok, out) = lat(root, &["daemon", "status"]);
    assert!(ok);
    assert!(out.contains("not running"), "after stop: {out}");
}
fn http_get(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to lat serve");
    write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = String::new();
    use std::io::Read;
    stream.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn serve_renders_the_human_view() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() {}\n").unwrap();
    let (ok, out) = lat(root, &["init"]);
    assert!(ok, "init failed: {out}");
    let (ok, out) = lat(root, &["know", "set", "greet", "we always greet politely"]);
    assert!(ok, "know set failed: {out}");

    let port = 47000 + (std::process::id() % 1000) as u16;
    let mut child = Command::new(env!("CARGO_BIN_EXE_lat"))
        .current_dir(root)
        .args(["serve", "--port", &port.to_string()])
        .env("LAT_AUTHOR", "cli-test")
        .spawn()
        .expect("serve spawns");

    let mut up = false;
    for _ in 0..50 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            up = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let result = std::panic::catch_unwind(|| {
        assert!(up, "lat serve never came up on {port}");
        let index = http_get(port, "/");
        assert!(index.contains("200 OK"), "index: {index}");
        assert!(index.contains("Lattice"), "html shell served");

        let changes = http_get(port, "/api/changes");
        assert!(changes.contains("Initial snapshot"), "changes list: {changes}");
        assert!(changes.contains("cli-test"), "provenance in list: {changes}");

        let body = changes.split("\r\n\r\n").nth(1).unwrap_or("");
        let json_start = body.find('[').unwrap();
        let parsed: serde_json::Value = serde_json::from_str(body[json_start..].trim()).unwrap();
        let id = parsed[0]["id"].as_str().unwrap().to_string();

        let detail = http_get(port, &format!("/api/change/{id}"));
        assert!(detail.contains("unified_diff"), "change detail carries diff: {detail}");

        let knowledge = http_get(port, "/api/knowledge");
        assert!(knowledge.contains("we always greet politely"), "knowledge: {knowledge}");

        let cst = http_get(port, &format!("/api/cst?change={id}&path=src/lib.rs"));
        assert!(cst.contains("\"type\":\"cst\""), "stored CST exported: {cst}");
        assert!(cst.contains("fn"), "cst carries tokens: {cst}");

        let trust = http_get(port, "/api/trust");
        assert!(trust.contains("cli-test"), "trust records: {trust}");
    });
    child.kill().ok();
    child.wait().ok();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}
#[test]
fn phase6_cli_surface() {
    // fed + ws tiers + atomic wired end to end through the binary.
    let dir_a = TempDir::new().unwrap();
    fs::create_dir_all(dir_a.path().join("src")).unwrap();
    fs::write(dir_a.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    let (ok, out) = lat(dir_a.path(), &["init"]);
    assert!(ok, "init A: {out}");

    let (ok, out) = lat(dir_a.path(), &["ws", "tiers"]);
    assert!(ok, "ws tiers: {out}");
    assert!(out.contains("tier3_sparse_copy"), "ladder report: {out}");
    assert!(out.contains("selected"), "ladder selection: {out}");

    // Clone A -> B, advance B, pull through a review boundary.
    let dir_b = TempDir::new().unwrap();
    copy_tree(dir_a.path(), dir_b.path());
    fs::write(dir_b.path().join("src/extra.rs"), "fn b() {}\n").unwrap();
    let (ok, out) = lat(dir_b.path(), &["land", "-m", "B adds extra"]);
    assert!(ok, "land B: {out}");

    let b_path = dir_b.path().to_string_lossy().into_owned();
    let (ok, out) = lat(dir_a.path(), &["fed", "add", "b", &b_path, "--boundary", "review"]);
    assert!(ok, "fed add: {out}");
    let (ok, out) = lat(dir_a.path(), &["fed", "list"]);
    assert!(ok && out.contains("Review"), "fed list shows boundary: {out}");
    let (ok, out) = lat(dir_a.path(), &["fed", "pull", "b"]);
    assert!(ok, "fed pull: {out}");
    assert!(out.contains("parked as proposal"), "review boundary parks: {out}");
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry.unwrap();
        let rel = entry.path().strip_prefix(from).unwrap();
        let target = to.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).unwrap();
        } else {
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}