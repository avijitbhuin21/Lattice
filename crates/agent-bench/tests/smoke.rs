//! Deterministic regression guard for the agent benchmark: every corpus
//! scenario must, under Lattice, lose nothing, corrupt nothing, and meet its
//! declared expectation — and must be reproducible run-to-run.

use agent_bench::{git_runner, lattice_runner, scenario::Scenario};
use std::fs;
use std::path::PathBuf;

fn scenarios_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scenarios")
}

fn load_all() -> Vec<Scenario> {
    let mut files: Vec<PathBuf> = fs::read_dir(scenarios_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|f| Scenario::from_json(&fs::read(f).unwrap()).unwrap())
        .collect()
}

#[test]
fn lattice_never_loses_or_corrupts_across_corpus() {
    let scenarios = load_all();
    assert!(!scenarios.is_empty(), "corpus must not be empty");
    for s in &scenarios {
        let card = lattice_runner::run(s).unwrap();
        assert_eq!(card.lost_updates, 0, "{}: silent lost update", s.name);
        assert!(!card.correctness_broken, "{}: broken merge", s.name);
        assert_eq!(
            card.task_success, card.agents,
            "{}: not all agents met expectation ({:?})",
            s.name, card.results
        );
        assert_eq!(card.safe_rate, 1.0, "{}: unsafe outcome", s.name);
    }
}

#[test]
fn runs_are_reproducible_for_a_fixed_seed() {
    let s = &load_all()[0];
    let a = lattice_runner::run(s).unwrap();
    let b = lattice_runner::run(s).unwrap();
    assert_eq!(a.auto_integration_rate, b.auto_integration_rate);
    assert_eq!(a.landed, b.landed);
    assert_eq!(a.diverged, b.diverged);
}

#[test]
fn git_baseline_runs_when_available() {
    if !git_runner::git_available() {
        eprintln!("git not available; skipping baseline check");
        return;
    }
    // The cross-file semantic break is git's known failure mode: a clean merge
    // into broken code. Assert the harness actually catches it.
    let scenarios = load_all();
    let sb = scenarios
        .iter()
        .find(|s| s.broken_if.is_some())
        .expect("corpus should include a semantic-break scenario");
    let card = git_runner::run(sb).unwrap();
    assert!(card.correctness_broken, "git should silently break {}", sb.name);
}
