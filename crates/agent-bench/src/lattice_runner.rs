//! The Lattice runner: one shared repo, per-agent workspaces edited in
//! parallel, lands serialized through the shared repo in a seeded order (the
//! single-writer commit point). Records outcomes and checks the core
//! invariant: a landed agent's disjoint work must survive in HEAD.

use crate::driver::{AgentDriver, ScriptedDriver};
use crate::rng::SplitMix64;
use crate::scenario::{Expect, Scenario};
use crate::scorecard::{AgentResult, LandKind, Scorecard};
use anyhow::{Context, Result};
use lattice_core::change::Intent;
use lattice_core::hash::Hash;
use lattice_core::merge_stack::{finish_resolution, land_workspace, open_resolution, LandOutcome};
use lattice_core::repo::Repo;
use lattice_core::snapshot::{flatten_tree, text_contents};
use lattice_core::workspace::Workspace;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Barrier};
use tempfile::TempDir;

fn write_file(root: &Path, rel: &str, content: &str) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)?;
    Ok(())
}

fn head_texts(repo: &Repo) -> Result<BTreeMap<String, String>> {
    match repo.head()? {
        None => Ok(BTreeMap::new()),
        Some(head) => {
            let change = repo.get_change(&head)?;
            let files = flatten_tree(&repo.store, &change.tree)?;
            Ok(text_contents(&repo.store, &files)?)
        }
    }
}

/// Run one scenario through Lattice and produce its scorecard.
pub fn run(scenario: &Scenario) -> Result<Scorecard> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    for (rel, content) in &scenario.base {
        write_file(root, rel, content)?;
    }
    let repo = Repo::init(root)?;
    repo.land(Intent { goal: "benchmark base snapshot".into(), ..Default::default() }, "bench")
        .context("landing base snapshot")?;

    let drivers: Vec<Arc<dyn AgentDriver>> = scenario
        .agents
        .iter()
        .map(|a| Arc::new(ScriptedDriver::from_spec(a)) as Arc<dyn AgentDriver>)
        .collect();

    // Each agent gets its own O(1) workspace, fully materialized.
    let mut tree_dirs = Vec::with_capacity(drivers.len());
    for d in &drivers {
        let mut ws = Workspace::create(&repo, d.name())?;
        ws.materialize(&repo, None)?;
        tree_dirs.push(ws.tree_dir());
    }

    // Simultaneous edit phase: every agent edits its own tree at once.
    let barrier = Arc::new(Barrier::new(drivers.len().max(1)));
    std::thread::scope(|s| {
        for (d, td) in drivers.iter().zip(&tree_dirs) {
            let b = barrier.clone();
            let d = d.clone();
            let td = td.clone();
            s.spawn(move || -> Result<()> {
                b.wait();
                d.act(&td)
            });
        }
    });

    // Serialized land phase in a seeded, reproducible order.
    let mut order: Vec<usize> = (0..drivers.len()).collect();
    SplitMix64::new(scenario.seed).shuffle(&mut order);

    let mut kinds: Vec<Option<LandKind>> = vec![None; drivers.len()];
    let mut landed_ids: Vec<Hash> = Vec::new();
    for &i in &order {
        let outcome = land_workspace(&repo, drivers[i].name(), drivers[i].intent())
            .with_context(|| format!("landing agent {}", drivers[i].name()))?;
        kinds[i] = Some(match outcome {
            LandOutcome::Landed(id) => {
                landed_ids.push(id);
                LandKind::Landed
            }
            LandOutcome::Diverged(div_id) => {
                let script = drivers[i].resolution();
                if script.is_empty() {
                    LandKind::Diverged
                } else {
                    // The resolve flow, scripted the way an LLM agent would
                    // play it: materialize conflicts, write merged files, land.
                    let dir = open_resolution(&repo, &div_id)?;
                    for (rel, content) in script {
                        let path = dir.join(rel);
                        if let Some(parent) = path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        fs::write(path, content)?;
                    }
                    let goal = format!("resolve: {}", drivers[i].intent().goal);
                    match finish_resolution(&repo, &div_id, goal)? {
                        LandOutcome::Landed(id) => {
                            landed_ids.push(id);
                            LandKind::Resolved
                        }
                        _ => LandKind::Diverged,
                    }
                }
            }
            LandOutcome::GateFailed(_) => LandKind::GateFailed,
        });
    }

    // Reachability invariant: every landed change is in the history log.
    let log: BTreeSet<Hash> = repo.log_ids()?.into_iter().collect();
    for id in &landed_ids {
        anyhow::ensure!(log.contains(id), "landed change {id} missing from history log");
    }

    let head = head_texts(&repo)?;
    let head_blob = head
        .iter()
        .map(|(p, c)| format!("{p}\n{c}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut results = Vec::with_capacity(drivers.len());
    for (i, d) in drivers.iter().enumerate() {
        let kind = kinds[i].unwrap();
        let expect = scenario.agents[i].expect;
        let (intent_present, silently_lost) =
            if matches!(kind, LandKind::Landed | LandKind::Resolved) {
                let present = d.present_markers().iter().all(|m| head_blob.contains(m));
                let absent = d.absent_markers().iter().all(|m| !head_blob.contains(m));
                let ok = present && absent;
                (ok, !ok)
            } else {
                (false, false)
            };

        let success = match expect {
            Expect::Merge => kind == LandKind::Landed && intent_present,
            Expect::Diverge => match kind {
                LandKind::Resolved => intent_present,
                LandKind::GateFailed => false,
                _ => !silently_lost,
            },
        };

        results.push(AgentResult {
            name: d.name().to_string(),
            expect,
            kind,
            intent_present,
            silently_lost,
            success,
        });
    }

    let broken = scenario
        .broken_if
        .as_ref()
        .is_some_and(|b| head_blob.contains(&b.present) && !head_blob.contains(&b.absent));
    Ok(Scorecard::summarize(&scenario.name, "lattice", results, broken))
}
