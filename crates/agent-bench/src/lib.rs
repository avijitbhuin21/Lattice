//! Live-agent task-success benchmark for Lattice.
//!
//! Spawns many scripted agents that edit their own workspaces simultaneously
//! (in-process threads, released through a barrier), then serializes their
//! `land` operations through the shared repo — the same single-writer commit
//! point a daemon would enforce. It measures how concurrent work integrates:
//! auto-merge rate, safely-detected divergences, and (the headline vs git)
//! silent lost updates. The identical task matrix is replayed against git so
//! the two systems can be compared on the same scenarios.

pub mod driver;
pub mod git_runner;
pub mod lattice_runner;
pub mod rng;
pub mod scenario;
pub mod scorecard;

pub use driver::{AgentDriver, ScriptedDriver};
pub use scenario::{AgentSpec, Expect, Scenario};
pub use scorecard::{AgentResult, LandKind, Scorecard};
