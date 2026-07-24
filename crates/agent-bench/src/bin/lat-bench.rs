//! `lat-bench` — run agent task-success scenarios through Lattice and git.
//!
//! Usage:
//!   lat-bench run <scenario.json | dir-of-scenarios> [--no-git] [--json OUT]

use agent_bench::scenario::Scenario;
use agent_bench::scorecard::Scorecard;
use agent_bench::{git_runner, lattice_runner};
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

fn collect_scenarios(path: &Path) -> Result<Vec<PathBuf>> {
    if path.is_dir() {
        let mut files: Vec<PathBuf> = fs::read_dir(path)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        files.sort();
        Ok(files)
    } else {
        Ok(vec![path.to_path_buf()])
    }
}

fn print_card(card: &Scorecard) {
    let flag = if card.correctness_broken { "  <-- BROKEN MERGE" } else { "" };
    println!(
        "  {:<7} | agents {:>2} | landed {:>2} diverged {:>2} resolved {:>2} gate {:>2} | auto {:>5.1}% safe {:>5.1}% success {:>5.1}% | lost {}{}",
        card.system,
        card.agents,
        card.landed,
        card.diverged,
        card.resolved,
        card.gate_failed,
        card.auto_integration_rate * 100.0,
        card.safe_rate * 100.0,
        card.task_success_rate * 100.0,
        card.lost_updates,
        flag,
    );
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] != "run" {
        eprintln!("usage: lat-bench run <scenario.json | dir> [--no-git] [--json OUT]");
        std::process::exit(2);
    }
    let mut target: Option<PathBuf> = None;
    let mut no_git = false;
    let mut json_out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--no-git" => no_git = true,
            "--json" => {
                i += 1;
                json_out = Some(PathBuf::from(args.get(i).context("--json needs a path")?));
            }
            other => target = Some(PathBuf::from(other)),
        }
        i += 1;
    }
    let target = target.context("no scenario path given")?;
    let files = collect_scenarios(&target)?;
    if files.is_empty() {
        bail!("no scenario files found at {}", target.display());
    }

    let use_git = !no_git && git_runner::git_available();
    if !no_git && !use_git {
        eprintln!("note: git not found on PATH — running Lattice only");
    }

    let mut all: Vec<Scorecard> = Vec::new();
    let (mut lat_auto, mut git_auto, mut lat_safe, mut git_safe, mut n) = (0.0, 0.0, 0.0, 0.0, 0);
    for file in &files {
        let scenario = Scenario::from_json(&fs::read(file)?)
            .with_context(|| format!("parsing {}", file.display()))?;
        println!("\n[{}]", scenario.name);
        let lat = lattice_runner::run(&scenario)
            .with_context(|| format!("lattice run of {}", scenario.name))?;
        print_card(&lat);
        lat_auto += lat.auto_integration_rate;
        lat_safe += lat.safe_rate;
        all.push(lat);
        if use_git {
            let g = git_runner::run(&scenario)
                .with_context(|| format!("git run of {}", scenario.name))?;
            print_card(&g);
            git_auto += g.auto_integration_rate;
            git_safe += g.safe_rate;
            all.push(g);
        }
        n += 1;
    }

    let n = n as f64;
    println!("\n== corpus summary over {} scenarios ==", files.len());
    println!("  lattice: auto-integration {:.1}%  safe {:.1}%", lat_auto / n * 100.0, lat_safe / n * 100.0);
    if use_git {
        println!("  git    : auto-integration {:.1}%  safe {:.1}%", git_auto / n * 100.0, git_safe / n * 100.0);
    }

    let lost: usize = all.iter().filter(|c| c.system == "lattice").map(|c| c.lost_updates).sum();
    if lost > 0 {
        eprintln!("\nINVARIANT VIOLATION: {lost} silent lost update(s) in Lattice runs");
        std::process::exit(1);
    }

    if let Some(out) = json_out {
        fs::write(&out, serde_json::to_vec_pretty(&all)?)?;
        println!("\nwrote scorecards to {}", out.display());
    }
    Ok(())
}
