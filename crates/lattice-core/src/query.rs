//! The query engine (§3.5, §4.1, §4.10): symbol-level reads sized for a
//! context window, never raw diffs. Every read takes an optional `as_of`
//! change — historical state is just another view of the node store — and
//! every current-state read is recorded in the caller's read-set (§4.11).

use crate::hash::Hash;
use crate::parsers::{def_name_types, lang_for_path, parse};
use crate::repo::Repo;
use crate::snapshot::{diff_to_ops, flatten_tree, text_contents};
use crate::symbols::SymbolTable;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One outline entry: a declaration signature, never the body.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutlineEntry {
    pub name: String,
    pub kind: String,
    pub signature: String,
    pub start_line: usize,
    pub end_line: usize,
}

/// A single-symbol definition read.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DefinitionHit {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub start_line: usize,
    pub text: String,
}

/// One reference location with excerpt.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReferenceHit {
    pub path: String,
    pub line: usize,
    pub excerpt: String,
}

/// Resolve the tree to read: `as_of` change, or HEAD.
pub fn resolve_state(repo: &Repo, as_of: Option<&Hash>) -> Result<(Hash, BTreeMap<String, String>)> {
    let change_id = match as_of {
        Some(id) => id.clone(),
        None => repo.head()?.context("repository has no HEAD")?,
    };
    let change = repo.get_change(&change_id)?;
    let files = flatten_tree(&repo.store, &change.tree)?;
    let texts = text_contents(&repo.store, &files)?;
    Ok((change_id, texts))
}

fn line_of(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].bytes().filter(|b| *b == b'\n').count() + 1
}

fn decl_nodes<'t>(tree: &'t tree_sitter::Tree, lang: &str) -> Vec<tree_sitter::Node<'t>> {
    let mut out = Vec::new();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        let target = if node.kind() == "export_statement" {
            node.child_by_field_name("declaration").unwrap_or(node)
        } else {
            node
        };
        if !def_name_types(lang).contains(&target.kind()) {
            continue;
        }
        if target.child_by_field_name("name").is_some() {
            out.push(target);
        }
    }
    out
}

fn decl_name(node: tree_sitter::Node, src: &[u8]) -> Option<String> {
    node.child_by_field_name("name")
        .map(|n| String::from_utf8_lossy(&src[n.byte_range()]).into_owned())
}

/// File outline: declaration signatures only (§4.1 — outline costs pages,
/// not files).
pub fn outline(repo: &Repo, path: &str, as_of: Option<&Hash>) -> Result<Vec<OutlineEntry>> {
    let (state, texts) = resolve_state(repo, as_of)?;
    let text = texts
        .get(path)
        .with_context(|| format!("no text file {path} as of {}", state.short()))?;
    let out = outline_from_text(path, text);
    record_read(repo, as_of, &format!("outline:{path}"), &state)?;
    Ok(out)
}

/// Outline one file from text already in hand. Callers that hold the source
/// use this instead of `outline`, which would re-materialize every file in
/// the repository just to find this one (PERF-1).
pub fn outline_from_text(path: &str, text: &str) -> Vec<OutlineEntry> {
    let Some(lang) = lang_for_path(path) else {
        return Vec::new();
    };
    let Some(tree) = parse(lang, text) else {
        return Vec::new();
    };
    let src = text.as_bytes();
    let mut out = Vec::new();
    for node in decl_nodes(&tree, lang) {
        let Some(name) = decl_name(node, src) else { continue };
        let sig_end = node
            .child_by_field_name("body")
            .map(|b| b.start_byte())
            .unwrap_or_else(|| node.end_byte());
        let signature = String::from_utf8_lossy(&src[node.start_byte()..sig_end])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        out.push(OutlineEntry {
            name,
            kind: node.kind().to_string(),
            signature,
            start_line: line_of(text, node.start_byte()),
            end_line: line_of(text, node.end_byte()),
        });
    }
    out
}

/// True when `text` could possibly yield a hit for `symbol`.
///
/// Both `definition` and `references` only ever match on a node whose source
/// bytes equal `symbol`, so a file that does not contain those bytes anywhere
/// cannot produce a hit. Skipping the parse for such files is therefore exactly
/// equivalent to scanning them, with no dependence on the symbol table — which
/// is what makes this safe to do without changing result semantics (PERF-8).
fn may_contain(text: &str, symbol: &str) -> bool {
    text.contains(symbol)
}

/// Single-symbol definition read with location context (§4.1).
pub fn definition(repo: &Repo, symbol: &str, as_of: Option<&Hash>) -> Result<Vec<DefinitionHit>> {
    let (state, texts) = resolve_state(repo, as_of)?;
    let mut hits = Vec::new();
    for (path, text) in &texts {
        if !may_contain(text, symbol) {
            continue;
        }
        let Some(lang) = lang_for_path(path) else { continue };
        let Some(tree) = parse(lang, text) else { continue };
        let src = text.as_bytes();
        for node in decl_nodes(&tree, lang) {
            if decl_name(node, src).as_deref() == Some(symbol) {
                hits.push(DefinitionHit {
                    path: path.clone(),
                    name: symbol.to_string(),
                    kind: node.kind().to_string(),
                    start_line: line_of(text, node.start_byte()),
                    text: String::from_utf8_lossy(&src[node.byte_range()]).into_owned(),
                });
            }
        }
    }
    if hits.is_empty() {
        bail!("no definition of `{symbol}` as of {}", state.short());
    }
    record_read(repo, as_of, &format!("def:{symbol}"), &state)?;
    Ok(hits)
}

/// Callers/references as locations + excerpts, never whole files (§4.1).
pub fn references(repo: &Repo, symbol: &str, as_of: Option<&Hash>) -> Result<Vec<ReferenceHit>> {
    let (state, texts) = resolve_state(repo, as_of)?;
    let mut hits = Vec::new();
    for (path, text) in &texts {
        if !may_contain(text, symbol) {
            continue;
        }
        let Some(lang) = lang_for_path(path) else { continue };
        let Some(tree) = parse(lang, text) else { continue };
        let src = text.as_bytes();
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.child_count() == 0
                && node.kind().contains("identifier")
                && &src[node.byte_range()] == symbol.as_bytes()
            {
                let is_def_name = node.parent().is_some_and(|p| {
                    def_name_types(lang).contains(&p.kind())
                        && p.child_by_field_name("name").map(|n| n.id()) == Some(node.id())
                });
                if !is_def_name {
                    let line = line_of(text, node.start_byte());
                    let excerpt = text.lines().nth(line - 1).unwrap_or("").trim().to_string();
                    hits.push(ReferenceHit { path: path.clone(), line, excerpt });
                }
            }
            for i in 0..node.child_count() as u32 {
                stack.push(node.child(i).unwrap());
            }
        }
    }
    record_read(repo, as_of, &format!("refs:{symbol}"), &state)?;
    Ok(hits)
}

/// Symbol-granular "what changed between states" summary — structured ops,
/// not a diff to grep through.
pub fn delta(repo: &Repo, from: &Hash, to: &Hash) -> Result<Vec<String>> {
    let from_files = flatten_tree(&repo.store, &repo.get_change(from)?.tree)?;
    let to_files = flatten_tree(&repo.store, &repo.get_change(to)?.tree)?;
    let from_texts = text_contents(&repo.store, &from_files)?;
    let to_texts = text_contents(&repo.store, &to_files)?;
    let mut table = SymbolTable::default();
    let baseline: BTreeMap<String, Vec<crate::symbols::RawDecl>> = from_texts
        .iter()
        .map(|(p, t)| {
            let name = p.rsplit('/').next().unwrap_or(p);
            (p.clone(), crate::symbols::extract_decls(name, t))
        })
        .collect();
    table.reconcile(&baseline);
    let ops = diff_to_ops(&from_texts, &to_texts, &mut table);
    Ok(ops
        .iter()
        .map(|op| describe_with_names(op, &table))
        .collect())
}

fn describe_with_names(op: &crate::algebra::Op, table: &SymbolTable) -> String {
    use crate::algebra::Op;
    let name_of = |id: &str| {
        table
            .get(id)
            .map(|s| format!("`{}` ({})", s.name, s.path))
            .unwrap_or_else(|| id.to_string())
    };
    match op {
        Op::AddDecl { name, scope, .. } => format!("added `{name}` in {scope}"),
        Op::DeleteDecl { id } => format!("deleted {}", name_of(id)),
        Op::ModifyBody { id, .. } => format!("modified body of {}", name_of(id)),
        Op::Rename { id, new_name } => format!("renamed {} to `{new_name}`", name_of(id)),
        Op::Move { id, new_scope } => format!("moved {} into {new_scope}", name_of(id)),
        Op::EditText { file, .. } => format!("text edit in {file}"),
    }
}

/// History query filter (§3.5): one queryable graph over changes, symbols,
/// intents, agents, tasks, and evidence.
#[derive(Clone, Debug, Default)]
pub struct HistoryQuery {
    pub author: Option<String>,
    pub runtime: Option<String>,
    pub goal_contains: Option<String>,
    pub task: Option<String>,
    pub symbol: Option<String>,
    pub claim_contains: Option<String>,
    pub verifier: Option<String>,
    pub verifier_red: bool,
    pub since: Option<Hash>,
    pub limit: Option<usize>,
}

/// A history query hit.
#[derive(Clone, Debug, Serialize)]
pub struct HistoryHit {
    pub id: Hash,
    pub goal: String,
    pub author: String,
    pub runtime: String,
    pub when_unix: u64,
    pub evidence: Vec<String>,
}

/// Run a history query over the change graph.
pub fn history(repo: &Repo, q: &HistoryQuery) -> Result<Vec<HistoryHit>> {
    let table = repo.symbols()?;
    let symbol_ids: Vec<String> = match &q.symbol {
        None => Vec::new(),
        Some(name) => table
            .symbols
            .iter()
            .filter(|s| s.name == *name)
            .map(|s| s.id.clone())
            .collect(),
    };
    let evidence_index = crate::events::load_evidence_index(repo)?;
    let mut hits = Vec::new();
    let mut in_range = q.since.is_none();
    for id in repo.log_ids()? {
        if !in_range {
            if Some(&id) == q.since.as_ref() {
                in_range = true;
            }
            continue;
        }
        let change = repo.get_change(&id)?;
        if let Some(author) = &q.author {
            if change.provenance.author != *author {
                continue;
            }
        }
        if let Some(runtime) = &q.runtime {
            if change.provenance.runtime != *runtime {
                continue;
            }
        }
        if let Some(goal) = &q.goal_contains {
            if !change.intent.goal.to_lowercase().contains(&goal.to_lowercase()) {
                continue;
            }
        }
        if let Some(task) = &q.task {
            if change.intent.task.as_deref() != Some(task.as_str()) {
                continue;
            }
        }
        if let Some(claim) = &q.claim_contains {
            if !change.intent.claims.iter().any(|c| c.contains(claim.as_str())) {
                continue;
            }
        }
        if q.symbol.is_some() {
            let touches = change
                .operations
                .iter()
                .any(|op| op.target_id().is_some_and(|t| symbol_ids.iter().any(|i| i == t)));
            if !touches {
                continue;
            }
        }
        let mut all_evidence: Vec<&crate::change::VerificationResult> =
            change.evidence.iter().collect();
        if let Some(extra) = evidence_index.get(&id.0) {
            all_evidence.extend(extra.iter());
        }
        if let Some(verifier) = &q.verifier {
            let matched = all_evidence
                .iter()
                .any(|e| e.verifier == *verifier && (!q.verifier_red || !e.passed));
            if !matched {
                continue;
            }
        }
        hits.push(HistoryHit {
            id: id.clone(),
            goal: change.intent.goal.clone(),
            author: change.provenance.author.clone(),
            runtime: change.provenance.runtime.clone(),
            when_unix: change.provenance.when_unix,
            evidence: all_evidence
                .iter()
                .map(|e| format!("{}:{}", e.verifier, if e.passed { "green" } else { "RED" }))
                .collect(),
        });
        if let Some(limit) = q.limit {
            if hits.len() >= limit {
                break;
            }
        }
    }
    Ok(hits)
}

/// Regression query (§3.5): which change made `verifier` start failing —
/// an index lookup over stored evidence, not a bisect.
pub fn which_broke(repo: &Repo, verifier: &str) -> Result<Option<Hash>> {
    let evidence_index = crate::events::load_evidence_index(repo)?;
    let mut last_green = false;
    let mut seen_any = false;
    let mut culprit: Option<Hash> = None;
    for id in repo.log_ids()? {
        let change = repo.get_change(&id)?;
        let mut statuses: Vec<bool> = change
            .evidence
            .iter()
            .filter(|e| e.verifier == verifier)
            .map(|e| e.passed)
            .collect();
        if let Some(extra) = evidence_index.get(&id.0) {
            statuses.extend(extra.iter().filter(|e| e.verifier == verifier).map(|e| e.passed));
        }
        let Some(passed) = statuses.last().copied() else { continue };
        if !passed && (last_green || !seen_any) && culprit.is_none() {
            culprit = Some(id.clone());
        }
        if passed {
            culprit = None;
            last_green = true;
        } else {
            last_green = false;
        }
        seen_any = true;
    }
    Ok(culprit)
}

/// Record a current-state read in the caller's read-set (§4.11). Historical
/// (`as_of`) reads are immutable views and need no tracking.
fn record_read(repo: &Repo, as_of: Option<&Hash>, key: &str, state: &Hash) -> Result<()> {
    if as_of.is_some() {
        return Ok(());
    }
    crate::readset::record(repo, key, state)
}
