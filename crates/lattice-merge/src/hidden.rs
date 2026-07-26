//! Hidden-conflict detection: names that existed in the base, are gone from
//! the merged state, and are still referenced by it. A text merge calls this
//! clean; it is the class of silent breakage that concurrent agents produce.
//!
//! Detection is name-based — no type information, no arity or signature
//! awareness, no cross-language references — so the extractor interface is
//! deliberately small and a host with its own symbol index can supply one.

use crate::checks::{new_arity_mismatches, new_duplicate_definitions};
use crate::parsers::{defined_names, referenced_names};
use crate::structural_merge::{merge_file, MergeOutcome, MergeStatus};
use anyhow::Result;
use std::collections::BTreeSet;

/// Supplies the defined and referenced names of one source text.
pub trait SymbolExtractor {
    /// Names this text declares.
    fn defined(&self, lang: &str, text: &str) -> BTreeSet<String>;

    /// Names this text references without declaring them itself.
    fn referenced(&self, lang: &str, text: &str) -> BTreeSet<String>;
}

/// The built-in tree-sitter extractor covering the bundled grammars.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeSitterExtractor;

impl SymbolExtractor for TreeSitterExtractor {
    fn defined(&self, lang: &str, text: &str) -> BTreeSet<String> {
        defined_names(lang, text)
    }

    fn referenced(&self, lang: &str, text: &str) -> BTreeSet<String> {
        referenced_names(lang, text)
    }
}

/// Names defined in `base_files`, absent from `merged_files`, yet still
/// referenced there — using a caller-supplied extractor.
pub fn hidden_conflicts_with(
    extractor: &dyn SymbolExtractor,
    lang: &str,
    base_files: &[&str],
    merged_files: &[&str],
) -> BTreeSet<String> {
    let mut base_defined = BTreeSet::new();
    for text in base_files {
        base_defined.extend(extractor.defined(lang, text));
    }
    let mut merged_defined = BTreeSet::new();
    let mut merged_refs = BTreeSet::new();
    for text in merged_files {
        merged_defined.extend(extractor.defined(lang, text));
        merged_refs.extend(extractor.referenced(lang, text));
    }
    base_defined
        .difference(&merged_defined)
        .filter(|name| merged_refs.contains(*name))
        .cloned()
        .collect()
}

/// Names defined in `base_files`, absent from `merged_files`, yet still
/// referenced there — using the built-in tree-sitter extractor.
pub fn hidden_conflicts(
    lang: &str,
    base_files: &[&str],
    merged_files: &[&str],
) -> BTreeSet<String> {
    hidden_conflicts_with(&TreeSitterExtractor, lang, base_files, merged_files)
}

/// A merge outcome plus every structural defect its result introduces.
#[derive(Clone, Debug)]
pub struct CheckedMerge {
    pub outcome: MergeOutcome,
    pub hidden: BTreeSet<String>,
    /// Names the merge defines twice in one scope (`kind:name`).
    pub duplicates: BTreeSet<String>,
    /// Call sites the merge leaves at an argument count no signature accepts
    /// (`name/argc`).
    pub arity: BTreeSet<String>,
}

impl CheckedMerge {
    /// True when the merge is textually clean and introduces no dangling
    /// references, duplicate definitions or stale-arity call sites — the only
    /// outcome safe to accept unattended.
    pub fn is_clean(&self) -> bool {
        self.outcome.status == MergeStatus::Clean
            && self.hidden.is_empty()
            && self.duplicates.is_empty()
            && self.arity.is_empty()
    }

    /// Every defect as flat labels, for reporting.
    pub fn defects(&self) -> Vec<String> {
        let mut out: Vec<String> = self.hidden.iter().map(|n| format!("dangling:{n}")).collect();
        out.extend(self.duplicates.iter().map(|n| format!("duplicate:{n}")));
        out.extend(self.arity.iter().map(|n| format!("arity:{n}")));
        out
    }
}

/// Three-way merge that also reports hidden conflicts, with a caller-supplied
/// extractor. Hidden conflicts are only computed for a textually clean merge:
/// a conflicted merge already needs human or agent resolution.
pub fn merge_file_checked_with(
    extractor: &dyn SymbolExtractor,
    lang: Option<&str>,
    base: &str,
    left: &str,
    right: &str,
) -> Result<CheckedMerge> {
    let outcome = merge_file(lang, base, left, right)?;
    let mut checked =
        CheckedMerge { outcome, hidden: BTreeSet::new(), duplicates: BTreeSet::new(), arity: BTreeSet::new() };
    if let Some(lang) = lang {
        if checked.outcome.status == MergeStatus::Clean {
            let merged: &str = &checked.outcome.text;
            checked.hidden = hidden_conflicts_with(extractor, lang, &[base], &[merged]);
            checked.duplicates = new_duplicate_definitions(lang, &[base], &[merged]);
            checked.arity = new_arity_mismatches(lang, &[base], &[merged]);
        }
    }
    Ok(checked)
}

/// Three-way merge over a whole file set, checked across files: dangling
/// references and stale-arity call sites are pooled over every merged file, so
/// a signature change in one file and a call in another are compared. A single
/// conflicting file escalates the whole set.
pub fn merge_files_checked(
    lang: &str,
    files: &[(String, String, String, String)],
) -> Result<(Vec<(String, MergeOutcome)>, CheckedMerge)> {
    let mut per_file = Vec::new();
    let mut conflicted = false;
    let mut strategies: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut merged_texts = Vec::new();
    let mut base_texts = Vec::new();
    for (path, base, left, right) in files {
        let outcome = merge_file(Some(lang), base, left, right)?;
        conflicted |= outcome.status != MergeStatus::Clean;
        for (k, v) in &outcome.strategies {
            *strategies.entry(k.clone()).or_insert(0) += v;
        }
        base_texts.push(base.clone());
        merged_texts.push(outcome.text.clone());
        per_file.push((path.clone(), outcome));
    }
    let joined = merged_texts.join("\n");
    let outcome = MergeOutcome {
        status: if conflicted { MergeStatus::Conflict } else { MergeStatus::Clean },
        text: joined,
        strategies,
    };
    let mut checked =
        CheckedMerge { outcome, hidden: BTreeSet::new(), duplicates: BTreeSet::new(), arity: BTreeSet::new() };
    if !conflicted {
        let base_refs: Vec<&str> = base_texts.iter().map(String::as_str).collect();
        let merged_refs: Vec<&str> = merged_texts.iter().map(String::as_str).collect();
        checked.hidden = hidden_conflicts(lang, &base_refs, &merged_refs);
        checked.duplicates = new_duplicate_definitions(lang, &base_refs, &merged_refs);
        checked.arity = new_arity_mismatches(lang, &base_refs, &merged_refs);
    }
    Ok((per_file, checked))
}

/// Criss-cross safety: with more than one candidate merge base, merge against
/// each and accept a clean result only when every base agrees on it. Divergent
/// clean results mean the answer depends on which base was picked, which is
/// exactly the silent breakage a single-base merge cannot see.
pub fn merge_file_checked_multibase(
    lang: Option<&str>,
    bases: &[&str],
    left: &str,
    right: &str,
) -> Result<CheckedMerge> {
    let mut first: Option<CheckedMerge> = None;
    for base in bases {
        let checked = merge_file_checked(lang, base, left, right)?;
        match &first {
            None => first = Some(checked),
            Some(prev) => {
                if !prev.is_clean() || !checked.is_clean() || prev.outcome.text != checked.outcome.text
                {
                    let mut out = prev.clone();
                    out.outcome.status = MergeStatus::Conflict;
                    out.outcome.strategies.insert("multibase_disagreement".into(), 1);
                    return Ok(out);
                }
            }
        }
    }
    first.ok_or_else(|| anyhow::anyhow!("at least one merge base is required"))
}

/// Three-way merge that also reports hidden conflicts, using the built-in
/// tree-sitter extractor.
pub fn merge_file_checked(
    lang: Option<&str>,
    base: &str,
    left: &str,
    right: &str,
) -> Result<CheckedMerge> {
    merge_file_checked_with(&TreeSitterExtractor, lang, base, left, right)
}
