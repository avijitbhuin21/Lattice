//! Line-level 3-way merge via `git merge-file --diff3` plus conflict-marker
//! parsing (port of `phase0/structural/linemerge.py`).

use anyhow::{bail, Context, Result};
use std::process::Command;

/// One conflict hunk with all three sides' lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Hunk {
    pub ours: Vec<String>,
    pub base: Vec<String>,
    pub theirs: Vec<String>,
}

/// A merged document: plain context segments interleaved with hunks.
#[derive(Clone, Debug)]
pub enum Segment {
    Context(Vec<String>),
    Conflict(Hunk),
}

/// Run git's 3-way line merge; returns (conflict_count, diff3-marked output).
pub fn line_merge(base: &str, left: &str, right: &str) -> Result<(i32, String)> {
    let dir = std::env::temp_dir().join(format!("lat-merge-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir)?;
    let (pb, pl, pr) = (dir.join("base"), dir.join("left"), dir.join("right"));
    std::fs::write(&pb, base)?;
    std::fs::write(&pl, left)?;
    std::fs::write(&pr, right)?;
    let out = Command::new("git")
        .args(["merge-file", "--diff3", "-p", "-L", "ours", "-L", "base", "-L", "theirs"])
        .arg(&pl)
        .arg(&pb)
        .arg(&pr)
        .output()
        .context("failed to spawn git merge-file")?;
    std::fs::remove_dir_all(&dir).ok();
    let code = out.status.code().unwrap_or(-1);
    if code < 0 {
        bail!("git merge-file failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok((code, String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// Split diff3-marked merge output into context segments and hunks.
pub fn parse_markers(marked: &str) -> Vec<Segment> {
    let mut doc = Vec::new();
    let mut context: Vec<String> = Vec::new();
    let lines: Vec<&str> = marked.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].starts_with("<<<<<<<") {
            if !context.is_empty() {
                doc.push(Segment::Context(std::mem::take(&mut context)));
            }
            let mut hunk = Hunk { ours: Vec::new(), base: Vec::new(), theirs: Vec::new() };
            let mut bucket = 0;
            i += 1;
            while i < lines.len() && !lines[i].starts_with(">>>>>>>") {
                if lines[i].starts_with("|||||||") {
                    bucket = 1;
                } else if lines[i].starts_with("=======") {
                    bucket = 2;
                } else {
                    match bucket {
                        0 => hunk.ours.push(lines[i].to_string()),
                        1 => hunk.base.push(lines[i].to_string()),
                        _ => hunk.theirs.push(lines[i].to_string()),
                    }
                }
                i += 1;
            }
            doc.push(Segment::Conflict(hunk));
        } else {
            context.push(lines[i].to_string());
        }
        i += 1;
    }
    if !context.is_empty() {
        doc.push(Segment::Context(context));
    }
    doc
}

/// Render a document whose hunks were all replaced by context back to text.
pub fn render(doc: &[Segment], trailing_newline: bool) -> Result<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in doc {
        match seg {
            Segment::Context(lines) => out.extend(lines.iter().map(String::as_str)),
            Segment::Conflict(_) => bail!("unresolved hunk"),
        }
    }
    let text = out.join("\n");
    Ok(if trailing_newline && !text.is_empty() { text + "\n" } else { text })
}
