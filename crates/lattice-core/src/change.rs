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
}

/// Auto-generated human view: prose summary plus a classic unified diff.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HumanRender {
    pub prose: String,
    pub unified_diff: String,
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
