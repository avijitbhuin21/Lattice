//! `lat` — the Lattice CLI: init / status / land / log / why / redact /
//! import / mirror / daemon.

mod daemon;

use anyhow::Result;
use clap::{Parser, Subcommand};
use lattice_core::change::Intent;
use lattice_core::gitio;
use lattice_core::hash::Hash;
use lattice_core::repo::{describe_op, Repo};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lat", about = "Lattice — agent-first version control", version)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Initialize a Lattice repository in the current directory.
    Init,
    /// Show working-tree changes against HEAD, with inferred typed ops.
    Status,
    /// Land the working tree as a new change.
    Land {
        /// Structured intent: what this change is trying to achieve.
        #[arg(short = 'm', long)]
        goal: String,
        /// Optional task link.
        #[arg(long)]
        task: Option<String>,
        /// Declared constraints (repeatable).
        #[arg(long)]
        constraint: Vec<String>,
        /// Machine-checkable claims (repeatable).
        #[arg(long)]
        claim: Vec<String>,
        /// Skip the continuous mirror export for this land.
        #[arg(long)]
        no_mirror: bool,
    },
    /// List landed changes, newest first.
    Log {
        /// Show full human render (prose + unified diff).
        #[arg(long)]
        full: bool,
    },
    /// Symbol-level history: which changes touched this symbol and why.
    Why { symbol: String },
    /// Redact an object: replace its content with a tombstone (§3.2.1).
    Redact {
        hash: String,
        /// Reason recorded in the signed redaction record.
        #[arg(long)]
        reason: String,
    },
    /// Import a Git repository's history (one-way ingestion).
    Import { source: PathBuf },
    /// Manage the read-only Git export mirror (§3.9).
    Mirror {
        /// Verify byte-identical checkout instead of exporting.
        #[arg(long)]
        verify: bool,
    },
    /// Run or control the local daemon.
    Daemon {
        #[command(subcommand)]
        action: DaemonCmd,
    },
}

#[derive(Subcommand)]
enum DaemonCmd {
    /// Run the daemon in the foreground.
    Run,
    /// Start the daemon in the background.
    Start,
    /// Report whether the daemon is running.
    Status,
    /// Stop the running daemon.
    Stop,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;
    match cli.command {
        Cmd::Init => {
            let repo = Repo::init(&cwd)?;
            let id = repo.land(
                Intent { goal: "Initial snapshot".into(), ..Default::default() },
                "cli",
            )?;
            gitio::export_mirror(&repo)?;
            println!("Initialized Lattice repository; initial change {}", id.short());
        }
        Cmd::Status => {
            let repo = Repo::open(&cwd)?;
            let report = repo.status()?;
            if report.added.is_empty() && report.modified.is_empty() && report.deleted.is_empty() {
                println!("clean: working tree matches HEAD");
                return Ok(());
            }
            for p in &report.added {
                println!("added:    {p}");
            }
            for p in &report.modified {
                println!("modified: {p}");
            }
            for p in &report.deleted {
                println!("deleted:  {p}");
            }
            if !report.inferred_ops.is_empty() {
                println!("\ninferred ops:");
                for op in &report.inferred_ops {
                    println!("  {}", describe_op(op));
                }
            }
        }
        Cmd::Land { goal, task, constraint, claim, no_mirror } => {
            let repo = Repo::open(&cwd)?;
            let id = repo.land(
                Intent { goal, task, constraints: constraint, claims: claim },
                "cli",
            )?;
            println!("landed {}", id.short());
            if !no_mirror {
                let n = gitio::export_mirror(&repo)?;
                println!("mirror: {n} commit(s) exported");
            }
        }
        Cmd::Log { full } => {
            let repo = Repo::open(&cwd)?;
            for id in repo.log_ids()?.into_iter().rev() {
                let change = repo.get_change(&id)?;
                println!(
                    "change {}  [{} @ {} via {}]",
                    id.short(),
                    change.provenance.author,
                    change.provenance.when_unix,
                    change.provenance.runtime
                );
                if full {
                    println!("{}", change.human_render.prose);
                    if !change.human_render.unified_diff.is_empty() {
                        println!("{}", change.human_render.unified_diff);
                    }
                    println!();
                } else {
                    println!("  {}", change.intent.goal);
                }
            }
        }
        Cmd::Why { symbol } => {
            let repo = Repo::open(&cwd)?;
            for (id, change, touches) in repo.why(&symbol)? {
                println!("change {}  goal: {}", id.short(), change.intent.goal);
                for t in touches {
                    println!("  {t}");
                }
            }
        }
        Cmd::Redact { hash, reason } => {
            let repo = Repo::open(&cwd)?;
            repo.redact(&Hash(hash.clone()), &reason)?;
            println!("redacted {hash}");
        }
        Cmd::Import { source } => {
            let repo = Repo::open(&cwd)?;
            let n = gitio::import_git(&repo, &source)?;
            println!("imported {n} commit(s) as changes");
            let m = gitio::export_mirror(&repo)?;
            println!("mirror: {m} commit(s) exported");
        }
        Cmd::Mirror { verify } => {
            let repo = Repo::open(&cwd)?;
            if verify {
                let mismatches = gitio::verify_mirror(&repo)?;
                if mismatches.is_empty() {
                    println!("mirror OK: checkout is byte-identical to HEAD");
                } else {
                    for m in &mismatches {
                        println!("MISMATCH {m}");
                    }
                    anyhow::bail!("mirror fidelity check failed ({} mismatches)", mismatches.len());
                }
            } else {
                let n = gitio::export_mirror(&repo)?;
                println!("mirror: {n} commit(s) exported");
            }
        }
        Cmd::Daemon { action } => match action {
            DaemonCmd::Run => daemon::run(&cwd)?,
            DaemonCmd::Start => daemon::start(&cwd)?,
            DaemonCmd::Status => daemon::status(&cwd)?,
            DaemonCmd::Stop => daemon::stop(&cwd)?,
        },
    }
    Ok(())
}
