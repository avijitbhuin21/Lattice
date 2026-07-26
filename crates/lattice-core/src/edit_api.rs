//! Structured edit API (Phase 3): typed operations in, no text diffing.
//! Operations are captured at write time and recorded verbatim on the
//! resulting change — never reconstructed by diffing (§3.3).

use crate::algebra::Op;
use crate::change::{Confidence, Intent};
use crate::hash::Hash;
use crate::parsers::{lang_for_path, parse};
use crate::repo::{inject_provenance, Repo};
use crate::snapshot::snapshot_dir;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;

/// A typed edit request — the API surface agents call instead of diffing text.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case")]
pub enum EditOp {
    /// Rename a declaration; optionally rewrite all references repo-wide.
    Rename { path: String, name: String, new_name: String, #[serde(default)] rename_refs: bool },
    /// Replace a declaration's body.
    ReplaceBody { path: String, name: String, new_body: String },
    /// Add a new top-level declaration (appended to the file).
    AddDecl { path: String, text: String },
    /// Delete a top-level declaration.
    DeleteDecl { path: String, name: String },
    /// Move a top-level declaration to another file.
    MoveDecl { from: String, to: String, name: String },
}

struct DeclSpans {
    whole: std::ops::Range<usize>,
    name: std::ops::Range<usize>,
    body: Option<std::ops::Range<usize>>,
}

fn find_decl(path: &str, text: &str, name: &str) -> Result<DeclSpans> {
    let lang = lang_for_path(path).with_context(|| format!("unsupported language: {path}"))?;
    let tree = parse(lang, text).context("parse failed")?;
    let src = text.as_bytes();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        let target = if node.kind() == "export_statement" {
            node.child_by_field_name("declaration").unwrap_or(node)
        } else {
            node
        };
        let Some(name_node) = target.child_by_field_name("name") else { continue };
        if &src[name_node.byte_range()] == name.as_bytes() {
            return Ok(DeclSpans {
                whole: node.byte_range(),
                name: name_node.byte_range(),
                body: target.child_by_field_name("body").map(|b| b.byte_range()),
            });
        }
    }
    bail!("no top-level declaration `{name}` in {path}")
}

fn symbol_id(repo: &Repo, path: &str, name: &str) -> String {
    repo.symbols()
        .ok()
        .and_then(|t| {
            t.symbols
                .iter()
                .find(|s| s.live && s.path == path && s.name == name)
                .map(|s| s.id.clone())
        })
        .unwrap_or_else(|| format!("{path}#{name}"))
}

fn rename_identifiers(repo: &Repo, old: &str, new: &str) -> Result<usize> {
    let mut rewritten = 0usize;
    let files = snapshot_dir(&repo.store, &repo.root)?;
    for path in files.keys() {
        let Some(lang) = lang_for_path(path) else { continue };
        let full = repo.root.join(path);
        let Ok(text) = fs::read_to_string(&full) else { continue };
        let Some(tree) = parse(lang, &text) else { continue };
        let src = text.as_bytes();
        let mut spans: Vec<std::ops::Range<usize>> = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.child_count() == 0
                && node.kind().contains("identifier")
                && &src[node.byte_range()] == old.as_bytes()
            {
                spans.push(node.byte_range());
            }
            for i in 0..node.child_count() as u32 {
                stack.push(node.child(i).unwrap());
            }
        }
        if spans.is_empty() {
            continue;
        }
        let mut out = text.clone();
        spans.sort_by_key(|r| std::cmp::Reverse(r.start));
        for span in spans {
            out.replace_range(span, new);
        }
        fs::write(full, out)?;
        rewritten += 1;
    }
    Ok(rewritten)
}

/// Apply one typed edit to the working tree; returns the algebra op that was
/// captured at write time.
pub fn apply_edit(repo: &Repo, op: &EditOp) -> Result<Op> {
    match op {
        EditOp::Rename { path, name, new_name, rename_refs } => {
            let full = repo.root.join(path);
            let text = fs::read_to_string(&full)?;
            let spans = find_decl(path, &text, name)?;
            let mut out = text.clone();
            out.replace_range(spans.name, new_name);
            fs::write(&full, out)?;
            if *rename_refs {
                rename_identifiers(repo, name, new_name)?;
            }
            Ok(Op::Rename { id: symbol_id(repo, path, name), new_name: new_name.clone() })
        }
        EditOp::ReplaceBody { path, name, new_body } => {
            let full = repo.root.join(path);
            let text = fs::read_to_string(&full)?;
            let spans = find_decl(path, &text, name)?;
            let body = spans.body.with_context(|| format!("`{name}` has no body"))?;
            let mut out = text.clone();
            out.replace_range(body, new_body);
            fs::write(&full, out)?;
            Ok(Op::ModifyBody {
                id: symbol_id(repo, path, name),
                new_body: Hash::of_bytes(new_body.as_bytes()).0,
                new_refs: BTreeSet::new(),
            })
        }
        EditOp::AddDecl { path, text } => {
            let full = repo.root.join(path);
            let mut existing = if full.exists() { fs::read_to_string(&full)? } else { String::new() };
            if !existing.is_empty() && !existing.ends_with('\n') {
                existing.push('\n');
            }
            existing.push_str(text);
            if !existing.ends_with('\n') {
                existing.push('\n');
            }
            fs::create_dir_all(full.parent().context("file has parent")?)?;
            fs::write(&full, &existing)?;
            let name = text
                .split_whitespace()
                .nth(1)
                .unwrap_or("new")
                .trim_end_matches(['(', '{', '<'])
                .to_string();
            Ok(Op::AddDecl {
                id: format!("{path}#{name}"),
                scope: path.clone(),
                name,
                body: String::new(),
                refs: BTreeSet::new(),
            })
        }
        EditOp::DeleteDecl { path, name } => {
            let full = repo.root.join(path);
            let text = fs::read_to_string(&full)?;
            let spans = find_decl(path, &text, name)?;
            let mut out = text.clone();
            let mut end = spans.whole.end;
            while out.as_bytes().get(end) == Some(&b'\n') {
                end += 1;
            }
            out.replace_range(spans.whole.start..end, "");
            fs::write(&full, out)?;
            Ok(Op::DeleteDecl { id: symbol_id(repo, path, name) })
        }
        EditOp::MoveDecl { from, to, name } => {
            let from_full = repo.root.join(from);
            let text = fs::read_to_string(&from_full)?;
            let spans = find_decl(from, &text, name)?;
            let decl_text = text[spans.whole.clone()].to_string();
            let id = symbol_id(repo, from, name);
            apply_edit(repo, &EditOp::DeleteDecl { path: from.clone(), name: name.clone() })?;
            apply_edit(repo, &EditOp::AddDecl { path: to.clone(), text: decl_text })?;
            Ok(Op::Move { id, new_scope: to.clone() })
        }
    }
}

/// Apply typed edits and land them as one change whose operations are the
/// write-time ops — no diff inference.
pub fn edit_and_land(repo: &Repo, edits: &[EditOp], intent: Intent) -> Result<Hash> {
    let mut ops = Vec::new();
    for edit in edits {
        ops.push(apply_edit(repo, edit)?);
    }
    let files = snapshot_dir(&repo.store, &repo.root)?;
    repo.land_files_explicit(
        files,
        ops,
        intent,
        inject_provenance("edit-api", Vec::new()),
        Vec::new(),
        Confidence::Normal,
    )
}
