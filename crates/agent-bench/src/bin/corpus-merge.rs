//! Replay a phase-0 corpus through the shipped Rust merge engine, one JSON line per case.
//!
//! Emits the merged text and status only; categorisation (Exact/Format/Differ/Conflict)
//! is left to the Python harness so that every engine in the comparison is classified by
//! exactly the same code. Reading the merged text back out is what makes the Rust engine
//! comparable to the phase-0 Python prototype rather than a separate, incomparable number.

use anyhow::{Context, Result};
use lattice_merge::hidden::merge_file_checked;
use lattice_merge::MergeStatus;
use serde_json::json;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

/// File extension used for a phase-0 language id.
fn ext_for_lang(lang: &str) -> Option<&'static str> {
    match lang {
        "rust" => Some("rs"),
        "typescript" => Some("ts"),
        "tsx" => Some("tsx"),
        "javascript" => Some("js"),
        "python" => Some("py"),
        _ => None,
    }
}

/// Stable label for a merge status.
fn status_label(status: MergeStatus) -> &'static str {
    match status {
        MergeStatus::Clean => "clean",
        MergeStatus::Conflict => "conflict",
        MergeStatus::ParseFallback => "parse_fallback",
    }
}

/// Run one case directory and write its JSON line.
fn run_case(out: &mut dyn Write, case_dir: &Path, case_id: &str) -> Result<()> {
    let meta_raw = fs::read_to_string(case_dir.join("meta.json"))
        .with_context(|| format!("reading meta.json in {}", case_dir.display()))?;
    let meta: serde_json::Value = serde_json::from_str(&meta_raw)?;
    let lang = meta["lang"].as_str().unwrap_or_default().to_string();
    let Some(ext) = ext_for_lang(&lang) else {
        writeln!(out, "{}", json!({"case": case_id, "lang": lang, "status": "unknown_lang"}))?;
        return Ok(());
    };

    let read = |name: &str| fs::read_to_string(case_dir.join(format!("{name}.{ext}")));
    let (base, left, right) = (read("base")?, read("left")?, read("right")?);

    match merge_file_checked(Some(&lang), &base, &left, &right) {
        Ok(checked) => {
            let defects = checked.defects();
            writeln!(
                out,
                "{}",
                json!({
                    "case": case_id,
                    "lang": lang,
                    "status": status_label(checked.outcome.status),
                    "text": checked.outcome.text,
                    "strategies": checked.outcome.strategies,
                    "defects": defects,
                    "is_clean": checked.is_clean(),
                })
            )?;
        }
        Err(e) => {
            writeln!(
                out,
                "{}",
                json!({"case": case_id, "lang": lang, "status": "panic",
                       "error": e.to_string()})
            )?;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = args.first().context("usage: corpus-merge <corpus_root> [--out <file>]")?;
    let out_path = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1));

    let mut out: Box<dyn Write> = match out_path {
        Some(p) => Box::new(BufWriter::new(
            fs::File::create(p).with_context(|| format!("creating {p}"))?,
        )),
        None => Box::new(BufWriter::new(std::io::stdout())),
    };

    let root = Path::new(root);
    let mut repos: Vec<_> = fs::read_dir(root)
        .with_context(|| format!("reading corpus root {}", root.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    repos.sort();

    let mut count = 0usize;
    for repo in repos {
        let repo_name = repo.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut cases: Vec<_> = fs::read_dir(&repo)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("meta.json").exists())
            .collect();
        cases.sort();
        for case in cases {
            let leaf = case.file_name().unwrap_or_default().to_string_lossy().to_string();
            run_case(out.as_mut(), &case, &format!("{repo_name}/{leaf}"))?;
            count += 1;
        }
    }
    out.flush()?;
    eprintln!("cases merged: {count}");
    Ok(())
}
