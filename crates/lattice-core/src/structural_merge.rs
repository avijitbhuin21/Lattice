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

fn node_key(node: tree_sitter::Node, src: &[u8], lang: &str) -> (String, bool) {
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
            let (inner, anon) = node_key(decl, src, lang);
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
        let (mut key, is_anon) = node_key(node, src, lang);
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
