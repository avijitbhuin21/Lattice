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
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(b"{\"cmd\":\"log\"}\n").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    let reply: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(reply["ok"], true, "daemon log reply: {reply}");
    assert!(!reply["changes"].as_array().unwrap().is_empty());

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
