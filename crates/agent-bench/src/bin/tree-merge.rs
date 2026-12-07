//! Three-way merge of whole directory trees with Lattice's checked merge, for the RQ2 agent
//! experiment. Usage: `tree-merge <base> <left> <right> <out> [--json <report>]`.
//!
//! Every file that exists in any revision is written to `<out>`. Files both sides changed
//! differently go through the structural merge; every source file of a language (changed or
//! not) is passed to `merge_files_checked` so the cross-file checks see the whole program,
//! because a signature change in one file and a new caller in another is exactly the
//! interference neither file's own merge can see.
//!
//! Verdict: `conflict` (markers written), `rejected` (textually clean but a check flagged it
//! or could not run), or `clean`. Exit code 0 / 1 / 2 respectively.

use anyhow::{Context, Result};
use lattice_merge::{lang_for_path, merge_file, merge_files_checked, MergeStatus};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Relative paths of every regular file under `root`, skipping VCS and build directories.
fn list_files(root: &Path) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            if path.is_dir() {
                if matches!(name.as_str(), ".git" | ".lat" | "target" | "node_modules"
                    | "__pycache__" | ".pytest_cache" | "dist") {
                    continue;
                }
                stack.push(path);
            } else if path.is_file() {
                let rel = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
                out.insert(rel);
            }
        }
    }
    Ok(out)
}

/// Read a file as text, or `None` if absent.
fn read_opt(root: &Path, rel: &str) -> Result<Option<String>> {
    match fs::read_to_string(root.join(rel)) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {rel}")),
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        anyhow::bail!("usage: tree-merge <base> <left> <right> <out> [--json <report>]");
    }
    let (base, left, right, out) =
        (Path::new(&args[0]), Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3]));
    let report_path = args.iter().position(|a| a == "--json").and_then(|i| args.get(i + 1));

    let mut paths = list_files(base)?;
    paths.extend(list_files(left)?);
    paths.extend(list_files(right)?);

    let mut result: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut by_lang: BTreeMap<&'static str, Vec<(String, String, String, String)>> =
        BTreeMap::new();
    let mut conflicts: Vec<String> = Vec::new();
    let mut structural: BTreeSet<String> = BTreeSet::new();

    for rel in &paths {
        let (b, l, r) = (read_opt(base, rel)?, read_opt(left, rel)?, read_opt(right, rel)?);
        let lang = lang_for_path(rel);
        let merged: Option<String> = if l == r {
            l.clone()
        } else if l == b {
            r.clone()
        } else if r == b {
            l.clone()
        } else {
            match (&l, &r) {
                (Some(lt), Some(rt)) => {
                    let bt = b.clone().unwrap_or_default();
                    if let Some(lang) = lang {
                        structural.insert(rel.clone());
                        by_lang.entry(lang).or_default().push((rel.clone(), bt, lt.clone(),
                                                               rt.clone()));
                        continue;
                    }
                    let o = merge_file(None, &bt, lt, rt)?;
                    if o.status != MergeStatus::Clean {
                        conflicts.push(rel.clone());
                    }
                    Some(o.text)
                }
                _ => {
                    // modify/delete: keep the modified side but refuse, as git does.
                    conflicts.push(rel.clone());
                    l.clone().or_else(|| r.clone())
                }
            }
        };
        if let (Some(lang), Some(text)) = (lang, &merged) {
            let bt = b.clone().unwrap_or_default();
            by_lang.entry(lang).or_default().push((rel.clone(), bt, text.clone(), text.clone()));
        }
        result.insert(rel.clone(), merged);
    }

    let mut defects: Vec<String> = Vec::new();
    for (lang, files) in &by_lang {
        let (per_file, checked) = merge_files_checked(lang, files)?;
        for (path, outcome) in per_file {
            if structural.contains(&path) {
                if outcome.status != MergeStatus::Clean {
                    conflicts.push(path.clone());
                }
                result.insert(path, Some(outcome.text));
            }
        }
        if !checked.is_conflicted() {
            defects.extend(checked.defects().into_iter().map(|d| format!("{lang}:{d}")));
        }
    }

    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    for (rel, text) in &result {
        if let Some(text) = text {
            let dest = out.join(rel);
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p)?;
            }
            fs::write(dest, text)?;
        }
    }

    conflicts.sort();
    conflicts.dedup();
    let verdict = if !conflicts.is_empty() {
        "conflict"
    } else if !defects.is_empty() {
        "rejected"
    } else {
        "clean"
    };
    let report = json!({"verdict": verdict, "conflicts": conflicts, "defects": defects,
                        "structural": structural});
    match report_path {
        Some(p) => fs::write(p, serde_json::to_string_pretty(&report)?)?,
        None => println!("{report}"),
    }
    std::process::exit(match verdict {
        "clean" => 0,
        "conflict" => 1,
        _ => 2,
    });
}
