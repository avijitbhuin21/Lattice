//! Client-side structural diff rendering (Phase 5): the Rust merge engine's
//! view of a change, in the browser via WASM. Input is two stored-CST JSON
//! trees exported by `lat serve` (`/api/cst`) — nodes carry their store
//! hashes, so unchanged subtrees are detected by identity without re-parsing
//! anything on the client.

use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct FileJson {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    root: Option<Node>,
}

#[derive(Deserialize, Clone)]
struct Node {
    id: String,
    kind: String,
    #[serde(default)]
    gap: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    children: Vec<Node>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn render_plain(node: &Node, out: &mut String) {
    out.push_str(&esc(&node.gap));
    if let Some(text) = &node.text {
        out.push_str(&esc(text));
    }
    for child in &node.children {
        render_plain(child, out);
    }
}

fn render_wrapped(node: &Node, tag: &str, out: &mut String) {
    let mut inner = String::new();
    render_plain(node, &mut inner);
    if !inner.is_empty() {
        out.push_str(&format!("<{tag}>{inner}</{tag}>"));
    }
}

/// Longest common subsequence over child identity hashes; falls back to kind
/// equality so a modified subtree still pairs with its counterpart.
fn lcs_pairs(old: &[Node], new: &[Node]) -> Vec<(usize, usize)> {
    let n = old.len();
    let m = new.len();
    let mut table = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if old[i].id == new[j].id || old[i].kind == new[j].kind {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i].id == new[j].id || old[i].kind == new[j].kind {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

fn diff_nodes(old: &Node, new: &Node, out: &mut String) {
    // Identical store hash: the whole subtree is unchanged by construction.
    if old.id == new.id {
        render_plain(new, out);
        return;
    }
    // Leaves (or kind changes): atomic replace.
    let leaves = old.children.is_empty() || new.children.is_empty();
    if old.kind != new.kind || leaves {
        render_wrapped(old, "del", out);
        render_wrapped(new, "ins", out);
        return;
    }
    out.push_str(&esc(&new.gap));
    if let Some(text) = &new.text {
        out.push_str(&esc(text));
    }
    let pairs = lcs_pairs(&old.children, &new.children);
    let (mut oi, mut ni) = (0usize, 0usize);
    for (po, pn) in pairs {
        for stale in &old.children[oi..po] {
            render_wrapped(stale, "del", out);
        }
        for fresh in &new.children[ni..pn] {
            render_wrapped(fresh, "ins", out);
        }
        diff_nodes(&old.children[po], &new.children[pn], out);
        oi = po + 1;
        ni = pn + 1;
    }
    for stale in &old.children[oi..] {
        render_wrapped(stale, "del", out);
    }
    for fresh in &new.children[ni..] {
        render_wrapped(fresh, "ins", out);
    }
}

fn diff_lines(old: &str, new: &str, out: &mut String) {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let n = old_lines.len();
    let m = new_lines.len();
    let mut table = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if old_lines[i] == new_lines[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old_lines[i] == new_lines[j] {
            out.push_str(&esc(old_lines[i]));
            out.push('\n');
            i += 1;
            j += 1;
        } else if j < m && (i >= n || table[i][j + 1] >= table[i + 1][j]) {
            out.push_str(&format!("<ins>{}</ins>\n", esc(new_lines[j])));
            j += 1;
        } else if i < n {
            out.push_str(&format!("<del>{}</del>\n", esc(old_lines[i])));
            i += 1;
        }
    }
}

fn render_side(file: &FileJson, tag: &str) -> String {
    let mut out = String::new();
    match (file.kind.as_str(), &file.root, &file.text) {
        ("cst", Some(root), _) => render_wrapped(root, tag, &mut out),
        ("text", _, Some(text)) => out.push_str(&format!("<{tag}>{}</{tag}>", esc(text))),
        _ => {}
    }
    out
}

/// Render an HTML structural diff of two exported file trees. Unchanged
/// subtrees pass through by store-hash identity; changed regions are wrapped
/// in `<ins>`/`<del>`.
#[wasm_bindgen]
pub fn render_structural_diff(old_json: &str, new_json: &str) -> String {
    let old: FileJson = match serde_json::from_str(old_json) {
        Ok(f) => f,
        Err(e) => return format!("parse error (old): {}", esc(&e.to_string())),
    };
    let new: FileJson = match serde_json::from_str(new_json) {
        Ok(f) => f,
        Err(e) => return format!("parse error (new): {}", esc(&e.to_string())),
    };
    let mut out = String::new();
    match (old.kind.as_str(), new.kind.as_str()) {
        ("cst", "cst") => diff_nodes(
            old.root.as_ref().expect("cst has root"),
            new.root.as_ref().expect("cst has root"),
            &mut out,
        ),
        ("text", "text") => diff_lines(
            old.text.as_deref().unwrap_or(""),
            new.text.as_deref().unwrap_or(""),
            &mut out,
        ),
        ("absent", _) => out = render_side(&new, "ins"),
        (_, "absent") => out = render_side(&old, "del"),
        _ => {
            out = render_side(&old, "del");
            out.push_str(&render_side(&new, "ins"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, kind: &str, text: Option<&str>, children: Vec<Node>) -> Node {
        Node {
            id: id.into(),
            kind: kind.into(),
            gap: if text.is_some() || !children.is_empty() { " ".into() } else { String::new() },
            text: text.map(String::from),
            children,
        }
    }

    #[test]
    fn unchanged_subtrees_pass_through_by_hash_identity() {
        let shared = node("aaa", "fn_item", Some("fn a() {}"), vec![]);
        let old = node(
            "r1",
            "source_file",
            None,
            vec![shared.clone(), node("bbb", "fn_item", Some("fn b() {}"), vec![])],
        );
        let new = node(
            "r2",
            "source_file",
            None,
            vec![shared, node("ccc", "fn_item", Some("fn c() {}"), vec![])],
        );
        let mut out = String::new();
        diff_nodes(&old, &new, &mut out);
        assert!(out.contains("fn a() {}"));
        assert!(!out.contains("<del> fn a"), "shared subtree must not be marked");
        assert!(out.contains("<del> fn b() {}</del>"));
        assert!(out.contains("<ins> fn c() {}</ins>"));
    }

    #[test]
    fn text_fallback_diffs_by_line() {
        let mut out = String::new();
        diff_lines("a\nb\nc", "a\nB\nc", &mut out);
        assert!(out.contains("<del>b</del>"));
        assert!(out.contains("<ins>B</ins>"));
        assert!(out.starts_with("a\n"));
    }

    #[test]
    fn html_is_escaped() {
        let mut out = String::new();
        diff_lines("<script>", "<style>", &mut out);
        assert!(!out.contains("<script>"));
        assert!(out.contains("&lt;script&gt;"));
    }
}
