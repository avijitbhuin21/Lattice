//! Drive the cross-file merge API over the multi-file corpus, one JSON line per case.
//!
//! Two modes, both deliberately free of any classification logic so the Python harness
//! judges every engine with the same code:
//!
//! * default — merge every case with `merge_files_checked`, write the merged texts to an
//!   output tree, and report per-file status plus the pooled cross-file defect sets.
//! * `--check` — read requests naming a base set and a candidate merged set on disk and
//!   report the same defect sets for them. This is what lets Mergiraf, git and the
//!   controls be checked by the identical checker rather than a reimplementation.

use anyhow::{Context, Result};
use lattice_merge::{
    hidden_conflicts, merge_files_checked, new_arity_mismatches, new_duplicate_definitions,
    MergeStatus,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Stable label for a merge status.
fn status_label(status: MergeStatus) -> &'static str {
    match status {
        MergeStatus::Clean => "clean",
        MergeStatus::Conflict => "conflict",
        MergeStatus::ParseFallback => "parse_fallback",
    }
}

/// Read a revision of a corpus file, treating an absent path as empty text.
fn read_rev(case_dir: &Path, slot: &str, ext: &str, rev: &str) -> Result<(String, bool)> {
    let path = case_dir.join(slot).join(format!("{rev}{ext}"));
    match fs::read_to_string(&path) {
        Ok(text) => Ok((text, true)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((String::new(), false)),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// One file's four revisions plus where it came from.
struct CaseFile {
    path: String,
    slot: String,
    ext: String,
    base: String,
    left: String,
    right: String,
    present: BTreeMap<String, bool>,
}

/// Merge one case, one language group at a time, and write its JSON line.
fn run_case(
    out: &mut dyn Write,
    case_dir: &Path,
    case_id: &str,
    out_root: Option<&Path>,
) -> Result<()> {
    let meta_raw = fs::read_to_string(case_dir.join("meta.json"))
        .with_context(|| format!("reading meta.json in {}", case_dir.display()))?;
    let meta: serde_json::Value = serde_json::from_str(&meta_raw)?;

    let mut by_lang: BTreeMap<String, Vec<CaseFile>> = BTreeMap::new();
    for entry in meta["files"].as_array().cloned().unwrap_or_default() {
        let lang = entry["lang"].as_str().unwrap_or_default().to_string();
        let slot = entry["dir"].as_str().unwrap_or_default().to_string();
        let ext = entry["ext"].as_str().unwrap_or_default().to_string();
        let (base, has_base) = read_rev(case_dir, &slot, &ext, "base")?;
        let (left, has_left) = read_rev(case_dir, &slot, &ext, "left")?;
        let (right, has_right) = read_rev(case_dir, &slot, &ext, "right")?;
        let (_, has_actual) = read_rev(case_dir, &slot, &ext, "actual")?;
        by_lang.entry(lang).or_default().push(CaseFile {
            path: entry["path"].as_str().unwrap_or_default().to_string(),
            slot,
            ext,
            base,
            left,
            right,
            present: BTreeMap::from([
                ("base".into(), has_base),
                ("left".into(), has_left),
                ("right".into(), has_right),
                ("actual".into(), has_actual),
            ]),
        });
    }

    let mut langs = serde_json::Map::new();
    for (lang, files) in &by_lang {
        let inputs: Vec<(String, String, String, String)> = files
            .iter()
            .map(|f| (f.path.clone(), f.base.clone(), f.left.clone(), f.right.clone()))
            .collect();
        let (per_file, checked) = match merge_files_checked(lang, &inputs) {
            Ok(v) => v,
            Err(e) => {
                langs.insert(lang.clone(), json!({"status": "error", "error": e.to_string()}));
                continue;
            }
        };

        let mut rows = Vec::new();
        for (file, (path, outcome)) in files.iter().zip(per_file.iter()) {
            let mut written: Option<String> = None;
            if let Some(root) = out_root {
                let dest = root.join(case_id).join(&file.slot);
                fs::create_dir_all(&dest)?;
                let dest = dest.join(format!("merged{}", file.ext));
                fs::write(&dest, &outcome.text)?;
                written = Some(
                    dest.strip_prefix(root).unwrap_or(&dest).to_string_lossy().replace('\\', "/"),
                );
            }
            rows.push(json!({
                "path": path,
                "slot": file.slot,
                "ext": file.ext,
                "status": status_label(outcome.status),
                "strategies": outcome.strategies,
                "present": file.present,
                "merged": written,
            }));
        }

        langs.insert(
            lang.clone(),
            json!({
                "status": status_label(checked.outcome.status),
                "hidden": checked.hidden,
                "duplicates": checked.duplicates,
                "arity": checked.arity,
                "strategies": checked.outcome.strategies,
                "files": rows,
            }),
        );
    }

    writeln!(
        out,
        "{}",
        json!({
            "case": case_id,
            "repo": meta["repo"],
            "merge": meta["merge"],
            "langs": langs,
        })
    )?;
    Ok(())
}

/// Run the cross-file checks over file sets already on disk.
fn run_checks(requests: &Path, out: &mut dyn Write) -> Result<()> {
    let file = fs::File::open(requests)
        .with_context(|| format!("opening {}", requests.display()))?;
    for line in std::io::BufReader::new(file).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let req: serde_json::Value = serde_json::from_str(&line)?;
        let lang = req["lang"].as_str().unwrap_or_default().to_string();
        let read_all = |key: &str| -> Result<Vec<String>> {
            let mut texts = Vec::new();
            for p in req[key].as_array().cloned().unwrap_or_default() {
                let p = p.as_str().unwrap_or_default();
                texts.push(match fs::read_to_string(p) {
                    Ok(t) => t,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(e) => return Err(e).with_context(|| format!("reading {p}")),
                });
            }
            Ok(texts)
        };
        let base = read_all("base")?;
        let merged = read_all("merged")?;
        let base_refs: Vec<&str> = base.iter().map(String::as_str).collect();
        let merged_refs: Vec<&str> = merged.iter().map(String::as_str).collect();
        writeln!(
            out,
            "{}",
            json!({
                "id": req["id"],
                "lang": lang,
                "hidden": hidden_conflicts(&lang, &base_refs, &merged_refs),
                "duplicates": new_duplicate_definitions(&lang, &base_refs, &merged_refs),
                "arity": new_arity_mismatches(&lang, &base_refs, &merged_refs),
            })
        )?;
    }
    Ok(())
}

/// Every case directory under a corpus root, as (case_id, path).
fn case_dirs(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut repos: Vec<_> = fs::read_dir(root)
        .with_context(|| format!("reading corpus root {}", root.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    repos.sort();
    let mut cases = Vec::new();
    for repo in repos {
        let repo_name = repo.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut inner: Vec<_> = fs::read_dir(&repo)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("meta.json").exists())
            .collect();
        inner.sort();
        for case in inner {
            let leaf = case.file_name().unwrap_or_default().to_string_lossy().to_string();
            cases.push((format!("{repo_name}/{leaf}"), case));
        }
    }
    Ok(cases)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let out_path = flag("--out");
    let mut out: Box<dyn Write> = match out_path {
        Some(p) => Box::new(BufWriter::new(
            fs::File::create(p).with_context(|| format!("creating {p}"))?,
        )),
        None => Box::new(BufWriter::new(std::io::stdout())),
    };

    if let Some(requests) = flag("--check") {
        run_checks(Path::new(requests), out.as_mut())?;
        out.flush()?;
        return Ok(());
    }

    let root = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .context("usage: multifile-merge <corpus_root> [--out <file>] [--out-dir <dir>] | --check <requests.jsonl> [--out <file>]")?;
    let out_dir = flag("--out-dir").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir)?;
    }

    let cases = case_dirs(Path::new(root))?;
    for (case_id, dir) in &cases {
        run_case(out.as_mut(), dir, case_id, out_dir.as_deref())?;
    }
    out.flush()?;
    eprintln!("cases merged: {}", cases.len());
    Ok(())
}
