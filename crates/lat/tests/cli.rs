//! End-to-end CLI tests driving the compiled `lat` binary, including the
//! daemon lifecycle.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn lat_code(dir: &Path, args: &[&str]) -> (i32, String) {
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
    (out.status.code().expect("lat exited normally"), text)
}

fn lat(dir: &Path, args: &[&str]) -> (bool, String) {
    let (code, text) = lat_code(dir, args);
    (code == 0, text)
}

#[test]
fn json_output_is_a_versioned_schema() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { work(); }\n").unwrap();

    let parse = |args: &[&str]| -> (i32, serde_json::Value) {
        let (code, text) = lat_code(root, args);
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with('{'))
            .unwrap_or_else(|| panic!("no json line in output of {args:?}: {text}"));
        (code, serde_json::from_str(line).expect("json parses"))
    };

    let (code, v) = parse(&["--json", "init"]);
    assert_eq!(code, 0, "init: {v}");
    assert_eq!(v["schema"], 1, "envelope carries the schema version: {v}");
    assert_eq!(v["command"], "init");
    assert_eq!(v["ok"], true);
    assert!(v["change_id"].as_str().is_some_and(|s| s.len() > 12), "full change id: {v}");

    let (_, v) = parse(&["--json", "status"]);
    assert_eq!(v["command"], "status");
    assert_eq!(v["clean"], true, "status: {v}");

    fs::write(root.join("src/lib.rs"), "fn omega() { work(); }\n").unwrap();
    let (_, v) = parse(&["--json", "status"]);
    assert_eq!(v["clean"], false);
    assert_eq!(v["modified"][0], "src/lib.rs", "status: {v}");
    assert!(!v["ops"].as_array().unwrap().is_empty(), "typed ops present: {v}");

    let (code, v) = parse(&["--json", "land", "-m", "Rename alpha to omega"]);
    assert_eq!(code, 0);
    assert_eq!(v["outcome"], "landed", "land: {v}");
    let landed = v["change_id"].as_str().unwrap().to_string();

    let (_, v) = parse(&["--json", "log"]);
    assert_eq!(v["changes"][0]["change_id"], landed.as_str(), "log: {v}");
    assert_eq!(v["changes"][0]["goal"], "Rename alpha to omega");
    assert_eq!(v["changes"][0]["author"], "cli-test");

    let (_, v) = parse(&["--json", "why", "omega"]);
    assert_eq!(v["symbol"], "omega");
    assert!(!v["changes"].as_array().unwrap().is_empty(), "why: {v}");

    let (_, v) = parse(&["--json", "ws", "new", "agent-a"]);
    assert_eq!(v["command"], "ws new", "nested command path: {v}");
    let (_, v) = parse(&["--json", "ws", "open", "agent-a"]);
    assert!(v["materialized"].as_u64().unwrap() > 0, "ws open: {v}");
    let tree = v["tree_dir"].as_str().unwrap().to_string();

    fs::write(Path::new(&tree).join("src/lib.rs"), "fn omega() { work(); more(); }\n").unwrap();
    let (_, v) = parse(&["--json", "ws", "status", "agent-a"]);
    assert_eq!(v["clean"], false);
    assert_eq!(v["changed"][0], "src/lib.rs", "ws status: {v}");

    let (code, v) = parse(&["--json", "ws", "land", "agent-a", "-m", "Extend omega"]);
    assert_eq!(code, 0, "ws land: {v}");
    assert_eq!(v["outcome"], "landed");
    assert!(v["workdir_skipped"].is_array(), "workdir sync reported: {v}");

    let (_, v) = parse(&["--json", "div", "list"]);
    assert!(v["divergences"].as_array().unwrap().is_empty(), "no divergences yet: {v}");

    let empty = TempDir::new().unwrap();
    let (code, text) = lat_code(empty.path(), &["--json", "status"]);
    assert_eq!(code, 1, "operational error exits 1: {text}");
    let line = text.lines().find(|l| l.trim_start().starts_with('{')).expect("json error");
    let v: serde_json::Value = serde_json::from_str(line).unwrap();
    assert_eq!(v["ok"], false, "errors are reported in the schema too: {v}");
    assert!(v["error"].as_str().is_some_and(|e| !e.is_empty()));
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
    let (code, out) = lat_code(root, &["ws", "land", "agent-d", "-m", "Set run result to 200"]);
    assert!(code == 2 && out.contains("DIVERGED"), "same-body edits must diverge: {code} {out}");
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
    let (code, out) = lat_code(root, &["ws", "land", "conflict", "-m", "WS2 edits alpha"]);
    assert!(code == 2 && out.contains("DIVERGED"), "expected divergence, exit 2: {code} {out}");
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
fn exit_codes_signal_land_outcomes() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { a(); }\n").unwrap();
    let (code, out) = lat_code(root, &["init"]);
    assert_eq!(code, 0, "init: {out}");

    // 0: a clean land.
    fs::write(root.join("src/lib.rs"), "fn alpha() { a_v2(); }\n").unwrap();
    let (code, out) = lat_code(root, &["land", "-m", "Alpha calls a_v2 instead"]);
    assert_eq!(code, 0, "clean land must exit 0: {out}");

    // 1: an operational error (nothing to land).
    let (code, out) = lat_code(root, &["land", "-m", "Nothing changed here at all"]);
    assert_eq!(code, 1, "operational error must exit 1: {out}");

    // 2: divergence.
    let (code, out) = lat_code(root, &["ws", "new", "side"]);
    assert_eq!(code, 0, "ws new: {out}");
    let (code, out) = lat_code(root, &["ws", "open", "side"]);
    assert_eq!(code, 0, "ws open: {out}");
    fs::write(
        root.join(".lat/workspaces/side/tree/src/lib.rs"),
        "fn alpha() { let x = 2; }\n",
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "fn alpha() { let x = 3; }\n").unwrap();
    let (code, out) = lat_code(root, &["land", "-m", "Main sets x to three"]);
    assert_eq!(code, 0, "main land: {out}");
    let (code, out) = lat_code(root, &["ws", "land", "side", "-m", "Workspace sets x to two"]);
    assert_eq!(code, 2, "divergence must exit 2: {out}");

    // 3: gate red — the verifier only runs on the workspace land path.
    fs::write(
        root.join(".lat/config.json"),
        "{\"verifiers\":[{\"name\":\"always-red\",\"cmd\":\"exit 1\",\"inputs\":[\"src/**\"]}]}",
    )
    .unwrap();
    let (code, out) = lat_code(root, &["ws", "new", "red"]);
    assert_eq!(code, 0, "ws new red: {out}");
    let (code, out) = lat_code(root, &["ws", "open", "red"]);
    assert_eq!(code, 0, "ws open red: {out}");
    fs::write(
        root.join(".lat/workspaces/red/tree/src/lib.rs"),
        "fn alpha() { let x = 3; }\n\nfn added() {}\n",
    )
    .unwrap();
    let (code, out) = lat_code(root, &["ws", "land", "red", "-m", "Workspace adds a function"]);
    assert_eq!(code, 3, "gate red must exit 3: {out}");
}

/// Stops the detached daemon even if the test panics first. Without this a
/// failed assertion leaves a `lat` process alive, which on Windows then holds
/// a lock on `target/debug/lat.exe` and makes the *next* `cargo test` fail to
/// link with zero tests run.
struct DaemonGuard {
    root: std::path::PathBuf,
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        lat(&self.root, &["daemon", "stop"]);
    }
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
    let _guard = DaemonGuard { root: root.to_path_buf() };

    let state: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join(".lat/daemon.json")).unwrap()).unwrap();
    let port = state["port"].as_u64().unwrap() as u16;
    let token = fs::read_to_string(root.join(".lat/token")).unwrap().trim().to_string();
    let send = |payload: &str| -> serde_json::Value {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(payload.as_bytes()).unwrap();
        stream.write_all(b"\n").unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        serde_json::from_str(line.trim()).unwrap()
    };
    let ask = |payload: &str| -> serde_json::Value {
        let mut value: serde_json::Value = serde_json::from_str(payload).unwrap();
        value["token"] = serde_json::Value::String(token.clone());
        send(&value.to_string())
    };

    // A caller that cannot read .lat/token gets nothing, port or no port.
    let reply = send("{\"cmd\":\"log\"}");
    assert_eq!(reply["ok"], false, "tokenless request must be refused: {reply}");
    assert!(
        reply["error"].as_str().unwrap_or_default().contains("unauthorized"),
        "tokenless request: {reply}"
    );
    let reply = send("{\"cmd\":\"log\",\"token\":\"wrong\"}");
    assert_eq!(reply["ok"], false, "wrong token must be refused: {reply}");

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
    sub.write_all(
        format!("{{\"cmd\":\"subscribe\",\"token\":\"{token}\",\"filter\":{{\"kind\":\"land\"}}}}\n")
            .as_bytes(),
    )
    .unwrap();
    sub.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    let mut sub_reader = BufReader::new(sub);
    let mut header = String::new();
    sub_reader.read_line(&mut header).unwrap();
    assert!(header.contains("streaming"), "subscribe header: {header}");
    let mut first_event = String::new();
    sub_reader.read_line(&mut first_event).unwrap();
    let event: serde_json::Value = serde_json::from_str(first_event.trim()).unwrap();
    assert_eq!(event["kind"], "land", "pushed event: {event}");

    // Real push: subscribe past the backlog, land from another process, and
    // require the event well inside the watcher's liveness backstop.
    let last_seq = ask("{\"cmd\":\"events\",\"filter\":{}}")["events"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["seq"]
        .as_u64()
        .unwrap();
    let mut push = TcpStream::connect(("127.0.0.1", port)).unwrap();
    push.write_all(
        format!(
            "{{\"cmd\":\"subscribe\",\"token\":\"{token}\",\"filter\":{{\"kind\":\"land\",\"since_seq\":{last_seq}}}}}\n"
        )
        .as_bytes(),
    )
    .unwrap();
    push.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    let mut push_reader = BufReader::new(push);
    let mut push_header = String::new();
    push_reader.read_line(&mut push_header).unwrap();
    assert!(push_header.contains("streaming"), "subscribe header: {push_header}");

    fs::write(root.join("b.txt"), "pushed\n").unwrap();
    let (ok, out) = lat(root, &["land", "-m", "Add b.txt while a subscriber waits"]);
    assert!(ok, "land during subscription: {out}");
    let mut pushed = String::new();
    push_reader
        .read_line(&mut pushed)
        .expect("a landed event must be pushed, not waited out");
    let event: serde_json::Value = serde_json::from_str(pushed.trim()).unwrap();
    assert_eq!(event["kind"], "land", "pushed event: {event}");
    assert!(event["seq"].as_u64().unwrap() > last_seq, "pushed event is new: {event}");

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
    http_request(port, path, "localhost", None)
}

fn http_request(port: u16, path: &str, host: &str, token: Option<&str>) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to lat serve");
    let auth = token.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\n{auth}Connection: close\r\n\r\n"
    )
    .unwrap();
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
        let token = fs::read_to_string(root.join(".lat/token")).unwrap().trim().to_string();
        let api = |path: &str| http_request(port, path, "localhost", Some(&token));
        let index = http_get(port, "/");
        assert!(index.contains("200 OK"), "index: {index}");
        assert!(index.contains("Lattice"), "html shell served");

        // A page on another origin cannot reach the API, tokenless callers
        // cannot either.
        let rebound = http_request(port, "/api/changes", "evil.example.com", Some(&token));
        assert!(rebound.contains("403"), "non-local Host must be refused: {rebound}");
        let untokened = http_request(port, "/api/changes", "localhost", None);
        assert!(untokened.contains("401"), "tokenless API call must be refused: {untokened}");

        let changes = api("/api/changes");
        assert!(changes.contains("Initial snapshot"), "changes list: {changes}");
        assert!(changes.contains("cli-test"), "provenance in list: {changes}");

        let body = changes.split("\r\n\r\n").nth(1).unwrap_or("");
        let json_start = body.find('[').unwrap();
        let parsed: serde_json::Value = serde_json::from_str(body[json_start..].trim()).unwrap();
        let id = parsed[0]["id"].as_str().unwrap().to_string();

        let detail = api(&format!("/api/change/{id}"));
        assert!(detail.contains("unified_diff"), "change detail carries diff: {detail}");

        let knowledge = api("/api/knowledge");
        assert!(knowledge.contains("we always greet politely"), "knowledge: {knowledge}");

        // The query-string form is what the launch URL uses.
        let via_query = http_request(
            port,
            &format!("/api/cst?change={id}&path=src/lib.rs&token={token}"),
            "localhost",
            None,
        );
        assert!(via_query.contains("\"type\":\"cst\""), "stored CST exported: {via_query}");
        assert!(via_query.contains("fn"), "cst carries tokens: {via_query}");

        let trust = api("/api/trust");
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