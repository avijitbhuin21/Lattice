//! The pluggable agent abstraction. Scripted agents replay a fixed task; a
//! future LLM-backed driver can implement the same trait without touching the
//! runners.

use crate::scenario::AgentSpec;
use anyhow::Result;
use lattice_core::change::Intent;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A benchmark agent: it mutates its own working tree and declares an intent.
pub trait AgentDriver: Send + Sync {
    /// The agent's stable name.
    fn name(&self) -> &str;
    /// The structured intent this agent will land with.
    fn intent(&self) -> Intent;
    /// Apply this agent's edits to its workspace working tree.
    fn act(&self, tree_dir: &Path) -> Result<()>;
    /// Paths the agent edited (added or modified) — used for outcome checks.
    fn edited_paths(&self) -> Vec<String>;
    /// Expected final content per edited path (for correctness checks).
    fn expected_content(&self) -> &BTreeMap<String, String>;
    /// Paths the agent deleted.
    fn deleted_paths(&self) -> &[String];
    /// Substrings that must be present in HEAD if the agent's work integrated.
    fn present_markers(&self) -> &[String];
    /// Substrings that must be absent in HEAD if the agent's work integrated.
    fn absent_markers(&self) -> &[String];
    /// Scripted divergence resolution (path -> merged content); empty when
    /// this agent never resolves.
    fn resolution(&self) -> &BTreeMap<String, String>;
}

/// An agent that replays a fixed set of file writes and deletes.
pub struct ScriptedDriver {
    name: String,
    goal: String,
    edits: BTreeMap<String, String>,
    deletes: Vec<String>,
    present: Vec<String>,
    absent: Vec<String>,
    resolution: BTreeMap<String, String>,
}

impl ScriptedDriver {
    /// Build a scripted driver from a scenario agent spec.
    pub fn from_spec(spec: &AgentSpec) -> Self {
        Self {
            name: spec.name.clone(),
            goal: spec.goal.clone(),
            edits: spec.edits.clone(),
            deletes: spec.deletes.clone(),
            present: spec.expect_present.clone(),
            absent: spec.expect_absent.clone(),
            resolution: spec.resolution.clone(),
        }
    }
}

impl AgentDriver for ScriptedDriver {
    fn name(&self) -> &str {
        &self.name
    }

    fn intent(&self) -> Intent {
        Intent { goal: self.goal.clone(), ..Default::default() }
    }

    fn act(&self, tree_dir: &Path) -> Result<()> {
        for (rel, content) in &self.edits {
            let path = tree_dir.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, content)?;
        }
        for rel in &self.deletes {
            let path = tree_dir.join(rel);
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn edited_paths(&self) -> Vec<String> {
        self.edits.keys().cloned().collect()
    }

    fn expected_content(&self) -> &BTreeMap<String, String> {
        &self.edits
    }

    fn deleted_paths(&self) -> &[String] {
        &self.deletes
    }

    fn present_markers(&self) -> &[String] {
        &self.present
    }

    fn absent_markers(&self) -> &[String] {
        &self.absent
    }

    fn resolution(&self) -> &BTreeMap<String, String> {
        &self.resolution
    }
}
