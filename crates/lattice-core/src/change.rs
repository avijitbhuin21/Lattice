//! The Change object (§3.3): typed ops + structured intent + provenance +
//! evidence, with an auto-generated human render.

use crate::algebra::Op;
use crate::hash::Hash;
use serde::{Deserialize, Serialize};

/// Structured intent: what the change is trying to achieve.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Intent {
    pub goal: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
    /// Divergence this change resolves, if any (resolutions-as-changes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolves: Option<Hash>,
    /// Change this change retracts, if any (§3.4.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retracts: Option<Hash>,
}

/// Provenance stamped by the runtime executing the write — never supplied by
/// the model making it (§3.3.1).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Provenance {
    pub author: String,
    pub session: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parent_changes: Vec<Hash>,
    pub when_unix: u64,
    /// "cli", "git-import", "daemon", ... — which runtime stamped this.
    pub runtime: String,
}

/// A verification result attached by a verifier; immutable once attached.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VerificationResult {
    pub verifier: String,
    pub passed: bool,
    pub detail: String,
    pub when_unix: u64,
    /// Identity that ran the verifier (runtime-injected). Detects
    /// self-dealing: evidence provided only by the change's own author.
    #[serde(default)]
    pub runner: String,
    /// Advisory results never block the gate (quarantined-flaky or
    /// configured advisory verifiers, §4.13/§3.7).
    #[serde(default)]
    pub advisory: bool,
    /// Drift metrics reported by advisory verifiers (§4.13): complexity
    /// deltas, duplication scores, API-surface size... higher = worse.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub metrics: std::collections::BTreeMap<String, f64>,
    /// True when served from the evidence cache instead of a fresh run.
    #[serde(default)]
    pub cached: bool,
    /// Content hash of the verifier's input set (§3.4.1).
    #[serde(default)]
    pub input_hash: String,
    /// Structured failure names (§4.7) — diffable across runs.
    #[serde(default)]
    pub failures: Vec<String>,
}

/// Auto-generated human view: prose summary plus a classic unified diff.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HumanRender {
    pub prose: String,
    pub unified_diff: String,
}

/// Confidence tier (§3.3.2): command-originated changes carry weaker typed
/// intent and skip layer-1 commutation reasoning during merges.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    #[default]
    Normal,
    CommandOriginated,
}

/// A change: operations + intent + provenance + evidence (§3.3).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub operations: Vec<Op>,
    pub intent: Intent,
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<VerificationResult>,
    pub human_render: HumanRender,
    /// Root tree hash of the resulting snapshot.
    pub tree: Hash,
    #[serde(default)]
    pub confidence: Confidence,
}

impl Change {
    /// Content hash identifying this change.
    pub fn id(&self) -> Hash {
        Hash::of_bytes(&serde_json::to_vec(self).expect("change serializes"))
    }
}

/// Build the prose half of the human render from the typed ops.
pub fn render_prose(goal: &str, ops: &[Op]) -> String {
    let mut lines = vec![goal.to_string()];
    for op in ops {
        let line = match op {
            Op::AddDecl { name, scope, .. } => format!("- add `{name}` in {scope}"),
            Op::DeleteDecl { id } => format!("- delete `{id}`"),
            Op::ModifyBody { id, .. } => format!("- modify body of `{id}`"),
            Op::Rename { id, new_name } => format!("- rename `{id}` to `{new_name}`"),
            Op::Move { id, new_scope } => format!("- move `{id}` into {new_scope}"),
            Op::EditText { file, .. } => format!("- text edit in {file}"),
        };
        lines.push(line);
    }
    lines.join("\n")
}

/// Build a unified diff between two sets of file contents.
pub fn render_unified_diff(
    old_files: &std::collections::BTreeMap<String, String>,
    new_files: &std::collections::BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    let mut paths: Vec<&String> = old_files.keys().chain(new_files.keys()).collect();
    paths.sort();
    paths.dedup();
    for path in paths {
        let empty = String::new();
        let old = old_files.get(path).unwrap_or(&empty);
        let new = new_files.get(path).unwrap_or(&empty);
        if old == new {
            continue;
        }
        let diff = similar::TextDiff::from_lines(old.as_str(), new.as_str());
        out.push_str(&format!("--- a/{path}\n+++ b/{path}\n"));
        out.push_str(
            &diff
                .unified_diff()
                .context_radius(3)
                .to_string(),
        );
    }
    out
}
