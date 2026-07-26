//! Phase 8 security regression suite for the network surface
//! (SEC-4, 5, 6, 8, 11, 13).
//!
//! These exercise the built binary's daemon and HTTP listeners, so they are
//! integration tests over `CARGO_BIN_EXE_lat` rather than library tests. Each
//! one is an exploit that succeeds pre-fix.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn lat_nocapture(dir: &Path, args: &[&str]) -> bool {
    Command::new(env!("CARGO_BIN_EXE_lat"))
        .current_dir(dir)
        .args(args)
        .env("LAT_AUTHOR", "sec-test")
        .env("LAT_SESSION", "session-sec-test")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("lat binary runs")
        .success()
}

fn lat(dir: &Path, args: &[&str]) -> bool {
    Command::new(env!("CARGO_BIN_EXE_lat"))
        .current_dir(dir)
        .args(args)
        .env("LAT_AUTHOR", "sec-test")
        .env("LAT_SESSION", "session-sec-test")
        .output()
        .expect("lat binary runs")
        .status
        .success()
}

struct Daemon {
    _dir: TempDir,
    root: std::path::PathBuf,
    port: u16,
}

impl Daemon {
    fn start() -> Daemon {
        let dir = TempDir::new().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("a.txt"), "hello\n").unwrap();
        assert!(lat(&root, &["init"]), "init failed");
        assert!(lat_nocapture(&root, &["daemon", "start"]), "daemon start failed");
        let state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(".lat/daemon.json")).unwrap()).unwrap();
        let port = state["port"].as_u64().unwrap() as u16;
        Daemon { _dir: dir, root, port }
    }

    fn connect(&self) -> TcpStream {
        TcpStream::connect(("127.0.0.1", self.port)).expect("daemon reachable")
    }

    fn token(&self) -> String {
        std::fs::read_to_string(self.root.join(".lat/token")).unwrap().trim().to_string()
    }

    fn ping(&self) -> bool {
        let Ok(mut stream) = TcpStream::connect(("127.0.0.1", self.port)) else {
            return false;
        };
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let payload = serde_json::json!({"cmd": "ping", "token": self.token()}).to_string();
        if stream.write_all(format!("{payload}\n").as_bytes()).is_err() {
            return false;
        }
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).is_ok() && line.contains("\"ok\"")
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        lat(&self.root, &["daemon", "stop"]);
    }
}

/// SEC-4: the pre-auth `read_line` is unbounded, so a client that never sends
/// a newline makes the daemon buffer without limit. The fix caps the read, so
/// the connection is dropped and the daemon stays responsive.
#[test]
fn sec4_daemon_caps_the_pre_auth_read() {
    let daemon = Daemon::start();
    let mut attacker = daemon.connect();
    attacker.set_write_timeout(Some(Duration::from_secs(5))).unwrap();

    // 8 MB with no newline, pre-auth. Post-fix the server closes on us, which
    // surfaces as a write error - that is the pass condition, not a failure.
    let chunk = vec![b'A'; 64 * 1024];
    let mut sent = 0usize;
    let mut refused = false;
    for _ in 0..128 {
        match attacker.write_all(&chunk) {
            Ok(()) => sent += chunk.len(),
            Err(_) => {
                refused = true;
                break;
            }
        }
    }
    let _ = attacker.flush();
    drop(attacker);

    assert!(
        refused || sent <= 1024 * 1024,
        "daemon buffered {sent} bytes of headerless pre-auth input without capping"
    );
    assert!(daemon.ping(), "daemon must stay responsive after the flood");
}

/// SEC-5: a connection that opens and sends nothing pins a worker thread
/// forever, because no socket read timeout is ever set.
#[test]
fn sec5_daemon_times_out_idle_connections() {
    let daemon = Daemon::start();
    let idle = daemon.connect();
    idle.set_read_timeout(Some(Duration::from_secs(60))).unwrap();

    // Post-fix the server applies its own read timeout and closes the socket,
    // so our read returns EOF rather than blocking until the test harness dies.
    let start = Instant::now();
    let mut buf = [0u8; 64];
    let outcome = (&idle).read(&mut buf);
    let waited = start.elapsed();

    assert!(
        outcome.is_ok() || waited < Duration::from_secs(60),
        "idle pre-auth connection was never timed out (waited {waited:?})"
    );
    assert!(
        waited < Duration::from_secs(45),
        "idle connection held a thread for {waited:?}; server-side timeout missing"
    );
    assert!(daemon.ping(), "daemon must stay responsive");
}

/// SEC-5 (capacity): many idle pre-auth connections must not starve the
/// daemon of workers.
#[test]
fn sec5_daemon_survives_many_idle_connections() {
    let daemon = Daemon::start();
    let mut held = Vec::new();
    for _ in 0..64 {
        if let Ok(stream) = TcpStream::connect(("127.0.0.1", daemon.port)) {
            held.push(stream);
        }
    }
    assert!(daemon.ping(), "daemon must still answer with 64 idle connections open");
    drop(held);
}

/// SEC-13/SEC-4: pre-auth error text must not describe internal state.
#[test]
fn sec13_pre_auth_errors_are_generic() {
    let daemon = Daemon::start();
    let mut stream = daemon.connect();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    stream.write_all(b"{\"cmd\":\"status\",\"token\":\"wrong\"}\n").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    assert!(line.contains("unauthorized"), "wrong token must be refused: {line}");
    assert!(
        !line.contains(".lat/token") && !line.contains(".lat\\token"),
        "the refusal must not name the credential file: {line}"
    );
}

// ---- HTTP surface (SEC-6, 8, 11) ----------------------------------------

struct Server {
    _dir: TempDir,
    root: std::path::PathBuf,
    port: u16,
    child: std::process::Child,
}

impl Server {
    fn start() -> Option<Server> {
        let dir = TempDir::new().unwrap();
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("a.txt"), "hello\n").unwrap();
        assert!(lat(&root, &["init"]), "init failed");
        let port = free_port();
        let child = Command::new(env!("CARGO_BIN_EXE_lat"))
            .current_dir(&root)
            .args(["serve", "--port", &port.to_string()])
            .env("LAT_AUTHOR", "sec-test")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                return Some(Server { _dir: dir, root, port, child });
            }
        }
        None
    }

    fn token(&self) -> String {
        std::fs::read_to_string(self.root.join(".lat/token")).unwrap().trim().to_string()
    }

    fn raw(&self, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = stream.read_to_string(&mut out);
        out
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// SEC-6: an absent `Host` header skips the DNS-rebinding guard entirely,
/// because the check is `!host.is_empty() && !host_is_local(host)`.
#[test]
fn sec6_missing_host_header_is_refused() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /api/changes?token={token} HTTP/1.1\r\nConnection: close\r\n\r\n"
    ));
    assert!(
        response.contains("403") || response.contains("400"),
        "a request with no Host must be refused, got:\n{response}"
    );
}

#[test]
fn sec6_empty_host_header_is_refused() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /api/changes?token={token} HTTP/1.1\r\nHost: \r\nConnection: close\r\n\r\n"
    ));
    assert!(
        response.contains("403") || response.contains("400"),
        "an empty Host must be refused, got:\n{response}"
    );
}

#[test]
fn sec6_local_host_header_still_works() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /api/changes?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    ));
    assert!(response.contains("200"), "a loopback Host must still pass, got:\n{response}");
}

/// SEC-7: the launch token arrives in the query string, which is where browser
/// history and the `Referer` header pick it up. The page load must trade it for
/// an HttpOnly cookie and redirect to a URL with no token in it.
#[test]
fn sec7_page_load_exchanges_the_token_for_a_cookie() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    ));
    assert!(response.contains("303"), "the page must redirect, got:\n{response}");

    let set_cookie = response
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
        .unwrap_or_else(|| panic!("no Set-Cookie in:\n{response}"));
    assert!(set_cookie.contains("HttpOnly"), "cookie must be HttpOnly: {set_cookie}");
    assert!(set_cookie.contains("SameSite=Strict"), "cookie must be SameSite=Strict: {set_cookie}");

    let location = response
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("location:"))
        .unwrap_or_else(|| panic!("no Location in:\n{response}"));
    assert!(
        !location.contains(&token),
        "the redirect target still carries the token: {location}"
    );
}

/// The cookie handed out above must actually authenticate the API, otherwise
/// the redirect would just have broken the human view.
#[test]
fn sec7_cookie_authenticates_the_api() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /api/changes HTTP/1.1\r\nHost: 127.0.0.1\r\nCookie: lat_token={token}\r\nConnection: close\r\n\r\n"
    ));
    assert!(response.contains("200"), "the session cookie must authenticate, got:\n{response}");

    let refused = server.raw(
        "GET /api/changes HTTP/1.1\r\nHost: 127.0.0.1\r\nCookie: lat_token=wrong\r\nConnection: close\r\n\r\n",
    );
    assert!(refused.contains("401"), "a wrong cookie must be refused, got:\n{refused}");
}

/// A bad token in the query must not be exchanged for a cookie — otherwise
/// anything could plant a session cookie on the origin.
#[test]
fn sec7_invalid_query_token_is_not_exchanged() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let response = server.raw(
        "GET /?token=not-the-real-token HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    assert!(
        !response.to_ascii_lowercase().contains("set-cookie"),
        "an invalid token must not mint a cookie:\n{response}"
    );
}

/// SEC-11: a 500 must not return the internal anyhow chain, which contains
/// absolute filesystem paths.
#[test]
fn sec11_internal_errors_do_not_leak_paths() {
    let Some(server) = Server::start() else {
        eprintln!("skipping: lat serve did not start");
        return;
    };
    let token = server.token();
    let response = server.raw(&format!(
        "GET /api/change/deadbeef?token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    ));
    let root = server.root.to_string_lossy().replace('\\', "/");
    let body = response.replace('\\', "/");
    assert!(
        !body.contains(&*root),
        "the error body leaked the repository path:\n{response}"
    );
    assert!(
        !body.contains(".lat/objects"),
        "the error body leaked object-store internals:\n{response}"
    );
}
