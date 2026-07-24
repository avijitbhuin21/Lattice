//! Scenario schema: a seed repo plus a set of agents, each with a scripted
//! task and an expected integration outcome.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What we expect concurrent integration to do with this agent's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Expect {
    /// Should integrate cleanly (disjoint / adjacent / commuting edits).
    Merge,
    /// Should be caught as a true semantic conflict rather than clobbered.
    Diverge,
}

/// One scripted agent's task.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentSpec {
    pub name: String,
    pub goal: String,
    /// path -> full new file content (added or modified).
    #[serde(default)]
    pub edits: BTreeMap<String, String>,
    /// paths this agent deletes (a rename is a delete plus an add).
    #[serde(default)]
    pub deletes: Vec<String>,
    /// Substrings that MUST appear in the final tree if this agent's work
    /// integrated (its contribution survived the merge).
    #[serde(default)]
    pub expect_present: Vec<String>,
    /// Substrings that must NOT appear in the final tree if this agent's work
    /// integrated (e.g. a symbol it removed).
    #[serde(default)]
    pub expect_absent: Vec<String>,
    /// Scripted resolution: when this agent's land diverges, it plays the
    /// resolver — writing these exact file contents (path -> merged content)
    /// into the resolution and landing it, the way an LLM agent would after
    /// reading both sides' intents.
    #[serde(default)]
    pub resolution: BTreeMap<String, String>,
    pub expect: Expect,
}

/// A post-integration semantic invariant: if `present` survives in the merged
/// tree while `absent` (its definition) does not, the result is broken code —
/// a clean merge that silently corrupted the program.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrokenIf {
    pub present: String,
    pub absent: String,
}

/// A complete benchmark scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    /// Seeds the land-ordering shuffle; identical seed => identical run.
    #[serde(default)]
    pub seed: u64,
    /// Initial committed file tree (path -> content).
    pub base: BTreeMap<String, String>,
    pub agents: Vec<AgentSpec>,
    /// Optional semantic invariant checked against the final merged tree.
    #[serde(default)]
    pub broken_if: Option<BrokenIf>,
}

impl Scenario {
    /// Parse a scenario from JSON bytes.
    pub fn from_json(bytes: &[u8]) -> anyhow::Result<Scenario> {
        Ok(serde_json::from_slice(bytes)?)
    }
}
