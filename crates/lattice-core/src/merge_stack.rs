//! The three-layer merge stack ("Land", §3.4): tree-op commutation,
//! structural CST merge with reference tracking, and the verification gate.
//! Divergences are first-class stored objects; resolutions are changes and
//! are never re-resolved; retraction is the first-class inverse (§3.4.2);
//! derived files re-run their generator instead of merging (§3.4.3).

use crate::algebra::commute::commute;
use crate::algebra::model::{Decl, State};
use crate::algebra::Op;
use crate::change::{Confidence, Intent, VerificationResult};
use crate::cst::materialize_file;
use crate::hash::Hash;
use crate::object::{EntryKind, Object};
use crate::parsers::{lang_for_path, parses_clean, rewrite_identifiers, rough_tokens};
use crate::repo::{inject_provenance, Repo};
use crate::snapshot::{build_tree, diff_to_ops, flatten_tree, text_contents, FileMap};
use crate::structural_merge::{
    extract_named_chunk, merge_file_idaware, replace_named_chunk, MergeStatus,
};
use crate::symbols::{extract_decls, SymbolTable};
use crate::workspace::Workspace;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

/// One unresolved file conflict inside a divergence.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FileConflict {
    pub path: String,
    /// diff3-marked text handed to the resolver.
    pub marked: String,
    /// Content signature (path + base/ours/theirs hashes): the key under
    /// which a resolution is remembered and reapplied.
    pub signature: Hash,
}

/// A first-class divergence: a valid, storable, syncable state carrying both
/// sides' intent records — not a working-directory emergency.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Divergence {
    pub base: Hash,
    pub ours_head: Hash,
    pub theirs_tree: Hash,
    pub ours_goals: Vec<String>,
    pub theirs_goal: String,
    pub ops_ours: Vec<crate::algebra::Op>,
    pub ops_theirs: Vec<crate::algebra::Op>,
    pub conflicts: Vec<FileConflict>,
    /// Hidden conflicts from reference tracking: names deleted on one side
    /// but still referenced after the merge.
    pub hidden: Vec<String>,
    /// Result checks that refused the merged state: duplicate definitions and
    /// call sites left at an argument count no signature accepts.
    #[serde(default)]
    pub checks: Vec<String>,
    pub created_unix: u64,
}

/// Divergence index entry (`.lat/divergences/<id>.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DivergenceEntry {
    pub id: Hash,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<Hash>,
    /// Creation time of the divergence, used to order the derived index.
    #[serde(default)]
    pub created_unix: u64,
}

/// Result of a three-layer merge attempt.
pub enum MergeResult {
    /// Every layer passed; the merged file map is ready to land.
    Merged {
        files: FileMap,
        strategies: BTreeMap<String, u32>,
        derived: Vec<String>,
    },
    /// A true conflict survived all layers.
    Diverged(Box<Divergence>),
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

pub use crate::gate::run_gate;
use crate::gate::glob_match;

fn conflict_signature(path: &str, base: Option<&Hash>, ours: Option<&Hash>, theirs: Option<&Hash>) -> Hash {
    let fmt = |h: Option<&Hash>| h.map(|h| h.0.clone()).unwrap_or_default();
    Hash::of_bytes(
        format!("{path}|{}|{}|{}", fmt(base), fmt(ours), fmt(theirs)).as_bytes(),
    )
}

fn resolutions_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("resolutions.json")
}

/// Load the resolutions memory: conflict signature -> resolved content.
pub fn load_resolutions(repo: &Repo) -> Result<BTreeMap<String, (EntryKind, Hash)>> {
    let path = resolutions_path(repo);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn save_resolutions(repo: &Repo, map: &BTreeMap<String, (EntryKind, Hash)>) -> Result<()> {
    fs::write(resolutions_path(repo), serde_json::to_vec_pretty(map)?)?;
    Ok(())
}

fn text_of(repo: &Repo, entry: Option<&(EntryKind, Hash)>) -> Result<Option<String>> {
    match entry {
        None => Ok(None),
        Some((kind, hash)) => {
            if matches!(kind, EntryKind::Cst | EntryKind::Text) {
                let bytes = materialize_file(&repo.store, *kind, hash)?;
                Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
            } else {
                Ok(None)
            }
        }
    }
}

/// Build the algebra `State` and symbol table for the base tree — the shared
/// identity frame both sides' ops are computed against.
fn base_model(base_texts: &BTreeMap<String, String>) -> (State, SymbolTable) {
    let mut extracted = BTreeMap::new();
    for (path, text) in base_texts {
        let name = path.rsplit('/').next().unwrap_or(path);
        extracted.insert(path.clone(), extract_decls(name, text));
    }
    let mut table = SymbolTable::default();
    table.reconcile(&extracted);
    let mut decls = BTreeMap::new();
    for s in &table.symbols {
        if s.live {
            decls.insert(
                s.id.clone(),
                Decl {
                    id: s.id.clone(),
                    scope: s.path.clone(),
                    name: s.name.clone(),
                    body: String::new(),
                    refs: BTreeSet::new(),
                },
            );
        }
    }
    (State { decls, files: BTreeMap::new() }, table)
}

/// The typed ops for one side, computed against the shared base identity frame
/// so ids line up across sides.
fn aligned_ops(
    base_table: &SymbolTable,
    base_texts: &BTreeMap<String, String>,
    side_texts: &BTreeMap<String, String>,
) -> Vec<Op> {
    diff_to_ops(base_texts, side_texts, &mut base_table.clone())
}

/// The base file a typed op pertains to (its declaration's home file).
fn op_path(op: &Op, base_table: &SymbolTable) -> Option<String> {
    match op {
        Op::EditText { file, .. } => Some(file.clone()),
        Op::AddDecl { scope, .. } => Some(scope.clone()),
        _ => op.target_id().and_then(|id| base_table.get(id).map(|s| s.path.clone())),
    }
}

/// For one file: the per-side rename maps (base name -> new name), but only
/// when every op pair the two sides made on the *same* declaration commutes
/// (the Engine-B gate). Returns empty maps otherwise, which disables the
/// identity-aware compose and preserves the existing merge behaviour.
fn idaware_renames(
    path: &str,
    base_table: &SymbolTable,
    base_state: &State,
    ops_ours: &[Op],
    ops_theirs: &[Op],
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let empty = (BTreeMap::new(), BTreeMap::new());
    let here = |ops: &[Op]| -> Vec<Op> {
        ops.iter().filter(|o| op_path(o, base_table).as_deref() == Some(path)).cloned().collect()
    };
    let ours_here = here(ops_ours);
    let theirs_here = here(ops_theirs);
    for a in &ours_here {
        for b in &theirs_here {
            if a.target_id().is_some()
                && a.target_id() == b.target_id()
                && !commute(base_state, a, b, None, None)
            {
                return empty;
            }
        }
    }
    let renames = |ops: &[Op]| -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        for op in ops {
            if let Op::Rename { id, new_name } = op {
                if let Some(sym) = base_table.get(id) {
                    m.insert(sym.name.clone(), new_name.clone());
                }
            }
        }
        m
    };
    (renames(&ours_here), renames(&theirs_here))
}

/// Cross-file Move-vs-body-edit compose (Engine B, multi-path): when one side
/// moved a declaration to another file and the other side edited its body in
/// place, the ops commute — produce the merged text for both files directly
/// (declaration lands at the new location with the edited body). Conservative:
/// only fires when each side touched nothing else in the involved files.
fn move_edit_overrides(
    base_table: &SymbolTable,
    base_state: &State,
    base_texts: &BTreeMap<String, String>,
    ours_texts: &BTreeMap<String, String>,
    theirs_texts: &BTreeMap<String, String>,
    ops_ours: &[Op],
    ops_theirs: &[Op],
) -> BTreeMap<String, String> {
    let mut overrides: BTreeMap<String, String> = BTreeMap::new();
    let mut poisoned: BTreeSet<String> = BTreeSet::new();
    let sides = [
        (ops_ours, ours_texts, ops_theirs, theirs_texts),
        (ops_theirs, theirs_texts, ops_ours, ours_texts),
    ];
    for (mover_ops, mover_texts, editor_ops, editor_texts) in sides {
        for op in mover_ops {
            let Op::Move { id, new_scope } = op else { continue };
            let mover_on_id =
                mover_ops.iter().filter(|o| o.target_id() == Some(id)).count();
            let editor_on_id: Vec<&Op> =
                editor_ops.iter().filter(|o| o.target_id() == Some(id)).collect();
            if mover_on_id != 1 || editor_on_id.len() != 1 {
                continue;
            }
            let edit = editor_on_id[0];
            if !matches!(edit, Op::ModifyBody { .. })
                || !commute(base_state, op, edit, None, None)
            {
                continue;
            }
            let Some(sym) = base_table.get(id) else { continue };
            let (src, dst, name) = (sym.path.clone(), new_scope.clone(), sym.name.clone());
            if src == dst {
                continue;
            }
            let (Some(lang), Some(lang_dst)) = (lang_for_path(&src), lang_for_path(&dst))
            else {
                continue;
            };
            if lang != lang_dst {
                continue;
            }
            if editor_texts.get(&dst) != base_texts.get(&dst) {
                continue;
            }
            let (Some(base_src), Some(mover_src), Some(editor_src), Some(mover_dst)) = (
                base_texts.get(&src),
                mover_texts.get(&src),
                editor_texts.get(&src),
                mover_texts.get(&dst),
            ) else {
                continue;
            };
            let Some((base_chunk, base_rest)) = extract_named_chunk(lang, base_src, &name)
            else {
                continue;
            };
            // Mover: pure removal at source, body-preserving insert at destination.
            if rough_tokens(mover_src) != rough_tokens(&base_rest) {
                continue;
            }
            let Some((moved_chunk, _)) = extract_named_chunk(lang, mover_dst, &name) else {
                continue;
            };
            if rough_tokens(&moved_chunk) != rough_tokens(&base_chunk) {
                continue;
            }
            // Editor: changed only this declaration in the source file.
            let Some((edited_chunk, editor_rest)) = extract_named_chunk(lang, editor_src, &name)
            else {
                continue;
            };
            if rough_tokens(&editor_rest) != rough_tokens(&base_rest) {
                continue;
            }
            let Some(merged_dst) = replace_named_chunk(lang, mover_dst, &name, &edited_chunk)
            else {
                continue;
            };
            if !parses_clean(lang, &merged_dst) || !parses_clean(lang, mover_src) {
                continue;
            }
            for (path, text) in [(src, mover_src.clone()), (dst, merged_dst)] {
                if overrides.insert(path.clone(), text).is_some() {
                    poisoned.insert(path);
                }
            }
        }
    }
    for path in poisoned {
        overrides.remove(&path);
    }
    overrides
}

/// Three-way merge of file maps through layers 1 and 2. `use_layer1` is
/// false for command-originated changes (lower-confidence tier): both-side
/// paths then always go through the structural machinery.
#[allow(clippy::too_many_arguments)]
pub fn merge_trees(
    repo: &Repo,
    base_files: &FileMap,
    ours_files: &FileMap,
    theirs_files: &FileMap,
    ours_goals: Vec<String>,
    theirs_goal: String,
    base_change: &Hash,
    ours_head: &Hash,
) -> Result<MergeResult> {
    let config = repo.config()?;
    let resolutions = load_resolutions(repo)?;
    let mut merged = base_files.clone();
    let mut strategies: BTreeMap<String, u32> = BTreeMap::new();
    let mut conflicts: Vec<FileConflict> = Vec::new();
    let mut derived: Vec<String> = Vec::new();

    // Engine B: typed ops for each side against the shared base identity frame,
    // used to compose renames with body edits (identity-aware merge).
    let base_texts_all = text_contents(&repo.store, base_files)?;
    let ours_texts_all = text_contents(&repo.store, ours_files)?;
    let theirs_texts_all = text_contents(&repo.store, theirs_files)?;
    let (base_state, base_table) = base_model(&base_texts_all);
    let ops_ours = aligned_ops(&base_table, &base_texts_all, &ours_texts_all);
    let ops_theirs = aligned_ops(&base_table, &base_texts_all, &theirs_texts_all);
    let overrides = move_edit_overrides(
        &base_table,
        &base_state,
        &base_texts_all,
        &ours_texts_all,
        &theirs_texts_all,
        &ops_ours,
        &ops_theirs,
    );

    let mut paths: BTreeSet<&String> = BTreeSet::new();
    paths.extend(base_files.keys());
    paths.extend(ours_files.keys());
    paths.extend(theirs_files.keys());

    for path in paths {
        // Engine B multi-path compose: a Move on one side + body edit on the
        // other resolved to a definitive merged text for both files involved.
        if let Some(text) = overrides.get(path) {
            *strategies.entry("move_edit_compose".into()).or_insert(0) += 1;
            let name = path.rsplit('/').next().unwrap_or(path);
            let entry = crate::cst::ingest_file(&repo.store, name, text.as_bytes())?;
            merged.insert(path.clone(), entry);
            continue;
        }
        let b = base_files.get(path);
        let o = ours_files.get(path);
        let t = theirs_files.get(path);
        let ours_changed = o != b;
        let theirs_changed = t != b;
        // Layer 1: tree-op commutation — edits to disjoint paths compose.
        if !theirs_changed {
            apply_side(&mut merged, path, o);
            continue;
        }
        if !ours_changed {
            *strategies.entry("layer1_commute".into()).or_insert(0) += 1;
            apply_side(&mut merged, path, t);
            continue;
        }
        if o == t {
            apply_side(&mut merged, path, o);
            continue;
        }
        // Derived files are never merged: regenerate against merged sources.
        if config.generators.iter().any(|g| glob_match(&g.pattern, path)) {
            derived.push(path.clone());
            apply_side(&mut merged, path, t);
            continue;
        }
        // Resolutions-as-changes: the same conflict is never resolved twice.
        let sig = conflict_signature(
            path,
            b.map(|e| &e.1),
            o.map(|e| &e.1),
            t.map(|e| &e.1),
        );
        if let Some(resolution) = resolutions.get(&sig.0) {
            *strategies.entry("resolution_replay".into()).or_insert(0) += 1;
            merged.insert(path.clone(), resolution.clone());
            continue;
        }
        // Delete-vs-modify is a true conflict.
        let (Some(_), Some(_)) = (o, t) else {
            conflicts.push(FileConflict {
                path: path.clone(),
                marked: format!("delete/modify conflict on {path}"),
                signature: sig,
            });
            continue;
        };
        // Layer 2: structural merge (line fast path inside merge_file).
        let base_text = text_of(repo, b)?.unwrap_or_default();
        let ours_text = text_of(repo, o)?;
        let theirs_text = text_of(repo, t)?;
        let (Some(ours_text), Some(theirs_text)) = (ours_text, theirs_text) else {
            conflicts.push(FileConflict {
                path: path.clone(),
                marked: format!("binary conflict on {path}"),
                signature: sig,
            });
            continue;
        };
        let outcome = {
            let (lr, rr) =
                idaware_renames(path, &base_table, &base_state, &ops_ours, &ops_theirs);
            merge_file_idaware(lang_for_path(path), &base_text, &ours_text, &theirs_text, &lr, &rr)?
        };
        for (k, v) in outcome.strategies {
            *strategies.entry(k).or_insert(0) += v;
        }
        if outcome.status == MergeStatus::Clean {
            let name = path.rsplit('/').next().unwrap_or(path);
            let entry = crate::cst::ingest_file(&repo.store, name, outcome.text.as_bytes())?;
            merged.insert(path.clone(), entry);
        } else {
            conflicts.push(FileConflict { path: path.clone(), marked: outcome.text, signature: sig });
        }
    }

    // Layer 2 reference tracking: hidden conflicts across the merged state,
    // plus the result checks that need no reference graph — duplicate
    // definitions per file and stale-arity call sites pooled across files.
    let per_lang_texts = |files: &FileMap, lang: &str| -> Result<Vec<String>> {
        let mut out = Vec::new();
        for (p, e) in files {
            if lang_for_path(p) == Some(lang) {
                if let Some(text) = text_of(repo, Some(e))? {
                    out.push(text);
                }
            }
        }
        Ok(out)
    };
    let compute_hidden = |merged: &FileMap| -> Result<BTreeSet<String>> {
        let mut hidden: BTreeSet<String> = BTreeSet::new();
        for lang in ["rust", "typescript", "tsx", "python", "javascript"] {
            let base_texts = per_lang_texts(base_files, lang)?;
            let merged_texts = per_lang_texts(merged, lang)?;
            let base_refs: Vec<&str> = base_texts.iter().map(String::as_str).collect();
            let merged_refs: Vec<&str> = merged_texts.iter().map(String::as_str).collect();
            hidden.extend(crate::hidden::hidden_conflicts(lang, &base_refs, &merged_refs));
        }
        Ok(hidden)
    };
    let compute_checks = |merged: &FileMap| -> Result<BTreeSet<String>> {
        let mut checks: BTreeSet<String> = BTreeSet::new();
        for lang in ["rust", "typescript", "tsx", "python", "javascript"] {
            let base_texts = per_lang_texts(base_files, lang)?;
            let merged_texts = per_lang_texts(merged, lang)?;
            let base_refs: Vec<&str> = base_texts.iter().map(String::as_str).collect();
            let merged_refs: Vec<&str> = merged_texts.iter().map(String::as_str).collect();
            checks.extend(
                crate::checks::new_duplicate_definitions(lang, &base_refs, &merged_refs)
                    .into_iter()
                    .map(|d| format!("duplicate-definition: {d}")),
            );
            checks.extend(
                crate::checks::new_arity_mismatches(lang, &base_refs, &merged_refs)
                    .into_iter()
                    .map(|a| format!("stale-call-arity: {a}")),
            );
        }
        Ok(checks)
    };
    let mut hidden: BTreeSet<String> = BTreeSet::new();
    let mut checks: BTreeSet<String> = BTreeSet::new();
    if conflicts.is_empty() {
        hidden = compute_hidden(&merged)?;
        checks = compute_checks(&merged)?;
    }

    // Rename-aware reference repair: a hidden conflict whose "deleted" name
    // was actually renamed by one side is stale-caller breakage, not a true
    // conflict — rewrite the remaining references to the new name.
    if conflicts.is_empty() && !hidden.is_empty() {
        let mut renames: BTreeMap<String, String> = BTreeMap::new();
        let mut ambiguous: BTreeSet<String> = BTreeSet::new();
        for op in ops_ours.iter().chain(ops_theirs.iter()) {
            if let Op::Rename { id, new_name } = op {
                if let Some(sym) = base_table.get(id) {
                    if let Some(prev) = renames.insert(sym.name.clone(), new_name.clone()) {
                        if prev != *new_name {
                            ambiguous.insert(sym.name.clone());
                        }
                    }
                }
            }
        }
        let mut rewrote = false;
        for old in hidden.clone() {
            let Some(new_name) = renames.get(&old) else { continue };
            if ambiguous.contains(&old) {
                continue;
            }
            for (path, entry) in merged.clone() {
                let Some(lang) = lang_for_path(&path) else { continue };
                let Some(text) = text_of(repo, Some(&entry))? else { continue };
                let Some(new_text) = rewrite_identifiers(lang, &text, &old, new_name) else {
                    continue;
                };
                if !parses_clean(lang, &new_text) {
                    continue;
                }
                let name = path.rsplit('/').next().unwrap_or(&path);
                let new_entry = crate::cst::ingest_file(&repo.store, name, new_text.as_bytes())?;
                merged.insert(path.clone(), new_entry);
                *strategies.entry("rename_ref_rewrite".into()).or_insert(0) += 1;
                rewrote = true;
            }
        }
        if rewrote {
            hidden = compute_hidden(&merged)?;
        }
    }

    if conflicts.is_empty() && hidden.is_empty() && checks.is_empty() {
        return Ok(MergeResult::Merged { files: merged, strategies, derived });
    }

    // Build the first-class divergence carrying both sides' intents and ops.
    let base_texts = text_contents(&repo.store, base_files)?;
    let ours_texts = text_contents(&repo.store, ours_files)?;
    let theirs_texts = text_contents(&repo.store, theirs_files)?;
    let mut table_a = repo.symbols()?;
    let mut table_b = table_a.clone();
    let ops_ours = crate::snapshot::diff_to_ops(&base_texts, &ours_texts, &mut table_a);
    let ops_theirs = crate::snapshot::diff_to_ops(&base_texts, &theirs_texts, &mut table_b);
    let theirs_tree = build_tree(&repo.store, theirs_files)?;
    Ok(MergeResult::Diverged(Box::new(Divergence {
        base: base_change.clone(),
        ours_head: ours_head.clone(),
        theirs_tree,
        ours_goals,
        theirs_goal,
        ops_ours,
        ops_theirs,
        conflicts,
        hidden: hidden.into_iter().collect(),
        checks: checks.into_iter().collect(),
        created_unix: now_unix(),
    })))
}

fn apply_side(merged: &mut FileMap, path: &str, side: Option<&(EntryKind, Hash)>) {
    match side {
        Some(entry) => {
            merged.insert(path.to_string(), entry.clone());
        }
        None => {
            merged.remove(path);
        }
    }
}

/// Outcome of landing a workspace through the stack.
#[derive(Debug)]
pub enum LandOutcome {
    Landed(Hash),
    Diverged(Hash),
    GateFailed(Vec<VerificationResult>),
}

fn div_dir(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("divergences")
}

fn legacy_div_index(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("divergences.json")
}

/// Import a pre-split `divergences.json` into one file per divergence.
fn absorb_legacy_index(repo: &Repo) -> Result<()> {
    let legacy = legacy_div_index(repo);
    if !legacy.exists() {
        return Ok(());
    }
    let entries: Vec<DivergenceEntry> =
        serde_json::from_slice(&fs::read(&legacy)?).unwrap_or_default();
    for entry in entries {
        let path = div_dir(repo).join(format!("{}.json", entry.id.0));
        if !path.exists() {
            crate::fsutil::write_atomic(&path, &serde_json::to_vec_pretty(&entry)?)?;
        }
    }
    fs::remove_file(&legacy).ok();
    Ok(())
}

fn save_div_entry(repo: &Repo, entry: &DivergenceEntry) -> Result<()> {
    let path = div_dir(repo).join(format!("{}.json", entry.id.0));
    crate::fsutil::write_atomic(&path, &serde_json::to_vec_pretty(entry)?)
}

/// Derive the divergence index by listing `.lat/divergences/`. A corrupt or
/// truncated record is skipped, never fatal: the others stay readable.
fn load_div_index(repo: &Repo) -> Result<Vec<DivergenceEntry>> {
    absorb_legacy_index(repo)?;
    let dir = div_dir(repo);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out: Vec<DivergenceEntry> = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        if let Ok(record) = serde_json::from_slice::<DivergenceEntry>(&bytes) {
            out.push(record);
        }
    }
    out.sort_by(|a, b| a.created_unix.cmp(&b.created_unix).then(a.id.0.cmp(&b.id.0)));
    Ok(out)
}

/// List divergences with status.
pub fn list_divergences(repo: &Repo) -> Result<Vec<DivergenceEntry>> {
    load_div_index(repo)
}

/// Fetch a divergence object.
pub fn get_divergence(repo: &Repo, id: &Hash) -> Result<Divergence> {
    match repo.store.get(id)? {
        Object::Divergence(d) => Ok(*d),
        other => bail!("{id} is not a divergence ({other:?})"),
    }
}

fn store_divergence(repo: &Repo, div: Divergence) -> Result<Hash> {
    let created = div.created_unix;
    let id = repo.store.put(&Object::Divergence(Box::new(div)))?;
    let path = div_dir(repo).join(format!("{}.json", id.0));
    if !path.exists() {
        save_div_entry(
            repo,
            &DivergenceEntry {
                id: id.clone(),
                status: "open".into(),
                resolved_by: None,
                created_unix: created,
            },
        )?;
    }
    Ok(id)
}

/// Land a workspace through the full three-layer stack.
pub fn land_workspace(repo: &Repo, ws_name: &str, mut intent: Intent) -> Result<LandOutcome> {
    let _lock = repo.lock()?;
    let mut ws = Workspace::open(repo, ws_name)?;
    let theirs_files = ws.effective_files(repo)?;
    let head = repo.head()?.context("repository has no HEAD")?;
    let base_change = ws.manifest.base.clone();

    let (files, derived, strategies): (FileMap, Vec<String>, BTreeMap<String, u32>) =
        if head == base_change {
            (theirs_files.clone(), Vec::new(), BTreeMap::new())
        } else {
            let base_files = flatten_tree(&repo.store, &repo.get_change(&base_change)?.tree)?;
            let ours_files = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
            let ours_goals = goals_between(repo, &base_change, &head)?;
            let use_layer1 = !changes_between_command_originated(repo, &base_change, &head)?;
            let result = merge_trees(
                repo,
                &base_files,
                &ours_files,
                &theirs_files,
                ours_goals,
                intent.goal.clone(),
                &base_change,
                &head,
            )?;
            match result {
                MergeResult::Diverged(div) => {
                    let id = store_divergence(repo, *div)?;
                    return Ok(LandOutcome::Diverged(id));
                }
                MergeResult::Merged { files, strategies, derived } => {
                    let mut strategies = strategies;
                    if !use_layer1 {
                        strategies.insert("layer1_skipped_low_confidence".into(), 1);
                    }
                    (files, derived, strategies)
                }
            }
        };

    let (files, evidence, green) = run_gate(repo, &files, &derived)?;
    if !green {
        return Ok(LandOutcome::GateFailed(evidence));
    }
    if !strategies.is_empty() {
        intent
            .claims
            .push(format!("merge strategies: {strategies:?}"));
    }
    let id = repo.land_files_full(files, intent, inject_provenance("cli", Vec::new()), evidence, Confidence::Normal)?;
    // Re-point the workspace at the new head; the next reconcile recomputes
    // the overlay against it.
    let dirty: Vec<String> = ws.manifest.stat_cache.keys().cloned().collect();
    ws.manifest.base = id.clone();
    for p in dirty {
        ws.manifest.hints.insert(p);
    }
    ws.save()?;
    Ok(LandOutcome::Landed(id))
}

fn goals_between(repo: &Repo, base: &Hash, head: &Hash) -> Result<Vec<String>> {
    let ids = repo.log_ids()?;
    let mut goals = Vec::new();
    let mut in_range = false;
    for id in ids {
        if id == *base {
            in_range = true;
            continue;
        }
        if in_range {
            goals.push(repo.get_change(&id)?.intent.goal);
        }
        if id == *head {
            break;
        }
    }
    Ok(goals)
}

fn changes_between_command_originated(repo: &Repo, base: &Hash, head: &Hash) -> Result<bool> {
    let ids = repo.log_ids()?;
    let mut in_range = false;
    for id in ids {
        if id == *base {
            in_range = true;
            continue;
        }
        if in_range && repo.get_change(&id)?.confidence == Confidence::CommandOriginated {
            return Ok(true);
        }
        if id == *head {
            break;
        }
    }
    Ok(false)
}

/// Materialize a divergence's conflicts for a resolver: marked files land in
/// `.lat/resolve/<id>/` and both sides' intents in `INTENTS.txt`.
pub fn open_resolution(repo: &Repo, id: &Hash) -> Result<std::path::PathBuf> {
    let div = get_divergence(repo, id)?;
    let dir = repo.lat_dir().join("resolve").join(id.short());
    fs::create_dir_all(&dir)?;
    for conflict in &div.conflicts {
        let target = dir.join(&conflict.path);
        fs::create_dir_all(target.parent().context("file has parent")?)?;
        fs::write(target, &conflict.marked)?;
    }
    let mut intents = String::from("== Ours (already landed) ==\n");
    for g in &div.ours_goals {
        intents.push_str(&format!("- {g}\n"));
    }
    intents.push_str(&format!("\n== Theirs (diverged) ==\n- {}\n", div.theirs_goal));
    if !div.hidden.is_empty() {
        intents.push_str(&format!("\n== Hidden conflicts (deleted but still referenced) ==\n{}\n", div.hidden.join(", ")));
    }
    if !div.checks.is_empty() {
        intents.push_str(&format!("\n== Failed result checks ==\n{}\n", div.checks.join(", ")));
    }
    fs::write(dir.join("INTENTS.txt"), intents)?;
    Ok(dir)
}

/// Finish a resolution: read the resolver's edited files, re-run the merge
/// with them, land the result as a change linked to the divergence, and
/// remember every conflict resolution for replay.
pub fn finish_resolution(repo: &Repo, id: &Hash, goal: String) -> Result<LandOutcome> {
    let _lock = repo.lock()?;
    let div = get_divergence(repo, id)?;
    let dir = repo.lat_dir().join("resolve").join(id.short());
    let base_files = flatten_tree(&repo.store, &repo.get_change(&div.base)?.tree)?;
    let ours_files = flatten_tree(&repo.store, &repo.get_change(&div.ours_head)?.tree)?;
    let theirs_files = flatten_tree(&repo.store, &div.theirs_tree)?;
    let mut resolutions = load_resolutions(repo)?;
    for conflict in &div.conflicts {
        let edited = dir.join(&conflict.path);
        if !edited.is_file() {
            bail!("missing resolved file: {}", conflict.path);
        }
        let text = fs::read_to_string(&edited)?;
        if text.contains("<<<<<<<") || text.contains(">>>>>>>") {
            bail!("{} still contains conflict markers", conflict.path);
        }
        let name = conflict.path.rsplit('/').next().unwrap_or(&conflict.path);
        let entry = crate::cst::ingest_file(&repo.store, name, text.as_bytes())?;
        resolutions.insert(conflict.signature.0.clone(), entry);
    }
    save_resolutions(repo, &resolutions)?;
    // Re-run the merge: recorded resolutions now cover every conflict.
    let result = merge_trees(
        repo,
        &base_files,
        &ours_files,
        &theirs_files,
        div.ours_goals.clone(),
        div.theirs_goal.clone(),
        &div.base,
        &div.ours_head,
    )?;
    let MergeResult::Merged { files, derived, .. } = result else {
        bail!("merge still diverges after resolution — are all conflicts resolved?");
    };
    let (files, evidence, green) = run_gate(repo, &files, &derived)?;
    if !green {
        return Ok(LandOutcome::GateFailed(evidence));
    }
    let intent = Intent { goal, resolves: Some(id.clone()), ..Default::default() };
    let change_id = repo.land_files_full(
        files,
        intent,
        inject_provenance("cli", Vec::new()),
        evidence,
        Confidence::Normal,
    )?;
    let mut index = load_div_index(repo)?;
    for entry in &mut index {
        if entry.id == *id {
            entry.status = "resolved".into();
            entry.resolved_by = Some(change_id.clone());
            save_div_entry(repo, entry)?;
        }
    }
    fs::remove_dir_all(&dir).ok();
    Ok(LandOutcome::Landed(change_id))
}

/// Retraction (§3.4.2): land the inverse of a change through the same
/// three-layer stack, linked to it with a structured reason.
pub fn retract(repo: &Repo, target: &Hash, reason: &str) -> Result<LandOutcome> {
    let _lock = repo.lock()?;
    let change = repo.get_change(target)?;
    let head = repo.head()?.context("no HEAD")?;
    let parent_tree = match change.provenance.parent_changes.first() {
        Some(parent) => repo.get_change(parent)?.tree,
        None => build_tree(&repo.store, &FileMap::new())?,
    };
    let goal = format!("Retract {}: {reason}", target.short());
    let intent = Intent { goal: goal.clone(), retracts: Some(target.clone()), ..Default::default() };
    let base_files = flatten_tree(&repo.store, &change.tree)?;
    let theirs_files = flatten_tree(&repo.store, &parent_tree)?;
    let ours_files = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
    if head == *target {
        let (files, evidence, green) = run_gate(repo, &theirs_files, &[])?;
        if !green {
            return Ok(LandOutcome::GateFailed(evidence));
        }
        let id = repo.land_files_full(files, intent, inject_provenance("cli", Vec::new()), evidence, Confidence::Normal)?;
        return Ok(LandOutcome::Landed(id));
    }
    let result = merge_trees(
        repo,
        &base_files,
        &ours_files,
        &theirs_files,
        goals_between(repo, target, &head)?,
        goal,
        target,
        &head,
    )?;
    match result {
        MergeResult::Diverged(div) => {
            let id = store_divergence(repo, *div)?;
            Ok(LandOutcome::Diverged(id))
        }
        MergeResult::Merged { files, derived, .. } => {
            let (files, evidence, green) = run_gate(repo, &files, &derived)?;
            if !green {
                return Ok(LandOutcome::GateFailed(evidence));
            }
            let id = repo.land_files_full(files, intent, inject_provenance("cli", Vec::new()), evidence, Confidence::Normal)?;
            Ok(LandOutcome::Landed(id))
        }
    }
}
