//! CST ingestion: tree-sitter parse into the Merkle DAG, versioned grammar
//! registry, per-grammar round-trip vetting, and text/binary escape hatches.

use crate::hash::Hash;
use crate::object::{CstNode, EntryKind, NodeChild, Object};
use crate::store::Store;
use anyhow::{bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::sync::atomic::{AtomicBool, Ordering};

/// Binaries larger than this are chunked content-defined (FastCDC).
pub const CHUNK_THRESHOLD: usize = 1 << 20;

/// A registered tree-sitter grammar with a pinned version identity.
pub struct Grammar {
    pub name: &'static str,
    pub version: &'static str,
    pub extensions: &'static [&'static str],
    language: fn() -> tree_sitter::Language,
    vetted_bad: AtomicBool,
}

impl Grammar {
    /// The versioned grammar id baked into every node ("rust@0.24").
    pub fn id(&self) -> String {
        format!("{}@{}", self.name, self.version)
    }
}

fn rust_language() -> tree_sitter::Language {
    tree_sitter_rust::LANGUAGE.into()
}

fn typescript_language() -> tree_sitter::Language {
    tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
}

fn python_language() -> tree_sitter::Language {
    tree_sitter_python::LANGUAGE.into()
}

fn javascript_language() -> tree_sitter::Language {
    tree_sitter_javascript::LANGUAGE.into()
}

/// The versioned grammar registry. Versions are part of node identity: a
/// grammar upgrade produces new nodes and never rewrites parsed history.
pub fn grammars() -> &'static [Grammar] {
    static GRAMMARS: std::sync::OnceLock<Vec<Grammar>> = std::sync::OnceLock::new();
    GRAMMARS.get_or_init(|| {
        vec![
            Grammar {
                name: "rust",
                version: "0.24",
                extensions: &["rs"],
                language: rust_language,
                vetted_bad: AtomicBool::new(false),
            },
            Grammar {
                name: "typescript",
                version: "0.23",
                extensions: &["ts", "tsx", "mts", "cts"],
                language: typescript_language,
                vetted_bad: AtomicBool::new(false),
            },
            Grammar {
                name: "python",
                version: "0.25",
                extensions: &["py", "pyi"],
                language: python_language,
                vetted_bad: AtomicBool::new(false),
            },
            Grammar {
                name: "javascript",
                version: "0.25",
                extensions: &["js", "mjs", "cjs", "jsx"],
                language: javascript_language,
                vetted_bad: AtomicBool::new(false),
            },
        ]
    })
}

/// Find the grammar responsible for a file name, if any.
pub fn grammar_for(file_name: &str) -> Option<&'static Grammar> {
    let ext = file_name.rsplit('.').next()?;
    grammars().iter().find(|g| g.extensions.contains(&ext))
}

fn store_ts_node(
    store: &Store,
    src: &[u8],
    node: tree_sitter::Node,
    grammar_id: &str,
) -> Result<Hash> {
    let named_kind = node.kind().to_string();
    if node.child_count() == 0 {
        let text = std::str::from_utf8(&src[node.byte_range()])?.to_string();
        return store.put(&Object::Node(CstNode {
            kind: named_kind,
            grammar: grammar_id.to_string(),
            text: Some(text),
            children: Vec::new(),
        }));
    }
    let mut children = Vec::new();
    let mut cursor = node.walk();
    let mut prev_end = node.start_byte();
    for child in node.children(&mut cursor) {
        let gap = std::str::from_utf8(&src[prev_end..child.start_byte()])?.to_string();
        prev_end = child.end_byte();
        let child_hash = store_ts_node(store, src, child, grammar_id)?;
        children.push(NodeChild { gap, hash: child_hash });
    }
    let trailing = std::str::from_utf8(&src[prev_end..node.end_byte()])?.to_string();
    if !trailing.is_empty() {
        let tail = store.put(&Object::Node(CstNode {
            kind: "_trailing".into(),
            grammar: grammar_id.to_string(),
            text: Some(trailing),
            children: Vec::new(),
        }))?;
        children.push(NodeChild { gap: String::new(), hash: tail });
    }
    store.put(&Object::Node(CstNode {
        kind: named_kind,
        grammar: grammar_id.to_string(),
        text: None,
        children,
    }))
}

/// Reconstruct the exact source text of a stored CST subtree.
pub fn render_node(store: &Store, hash: &Hash) -> Result<String> {
    match store.get(hash)? {
        Object::Node(node) => {
            if let Some(text) = node.text {
                return Ok(text);
            }
            let mut out = String::new();
            for child in &node.children {
                out.push_str(&child.gap);
                out.push_str(&render_node(store, &child.hash)?);
            }
            Ok(out)
        }
        other => bail!("expected CST node, found {other:?}"),
    }
}

/// Ingest one file's bytes into the store. Tries CST first, degrades to a
/// line-structured text blob, then to (possibly chunked) binary. Returns the
/// entry kind and the file object's hash.
pub fn ingest_file(store: &Store, file_name: &str, bytes: &[u8]) -> Result<(EntryKind, Hash)> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        if let Some(grammar) = grammar_for(file_name) {
            if !grammar.vetted_bad.load(Ordering::Relaxed) {
                if let Some(hash) = try_ingest_cst(store, grammar, text)? {
                    return Ok((EntryKind::Cst, hash));
                }
            }
        }
        return Ok((EntryKind::Text, put_text_blob(store, text)?));
    }
    if bytes.len() > CHUNK_THRESHOLD {
        return Ok((EntryKind::ChunkedBinary, put_chunked(store, bytes)?));
    }
    let hash = store.put(&Object::BinBlob { data_b64: B64.encode(bytes) })?;
    Ok((EntryKind::Binary, hash))
}

/// Parse with the grammar and vet the round trip: reconstruction must be
/// byte-identical or the grammar is flagged and the file falls back to text.
fn try_ingest_cst(store: &Store, grammar: &'static Grammar, text: &str) -> Result<Option<Hash>> {
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&(grammar.language)()).is_err() {
        return Ok(None);
    }
    let Some(tree) = parser.parse(text, None) else {
        return Ok(None);
    };
    if tree.root_node().has_error() {
        return Ok(None);
    }
    let grammar_id = grammar.id();
    let root = store_ts_node(store, text.as_bytes(), tree.root_node(), &grammar_id)?;
    let rendered = render_node(store, &root)?;
    if rendered != text {
        grammar.vetted_bad.store(true, Ordering::Relaxed);
        return Ok(None);
    }
    let file = store.put(&Object::CstFile { root, grammar: grammar_id })?;
    Ok(Some(file))
}

fn put_text_blob(store: &Store, text: &str) -> Result<Hash> {
    let trailing_newline = text.ends_with('\n');
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    store.put(&Object::TextBlob { lines, trailing_newline })
}

fn put_chunked(store: &Store, bytes: &[u8]) -> Result<Hash> {
    let chunker = fastcdc::v2020::FastCDC::new(bytes, 64 << 10, 256 << 10, 1 << 20);
    let mut chunks = Vec::new();
    for chunk in chunker {
        let data = &bytes[chunk.offset..chunk.offset + chunk.length];
        chunks.push(store.put(&Object::Chunk { data_b64: B64.encode(data) })?);
    }
    store.put(&Object::ChunkedBlob { chunks, total_len: bytes.len() as u64 })
}

/// Materialize a stored file object back to its exact original bytes.
pub fn materialize_file(store: &Store, kind: EntryKind, hash: &Hash) -> Result<Vec<u8>> {
    crate::metrics::bump_file_materialize();
    match (kind, store.get(hash)?) {
        (EntryKind::Cst, Object::CstFile { root, .. }) => {
            Ok(render_node(store, &root)?.into_bytes())
        }
        (EntryKind::Text, Object::TextBlob { lines, trailing_newline }) => {
            let mut text = lines.join("\n");
            if trailing_newline {
                text.push('\n');
            }
            Ok(text.into_bytes())
        }
        (EntryKind::Binary, Object::BinBlob { data_b64 }) => Ok(B64.decode(data_b64)?),
        (EntryKind::ChunkedBinary, Object::ChunkedBlob { chunks, .. }) => {
            let mut out = Vec::new();
            for chunk_hash in &chunks {
                match store.get(chunk_hash)? {
                    Object::Chunk { data_b64 } => out.extend(B64.decode(data_b64)?),
                    other => bail!("expected chunk, found {other:?}"),
                }
            }
            Ok(out)
        }
        (kind, obj) => bail!("entry kind {kind:?} does not match object {obj:?}"),
    }
}

/// Export a stored file as a plain JSON tree for client-side (WASM)
/// structural rendering: CST files expand into `{kind, gap, text?, children}`
/// nodes straight from the store — no re-parsing anywhere.
pub fn export_json(store: &Store, kind: EntryKind, hash: &Hash) -> Result<serde_json::Value> {
    match (kind, store.get(hash)?) {
        (EntryKind::Cst, Object::CstFile { root, grammar }) => Ok(serde_json::json!({
            "type": "cst",
            "grammar": grammar,
            "root": export_node(store, &root, "")?,
        })),
        _ => {
            let bytes = materialize_file(store, kind, hash)?;
            match String::from_utf8(bytes) {
                Ok(text) => Ok(serde_json::json!({ "type": "text", "text": text })),
                Err(_) => Ok(serde_json::json!({ "type": "binary" })),
            }
        }
    }
}

fn export_node(store: &Store, hash: &Hash, gap: &str) -> Result<serde_json::Value> {
    match store.get(hash)? {
        Object::Node(node) => {
            let children = node
                .children
                .iter()
                .map(|c| export_node(store, &c.hash, &c.gap))
                .collect::<Result<Vec<_>>>()?;
            Ok(serde_json::json!({
                "id": hash.0,
                "kind": node.kind,
                "gap": gap,
                "text": node.text,
                "children": children,
            }))
        }
        Object::Tombstone { why, .. } => Ok(serde_json::json!({
            "id": hash.0,
            "kind": "[redacted]",
            "gap": gap,
            "text": format!("[redacted: {why}]"),
            "children": [],
        })),
        other => bail!("expected CST node, found {other:?}"),
    }
}
