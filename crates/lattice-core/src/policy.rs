//! Land policies (§3.8): owner-defined, versioned IN the tree
//! (`lattice-policy.json`), consumed by proposals. Trust thresholds,
//! sensitive paths requiring human review, per-path required verifiers
//! (the CODEOWNERS successor), self-dealing detection, and the rule that a
//! policy change is always gated by the OLD policy.

use crate::change::VerificationResult;
use crate::gate::glob_match;
use crate::hash::Hash;
use crate::repo::Repo;
use crate::snapshot::{flatten_tree, FileMap};
use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const POLICY_FILE: &str = "lattice-policy.json";

/// Per-path verifier requirement: paths matching `pattern` may only land
/// when every listed verifier is green in the change's evidence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PathRule {
    pub pattern: String,
    #[serde(default)]
    pub required_verifiers: Vec<String>,
    /// Sensitive paths always require human review.
    #[serde(default)]
    pub require_review: bool,
}

/// The land policy, versioned as part of the tree.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Policy {
    /// Auto-land only when the author's trust is at least this (§4.5).
    #[serde(default = "default_auto_trust")]
    pub auto_land_min_trust: f64,
    /// Below this trust, a second distinct verifier runner is required.
    #[serde(default)]
    pub second_runner_below_trust: f64,
    #[serde(default)]
    pub path_rules: Vec<PathRule>,
    /// Reject evidence provided exclusively by the change's own author.
    #[serde(default)]
    pub reject_self_dealing: bool,
    /// Auto-land requires every claim to be machine-checkable (risk #4:
    /// "green" must mean something). Failed checkable claims block always.
    #[serde(default)]
    pub require_checkable_claims: bool,
    /// Auto-land requires at least one green *blocking* verifier in evidence.
    /// A clean structural merge is not a correctness proof, so a repo that
    /// wants unattended agent lands should turn this on.
    #[serde(default)]
    pub require_verifier: bool,
    /// Session-trace retention in days (§3.3.3); 0 = keep forever.
    #[serde(default)]
    pub trace_retention_days: u64,
    /// Gating for knowledge-layer writes (§3.8: a trust surface).
    #[serde(default)]
    pub knowledge: KnowledgeRules,
}

/// Policy for writes to the knowledge layer (§4.3), which agents consume as
/// instructions — gated like a sensitive path (§3.8).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct KnowledgeRules {
    /// Every knowledge write requires human review.
    #[serde(default)]
    pub require_review: bool,
    /// Minimum author trust to write facts without review.
    #[serde(default)]
    pub min_trust: f64,
}

fn default_auto_trust() -> f64 {
    0.5
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            auto_land_min_trust: default_auto_trust(),
            second_runner_below_trust: 0.0,
            path_rules: Vec::new(),
            reject_self_dealing: false,
            require_checkable_claims: false,
            require_verifier: false,
            trace_retention_days: 0,
            knowledge: KnowledgeRules::default(),
        }
    }
}

/// The policy in force: read from HEAD's tree — never from the incoming
/// change, so a policy change is gated by the OLD policy.
pub fn effective_policy(repo: &Repo) -> Result<Policy> {
    let Some(head) = repo.head()? else {
        return Ok(Policy::default());
    };
    let files = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
    let Some((kind, hash)) = files.get(POLICY_FILE) else {
        return Ok(Policy::default());
    };
    let bytes = crate::cst::materialize_file(&repo.store, *kind, hash)?;
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}

/// Policy verdict for a proposed land.
#[derive(Clone, Debug, Serialize)]
pub struct PolicyDecision {
    pub auto_land: bool,
    pub require_review: bool,
    pub reasons: Vec<String>,
}

/// Evaluate the effective (old) policy against a proposed change.
pub fn evaluate(
    repo: &Repo,
    author: &str,
    changed_paths: &[String],
    evidence: &[VerificationResult],
    base_files: &FileMap,
    new_files: &FileMap,
) -> Result<PolicyDecision> {
    let policy = effective_policy(repo)?;
    let mut reasons = Vec::new();
    let mut require_review = false;
    let mut auto_land = true;

    let trust = crate::trust::trust_of(repo, author)?;
    if trust < policy.auto_land_min_trust {
        auto_land = false;
        reasons.push(format!(
            "author trust {trust:.2} below auto-land threshold {:.2}",
            policy.auto_land_min_trust
        ));
    }
    if trust < policy.second_runner_below_trust {
        let runners: std::collections::BTreeSet<&str> =
            evidence.iter().map(|e| e.runner.as_str()).collect();
        if runners.len() < 2 {
            auto_land = false;
            reasons.push(format!(
                "trust {trust:.2} requires a second verifier runner; saw {runners:?}"
            ));
        }
    }

    // Policy changes are gated by the old policy: always review.
    if base_files.get(POLICY_FILE).map(|e| &e.1) != new_files.get(POLICY_FILE).map(|e| &e.1) {
        require_review = true;
        auto_land = false;
        reasons.push("policy change — gated by the old policy (human review)".into());
    }

    // Knowledge-layer writes are a trust surface (§3.8): agents consume facts
    // as instructions, so writing them is gated like a sensitive path.
    let kfile = crate::knowledge::KNOWLEDGE_FILE;
    if base_files.get(kfile).map(|e| &e.1) != new_files.get(kfile).map(|e| &e.1) {
        if policy.knowledge.require_review {
            require_review = true;
            auto_land = false;
            reasons.push("knowledge-layer write — human review required by policy".into());
        }
        if trust < policy.knowledge.min_trust {
            auto_land = false;
            reasons.push(format!(
                "knowledge-layer write needs trust ≥ {:.2}; author has {trust:.2}",
                policy.knowledge.min_trust
            ));
        }
    }

    for rule in &policy.path_rules {
        let touched: Vec<&String> = changed_paths
            .iter()
            .filter(|p| glob_match(&rule.pattern, p))
            .collect();
        if touched.is_empty() {
            continue;
        }
        if rule.require_review {
            require_review = true;
            auto_land = false;
            reasons.push(format!("sensitive path touched ({}): {touched:?}", rule.pattern));
        }
        for required in &rule.required_verifiers {
            let green = evidence.iter().any(|e| e.verifier == *required && e.passed);
            if !green {
                auto_land = false;
                reasons.push(format!(
                    "path rule {} requires green `{required}` evidence",
                    rule.pattern
                ));
            }
        }
    }

    // Self-dealing (§3.8): all *blocking* evidence provided by the change's
    // author. Advisory entries (incl. Lattice's own) are not the author's
    // evidence and must not launder a self-dealt land.
    if policy.reject_self_dealing {
        let blocking: Vec<&VerificationResult> =
            evidence.iter().filter(|e| !e.advisory).collect();
        if !blocking.is_empty() && blocking.iter().all(|e| e.runner == author) {
            auto_land = false;
            reasons.push("author-provided-evidence-only (self-dealing flag)".into());
        }
    }

    // RESULTS #5: a clean merge is not a correctness proof — the gate is the
    // only acceptance signal, so a repo may demand one be present.
    if policy.require_verifier && !evidence.iter().any(|e| !e.advisory && e.passed) {
        auto_land = false;
        reasons.push("policy requires a green blocking verifier; none in evidence".into());
    }

    Ok(PolicyDecision { auto_land, require_review, reasons })
}

/// Changed paths between two file maps.
pub fn changed_paths(base: &FileMap, new: &FileMap) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (path, entry) in new {
        if base.get(path) != Some(entry) {
            out.push(path.clone());
        }
    }
    for path in base.keys() {
        if !new.contains_key(path) {
            out.push(path.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Convenience: evaluate a tree-to-tree land under the effective policy.
pub fn evaluate_trees(
    repo: &Repo,
    author: &str,
    base_tree: &Hash,
    new_files: &FileMap,
    evidence: &[VerificationResult],
) -> Result<PolicyDecision> {
    let base_files = flatten_tree(&repo.store, base_tree)?;
    let changed = changed_paths(&base_files, new_files);
    evaluate(repo, author, &changed, evidence, &base_files, new_files)
}
