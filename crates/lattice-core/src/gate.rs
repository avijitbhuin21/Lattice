//! The verification gate, platform edition (§3.4.1, §4.7, §3.7): structured
//! verifier output, an evidence cache keyed on (verifier, input-set hash) —
//! which makes incremental verification a content-address lookup — flakiness
//! measurement with auto-quarantine to advisory status, scrubbed-environment
//! execution with reads scoped to the materialized merge, and runtime-
//! injected runner identity for self-dealing detection.

use crate::change::VerificationResult;
use crate::cst::materialize_file;
use crate::hash::Hash;
use crate::repo::{Repo, VerifierCfg};
use crate::snapshot::FileMap;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Suffix/prefix glob: "*.lock", "src/**", exact names, or "*".
pub fn glob_match(pattern: &str, path: &str) -> bool {
    if pattern == "*" || pattern == "**" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix("/**") {
        return path == prefix || path.starts_with(&format!("{prefix}/"));
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some(suffix) = pattern.strip_prefix('*') {
        name.ends_with(suffix) || path.ends_with(suffix)
    } else {
        name == pattern || path == pattern
    }
}

/// Content hash of a verifier's input set within a tree (§3.4.1).
pub fn input_set_hash(verifier: &VerifierCfg, files: &FileMap) -> String {
    let mut acc = String::new();
    for (path, (_, hash)) in files {
        let matches = if verifier.inputs.is_empty() {
            true
        } else {
            verifier.inputs.iter().any(|p| glob_match(p, path))
        };
        if matches {
            acc.push_str(path);
            acc.push('|');
            acc.push_str(&hash.0);
            acc.push('\n');
        }
    }
    Hash::of_bytes(acc.as_bytes()).0
}

type EvidenceCache = BTreeMap<String, VerificationResult>;

fn cache_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("evidence_cache.json")
}

fn load_cache(repo: &Repo) -> EvidenceCache {
    fs::read(cache_path(repo))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_cache(repo: &Repo, cache: &EvidenceCache) -> Result<()> {
    fs::write(cache_path(repo), serde_json::to_vec_pretty(cache)?)?;
    Ok(())
}

/// Per-verifier reliability stats (§3.7).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VerifierStats {
    pub runs: u64,
    /// Same input set, different outcome — the definition of flaky.
    pub flips: u64,
    pub quarantined: bool,
    /// Last observed outcome per input hash (flip detection).
    #[serde(default)]
    pub last_outcome: BTreeMap<String, bool>,
}

type StatsMap = BTreeMap<String, VerifierStats>;

fn stats_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("verifier_stats.json")
}

/// Load verifier reliability stats.
pub fn load_stats(repo: &Repo) -> StatsMap {
    fs::read(stats_path(repo))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_stats(repo: &Repo, stats: &StatsMap) -> Result<()> {
    fs::write(stats_path(repo), serde_json::to_vec_pretty(stats)?)?;
    Ok(())
}

/// Manually quarantine (or release) a verifier to advisory status.
pub fn set_quarantine(repo: &Repo, verifier: &str, quarantined: bool) -> Result<()> {
    let mut stats = load_stats(repo);
    stats.entry(verifier.to_string()).or_default().quarantined = quarantined;
    save_stats(repo, &stats)
}

/// What one gate-tree sync actually touched — the P1.3 perf instrument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GateSync {
    pub written: usize,
    pub removed: usize,
    pub unchanged: usize,
}

/// Manifest entry for one path in the persistent gate tree.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct GateStatEntry {
    hash: String,
    size: u64,
    mtime_ms: u128,
    #[serde(default)]
    recorded_ms: u128,
}

type GateManifest = BTreeMap<String, GateStatEntry>;

/// Directory verifiers run in. Persistent per repo, so incremental build
/// artefacts (`target/`, `node_modules/`) survive between lands.
pub fn gate_tree_dir(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("gate").join("tree")
}

fn gate_manifest_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("gate").join("manifest.json")
}

fn load_gate_manifest(repo: &Repo) -> GateManifest {
    fs::read(gate_manifest_path(repo))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn record_gate_manifest(repo: &Repo, dir: &Path, files: &FileMap) -> Result<()> {
    let mut manifest = GateManifest::new();
    let now = crate::snapshot::now_millis();
    for (path, (_, hash)) in files {
        let (size, mtime_ms) = match fs::metadata(dir.join(path)) {
            Ok(meta) => (meta.len(), crate::snapshot::mtime_millis(&meta)),
            Err(_) => continue,
        };
        manifest.insert(
            path.clone(),
            GateStatEntry { hash: hash.0.clone(), size, mtime_ms, recorded_ms: now },
        );
    }
    crate::fsutil::write_atomic(&gate_manifest_path(repo), &serde_json::to_vec(&manifest)?)
}

/// Bring the persistent gate tree in line with `files`: write only the paths
/// whose content changed since the last sync, delete the ones that are gone.
/// Land cost scales with the changed-file count, not the tree size (§P1.3).
///
/// A path is skipped only when its stored hash, size and mtime all match the
/// manifest and the entry is not racily-clean — so a verifier that mutates the
/// tree is corrected on the next land instead of silently persisting.
pub fn sync_gate_tree(repo: &Repo, files: &FileMap) -> Result<(std::path::PathBuf, GateSync)> {
    let dir = gate_tree_dir(repo);
    fs::create_dir_all(&dir)?;
    crate::pathcase::ensure_writable(files.keys(), &dir)?;
    let manifest = load_gate_manifest(repo);
    let mut sync = GateSync::default();

    for (path, (kind, hash)) in files {
        let target = dir.join(path);
        let fresh = manifest.get(path).is_some_and(|entry| {
            entry.hash == hash.0
                && entry.mtime_ms < entry.recorded_ms
                && fs::metadata(&target).is_ok_and(|meta| {
                    meta.len() == entry.size && crate::snapshot::mtime_millis(&meta) == entry.mtime_ms
                })
        });
        if fresh {
            sync.unchanged += 1;
            continue;
        }
        let bytes = materialize_file(&repo.store, *kind, hash)?;
        fs::create_dir_all(target.parent().context("file has parent")?)?;
        crate::fsutil::write_atomic(&target, &bytes)?;
        sync.written += 1;
    }

    for path in manifest.keys() {
        if !files.contains_key(path) && fs::remove_file(dir.join(path)).is_ok() {
            sync.removed += 1;
        }
    }

    record_gate_manifest(repo, &dir, files)?;
    Ok((dir, sync))
}

#[derive(Deserialize)]
struct JsonReport {
    passed: bool,
    #[serde(default)]
    failures: Vec<String>,
    /// Advisory drift metrics (§4.13); higher = worse by convention.
    #[serde(default)]
    metrics: std::collections::BTreeMap<String, f64>,
}

fn run_verifier_scrubbed(cmdline: &str, cwd: &Path) -> Result<std::process::Output> {
    // Sandboxing floor: reads scoped to the materialized merge dir, no
    // ambient credentials (scrubbed environment). Container/WASM isolation
    // is a hosted-deployment concern layered on the same interface.
    let keep = ["PATH", "SYSTEMROOT", "SYSTEMDRIVE", "COMSPEC", "TEMP", "TMP", "WINDIR", "HOME", "LANG"];
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.raw_arg("/C").raw_arg(cmdline);
        }
        #[cfg(not(windows))]
        c.args(["/C", cmdline]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", cmdline]);
        c
    };
    cmd.current_dir(cwd).env_clear();
    for key in keep {
        if let Ok(value) = std::env::var(key) {
            cmd.env(key, value);
        }
    }
    Ok(cmd.output()?)
}

/// Layer 3: sync `files` into the persistent gate tree, re-run generators for
/// the derived paths, then run every configured verifier. Cache hits skip runs;
/// flaky verifiers are auto-quarantined to advisory; advisory failures never
/// block. Returns (possibly regenerated files, evidence, gate-green).
pub fn run_gate(
    repo: &Repo,
    files: &FileMap,
    derived: &[String],
) -> Result<(FileMap, Vec<VerificationResult>, bool)> {
    run_gate_with(repo, files, derived, false)
}

/// Verifier name of the synthetic notice attached to an ungated land.
pub const NO_VERIFIER: &str = "gate:no-verifier";

/// Advisory evidence recording that a land had no blocking verifier behind it.
pub fn no_verifier_advisory() -> VerificationResult {
    VerificationResult {
        verifier: NO_VERIFIER.into(),
        passed: true,
        detail: "no blocking verifier stood behind this land: a clean structural \
                 merge is not evidence of correctness — register a verifier in \
                 .lat/config.json"
            .into(),
        when_unix: now_unix(),
        runner: "lattice".into(),
        advisory: true,
        metrics: std::collections::BTreeMap::new(),
        cached: false,
        input_hash: String::new(),
        failures: Vec::new(),
    }
}

/// Gate with cache control: `bypass_cache` forces fresh runs (post-land
/// re-verification — this is what feeds flakiness measurement).
pub fn run_gate_with(
    repo: &Repo,
    files: &FileMap,
    derived: &[String],
    bypass_cache: bool,
) -> Result<(FileMap, Vec<VerificationResult>, bool)> {
    let config = repo.config()?;
    let mut files = files.clone();
    // §3.4.1 + RESULTS #5: a repo with no blocking verifier lands structurally
    // clean merges on nobody's authority. Never silent — advisory evidence
    // rides the change graph so the unguarded state is auditable after the fact.
    let unguarded = !config.verifiers.iter().any(|v| !v.advisory);
    if config.verifiers.is_empty() && derived.is_empty() {
        return Ok((files, vec![no_verifier_advisory()], true));
    }
    let (dir, _sync) = sync_gate_tree(repo, &files)?;
    // §3.4.3: merge the cause, not the effect — regenerate derived files.
    for path in derived {
        if let Some(generator) = config.generators.iter().find(|g| glob_match(&g.pattern, path)) {
            run_verifier_scrubbed(&generator.cmd, &dir)?;
            let on_disk = dir.join(path);
            if on_disk.is_file() {
                let bytes = fs::read(&on_disk)?;
                let name = path.rsplit('/').next().unwrap_or(path);
                let entry = crate::cst::ingest_file(&repo.store, name, &bytes)?;
                files.insert(path.clone(), entry);
            }
        }
    }

    let runner = crate::identity::current().author;
    let mut cache = load_cache(repo);
    let mut stats = load_stats(repo);
    let mut evidence = Vec::new();
    let mut all_green = true;

    for verifier in &config.verifiers {
        let input_hash = input_set_hash(verifier, &files);
        let cache_key = format!("{}::{}", verifier.name, input_hash);
        let stat = stats.entry(verifier.name.clone()).or_default();
        let advisory = verifier.advisory || stat.quarantined;

        if !bypass_cache {
            if let Some(hit) = cache.get(&cache_key) {
                // Incremental verification (§3.4.1): unchanged input set == hit.
                let mut result = hit.clone();
                result.cached = true;
                result.advisory = advisory;
                if !result.passed && !advisory {
                    all_green = false;
                }
                evidence.push(result);
                continue;
            }
        }

        let output = run_verifier_scrubbed(&verifier.cmd, &dir)?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let (passed, failures, metrics) = if verifier.json_output {
            match serde_json::from_str::<JsonReport>(stdout.trim()) {
                Ok(report) => (report.passed, report.failures, report.metrics),
                Err(e) => {
                    (false, vec![format!("malformed verifier report: {e}")], Default::default())
                }
            }
        } else {
            (output.status.success(), Vec::new(), Default::default())
        };
        let mut detail = stdout;
        detail.push_str(&String::from_utf8_lossy(&output.stderr));
        detail.truncate(2000);

        // Flakiness (§3.7): same input set, different outcome.
        stat.runs += 1;
        if let Some(previous) = stat.last_outcome.get(&input_hash) {
            if *previous != passed {
                stat.flips += 1;
            }
        }
        stat.last_outcome.insert(input_hash.clone(), passed);
        if stat.last_outcome.len() > 50 {
            let first = stat.last_outcome.keys().next().cloned().unwrap();
            stat.last_outcome.remove(&first);
        }
        if !stat.quarantined && stat.runs >= 4 && stat.flips * 10 >= stat.runs * 3 {
            stat.quarantined = true; // auto-quarantine to advisory status
        }
        let advisory = verifier.advisory || stat.quarantined;

        let result = VerificationResult {
            verifier: verifier.name.clone(),
            passed,
            detail,
            when_unix: now_unix(),
            runner: runner.clone(),
            advisory,
            metrics,
            cached: false,
            input_hash,
            failures,
        };
        if !passed && !advisory {
            all_green = false;
        }
        cache.insert(cache_key, result.clone());
        evidence.push(result);
    }
    save_cache(repo, &cache)?;
    save_stats(repo, &stats)?;
    record_gate_manifest(repo, &dir, &files)?;
    if unguarded {
        evidence.push(no_verifier_advisory());
    }
    Ok((files, evidence, all_green))
}

/// Evidence diff across runs: (newly_failing, newly_passing) failure names,
/// falling back to whole-verifier status when no structured failures exist.
pub fn evidence_diff(
    old: &[VerificationResult],
    new: &[VerificationResult],
) -> (Vec<String>, Vec<String>) {
    let failures = |results: &[VerificationResult]| -> Vec<String> {
        let mut out = Vec::new();
        for r in results {
            if r.failures.is_empty() {
                if !r.passed {
                    out.push(r.verifier.clone());
                }
            } else {
                out.extend(r.failures.iter().map(|f| format!("{}::{f}", r.verifier)));
            }
        }
        out
    };
    let old_fail = failures(old);
    let new_fail = failures(new);
    let newly_failing = new_fail.iter().filter(|f| !old_fail.contains(f)).cloned().collect();
    let newly_passing = old_fail.iter().filter(|f| !new_fail.contains(f)).cloned().collect();
    (newly_failing, newly_passing)
}
