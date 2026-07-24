//! The scorecard: per-agent outcomes plus the aggregate metrics that make
//! Lattice and git comparable on the same scenario.

use crate::scenario::Expect;
use serde::{Deserialize, Serialize};

/// What happened when an agent's work hit the shared repo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandKind {
    /// Integrated into HEAD with no manual step.
    Landed,
    /// Caught as a first-class conflict (Lattice) / merge conflict (git).
    Diverged,
    /// Diverged first, then integrated through the scripted resolve flow.
    Resolved,
    /// Blocked by the verification gate.
    GateFailed,
}

/// Outcome for a single agent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentResult {
    pub name: String,
    pub expect: Expect,
    pub kind: LandKind,
    /// The agent's edits (on paths no later lander touched) are present in HEAD.
    pub intent_present: bool,
    /// The agent's work was neither integrated nor preserved as a conflict —
    /// it was silently dropped. Must always be false.
    pub silently_lost: bool,
    /// The scenario's expectation was met.
    pub success: bool,
}

/// Aggregate result for one system on one scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scorecard {
    pub scenario: String,
    pub system: String,
    pub agents: usize,
    pub landed: usize,
    pub diverged: usize,
    /// Divergences integrated through the resolve flow (a manual-but-guided step).
    pub resolved: usize,
    pub gate_failed: usize,
    /// Agents whose work integrated cleanly and correctly (comparable metric).
    pub auto_integrated: usize,
    /// Agents whose work was integrated OR safely preserved as a conflict.
    pub safely_handled: usize,
    /// Agents that met the scenario expectation.
    pub task_success: usize,
    /// Agents whose committed work vanished with no trace.
    pub lost_updates: usize,
    /// The final merged tree violated a scenario semantic invariant (a clean
    /// merge that produced broken code).
    pub correctness_broken: bool,
    pub auto_integration_rate: f64,
    pub safe_rate: f64,
    pub task_success_rate: f64,
    pub results: Vec<AgentResult>,
}

impl Scorecard {
    /// Fold per-agent results into aggregate metrics. When `correctness_broken`
    /// is set, an integration that looked successful actually corrupted the
    /// program, so it counts as neither safe nor a task success.
    pub fn summarize(
        scenario: &str,
        system: &str,
        mut results: Vec<AgentResult>,
        correctness_broken: bool,
    ) -> Scorecard {
        if correctness_broken {
            for r in &mut results {
                if matches!(r.kind, LandKind::Landed | LandKind::Resolved) {
                    r.success = false;
                }
            }
        }
        let agents = results.len();
        let landed = results.iter().filter(|r| r.kind == LandKind::Landed).count();
        let diverged = results.iter().filter(|r| r.kind == LandKind::Diverged).count();
        let resolved = results.iter().filter(|r| r.kind == LandKind::Resolved).count();
        let gate_failed = results.iter().filter(|r| r.kind == LandKind::GateFailed).count();
        let auto_integrated = results
            .iter()
            .filter(|r| r.kind == LandKind::Landed && r.intent_present)
            .count();
        let safely_handled = if correctness_broken {
            0
        } else {
            results.iter().filter(|r| !r.silently_lost).count()
        };
        let task_success = results.iter().filter(|r| r.success).count();
        let lost_updates = results.iter().filter(|r| r.silently_lost).count();
        let rate = |n: usize| if agents == 0 { 0.0 } else { n as f64 / agents as f64 };
        Scorecard {
            scenario: scenario.to_string(),
            system: system.to_string(),
            agents,
            landed,
            diverged,
            resolved,
            gate_failed,
            auto_integrated,
            safely_handled,
            task_success,
            lost_updates,
            correctness_broken,
            auto_integration_rate: rate(auto_integrated),
            safe_rate: rate(safely_handled),
            task_success_rate: rate(task_success),
            results,
        }
    }
}
