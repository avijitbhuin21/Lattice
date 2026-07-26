//! `lat` — the Lattice CLI: init / status / land / log / why / redact /
//! import / mirror / daemon.

mod daemon;
mod serve;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use lattice_core::change::Intent;
use lattice_core::edit_api;
use lattice_core::gitio;
use lattice_core::hash::Hash;
use lattice_core::merge_stack;
use lattice_core::query;
use lattice_core::repo::{describe_op, Repo};
use lattice_core::session;
use lattice_core::workspace::Workspace;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

/// Outcome exit codes: 0 landed clean, 1 operational error, 2 diverged,
/// 3 gate red, 4 held for review by policy.
const EXIT_DIVERGED: u8 = 2;
const EXIT_GATE_RED: u8 = 3;
const EXIT_NEEDS_REVIEW: u8 = 4;

/// Version of the `--json` envelope. Every machine-readable payload carries
/// it; fields are only ever added within a schema version.
const JSON_SCHEMA: u32 = 1;

static EXIT_CODE: AtomicU8 = AtomicU8::new(0);
static JSON_MODE: AtomicBool = AtomicBool::new(false);
static COMMAND_PATH: OnceLock<String> = OnceLock::new();

/// Record a non-zero outcome code for the process to exit with.
fn set_exit(code: u8) {
    EXIT_CODE.store(code, Ordering::Relaxed);
}

/// True when the caller asked for machine-readable output.
fn json_mode() -> bool {
    JSON_MODE.load(Ordering::Relaxed)
}

/// Print one result envelope: the caller's fields plus schema and command.
fn emit(mut body: Value) {
    let map = body.as_object_mut().expect("json body is an object");
    map.insert("schema".into(), json!(JSON_SCHEMA));
    map.insert(
        "command".into(),
        json!(COMMAND_PATH.get().map(String::as_str).unwrap_or("lat")),
    );
    match serde_json::to_string(&body) {
        Ok(line) => println!("{line}"),
        Err(e) => eprintln!("lat: could not serialize output: {e}"),
    }
}

/// The full subcommand path as invoked, e.g. `ws land`.
fn command_path(matches: &clap::ArgMatches) -> String {
    let mut parts = Vec::new();
    let mut current = matches.subcommand();
    while let Some((name, sub)) = current {
        parts.push(name.to_string());
        current = sub.subcommand();
    }
    parts.join(" ")
}

#[derive(Parser)]
#[command(name = "lat", about = "Lattice — agent-first version control", version)]
struct Cli {
    /// Author recorded on changes (overrides LAT_AUTHOR).
    #[arg(long, global = true)]
    author: Option<String>,
    /// Session recorded on changes, traces and read-sets (overrides
    /// LAT_SESSION).
    #[arg(long, global = true)]
    session: Option<String>,
    /// Emit machine-readable JSON instead of prose (the integration
    /// contract; see HOW-TO-USE.md §4).
    #[arg(long, global = true)]
    json: bool,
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
        /// Export, then push the mirror. Takes a remote name or a URL/path
        /// (stored as `origin`); defaults to `origin`.
        #[arg(long, num_args = 0..=1, default_missing_value = "origin")]
        push: Option<String>,
    },
    /// Run or control the local daemon.
    Daemon {
        #[command(subcommand)]
        action: DaemonCmd,
    },
    /// Copy-on-write workspaces (§3.6).
    Ws {
        #[command(subcommand)]
        action: WsCmd,
    },
    /// First-class divergences.
    Div {
        #[command(subcommand)]
        action: DivCmd,
    },
    /// Resolve a divergence: open materializes both sides' intents and the
    /// marked conflicts; --done lands the resolution as a change.
    Resolve {
        id: String,
        #[arg(long)]
        done: bool,
        #[arg(short = 'm', long, default_value = "")]
        goal: String,
    },
    /// Retract a landed change: land its inverse with a structured reason.
    Retract {
        change: String,
        #[arg(short = 'm', long)]
        reason: String,
    },
    /// Run a shell command and capture its file delta as one atomic,
    /// lower-confidence change (§3.3.2).
    Run {
        #[arg(trailing_var_arg = true, required = true)]
        cmdline: Vec<String>,
    },
    /// Transactional multi-file edit session (§4.8).
    Tx {
        #[command(subcommand)]
        action: TxCmd,
    },
    /// File outline: declaration signatures only (query engine, §4.1).
    Outline {
        path: String,
        #[arg(long)]
        as_of: Option<String>,
    },
    /// Single-symbol definition read with context.
    Def {
        symbol: String,
        #[arg(long)]
        as_of: Option<String>,
    },
    /// References to a symbol: locations + excerpts.
    Refs {
        symbol: String,
        #[arg(long)]
        as_of: Option<String>,
    },
    /// Symbol-granular summary of what changed between two states.
    Delta { from: String, to: String },
    /// History query over changes, symbols, intents, agents, evidence (§3.5).
    Query {
        #[arg(long)]
        author: Option<String>,
        #[arg(long)]
        runtime: Option<String>,
        #[arg(long)]
        goal: Option<String>,
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        symbol: Option<String>,
        #[arg(long)]
        claim: Option<String>,
        #[arg(long)]
        verifier: Option<String>,
        /// With --verifier: only changes where it failed.
        #[arg(long)]
        red: bool,
        #[arg(long)]
        since: Option<String>,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Regression query: which change made this verifier start failing.
    Broke { verifier: String },
    /// Run the verification gate against a landed change and attach the
    /// evidence (post-land verification).
    Verify {
        /// Change to verify (default: HEAD).
        change: Option<String>,
    },
    /// Structured edit API: typed operations in, no text diffing.
    Edit {
        #[command(subcommand)]
        action: EditCmd,
    },
    /// Read the event stream (append-only; use the daemon to subscribe).
    Events {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        since_seq: Option<u64>,
    },
    /// Read-set operations (§4.11): tracked, expiring beliefs.
    Reads {
        #[command(subcommand)]
        action: ReadsCmd,
    },
    /// Create a proposal from a workspace (change + claims).
    Propose {
        workspace: String,
        #[arg(short = 'm', long)]
        goal: String,
        #[arg(long)]
        claim: Vec<String>,
    },
    /// Manage proposals: list, land (gate + policy), auto-land greens.
    Proposal {
        #[command(subcommand)]
        action: ProposalCmd,
    },
    /// Batched speculative verification with bisect-on-red (§3.4.1).
    Batch {
        /// Proposal id prefixes to batch (default: all open).
        ids: Vec<String>,
    },
    /// Tournament merge (§4.4): verify all candidates, land the best.
    Tournament {
        /// Proposal id prefixes competing.
        ids: Vec<String>,
    },
    /// Trust/track-record per author identity (§4.5).
    Trust,
    /// Advisory drift dashboard: metric trends, worsening changes (§4.13).
    Advisory {
        /// List landed changes with worsening advisory trends (review routing).
        #[arg(long)]
        worsening: bool,
    },
    /// Knowledge layer: durable, versioned, queryable project facts (§4.3).
    Know {
        #[command(subcommand)]
        action: KnowCmd,
    },
    /// Serve the human view: web UI + JSON API on localhost (Phase 5).
    Serve {
        /// Port to bind on 127.0.0.1 (0 = ephemeral).
        #[arg(short, long, default_value_t = 7420)]
        port: u16,
    },
    /// Federation: named remote stores behind explicit trust boundaries.
    Fed {
        #[command(subcommand)]
        action: FedCmd,
    },
    /// Cross-store atomic land: two-phase, all-or-nothing (§4.12).
    Atomic {
        /// Participants as `store-path:proposal-id-prefix` pairs.
        parts: Vec<String>,
        /// Land even where policy demands review (human approval).
        #[arg(long)]
        override_review: bool,
        /// Report (and clear where provably safe) a journal left by a land
        /// that crashed mid-commit, instead of landing anything.
        #[arg(long)]
        recover: bool,
        /// With `--recover`: also drop a journal whose commit never ran.
        #[arg(long)]
        discard: bool,
    },
    /// Semantic code search over the store's own incremental index (§4.2).
    Search {
        /// Natural-language or code query.
        query: String,
        /// Number of hits to return.
        #[arg(short, long, default_value_t = 10)]
        k: usize,
        /// Only refresh the index (per-change incremental), don't search.
        #[arg(long)]
        reindex: bool,
    },
    /// Show the effective land policy (from HEAD) or check a workspace.
    Policy,
    /// Capability tokens: mint, delegate downward, check (§4.6).
    Cap {
        #[command(subcommand)]
        action: CapCmd,
    },
    /// Session traces: capability-guarded reads, retention GC (§3.3.3).
    Trace {
        #[command(subcommand)]
        action: TraceCmd,
    },
    /// Sync with another Lattice store (order-independent objects,
    /// linearizable land gate with loser re-verification — §3.10).
    Sync {
        remote: PathBuf,
        /// Push local changes into the remote (default: pull).
        #[arg(long)]
        push: bool,
    },
    /// Verifier reliability: stats, flakiness, quarantine (§3.7).
    Verifier {
        #[command(subcommand)]
        action: VerifierCmd,
    },
    /// Evidence for a change; --diff shows what's newly failing.
    Evidence {
        change: String,
        #[arg(long)]
        diff: Option<String>,
    },
    /// Rate/anomaly signals on the event stream.
    Anomalies {
        #[arg(long, default_value_t = 3600)]
        window_secs: u64,
        #[arg(long, default_value_t = 20)]
        max_lands: usize,
    },
}

#[derive(Subcommand)]
enum FedCmd {
    /// Register a remote store behind an explicit boundary.
    Add {
        name: String,
        path: String,
        /// Trust boundary: trusted | gated | review.
        #[arg(long, default_value = "gated")]
        boundary: String,
    },
    /// List remotes and their boundaries.
    List,
    /// Remove a remote.
    Rm { name: String },
    /// Pull a remote's history through its trust boundary.
    Pull { name: String },
    /// Push into a remote, honoring the boundary IT declares for us.
    Push { name: String },
}

#[derive(Subcommand)]
enum KnowCmd {
    /// Add or update a fact; lands as a policy-gated change (§3.8).
    Set {
        /// Stable fact id (slug); reusing an id updates the fact.
        id: String,
        statement: String,
        /// Tags for querying (repeatable).
        #[arg(long)]
        tag: Vec<String>,
        /// Path glob this fact applies to.
        #[arg(long)]
        scope: Option<String>,
    },
    /// Retract a fact with a structured reason (§3.4.2); the fact stays visible as retracted.
    Retract {
        id: String,
        #[arg(short = 'm', long)]
        reason: String,
    },
    /// List facts, filtered by tag / applicable path / free text.
    List {
        #[arg(long)]
        tag: Option<String>,
        /// Show only facts whose scope covers this path.
        #[arg(long)]
        path: Option<String>,
        /// Free-text filter over id + statement.
        #[arg(long)]
        find: Option<String>,
        /// Include retracted facts.
        #[arg(long)]
        retracted: bool,
        /// Read the layer as of a change id (time travel).
        #[arg(long)]
        as_of: Option<String>,
    },
    /// Show one fact in full, with provenance.
    Show {
        id: String,
        #[arg(long)]
        as_of: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProposalCmd {
    List,
    /// Land one proposal through merge + gate + policy.
    Land {
        id: String,
        /// Land even when policy demands review (human approval).
        #[arg(long)]
        approve: bool,
    },
    /// Auto-land every open proposal that is green and policy-allowed.
    Auto,
}

#[derive(Subcommand)]
enum CapCmd {
    Mint {
        #[arg(long)]
        scope: Vec<String>,
        #[arg(long, default_value_t = 3600)]
        ttl_secs: u64,
    },
    Delegate {
        token: String,
        #[arg(long)]
        scope: Vec<String>,
        #[arg(long, default_value_t = 3600)]
        ttl_secs: u64,
    },
    Check { token: String, scope: String },
}

#[derive(Subcommand)]
enum TraceCmd {
    /// Read a session trace (requires a trace:read capability).
    Show {
        session: String,
        #[arg(long)]
        cap: String,
    },
    /// Delete traces older than the policy's retention window.
    Gc,
}

#[derive(Subcommand)]
enum VerifierCmd {
    Stats,
    Quarantine { name: String },
    Release { name: String },
}

#[derive(Subcommand)]
enum EditCmd {
    /// Rename a declaration (optionally rewriting all references).
    Rename {
        path: String,
        name: String,
        new_name: String,
        #[arg(long)]
        refs: bool,
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Replace a declaration's body.
    ReplaceBody {
        path: String,
        name: String,
        new_body: String,
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Add a top-level declaration.
    Add {
        path: String,
        text: String,
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Delete a top-level declaration.
    Delete {
        path: String,
        name: String,
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Move a top-level declaration to another file.
    Move {
        from: String,
        to: String,
        name: String,
        #[arg(short = 'm', long)]
        goal: String,
    },
}

#[derive(Subcommand)]
enum ReadsCmd {
    /// List this session's recorded reads.
    List,
    /// Show reads whose premises changed since they were read.
    Stale,
    /// Clear this session's read-set.
    Clear,
}

#[derive(Subcommand)]
enum WsCmd {
    /// Create a workspace: O(1) pointer + empty overlay, no file copies.
    New { name: String },
    /// List workspaces.
    List,
    /// Materialize the workspace tree lazily (all files, or --path).
    Open {
        name: String,
        #[arg(long)]
        path: Vec<String>,
    },
    /// Reconcile against the stat cache and show the overlay.
    Status { name: String },
    /// Record a watcher hint: force a rehash of one path on next reconcile.
    Hint { name: String, path: String },
    /// Land the workspace through the three-layer merge stack.
    Land {
        name: String,
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Delete a workspace.
    Rm { name: String },
    /// Garbage-collect clean, idle workspaces.
    Gc {
        /// Only collect workspaces idle at least this many seconds.
        #[arg(long, default_value_t = 0)]
        idle_secs: u64,
    },
    /// Probe the materialization capability ladder (§3.6.1 tiers).
    Tiers,
}

#[derive(Subcommand)]
enum DivCmd {
    /// List divergences and their status.
    List,
    /// Show one divergence: conflicts, hidden conflicts, both intents.
    Show { id: String },
}

#[derive(Subcommand)]
enum TxCmd {
    /// Open a transaction (snapshot the rollback point).
    Begin,
    /// Verify and land the transaction atomically.
    Commit {
        #[arg(short = 'm', long)]
        goal: String,
    },
    /// Roll the working tree back to the transaction's start state.
    Abort,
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

/// Resolve the acting identity once: explicit flags win over the
/// environment, and the result is what every later call attributes to.
fn install_identity(author: Option<&str>, session: Option<&str>) {
    if author.is_none() && session.is_none() {
        return;
    }
    let mut identity = lattice_core::identity::Identity::from_env();
    if let Some(author) = author {
        identity.author = author.to_string();
    }
    if let Some(session) = session {
        identity.session = Some(session.to_string());
    }
    lattice_core::identity::set_process_default(identity);
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::from(EXIT_CODE.load(Ordering::Relaxed)),
        Err(err) => {
            if json_mode() {
                emit(json!({"ok": false, "error": format!("{err:#}")}));
            } else {
                eprintln!("error: {err:#}");
            }
            std::process::ExitCode::from(1)
        }
    }
}

fn run() -> Result<()> {
    let matches = <Cli as clap::CommandFactory>::command().get_matches();
    let path = command_path(&matches);
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches(&matches)?;
    COMMAND_PATH.set(path).ok();
    JSON_MODE.store(cli.json, Ordering::Relaxed);
    install_identity(cli.author.as_deref(), cli.session.as_deref());
    let cwd = std::env::current_dir()?;
    match cli.command {
        Cmd::Init => {
            let repo = Repo::init(&cwd)?;
            let id = repo.land(
                Intent { goal: "Initial snapshot".into(), ..Default::default() },
                "cli",
            )?;
            let mirrored = gitio::export_mirror(&repo)?;
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "root": repo.root.display().to_string(),
                    "change_id": id.0,
                    "mirror_commits": mirrored,
                }));
            } else {
                println!("Initialized Lattice repository; initial change {}", id.short());
            }
        }
        Cmd::Status => {
            let repo = Repo::open(&cwd)?;
            let report = repo.status()?;
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "clean": report.added.is_empty()
                        && report.modified.is_empty()
                        && report.deleted.is_empty(),
                    "added": report.added,
                    "modified": report.modified,
                    "deleted": report.deleted,
                    "ops": report.inferred_ops.iter().map(describe_op).collect::<Vec<_>>(),
                    "workdir_drift": report.workdir_drift,
                }));
                return Ok(());
            }
            let print_drift = |drift: &[String]| {
                if drift.is_empty() {
                    return;
                }
                println!(
                    "\n{} file(s) differ from HEAD and were not synced:",
                    drift.len()
                );
                for p in drift {
                    println!("  drift:  {p}");
                }
            };
            if report.added.is_empty() && report.modified.is_empty() && report.deleted.is_empty() {
                println!("clean: working tree matches HEAD");
                print_drift(&report.workdir_drift);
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
            print_drift(&report.workdir_drift);
        }
        Cmd::Land { goal, task, constraint, claim, no_mirror } => {
            let repo = Repo::open(&cwd)?;
            lattice_core::readset::enforce_fresh_reads(&repo)?;
            let id = repo.land(
                Intent { goal, task, constraints: constraint, claims: claim, ..Default::default() },
                "cli",
            )?;
            lattice_core::readset::notify_invalidation(&repo, &id)?;
            let mirrored = if no_mirror { None } else { Some(gitio::export_mirror(&repo)?) };
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "outcome": "landed",
                    "change_id": id.0,
                    "mirror_commits": mirrored,
                }));
            } else {
                println!("landed {}", id.short());
                if let Some(n) = mirrored {
                    println!("mirror: {n} commit(s) exported");
                }
            }
        }
        Cmd::Log { full } => {
            let repo = Repo::open(&cwd)?;
            if json_mode() {
                let mut changes = Vec::new();
                for id in repo.log_ids()?.into_iter().rev() {
                    let change = repo.get_change(&id)?;
                    let mut entry = json!({
                        "change_id": id.0,
                        "goal": change.intent.goal,
                        "author": change.provenance.author,
                        "when_unix": change.provenance.when_unix,
                        "runtime": change.provenance.runtime,
                    });
                    if full {
                        entry["prose"] = json!(change.human_render.prose);
                        entry["unified_diff"] = json!(change.human_render.unified_diff);
                    }
                    changes.push(entry);
                }
                emit(json!({"ok": true, "changes": changes}));
                return Ok(());
            }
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
            let hits = repo.why(&symbol)?;
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "symbol": symbol,
                    "changes": hits.iter().map(|(id, change, touches)| json!({
                        "change_id": id.0,
                        "goal": change.intent.goal,
                        "touches": touches,
                    })).collect::<Vec<_>>(),
                }));
                return Ok(());
            }
            for (id, change, touches) in hits {
                println!("change {}  goal: {}", id.short(), change.intent.goal);
                for t in touches {
                    println!("  {t}");
                }
            }
        }
        Cmd::Redact { hash, reason } => {
            let repo = Repo::open(&cwd)?;
            repo.redact(&Hash::parse(&hash)?, &reason)?;
            println!("redacted {hash}");
        }
        Cmd::Import { source } => {
            let repo = Repo::open(&cwd)?;
            let n = gitio::import_git(&repo, &source)?;
            println!("imported {n} commit(s) as changes");
            let m = gitio::export_mirror(&repo)?;
            println!("mirror: {m} commit(s) exported");
        }
        Cmd::Mirror { verify, push } => {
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
            } else if let Some(remote) = push {
                let n = gitio::export_mirror(&repo)?;
                println!("mirror: {n} commit(s) exported");
                let name = gitio::push_mirror(&repo, &remote)?;
                println!("mirror pushed to {name}");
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
        Cmd::Ws { action } => handle_ws(&cwd, action)?,
        Cmd::Div { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                DivCmd::List => {
                    let entries = merge_stack::list_divergences(&repo)?;
                    if json_mode() {
                        emit(json!({
                            "ok": true,
                            "divergences": entries.iter().map(|e| json!({
                                "divergence_id": e.id.0,
                                "status": e.status,
                                "resolved_by": e.resolved_by.as_ref().map(|h| h.0.clone()),
                                "created_unix": e.created_unix,
                            })).collect::<Vec<_>>(),
                        }));
                        return Ok(());
                    }
                    for entry in entries {
                        println!("{}  {}", entry.id.short(), entry.status);
                    }
                }
                DivCmd::Show { id } => {
                    let id = resolve_div_id(&repo, &id)?;
                    let div = merge_stack::get_divergence(&repo, &id)?;
                    if json_mode() {
                        emit(json!({
                            "ok": true,
                            "divergence_id": id.0,
                            "ours_goals": div.ours_goals,
                            "theirs_goal": div.theirs_goal,
                            "conflicts": div.conflicts.iter().map(|c| c.path.clone())
                                .collect::<Vec<_>>(),
                            "hidden": div.hidden,
                            "checks": div.checks,
                        }));
                        return Ok(());
                    }
                    println!("divergence {}", id.short());
                    println!("ours (landed): {:?}", div.ours_goals);
                    println!("theirs: {}", div.theirs_goal);
                    for c in &div.conflicts {
                        println!("conflict: {}", c.path);
                    }
                    if !div.hidden.is_empty() {
                        println!("hidden conflicts: {}", div.hidden.join(", "));
                    }
                    if !div.checks.is_empty() {
                        println!("failed result checks: {}", div.checks.join(", "));
                    }
                }
            }
        }
        Cmd::Resolve { id, done, goal } => {
            let repo = Repo::open(&cwd)?;
            let id = resolve_div_id(&repo, &id)?;
            if !done {
                let dir = merge_stack::open_resolution(&repo, &id)?;
                if json_mode() {
                    emit(json!({
                        "ok": true,
                        "divergence_id": id.0,
                        "resolution_dir": dir.display().to_string(),
                    }));
                } else {
                    println!("conflicts materialized in {}", dir.display());
                    println!("edit the files (remove all markers), then: lat resolve {} --done -m <goal>", id.short());
                }
            } else {
                if goal.is_empty() {
                    anyhow::bail!("--done requires -m <goal>");
                }
                let prev_head = repo.head()?;
                report_land(&repo, prev_head, merge_stack::finish_resolution(&repo, &id, goal)?)?;
            }
        }
        Cmd::Retract { change, reason } => {
            let repo = Repo::open(&cwd)?;
            let target = resolve_change_id(&repo, &change)?;
            let prev_head = repo.head()?;
            report_land(&repo, prev_head, merge_stack::retract(&repo, &target, &reason)?)?;
        }
        Cmd::Run { cmdline } => {
            let repo = Repo::open(&cwd)?;
            let cmd = cmdline.join(" ");
            match session::capture_command(&repo, &cmd)? {
                session::CaptureOutcome::Landed(id) => {
                    gitio::export_mirror(&repo)?;
                    if json_mode() {
                        emit(json!({"ok": true, "outcome": "landed", "change_id": id.0}));
                    } else {
                        println!("captured command as change {} (lower-confidence tier)", id.short());
                    }
                }
                session::CaptureOutcome::NoChanges => {
                    if json_mode() {
                        emit(json!({"ok": true, "outcome": "no_changes"}));
                    } else {
                        println!("command made no file changes");
                    }
                }
                session::CaptureOutcome::GateFailed(evidence) => {
                    if json_mode() {
                        emit(json!({
                            "ok": false,
                            "outcome": "gate_failed",
                            "gate": gate_json(&evidence),
                        }));
                    } else {
                        print_gate_failure(&evidence);
                        eprintln!("verification gate rejected the post-command state");
                    }
                    set_exit(EXIT_GATE_RED);
                }
            }
        }
        Cmd::Tx { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                TxCmd::Begin => {
                    session::tx_begin(&repo)?;
                    println!("transaction open — edit freely, then commit or abort");
                }
                TxCmd::Commit { goal } => {
                    lattice_core::readset::enforce_fresh_reads(&repo)?;
                    let intent = Intent { goal, ..Default::default() };
                    match session::tx_commit(&repo, intent)? {
                        session::CaptureOutcome::Landed(id) => {
                            println!("tx committed as {}", id.short());
                            lattice_core::readset::notify_invalidation(&repo, &id)?;
                            gitio::export_mirror(&repo)?;
                        }
                        session::CaptureOutcome::NoChanges => println!("nothing to commit"),
                        session::CaptureOutcome::GateFailed(evidence) => {
                            print_gate_failure(&evidence);
                            eprintln!("gate red — tx stays open (fix and retry, or abort)");
                            set_exit(EXIT_GATE_RED);
                        }
                    }
                }
                TxCmd::Abort => {
                    let n = session::tx_abort(&repo)?;
                    println!("tx aborted; {n} path(s) restored");
                }
            }
        }
        Cmd::Outline { path, as_of } => {
            let repo = Repo::open(&cwd)?;
            let as_of = as_of.map(|p| resolve_change_id(&repo, &p)).transpose()?;
            for entry in query::outline(&repo, &path, as_of.as_ref())? {
                println!("{}:{}-{}  {}", entry.kind, entry.start_line, entry.end_line, entry.signature);
            }
        }
        Cmd::Def { symbol, as_of } => {
            let repo = Repo::open(&cwd)?;
            let as_of = as_of.map(|p| resolve_change_id(&repo, &p)).transpose()?;
            for hit in query::definition(&repo, &symbol, as_of.as_ref())? {
                println!("{}:{} ({})", hit.path, hit.start_line, hit.kind);
                println!("{}", hit.text);
            }
        }
        Cmd::Refs { symbol, as_of } => {
            let repo = Repo::open(&cwd)?;
            let as_of = as_of.map(|p| resolve_change_id(&repo, &p)).transpose()?;
            for hit in query::references(&repo, &symbol, as_of.as_ref())? {
                println!("{}:{}  {}", hit.path, hit.line, hit.excerpt);
            }
        }
        Cmd::Delta { from, to } => {
            let repo = Repo::open(&cwd)?;
            let from = resolve_change_id(&repo, &from)?;
            let to = resolve_change_id(&repo, &to)?;
            for line in query::delta(&repo, &from, &to)? {
                println!("{line}");
            }
        }
        Cmd::Query { author, runtime, goal, task, symbol, claim, verifier, red, since, limit } => {
            let repo = Repo::open(&cwd)?;
            let since = since.map(|p| resolve_change_id(&repo, &p)).transpose()?;
            let q = query::HistoryQuery {
                author,
                runtime,
                goal_contains: goal,
                task,
                symbol,
                claim_contains: claim,
                verifier,
                verifier_red: red,
                since,
                limit,
            };
            for hit in query::history(&repo, &q)? {
                println!(
                    "{}  [{} via {}] {}  {}",
                    hit.id.short(),
                    hit.author,
                    hit.runtime,
                    hit.goal,
                    hit.evidence.join(" ")
                );
            }
        }
        Cmd::Broke { verifier } => {
            let repo = Repo::open(&cwd)?;
            match query::which_broke(&repo, &verifier)? {
                Some(id) => {
                    let change = repo.get_change(&id)?;
                    println!("{} broke at change {}: {}", verifier, id.short(), change.intent.goal);
                }
                None => println!("{verifier} has no recorded green->red transition"),
            }
        }
        Cmd::Verify { change } => {
            let repo = Repo::open(&cwd)?;
            let id = match change {
                Some(prefix) => resolve_change_id(&repo, &prefix)?,
                None => repo.head()?.context("no HEAD")?,
            };
            let target = repo.get_change(&id)?;
            let files = lattice_core::snapshot::flatten_tree(&repo.store, &target.tree)?;
            let (_, evidence, green) = lattice_core::gate::run_gate_with(&repo, &files, &[], true)?;
            print_gate_failure(&evidence);
            lattice_core::events::attach_evidence(&repo, &id, evidence)?;
            println!(
                "verified {} — {}",
                id.short(),
                if green { "all green" } else { "RED" }
            );
        }
        Cmd::Edit { action } => {
            let repo = Repo::open(&cwd)?;
            let (edits, goal) = match action {
                EditCmd::Rename { path, name, new_name, refs, goal } => (
                    vec![edit_api::EditOp::Rename { path, name, new_name, rename_refs: refs }],
                    goal,
                ),
                EditCmd::ReplaceBody { path, name, new_body, goal } => {
                    (vec![edit_api::EditOp::ReplaceBody { path, name, new_body }], goal)
                }
                EditCmd::Add { path, text, goal } => {
                    (vec![edit_api::EditOp::AddDecl { path, text }], goal)
                }
                EditCmd::Delete { path, name, goal } => {
                    (vec![edit_api::EditOp::DeleteDecl { path, name }], goal)
                }
                EditCmd::Move { from, to, name, goal } => {
                    (vec![edit_api::EditOp::MoveDecl { from, to, name }], goal)
                }
            };
            lattice_core::readset::enforce_fresh_reads(&repo)?;
            let intent = Intent { goal, ..Default::default() };
            let id = edit_api::edit_and_land(&repo, &edits, intent)?;
            lattice_core::readset::notify_invalidation(&repo, &id)?;
            println!("landed {} (typed ops captured at write time)", id.short());
            gitio::export_mirror(&repo)?;
        }
        Cmd::Events { kind, since_seq } => {
            let repo = Repo::open(&cwd)?;
            let filter = lattice_core::events::EventFilter { kind, path_contains: None, since_seq };
            for event in lattice_core::events::read_events(&repo, Some(&filter))? {
                println!("#{} {} [{}] {}", event.seq, event.kind, event.session, event.payload);
            }
        }
        Cmd::Reads { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                ReadsCmd::List => {
                    for read in lattice_core::readset::list_reads(&repo)? {
                        println!("{}  as of {}", read.key, read.as_of.short());
                    }
                }
                ReadsCmd::Stale => {
                    let session = lattice_core::identity::current().session_label();
                    let stale = lattice_core::readset::stale_reads(&repo, &session)?;
                    if stale.is_empty() {
                        println!("all reads fresh");
                    }
                    for s in stale {
                        println!("STALE {}  read at {}  changed by {}", s.key, s.read_as_of.short(), s.invalidated_by.short());
                    }
                }
                ReadsCmd::Clear => {
                    lattice_core::readset::clear_reads(&repo)?;
                    println!("read-set cleared");
                }
            }
        }
        Cmd::Propose { workspace, goal, claim } => {
            let repo = Repo::open(&cwd)?;
            let intent = Intent { goal, claims: claim, ..Default::default() };
            let id = lattice_core::proposal::propose_workspace(&repo, &workspace, intent)?;
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "proposal_id": id.0,
                    "status": "open",
                    "workspace": workspace,
                }));
            } else {
                println!("proposal {} created (open)", id.short());
            }
        }
        Cmd::Proposal { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                ProposalCmd::List => {
                    let entries = lattice_core::proposal::list(&repo)?;
                    if json_mode() {
                        emit(json!({
                            "ok": true,
                            "proposals": entries.iter().map(|e| json!({
                                "proposal_id": e.id.0,
                                "status": e.status,
                                "landed_as": e.landed_as.as_ref().map(|h| h.0.clone()),
                                "notes": e.notes,
                            })).collect::<Vec<_>>(),
                        }));
                        return Ok(());
                    }
                    for entry in entries {
                        let landed = entry
                            .landed_as
                            .map(|h| format!(" -> {}", h.short()))
                            .unwrap_or_default();
                        println!("{}  {}{}  {}", entry.id.short(), entry.status, landed, entry.notes.join("; "));
                    }
                }
                ProposalCmd::Land { id, approve } => {
                    let id = resolve_proposal_id(&repo, &id)?;
                    let outcome = lattice_core::proposal::land_proposal(&repo, &id, approve)?;
                    report_proposal(&repo, outcome)?;
                }
                ProposalCmd::Auto => {
                    for (id, outcome) in lattice_core::proposal::auto_land(&repo)? {
                        println!("{}: {}", id.short(), outcome);
                    }
                    gitio::export_mirror(&repo)?;
                }
            }
        }
        Cmd::Batch { ids } => {
            let repo = Repo::open(&cwd)?;
            let ids = resolve_proposal_set(&repo, &ids)?;
            let (landed, offenders) = lattice_core::proposal::batch_land(&repo, &ids)?;
            match landed {
                Some(change) => println!("batch landed as {}", change.short()),
                None => println!("nothing landed"),
            }
            for offender in offenders {
                println!("offender isolated by bisect: {}", offender.short());
            }
            gitio::export_mirror(&repo)?;
        }
        Cmd::Tournament { ids } => {
            let repo = Repo::open(&cwd)?;
            let ids = resolve_proposal_set(&repo, &ids)?;
            let (winner, scores) = lattice_core::proposal::tournament(&repo, &ids)?;
            for (id, score, viable) in scores {
                println!("candidate {}: score {} viable {}", id.short(), score, viable);
            }
            println!("winner landed as {}", winner.short());
            gitio::export_mirror(&repo)?;
        }
        Cmd::Trust => {
            let repo = Repo::open(&cwd)?;
            for (author, record) in lattice_core::trust::track_records(&repo)? {
                println!(
                    "{author}: trust {:.2}  (lands {}, green {}, red {}, retracted {}, resolutions {})",
                    record.trust, record.lands, record.green_evidence, record.red_evidence,
                    record.retracted, record.resolutions
                );
            }
        }
        Cmd::Policy => {
            let repo = Repo::open(&cwd)?;
            let policy = lattice_core::policy::effective_policy(&repo)?;
            println!("{}", serde_json::to_string_pretty(&policy)?);
        }
        Cmd::Advisory { worsening } => {
            let repo = Repo::open(&cwd)?;
            if worsening {
                for c in lattice_core::advisory::worsening(&repo)? {
                    println!("{}  {}  {}", c.change.short(), c.author, c.goal);
                    for (verifier, metric, prev, now) in &c.regressions {
                        println!("    {verifier}/{metric}: {prev} -> {now}");
                    }
                }
            } else {
                for t in lattice_core::advisory::trends(&repo)? {
                    let last = t.points.last().map(|p| p.value).unwrap_or(0.0);
                    println!(
                        "{}/{}: {} points, latest {last}, drift {:+}",
                        t.verifier, t.metric, t.points.len(), t.delta
                    );
                }
            }
        }
        Cmd::Fed { action } => {
            let repo = Repo::open(&cwd)?;
            use lattice_core::federation::{self, FederationOutcome};
            let report = |out: FederationOutcome| match out {
                FederationOutcome::Synced(s) => println!("synced: {s:?}"),
                FederationOutcome::Proposed(id) => {
                    println!("review boundary: parked as proposal {} — `lat proposal land`", id.short())
                }
                FederationOutcome::GateRed(reds) => println!("gate red at boundary: {reds:?}"),
            };
            match action {
                FedCmd::Add { name, path, boundary } => {
                    federation::add_remote(&repo, &name, &path, boundary.parse()?)?;
                    println!("remote `{name}` -> {path} [{boundary}]");
                }
                FedCmd::List => {
                    for r in federation::remotes(&repo)? {
                        println!("{}: {} [{:?}]", r.name, r.path, r.boundary);
                    }
                }
                FedCmd::Rm { name } => {
                    federation::remove_remote(&repo, &name)?;
                    println!("removed `{name}`");
                }
                FedCmd::Pull { name } => report(federation::pull(&repo, &name)?),
                FedCmd::Push { name } => report(federation::push(&repo, &name)?),
            }
        }
        Cmd::Atomic { parts, override_review, recover, discard } => {
            use lattice_core::atomic::{atomic_land, AtomicOutcome, RecoveryState};
            if recover {
                let roots: Vec<String> =
                    if parts.is_empty() { vec![cwd.to_string_lossy().into_owned()] } else { parts };
                for root in roots {
                    let repo = Repo::open(std::path::Path::new(&root))?;
                    match lattice_core::atomic::recover(&repo, discard)? {
                        RecoveryState::Clean => println!("{root}: clean (no atomic journal)"),
                        RecoveryState::Committed { txn, change } => {
                            println!("{root}: txn {txn} committed as {change} — journal cleared");
                        }
                        RecoveryState::Interrupted { txn, proposal, stores } => {
                            println!(
                                "{root}: txn {txn} INTERRUPTED before commit (proposal {proposal})"
                            );
                            println!("  participants: {}", stores.join(", "));
                            if discard {
                                println!("  journal discarded on request");
                            } else {
                                println!("  re-run the land, or pass --discard once reconciled");
                            }
                            set_exit(1);
                        }
                    }
                }
                return Ok(());
            }
            let mut repos = Vec::new();
            for part in &parts {
                let (store, prefix) = part
                    .rsplit_once(':')
                    .with_context(|| format!("expected store-path:proposal, got {part}"))?;
                let repo = Repo::open(std::path::Path::new(store))?;
                let id = resolve_proposal_id(&repo, prefix)?;
                repos.push((repo, id));
            }
            let refs: Vec<(&Repo, Hash)> =
                repos.iter().map(|(r, h)| (r, h.clone())).collect();
            match atomic_land(&refs, override_review)? {
                AtomicOutcome::Landed(landed) => {
                    for (store, change) in landed {
                        println!("{store}: landed {}", change.short());
                    }
                }
                AtomicOutcome::Aborted { store, reason } => {
                    println!("ABORTED (nothing landed) — {store}: {reason}");
                    std::process::exit(1);
                }
            }
        }
        Cmd::Know { action } => {
            let repo = Repo::open(&cwd)?;
            use lattice_core::knowledge;
            match action {
                KnowCmd::Set { id, statement, tag, scope } => {
                    let change = knowledge::set_fact(&repo, &id, &statement, tag, scope, "cli")?;
                    println!("fact `{id}` landed as {change}");
                }
                KnowCmd::Retract { id, reason } => {
                    let change = knowledge::retract_fact(&repo, &id, &reason, "cli")?;
                    println!("fact `{id}` retracted in {change}");
                }
                KnowCmd::List { tag, path, find, retracted, as_of } => {
                    let as_of = as_of.map(|p| resolve_change_id(&repo, &p)).transpose()?;
                    let k = knowledge::knowledge_at(&repo, as_of.as_ref())?;
                    for fact in knowledge::query(
                        &k,
                        tag.as_deref(),
                        path.as_deref(),
                        find.as_deref(),
                        retracted,
                    ) {
                        let mark = if fact.retracted.is_some() { " [RETRACTED]" } else { "" };
                        let tags = if fact.tags.is_empty() {
                            String::new()
                        } else {
                            format!("  #{}", fact.tags.join(" #"))
                        };
                        println!("{}{mark}: {}{tags}", fact.id, fact.statement);
                    }
                }
                KnowCmd::Show { id, as_of } => {
                    let as_of = as_of.map(|p| resolve_change_id(&repo, &p)).transpose()?;
                    let k = knowledge::knowledge_at(&repo, as_of.as_ref())?;
                    match k.facts.iter().find(|f| f.id == id) {
                        Some(fact) => println!("{}", serde_json::to_string_pretty(fact)?),
                        None => anyhow::bail!("no fact with id `{id}`"),
                    }
                }
            }
        }
        Cmd::Serve { port } => {
            let repo = Repo::open(&cwd)?;
            serve::run(repo.root, port)?;
        }
        Cmd::Search { query, k, reindex } => {
            let repo = Repo::open(&cwd)?;
            let mut embedder = lattice_core::search::FastEmbedder::new(&repo)?;
            if reindex {
                let stats = lattice_core::search::update_index(&repo, &mut embedder)?;
                println!(
                    "index updated: {} embedded, {} reused, {} removed",
                    stats.embedded, stats.reused, stats.removed
                );
            } else {
                for hit in lattice_core::search::search(&repo, &mut embedder, &query, k)? {
                    let symbol = hit.symbol.as_deref().unwrap_or("(file)");
                    println!("{:.3}  {}:{}  {} {symbol}", hit.score, hit.path, hit.line, hit.kind);
                }
            }
        }
        Cmd::Cap { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                CapCmd::Mint { scope, ttl_secs } => {
                    println!("{}", lattice_core::capability::mint(&repo, &scope, ttl_secs)?);
                }
                CapCmd::Delegate { token, scope, ttl_secs } => {
                    println!("{}", lattice_core::capability::delegate(&repo, &token, &scope, ttl_secs)?);
                }
                CapCmd::Check { token, scope } => {
                    let cap = lattice_core::capability::check(&repo, &token, &scope)?;
                    println!("ok: scope `{scope}` granted (expires {})", cap.expires_unix);
                }
            }
        }
        Cmd::Trace { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                TraceCmd::Show { session, cap } => {
                    for entry in lattice_core::capability::read_trace(&repo, &session, &cap)? {
                        println!("{entry}");
                    }
                }
                TraceCmd::Gc => {
                    let n = lattice_core::capability::gc_traces(&repo)?;
                    println!("removed {n} trace file(s) past retention");
                }
            }
        }
        Cmd::Sync { remote, push } => {
            let local = Repo::open(&cwd)?;
            let remote = lattice_core::sync::open_remote(&remote)?;
            let prev_head = local.head()?;
            let outcome = if push {
                lattice_core::sync::sync_into(&local, &remote)?
            } else {
                lattice_core::sync::sync_into(&remote, &local)?
            };
            println!("sync: {outcome:?}");
            if !push {
                if let Some(prev) = prev_head {
                    report_workdir_sync(local.sync_workdir(&prev)?);
                }
            }
        }
        Cmd::Verifier { action } => {
            let repo = Repo::open(&cwd)?;
            match action {
                VerifierCmd::Stats => {
                    for (name, stat) in lattice_core::gate::load_stats(&repo) {
                        println!(
                            "{name}: runs {} flips {} quarantined {}",
                            stat.runs, stat.flips, stat.quarantined
                        );
                    }
                }
                VerifierCmd::Quarantine { name } => {
                    lattice_core::gate::set_quarantine(&repo, &name, true)?;
                    println!("{name} quarantined to advisory status");
                }
                VerifierCmd::Release { name } => {
                    lattice_core::gate::set_quarantine(&repo, &name, false)?;
                    println!("{name} released from quarantine");
                }
            }
        }
        Cmd::Evidence { change, diff } => {
            let repo = Repo::open(&cwd)?;
            let id = resolve_change_id(&repo, &change)?;
            let all = collect_evidence(&repo, &id)?;
            for e in &all {
                println!(
                    "{}: {}{}{}  {}",
                    e.verifier,
                    if e.passed { "green" } else { "RED" },
                    if e.advisory { " (advisory)" } else { "" },
                    if e.cached { " (cached)" } else { "" },
                    e.failures.join(", ")
                );
            }
            if let Some(other) = diff {
                let other_id = resolve_change_id(&repo, &other)?;
                let old = collect_evidence(&repo, &other_id)?;
                let (newly_failing, newly_passing) = lattice_core::gate::evidence_diff(&old, &all);
                println!("newly failing: {newly_failing:?}");
                println!("newly passing: {newly_passing:?}");
            }
        }
        Cmd::Anomalies { window_secs, max_lands } => {
            let repo = Repo::open(&cwd)?;
            let anomalies = lattice_core::events::detect_anomalies(&repo, window_secs, max_lands)?;
            if anomalies.is_empty() {
                println!("no anomalies in the last {window_secs}s");
            }
            for a in anomalies {
                println!("ANOMALY [{}] session {}: {}", a.kind, a.session, a.detail);
            }
        }
    }
    Ok(())
}

fn collect_evidence(
    repo: &Repo,
    id: &Hash,
) -> Result<Vec<lattice_core::change::VerificationResult>> {
    let mut all = repo.get_change(id)?.evidence;
    if let Some(extra) = lattice_core::events::load_evidence_index(repo)?.get(&id.0) {
        all.extend(extra.clone());
    }
    Ok(all)
}

fn report_proposal(repo: &Repo, outcome: lattice_core::proposal::ProposalOutcome) -> Result<()> {
    use lattice_core::proposal::ProposalOutcome;
    match outcome {
        ProposalOutcome::Landed(change) => {
            gitio::export_mirror(repo)?;
            if json_mode() {
                emit(json!({"ok": true, "outcome": "landed", "change_id": change.0}));
            } else {
                println!("proposal landed as {}", change.short());
            }
        }
        ProposalOutcome::Diverged(div) => {
            if json_mode() {
                emit(json!({"ok": false, "outcome": "diverged", "divergence_id": div.0}));
            } else {
                println!("DIVERGED: {}", div.short());
            }
            set_exit(EXIT_DIVERGED);
        }
        ProposalOutcome::GateRed(reds) => {
            if json_mode() {
                emit(json!({"ok": false, "outcome": "gate_failed", "red_verifiers": reds}));
            } else {
                println!("gate RED: {reds:?} — nothing landed");
            }
            set_exit(EXIT_GATE_RED);
        }
        ProposalOutcome::NeedsReview(reasons) => {
            if json_mode() {
                emit(json!({"ok": false, "outcome": "needs_review", "reasons": reasons}));
            } else {
                println!("needs review (policy):");
                for reason in reasons {
                    println!("  - {reason}");
                }
            }
            set_exit(EXIT_NEEDS_REVIEW);
        }
    }
    Ok(())
}

fn resolve_proposal_id(repo: &Repo, prefix: &str) -> Result<Hash> {
    let matches: Vec<Hash> = lattice_core::proposal::list(repo)?
        .into_iter()
        .map(|e| e.id)
        .filter(|h| h.0.starts_with(prefix))
        .collect();
    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        0 => anyhow::bail!("no proposal matches {prefix}"),
        _ => anyhow::bail!("ambiguous proposal id {prefix}"),
    }
}

fn resolve_proposal_set(repo: &Repo, prefixes: &[String]) -> Result<Vec<Hash>> {
    if prefixes.is_empty() {
        return Ok(lattice_core::proposal::list(repo)?
            .into_iter()
            .filter(|e| e.status == "open")
            .map(|e| e.id)
            .collect());
    }
    prefixes.iter().map(|p| resolve_proposal_id(repo, p)).collect()
}

fn handle_ws(cwd: &std::path::Path, action: WsCmd) -> Result<()> {
    let repo = Repo::open(cwd)?;
    match action {
        WsCmd::New { name } => {
            Workspace::create(&repo, &name)?;
            if json_mode() {
                emit(json!({"ok": true, "workspace": name}));
            } else {
                println!("workspace {name} created (O(1): pointer + empty overlay)");
            }
        }
        WsCmd::List => {
            let mut listed = Vec::new();
            for name in Workspace::list(&repo)? {
                let ws = Workspace::open(&repo, &name)?;
                if json_mode() {
                    listed.push(json!({"workspace": name, "base": ws.manifest.base.0}));
                } else {
                    println!("{name}  base={}", ws.manifest.base.short());
                }
            }
            if json_mode() {
                emit(json!({"ok": true, "workspaces": listed}));
            }
        }
        WsCmd::Open { name, path } => {
            let mut ws = Workspace::open(&repo, &name)?;
            let paths = if path.is_empty() { None } else { Some(path.as_slice()) };
            let n = ws.materialize(&repo, paths)?;
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "workspace": name,
                    "materialized": n,
                    "tree_dir": ws.tree_dir().display().to_string(),
                }));
            } else {
                println!("materialized {n} file(s) into {}", ws.tree_dir().display());
            }
        }
        WsCmd::Status { name } => {
            let mut ws = Workspace::open(&repo, &name)?;
            let overlay = ws.reconcile(&repo)?;
            if json_mode() {
                let changed: Vec<&String> =
                    overlay.iter().filter(|(_, e)| e.is_some()).map(|(p, _)| p).collect();
                let deleted: Vec<&String> =
                    overlay.iter().filter(|(_, e)| e.is_none()).map(|(p, _)| p).collect();
                emit(json!({
                    "ok": true,
                    "workspace": name,
                    "clean": overlay.is_empty(),
                    "changed": changed,
                    "deleted": deleted,
                }));
                return Ok(());
            }
            if overlay.is_empty() {
                println!("workspace {name} is clean against its base");
            }
            for (path, entry) in overlay {
                match entry {
                    Some(_) => println!("changed: {path}"),
                    None => println!("deleted: {path}"),
                }
            }
        }
        WsCmd::Hint { name, path } => {
            let mut ws = Workspace::open(&repo, &name)?;
            ws.hint(&path)?;
            println!("hint recorded for {path}");
        }
        WsCmd::Land { name, goal } => {
            let intent = Intent { goal, ..Default::default() };
            lattice_core::readset::enforce_fresh_reads(&repo)?;
            let prev_head = repo.head()?;
            report_land(&repo, prev_head, merge_stack::land_workspace(&repo, &name, intent)?)?;
        }
        WsCmd::Rm { name } => {
            Workspace::open(&repo, &name)?.remove(&repo)?;
            println!("workspace {name} removed");
        }
        WsCmd::Gc { idle_secs } => {
            let removed = lattice_core::workspace::gc(&repo, idle_secs)?;
            println!("collected {} workspace(s): {removed:?}", removed.len());
        }
        WsCmd::Tiers => {
            let report = lattice_core::workspace::probe_tiers(&repo)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
    }
    Ok(())
}

fn report_land(
    repo: &Repo,
    prev_head: Option<Hash>,
    outcome: merge_stack::LandOutcome,
) -> Result<()> {
    match outcome {
        merge_stack::LandOutcome::Landed(id) => {
            lattice_core::readset::notify_invalidation(repo, &id)?;
            let n = gitio::export_mirror(repo)?;
            let sync = match prev_head {
                Some(prev) => Some(repo.sync_workdir(&prev)?),
                None => None,
            };
            if json_mode() {
                emit(json!({
                    "ok": true,
                    "outcome": "landed",
                    "change_id": id.0,
                    "mirror_commits": n,
                    "workdir_updated": sync.as_ref().map(|s| s.updated.clone()).unwrap_or_default(),
                    "workdir_deleted": sync.as_ref().map(|s| s.deleted.clone()).unwrap_or_default(),
                    "workdir_skipped": sync.as_ref().map(|s| s.skipped.clone()).unwrap_or_default(),
                }));
            } else {
                println!("landed {}", id.short());
                println!("mirror: {n} commit(s) exported");
                if let Some(sync) = sync {
                    report_workdir_sync(sync);
                }
            }
        }
        merge_stack::LandOutcome::Diverged(id) => {
            if json_mode() {
                emit(json!({"ok": false, "outcome": "diverged", "divergence_id": id.0}));
            } else {
                println!("DIVERGED: stored as divergence {}", id.short());
                println!(
                    "inspect: lat div show {}   resolve: lat resolve {}",
                    id.short(),
                    id.short()
                );
            }
            set_exit(EXIT_DIVERGED);
        }
        merge_stack::LandOutcome::GateFailed(evidence) => {
            if json_mode() {
                emit(json!({
                    "ok": false,
                    "outcome": "gate_failed",
                    "gate": gate_json(&evidence),
                }));
            } else {
                print_gate_failure(&evidence);
                println!("gate red — nothing landed");
            }
            set_exit(EXIT_GATE_RED);
        }
    }
    Ok(())
}

/// Per-verifier gate result in the `--json` schema.
fn gate_json(evidence: &[lattice_core::change::VerificationResult]) -> Value {
    json!(evidence
        .iter()
        .map(|v| json!({
            "name": v.verifier,
            "status": if v.passed { "green" } else { "red" },
            "advisory": v.advisory,
        }))
        .collect::<Vec<_>>())
}

/// Print a one-line summary of a primary-working-dir auto-sync.
fn report_workdir_sync(sync: lattice_core::repo::WorkdirSync) {
    if sync.is_empty() {
        return;
    }
    println!(
        "workdir: {} file(s) updated, {} deleted",
        sync.updated.len(),
        sync.deleted.len()
    );
    for path in &sync.skipped {
        println!("workdir: skipped {path} (local edits — reconcile manually)");
    }
}

fn print_gate_failure(evidence: &[lattice_core::change::VerificationResult]) {
    for v in evidence {
        println!(
            "verifier {}: {}",
            v.verifier,
            if v.passed { "green" } else { "RED" }
        );
    }
}

fn resolve_div_id(repo: &Repo, prefix: &str) -> Result<Hash> {
    let matches: Vec<Hash> = merge_stack::list_divergences(repo)?
        .into_iter()
        .map(|e| e.id)
        .filter(|h| h.0.starts_with(prefix))
        .collect();
    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        0 => anyhow::bail!("no divergence matches {prefix}"),
        _ => anyhow::bail!("ambiguous divergence id {prefix}"),
    }
}

fn resolve_change_id(repo: &Repo, prefix: &str) -> Result<Hash> {
    let matches: Vec<Hash> = repo
        .log_ids()?
        .into_iter()
        .filter(|h| h.0.starts_with(prefix))
        .collect();
    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        0 => anyhow::bail!("no change matches {prefix}"),
        _ => anyhow::bail!("ambiguous change id {prefix}"),
    }
}
