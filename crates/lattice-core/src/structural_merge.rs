//! Three-way structural file merge (port of
//! `phase0/structural/structural_merge.py`): line-merge fast path, hunk
//! strategies, then declaration-level merge — CST machinery is only paid for
//! on residual conflicts.

use crate::linemerge::{line_merge, parse_markers, render, Hunk, Segment};
use crate::parsers::{commutative_parents, parse, parses_clean, rough_tokens, TRIVIA_TYPES};
use anyhow::Result;
use std::collections::BTreeMap;

/// Result of a structural file merge.
#[derive(Clone, Debug)]
pub struct MergeOutcome {
    pub status: MergeStatus,
    pub text: String,
    pub strategies: BTreeMap<String, u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeStatus {
    Clean,
    Conflict,
    ParseFallback,
}

fn bump(stats: &mut BTreeMap<String, u32>, key: &str) {
    *stats.entry(key.to_string()).or_insert(0) += 1;
}

fn base_prefix_lines(doc: &[Segment], upto: usize) -> Vec<String> {
    let mut out = Vec::new();
    for seg in &doc[..upto] {
        match seg {
            Segment::Context(lines) => out.extend(lines.clone()),
            Segment::Conflict(h) => out.extend(h.base.clone()),
        }
    }
    out
}

fn enclosing_commutative(base_tree: &tree_sitter::Tree, offset: usize, lang: &str) -> bool {
    let root = base_tree.root_node();
    let mut node = root.descendant_for_byte_range(offset, offset);
    while let Some(n) = node {
        if commutative_parents(lang).contains(&n.kind()) {
            return true;
        }
        node = n.parent();
    }
    false
}

fn resolve_hunk(
    hunk: &Hunk,
    doc: &[Segment],
    idx: usize,
    base_tree: &tree_sitter::Tree,
    lang: &str,
    stats: &mut BTreeMap<String, u32>,
) -> Option<Vec<String>> {
    if hunk.ours == hunk.theirs {
        bump(stats, "identical");
        return Some(hunk.ours.clone());
    }
    let ours_t = rough_tokens(&hunk.ours.join("\n"));
    let base_t = rough_tokens(&hunk.base.join("\n"));
    let theirs_t = rough_tokens(&hunk.theirs.join("\n"));
    if ours_t == base_t {
        bump(stats, "format_only");
        return Some(hunk.theirs.clone());
    }
    if theirs_t == base_t {
        bump(stats, "format_only");
        return Some(hunk.ours.clone());
    }
    if ours_t == theirs_t {
        bump(stats, "format_only");
        return Some(hunk.ours.clone());
    }
    if hunk.base.is_empty() {
        let prefix = base_prefix_lines(doc, idx).join("\n");
        let offset = prefix.len() + usize::from(!prefix.is_empty());
        if enclosing_commutative(base_tree, offset, lang) {
            bump(stats, "commutative_insert");
            let mut both = hunk.ours.clone();
            both.extend(hunk.theirs.clone());
            return Some(both);
        }
    }
    None
}

fn node_key(node: tree_sitter::Node, src: &[u8]) -> (String, bool) {
    if node.kind() == "export_statement" {
        let decl = node.child_by_field_name("declaration").or_else(|| {
            (0..node.named_child_count()).map(|i| node.named_child(i).unwrap()).find(|c| {
                let k = c.kind();
                (k.ends_with("declaration")
                    || k.ends_with("_statement")
                    || k.ends_with("function")
                    || k.ends_with("class"))
                    && k != "string"
            })
        });
        if let Some(decl) = decl {
            let (inner, anon) = node_key(decl, src);
            return (format!("export+{inner}"), anon);
        }
    }
    if let Some(name) = node.child_by_field_name("name") {
        let name_text = String::from_utf8_lossy(&src[name.byte_range()]);
        return (format!("{}:{}", node.kind(), name_text), false);
    }
    if node.kind() == "impl_item" {
        let header_end = node
            .child_by_field_name("body")
            .map(|b| b.start_byte())
            .unwrap_or_else(|| node.end_byte());
        let header = String::from_utf8_lossy(&src[node.start_byte()..header_end]);
        let squashed = header.split_whitespace().collect::<Vec<_>>().join(" ");
        return (format!("{}:{}", node.kind(), squashed), false);
    }
    let toks = rough_tokens(&String::from_utf8_lossy(&src[node.byte_range()])).join(" ");
    (format!("{}:{}", node.kind(), toks), true)
}

type DeclChunk = (String, String, bool);

fn decl_chunks(lang: &str, text: &str) -> Option<Vec<DeclChunk>> {
    let tree = parse(lang, text)?;
    if tree.root_node().has_error() {
        return None;
    }
    let src = text.as_bytes();
    let mut chunks: Vec<DeclChunk> = Vec::new();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut start = 0usize;
    let root = tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        if TRIVIA_TYPES.contains(&node.kind()) {
            continue;
        }
        let (mut key, is_anon) = node_key(node, src);
        let count = seen.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            key = format!("{key}#{count}");
        }
        let chunk_text = String::from_utf8_lossy(&src[start..node.end_byte()]).into_owned();
        chunks.push((key, chunk_text, is_anon));
        start = node.end_byte();
    }
    let tail = String::from_utf8_lossy(&src[start..]).into_owned();
    if !tail.is_empty() {
        chunks.push(("__tail__".into(), tail, false));
    }
    Some(chunks)
}

fn decl_merge(
    lang: &str,
    base: &str,
    left: &str,
    right: &str,
    stats: &mut BTreeMap<String, u32>,
) -> Option<String> {
    let cb = decl_chunks(lang, base)?;
    let cl = decl_chunks(lang, left)?;
    let cr = decl_chunks(lang, right)?;
    let mb: BTreeMap<&str, &str> = cb.iter().map(|(k, t, _)| (k.as_str(), t.as_str())).collect();
    let ml: BTreeMap<&str, &str> = cl.iter().map(|(k, t, _)| (k.as_str(), t.as_str())).collect();
    let mr: BTreeMap<&str, &str> = cr.iter().map(|(k, t, _)| (k.as_str(), t.as_str())).collect();
    if mb.len() != cb.len() || ml.len() != cl.len() || mr.len() != cr.len() {
        return None;
    }
    let anon = |c: &[DeclChunk]| -> Vec<String> {
        let mut v: Vec<String> =
            c.iter().filter(|(_, _, a)| *a).map(|(k, _, _)| k.clone()).collect();
        v.sort();
        v
    };
    let (ab, al, ar) = (anon(&cb), anon(&cl), anon(&cr));
    if ab != al && ab != ar {
        return None;
    }
    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    let mut all_keys: Vec<&str> = mb.keys().chain(ml.keys()).chain(mr.keys()).copied().collect();
    all_keys.sort_unstable();
    all_keys.dedup();
    for key in all_keys {
        let (b, l, r) = (mb.get(key), ml.get(key), mr.get(key));
        if l == r {
            if let Some(l) = l {
                merged.insert(key.into(), (*l).into());
            }
            continue;
        }
        if b == l {
            if let Some(r) = r {
                merged.insert(key.into(), (*r).into());
            }
            continue;
        }
        if b == r {
            if let Some(l) = l {
                merged.insert(key.into(), (*l).into());
            }
            continue;
        }
        return None;
    }
    let mut order: Vec<String> = Vec::new();
    for (k, _, _) in &cb {
        if merged.contains_key(k) && !order.contains(k) {
            order.push(k.clone());
        }
    }
    let keys_l: Vec<&String> = cl.iter().map(|(k, _, _)| k).collect();
    let keys_r: Vec<&String> = cr.iter().map(|(k, _, _)| k).collect();
    for side_keys in [&keys_l, &keys_r] {
        for (i, k) in side_keys.iter().enumerate() {
            if merged.contains_key(*k) && !order.contains(*k) {
                let anchor = side_keys[..i].iter().rev().find(|p| order.contains(**p));
                match anchor {
                    None => order.insert(0, (*k).clone()),
                    Some(anchor) => {
                        let pos = order.iter().position(|o| o == *anchor).unwrap();
                        order.insert(pos + 1, (*k).clone());
                    }
                }
            }
        }
    }
    if let Some(pos) = order.iter().position(|k| k == "__tail__") {
        let tail = order.remove(pos);
        order.push(tail);
    }
    bump(stats, "decl_merge");
    Some(order.iter().map(|k| merged[k].clone()).collect::<String>())
}

/// Find the unique top-level decl chunk named `name`; returns its index in
/// the chunk list. None when absent, duplicated, or the file does not chunk.
fn named_chunk_index(chunks: &[DeclChunk], name: &str) -> Option<usize> {
    let mut found = None;
    for (i, (key, _, _)) in chunks.iter().enumerate() {
        let base = key.strip_prefix("export+").unwrap_or(key);
        if base.split_once(':').is_some_and(|(_, n)| n == name) {
            if found.is_some() {
                return None;
            }
            found = Some(i);
        }
    }
    found
}

/// Split `text` into the unique top-level decl chunk named `name` and the
/// remainder of the file with that chunk removed. Conservative: None on any
/// ambiguity (parse error, duplicate names, name absent).
pub fn extract_named_chunk(lang: &str, text: &str, name: &str) -> Option<(String, String)> {
    let chunks = decl_chunks(lang, text)?;
    let idx = named_chunk_index(&chunks, name)?;
    let chunk = chunks[idx].1.clone();
    let rest: String = chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != idx)
        .map(|(_, (_, t, _))| t.as_str())
        .collect();
    Some((chunk, rest))
}

/// Replace the unique top-level decl chunk named `name` in `text` with
/// `new_chunk`, preserving surrounding chunks. None on any ambiguity.
pub fn replace_named_chunk(lang: &str, text: &str, name: &str, new_chunk: &str) -> Option<String> {
    let chunks = decl_chunks(lang, text)?;
    let idx = named_chunk_index(&chunks, name)?;
    Some(
        chunks
            .iter()
            .enumerate()
            .map(|(i, (_, t, _))| if i == idx { new_chunk } else { t.as_str() })
            .collect(),
    )
}

/// Rename the top-level declaration named `old` to `new` in `text`, touching
/// only the declaration's own name token. Returns None if it is not found.
fn rename_top_decl(lang: &str, text: &str, old: &str, new: &str) -> Option<String> {
    let tree = parse(lang, text)?;
    let src = text.as_bytes();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        let target = if node.kind() == "export_statement" {
            node.child_by_field_name("declaration").unwrap_or(node)
        } else {
            node
        };
        if let Some(name_node) = target.child_by_field_name("name") {
            if &src[name_node.byte_range()] == old.as_bytes() {
                let mut out = text.to_string();
                out.replace_range(name_node.byte_range(), new);
                return Some(out);
            }
        }
    }
    None
}

/// Identity-aware declaration merge: uses the typed rename ops (base name ->
/// new name, per side) to match declarations across sides by identity rather
/// than by current name, so a rename on one side composes with a body edit on
/// the other. Conservative — returns None (falling back to a conflict) on
/// anything it cannot compose with certainty.
fn decl_merge_idaware(
    lang: &str,
    base: &str,
    left: &str,
    right: &str,
    left_ren: &BTreeMap<String, String>,
    right_ren: &BTreeMap<String, String>,
    stats: &mut BTreeMap<String, u32>,
) -> Option<String> {
    let cb = decl_chunks(lang, base)?;
    let cl = decl_chunks(lang, left)?;
    let cr = decl_chunks(lang, right)?;
    let mb: BTreeMap<&str, &str> = cb.iter().map(|(k, t, _)| (k.as_str(), t.as_str())).collect();
    if mb.len() != cb.len() {
        return None;
    }

    let l_rev: BTreeMap<&str, &str> =
        left_ren.iter().map(|(b, n)| (n.as_str(), b.as_str())).collect();
    let r_rev: BTreeMap<&str, &str> =
        right_ren.iter().map(|(b, n)| (n.as_str(), b.as_str())).collect();
    let canon = |key: &str, rev: &BTreeMap<&str, &str>| -> String {
        match key.split_once(':') {
            Some((kind, name)) => match rev.get(name) {
                Some(base_name) => format!("{kind}:{base_name}"),
                None => key.to_string(),
            },
            None => key.to_string(),
        }
    };
    let cl_canon: BTreeMap<String, &str> =
        cl.iter().map(|(k, t, _)| (canon(k, &l_rev), t.as_str())).collect();
    let cr_canon: BTreeMap<String, &str> =
        cr.iter().map(|(k, t, _)| (canon(k, &r_rev), t.as_str())).collect();
    if cl_canon.len() != cl.len() || cr_canon.len() != cr.len() {
        return None;
    }

    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    let mut all: Vec<String> = mb
        .keys()
        .map(|k| k.to_string())
        .chain(cl_canon.keys().cloned())
        .chain(cr_canon.keys().cloned())
        .collect();
    all.sort_unstable();
    all.dedup();

    for key in &all {
        let b = mb.get(key.as_str()).copied();
        let l = cl_canon.get(key).copied();
        let r = cr_canon.get(key).copied();
        if l == r {
            if let Some(l) = l {
                merged.insert(key.clone(), l.to_string());
            }
            continue;
        }
        if b == l {
            if let Some(r) = r {
                merged.insert(key.clone(), r.to_string());
            }
            continue;
        }
        if b == r {
            if let Some(l) = l {
                merged.insert(key.clone(), l.to_string());
            }
            continue;
        }
        // Both sides diverge from base: only the rename+body compose is safe.
        let (Some(bt), Some(lt), Some(rt)) = (b, l, r) else {
            return None;
        };
        let base_name = key.split_once(':').map(|(_, n)| n.to_string())?;
        let l_new = left_ren.get(&base_name);
        let r_new = right_ren.get(&base_name);
        if let Some(l_new) = l_new {
            if r_new.is_none()
                && rename_top_decl(lang, lt, l_new, &base_name).as_deref() == Some(bt)
                && rt != bt
            {
                let composed = rename_top_decl(lang, rt, &base_name, l_new)?;
                merged.insert(key.clone(), composed);
                continue;
            }
        }
        if let Some(r_new) = r_new {
            if l_new.is_none()
                && rename_top_decl(lang, rt, r_new, &base_name).as_deref() == Some(bt)
                && lt != bt
            {
                let composed = rename_top_decl(lang, lt, &base_name, r_new)?;
                merged.insert(key.clone(), composed);
                continue;
            }
        }
        return None;
    }

    let mut order: Vec<String> = Vec::new();
    for (k, _, _) in &cb {
        if merged.contains_key(k) && !order.contains(k) {
            order.push(k.clone());
        }
    }
    for canon_keys in [&cl_canon, &cr_canon] {
        for k in canon_keys.keys() {
            if merged.contains_key(k) && !order.contains(k) {
                order.push(k.clone());
            }
        }
    }
    if let Some(pos) = order.iter().position(|k| k == "__tail__") {
        let tail = order.remove(pos);
        order.push(tail);
    }
    bump(stats, "idaware_decl_merge");
    Some(order.iter().map(|k| merged[k].clone()).collect::<String>())
}

/// Identity-aware merge entry point: run the normal pipeline first, then — only
/// if it did not resolve — use the typed rename ops to compose a rename on one
/// side with a body edit on the other. Falls back to the normal outcome on any
/// uncertainty, so it can only ever turn a conflict into a clean merge.
pub fn merge_file_idaware(
    lang: Option<&str>,
    base: &str,
    left: &str,
    right: &str,
    left_ren: &BTreeMap<String, String>,
    right_ren: &BTreeMap<String, String>,
) -> Result<MergeOutcome> {
    let base_out = merge_file(lang, base, left, right)?;
    if base_out.status == MergeStatus::Clean {
        return Ok(base_out);
    }
    let Some(lang) = lang else { return Ok(base_out) };
    if left_ren.is_empty() && right_ren.is_empty() {
        return Ok(base_out);
    }
    if !(parses_clean(lang, base) && parses_clean(lang, left) && parses_clean(lang, right)) {
        return Ok(base_out);
    }
    let mut stats = base_out.strategies.clone();
    if let Some(text) = decl_merge_idaware(lang, base, left, right, left_ren, right_ren, &mut stats) {
        if parses_clean(lang, &text) {
            return Ok(MergeOutcome { status: MergeStatus::Clean, text, strategies: stats });
        }
    }
    Ok(base_out)
}

/// Full pipeline: line merge fast path, hunk strategies, then decl merge.
pub fn merge_file(lang: Option<&str>, base: &str, left: &str, right: &str) -> Result<MergeOutcome> {
    let mut stats = BTreeMap::new();
    let (conflicts, marked) = line_merge(base, left, right)?;
    if conflicts == 0 {
        bump(&mut stats, "line_clean");
        return Ok(MergeOutcome { status: MergeStatus::Clean, text: marked, strategies: stats });
    }
    let Some(lang) = lang else {
        return Ok(MergeOutcome {
            status: MergeStatus::Conflict,
            text: marked,
            strategies: stats,
        });
    };
    if !(parses_clean(lang, base) && parses_clean(lang, left) && parses_clean(lang, right)) {
        return Ok(MergeOutcome {
            status: MergeStatus::ParseFallback,
            text: marked,
            strategies: stats,
        });
    }
    let base_tree = parse(lang, base).expect("base parsed clean");
    let doc = parse_markers(&marked);
    let mut resolved: Vec<Segment> = Vec::new();
    let mut unresolved = 0usize;
    for (idx, seg) in doc.iter().enumerate() {
        match seg {
            Segment::Conflict(hunk) => {
                match resolve_hunk(hunk, &doc, idx, &base_tree, lang, &mut stats) {
                    Some(lines) => resolved.push(Segment::Context(lines)),
                    None => {
                        unresolved += 1;
                        resolved.push(seg.clone());
                    }
                }
            }
            Segment::Context(_) => resolved.push(seg.clone()),
        }
    }
    if unresolved == 0 {
        let text = render(&resolved, base.ends_with('\n'))?;
        if parses_clean(lang, &text) {
            return Ok(MergeOutcome { status: MergeStatus::Clean, text, strategies: stats });
        }
        bump(&mut stats, "downgraded_parse");
    }
    if let Some(text) = decl_merge(lang, base, left, right, &mut stats) {
        if parses_clean(lang, &text) {
            return Ok(MergeOutcome { status: MergeStatus::Clean, text, strategies: stats });
        }
    }
    bump(&mut stats, "true_conflict");
    Ok(MergeOutcome { status: MergeStatus::Conflict, text: marked, strategies: stats })
}
