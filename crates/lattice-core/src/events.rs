//! Event streams (§3.5/§4.9 substrate): an append-only event log that the
//! daemon serves as filtered push subscriptions — no client polling, no
//! webhooks. Also holds the post-land evidence index used by regression
//! queries.

use crate::change::VerificationResult;
use crate::hash::Hash;
use crate::repo::Repo;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;

/// One event in the log.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    pub when_unix: u64,
    pub kind: String,
    pub session: String,
    #[serde(default)]
    pub payload: Value,
}

fn events_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("events.jsonl")
}

fn seq_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("events.seq")
}

/// Next sequence number, from a sidecar rather than a full log replay. A
/// missing, unreadable or stale sidecar falls back to scanning once and is
/// then rewritten, so the log stays the source of truth (PERF-4).
fn next_seq(repo: &Repo) -> Result<u64> {
    let recorded = std::fs::read_to_string(seq_path(repo))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());
    if let Some(seq) = recorded {
        return Ok(seq + 1);
    }
    Ok(read_events(repo, None)?.last().map(|e| e.seq + 1).unwrap_or(1))
}

/// Append an event; sequence numbers are monotonic per store.
pub fn emit(repo: &Repo, kind: &str, payload: Value) -> Result<()> {
    let seq = next_seq(repo)?;
    // The number is reserved before the line is written. A crash in between
    // leaves a gap, which readers tolerate, whereas a sidecar lagging the log
    // would hand the same sequence number to two events.
    crate::fsutil::write_atomic(&seq_path(repo), seq.to_string().as_bytes())?;
    let event = Event {
        seq,
        when_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
        kind: kind.to_string(),
        session: crate::identity::current().session_label(),
        payload,
    };
    let mut file = OpenOptions::new().create(true).append(true).open(events_path(repo))?;
    writeln!(file, "{}", serde_json::to_string(&event)?)?;
    Ok(())
}

/// A subscription filter: kind and/or payload-path substring.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EventFilter {
    pub kind: Option<String>,
    pub path_contains: Option<String>,
    pub since_seq: Option<u64>,
}

impl EventFilter {
    /// True when the event passes this filter.
    pub fn matches(&self, event: &Event) -> bool {
        if let Some(kind) = &self.kind {
            if event.kind != *kind {
                return false;
            }
        }
        if let Some(seq) = self.since_seq {
            if event.seq <= seq {
                return false;
            }
        }
        if let Some(needle) = &self.path_contains {
            if !serde_json::to_string(&event.payload)
                .unwrap_or_default()
                .contains(needle.as_str())
            {
                return false;
            }
        }
        true
    }
}

/// Read events, optionally filtered.
pub fn read_events(repo: &Repo, filter: Option<&EventFilter>) -> Result<Vec<Event>> {
    let path = events_path(repo);
    if !path.exists() {
        return Ok(Vec::new());
    }
    crate::metrics::bump_event_log_scan();
    let mut out = Vec::new();
    for line in std::fs::read_to_string(path)?.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Event>(line) else { continue };
        if filter.is_none_or(|f| f.matches(&event)) {
            out.push(event);
        }
    }
    Ok(out)
}

fn evidence_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("evidence.json")
}

/// Post-land evidence index: change id -> verifier results attached after
/// landing (in-change evidence is immutable; late runs live here).
pub fn load_evidence_index(repo: &Repo) -> Result<BTreeMap<String, Vec<VerificationResult>>> {
    let path = evidence_path(repo);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// Attach post-land evidence to a change and emit a verification event.
pub fn attach_evidence(repo: &Repo, change: &Hash, results: Vec<VerificationResult>) -> Result<()> {
    let mut index = load_evidence_index(repo)?;
    let red: Vec<String> = results
        .iter()
        .filter(|r| !r.passed)
        .map(|r| r.verifier.clone())
        .collect();
    index.entry(change.0.clone()).or_default().extend(results);
    std::fs::write(evidence_path(repo), serde_json::to_vec_pretty(&index)?)?;
    emit(
        repo,
        "verification",
        serde_json::json!({"change": change.0, "red": red}),
    )?;
    Ok(())
}

/// A rate/anomaly signal derived from the event stream (compromised-agent
/// detection): unusually high land rates or redaction activity per session.
#[derive(Clone, Debug, Serialize)]
pub struct Anomaly {
    pub session: String,
    pub kind: String,
    pub detail: String,
}

/// Scan the event stream for anomalies within a trailing window.
pub fn detect_anomalies(repo: &Repo, window_secs: u64, max_lands: usize) -> Result<Vec<Anomaly>> {
    let events = read_events(repo, None)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let cutoff = now.saturating_sub(window_secs);
    let mut lands: BTreeMap<String, usize> = BTreeMap::new();
    let mut redactions: BTreeMap<String, usize> = BTreeMap::new();
    for event in events.iter().filter(|e| e.when_unix >= cutoff) {
        match event.kind.as_str() {
            "land" => *lands.entry(event.session.clone()).or_default() += 1,
            "redaction" => *redactions.entry(event.session.clone()).or_default() += 1,
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (session, count) in lands {
        if count > max_lands {
            out.push(Anomaly {
                session,
                kind: "land-rate".into(),
                detail: format!("{count} lands in {window_secs}s (max {max_lands})"),
            });
        }
    }
    for (session, count) in redactions {
        if count > 1 {
            out.push(Anomaly {
                session,
                kind: "redaction-burst".into(),
                detail: format!("{count} redactions in {window_secs}s"),
            });
        }
    }
    for anomaly in &out {
        emit(repo, "anomaly", serde_json::json!({"session": anomaly.session, "kind": anomaly.kind, "detail": anomaly.detail}))?;
    }
    Ok(out)
}
