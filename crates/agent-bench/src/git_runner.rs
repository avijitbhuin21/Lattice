//! The git baseline: the same task matrix replayed with branches and merges.
//! Each agent commits on a branch off the shared base; branches are merged
//! into the trunk in the same seeded order. A clean merge integrates; a merge
//! conflict is aborted and recorded as a divergence (git's blocking outcome).

use crate::driver::{AgentDriver, ScriptedDriver};
use crate::rng::SplitMix64;
use crate::scenario::{Expect, Scenario};
use crate::scorecard::{AgentResult, LandKind, Scorecard};
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn git(root: &Path, args: &[&str]) -> Result<(bool, String)> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("running git {args:?}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned()
        + &String::from_utf8_lossy(&out.stderr);
    Ok((out.status.success(), text))
}

fn git_ok(root: &Path, args: &[&str]) -> Result<String> {
    let (ok, text) = git(root, args)?;
    if !ok {
        bail!("git {args:?} failed: {text}");
    }
    Ok(text)
}

/// True if `git` is on PATH — callers skip the baseline gracefully otherwise.
pub fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn write_file(root: &Path, rel: &str, content: &str) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)?;
    Ok(())
}

fn apply_agent(root: &Path, d: &dyn AgentDriver) -> Result<()> {
    for (rel, content) in d.expected_content() {
        write_file(root, rel, content)?;
    }
    for rel in d.deleted_paths() {
        let path = root.join(rel);
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// Run one scenario through git and produce its scorecard.
pub fn run(scenario: &Scenario) -> Result<Scorecard> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    git_ok(root, &["init", "--quiet"])?;
    git_ok(root, &["config", "user.email", "bench@lattice.test"])?;
    git_ok(root, &["config", "user.name", "lattice-bench"])?;
    git_ok(root, &["config", "commit.gpgsign", "false"])?;
    git_ok(root, &["config", "core.autocrlf", "false"])?;
    git_ok(root, &["config", "core.eol", "lf"])?;

    for (rel, content) in &scenario.base {
        write_file(root, rel, content)?;
    }
    git_ok(root, &["add", "-A"])?;
    git_ok(root, &["commit", "--quiet", "-m", "benchmark base snapshot"])?;
    let trunk = git_ok(root, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string();
    let base_sha = git_ok(root, &["rev-parse", "HEAD"])?.trim().to_string();

    let drivers: Vec<ScriptedDriver> =
        scenario.agents.iter().map(ScriptedDriver::from_spec).collect();

    let branches: Vec<String> = (0..drivers.len()).map(|i| format!("agent_{i}")).collect();
    for (i, d) in drivers.iter().enumerate() {
        git_ok(root, &["checkout", "--quiet", "-b", &branches[i], &base_sha])?;
        apply_agent(root, d)?;
        git_ok(root, &["add", "-A"])?;
        let goal = scenario.agents[i].goal.clone();
        git_ok(root, &["commit", "--quiet", "-m", &goal])?;
        git_ok(root, &["checkout", "--quiet", &trunk])?;
    }

    let mut order: Vec<usize> = (0..drivers.len()).collect();
    SplitMix64::new(scenario.seed).shuffle(&mut order);

    let mut kinds: Vec<Option<LandKind>> = vec![None; drivers.len()];
    for &i in &order {
        let (ok, _) = git(root, &["merge", "--no-ff", "--no-edit", "-q", &branches[i]])?;
        if ok {
            kinds[i] = Some(LandKind::Landed);
        } else {
            git_ok(root, &["merge", "--abort"])?;
            kinds[i] = Some(LandKind::Diverged);
        }
    }

    // Final content is the checked-out trunk working tree.
    let head_blob = read_tree_blob(root)?;

    let mut results = Vec::with_capacity(drivers.len());
    for (i, d) in drivers.iter().enumerate() {
        let kind = kinds[i].unwrap();
        let expect = scenario.agents[i].expect;
        let (intent_present, silently_lost) = if kind == LandKind::Landed {
            let present = d.present_markers().iter().all(|m| head_blob.contains(m));
            let absent = d.absent_markers().iter().all(|m| !head_blob.contains(m));
            let ok = present && absent;
            (ok, !ok)
        } else {
            (false, false)
        };
        let success = match expect {
            Expect::Merge => kind == LandKind::Landed && intent_present,
            Expect::Diverge => !silently_lost && kind != LandKind::GateFailed,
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
    Ok(Scorecard::summarize(&scenario.name, "git", results, broken))
}

/// Concatenate every tracked working-tree file (skipping `.git`) so markers
/// can be checked against the whole merged result.
fn read_tree_blob(root: &Path) -> Result<String> {
    let mut blob = String::new();
    for entry in walk_files(root)? {
        let rel = entry.strip_prefix(root).unwrap_or(&entry).to_string_lossy().replace('\\', "/");
        if let Ok(text) = fs::read_to_string(&entry) {
            blob.push_str(&rel);
            blob.push('\n');
            blob.push_str(&text);
            blob.push('\n');
        }
    }
    Ok(blob)
}

fn walk_files(root: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == ".git") {
                    continue;
                }
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    Ok(out)
}
