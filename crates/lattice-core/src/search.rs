//! Built-in semantic search (§4.2): an embedding + symbol index maintained by
//! the store itself, updated incrementally per change — because changes are
//! structured, only units touched by a change are re-embedded. The embedding
//! backend is pluggable (`Embedder`); the CLI ships a local ONNX model
//! (fastembed) behind the `fastembed-model` feature.

use crate::hash::Hash;
use crate::repo::Repo;
use crate::snapshot::{flatten_tree, text_contents, FileMap};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const INDEX_FILE: &str = "search_index.json";
const MAX_UNIT_CHARS: usize = 4000;

/// Pluggable embedding backend. `id()` is baked into the index so switching
/// models invalidates stale vectors instead of mixing spaces.
pub trait Embedder {
    fn id(&self) -> String;
    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

/// One indexed unit: a symbol (when the file parses) or a whole file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IndexUnit {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub kind: String,
    pub line: usize,
    /// Hash of the embedded text: unchanged units are never re-embedded.
    pub content_hash: Hash,
    pub vector: Vec<f32>,
}

/// The persisted index, tied to one embedder identity and one indexed head.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SearchIndex {
    pub embedder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indexed_head: Option<Hash>,
    #[serde(default)]
    pub units: Vec<IndexUnit>,
}

/// What an incremental update actually did (observability + tests).
#[derive(Clone, Copy, Debug, Default)]
pub struct UpdateStats {
    pub embedded: usize,
    pub reused: usize,
    pub removed: usize,
}

/// A ranked search hit.
#[derive(Clone, Debug, Serialize)]
pub struct SearchHit {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub kind: String,
    pub line: usize,
    pub score: f32,
}

fn index_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join(INDEX_FILE)
}

/// Load the persisted index; empty when missing or from another embedder.
pub fn load_index(repo: &Repo, embedder_id: &str) -> SearchIndex {
    let loaded: Option<SearchIndex> = std::fs::read(index_path(repo))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    match loaded {
        Some(idx) if idx.embedder == embedder_id => idx,
        _ => SearchIndex { embedder: embedder_id.to_string(), ..Default::default() },
    }
}

fn save_index(repo: &Repo, index: &SearchIndex) -> Result<()> {
    std::fs::write(index_path(repo), serde_json::to_vec(index)?)?;
    Ok(())
}

fn files_at(repo: &Repo, change: Option<&Hash>) -> Result<FileMap> {
    match change {
        None => Ok(FileMap::new()),
        Some(id) => flatten_tree(&repo.store, &repo.get_change(id)?.tree),
    }
}

/// Extract embeddable units for one file: per-symbol when it parses,
/// whole-file otherwise. Returns (symbol, kind, line, text).
fn extract_units(
    repo: &Repo,
    path: &str,
    text: &str,
    head: &Hash,
) -> Vec<(Option<String>, String, usize, String)> {
    let outline = crate::query::outline(repo, path, Some(head)).unwrap_or_default();
    if outline.is_empty() {
        let mut body: String = text.chars().take(MAX_UNIT_CHARS).collect();
        body.insert_str(0, &format!("{path}\n"));
        return vec![(None, "file".into(), 1, body)];
    }
    let lines: Vec<&str> = text.lines().collect();
    outline
        .into_iter()
        .map(|entry| {
            let start = entry.start_line.saturating_sub(1).min(lines.len());
            let end = entry.end_line.min(lines.len());
            let body: String = lines[start..end].join("\n").chars().take(MAX_UNIT_CHARS).collect();
            let unit_text = format!("{path} {} {}\n{body}", entry.kind, entry.name);
            (Some(entry.name), entry.kind, entry.start_line, unit_text)
        })
        .collect()
}

/// Bring the index up to date with HEAD, re-embedding only units belonging to
/// paths changed since the last indexed head (§4.2 incremental maintenance).
pub fn update_index(repo: &Repo, embedder: &mut dyn Embedder) -> Result<UpdateStats> {
    let mut index = load_index(repo, &embedder.id());
    let head = repo.head()?;
    if index.indexed_head == head {
        return Ok(UpdateStats::default());
    }
    let old_files = files_at(repo, index.indexed_head.as_ref())?;
    let new_files = files_at(repo, head.as_ref())?;
    let changed = crate::policy::changed_paths(&old_files, &new_files);

    let mut stats = UpdateStats::default();
    let mut reusable: BTreeMap<(String, Hash), Vec<f32>> = BTreeMap::new();
    index.units.retain(|u| {
        if changed.contains(&u.path) {
            reusable.insert((u.path.clone(), u.content_hash.clone()), u.vector.clone());
            stats.removed += 1;
            false
        } else {
            true
        }
    });

    if let Some(head) = &head {
        let touched: FileMap = new_files
            .iter()
            .filter(|(p, _)| changed.contains(*p))
            .map(|(p, e)| (p.clone(), e.clone()))
            .collect();
        let texts = text_contents(&repo.store, &touched)?;
        let mut pending: Vec<IndexUnit> = Vec::new();
        let mut pending_texts: Vec<String> = Vec::new();
        for (path, text) in &texts {
            for (symbol, kind, line, unit_text) in extract_units(repo, path, text, head) {
                let content_hash = Hash::of_bytes(unit_text.as_bytes());
                if let Some(vector) = reusable.get(&(path.clone(), content_hash.clone())) {
                    stats.reused += 1;
                    index.units.push(IndexUnit {
                        path: path.clone(),
                        symbol,
                        kind,
                        line,
                        content_hash,
                        vector: vector.clone(),
                    });
                } else {
                    pending.push(IndexUnit {
                        path: path.clone(),
                        symbol,
                        kind,
                        line,
                        content_hash,
                        vector: Vec::new(),
                    });
                    pending_texts.push(unit_text);
                }
            }
        }
        if !pending.is_empty() {
            let vectors = embedder.embed(&pending_texts)?;
            anyhow::ensure!(vectors.len() == pending.len(), "embedder returned wrong count");
            for (unit, vector) in pending.iter_mut().zip(vectors) {
                unit.vector = vector;
                stats.embedded += 1;
            }
            index.units.append(&mut pending);
        }
    }
    index.indexed_head = head;
    save_index(repo, &index)?;
    Ok(stats)
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Semantic search over the current state: brings the index up to date
/// incrementally, then ranks units by cosine similarity to the query.
pub fn search(
    repo: &Repo,
    embedder: &mut dyn Embedder,
    query: &str,
    k: usize,
) -> Result<Vec<SearchHit>> {
    update_index(repo, embedder)?;
    let index = load_index(repo, &embedder.id());
    let qv = embedder
        .embed(std::slice::from_ref(&query.to_string()))?
        .into_iter()
        .next()
        .unwrap_or_default();
    let mut hits: Vec<SearchHit> = index
        .units
        .iter()
        .map(|u| SearchHit {
            path: u.path.clone(),
            symbol: u.symbol.clone(),
            kind: u.kind.clone(),
            line: u.line,
            score: cosine(&qv, &u.vector),
        })
        .collect();
    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    hits.truncate(k);
    Ok(hits)
}

/// Local ONNX embedding backend (fastembed, BGE-small-en-v1.5). The model
/// downloads once into `.lat/embed_cache` and runs offline thereafter.
#[cfg(feature = "fastembed-model")]
pub struct FastEmbedder {
    model: fastembed::TextEmbedding,
}

#[cfg(feature = "fastembed-model")]
impl FastEmbedder {
    /// Load (downloading on first use) the default local embedding model.
    pub fn new(repo: &Repo) -> Result<FastEmbedder> {
        let cache = repo.lat_dir().join("embed_cache");
        let options =
            fastembed::TextInitOptions::new(fastembed::EmbeddingModel::BGESmallENV15)
                .with_cache_dir(cache);
        Ok(FastEmbedder { model: fastembed::TextEmbedding::try_new(options)? })
    }
}

#[cfg(feature = "fastembed-model")]
impl Embedder for FastEmbedder {
    fn id(&self) -> String {
        "fastembed/bge-small-en-v1.5".into()
    }

    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
        self.model.embed(refs, None)
    }
}
