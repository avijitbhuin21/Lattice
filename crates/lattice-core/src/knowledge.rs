//! Repo-level knowledge layer (§4.3): durable, versioned facts about the
//! project that aren't derivable from code. Facts live in
//! `lattice-knowledge.json` versioned IN the tree, so every write is a landed
//! change (full history, `as_of` reads) and is gated by the effective policy
//! (§3.8). Every fact carries its own provenance; retraction is first-class
//! and keeps the fact visible as retracted rather than erasing it.

use crate::change::Intent;
use crate::hash::Hash;
use crate::repo::{inject_provenance, Repo};
use crate::snapshot::flatten_tree;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

pub const KNOWLEDGE_FILE: &str = "lattice-knowledge.json";

/// Who wrote this fact, stamped by the runtime — never model-reported.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FactProvenance {
    pub author: String,
    pub session: String,
    pub when_unix: u64,
    pub runtime: String,
}

/// A first-class retraction (§3.4.2): the fact stays, marked untrusted.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Retraction {
    pub who: String,
    pub when_unix: u64,
    pub reason: String,
}

/// One durable project fact ("we never commit vendor assets", ...).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Fact {
    /// Stable identifier (slug); setting an existing id updates the fact
    /// (old versions remain readable via `as_of`).
    pub id: String,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Optional path glob this fact applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    pub provenance: FactProvenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retracted: Option<Retraction>,
}

/// The whole knowledge layer as stored in the tree.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Knowledge {
    #[serde(default)]
    pub facts: Vec<Fact>,
}

/// Read the knowledge layer as of a change (or HEAD when `as_of` is None).
pub fn knowledge_at(repo: &Repo, as_of: Option<&Hash>) -> Result<Knowledge> {
    let head = match as_of {
        Some(h) => Some(h.clone()),
        None => repo.head()?,
    };
    let Some(id) = head else {
        return Ok(Knowledge::default());
    };
    let files = flatten_tree(&repo.store, &repo.get_change(&id)?.tree)?;
    let Some((kind, hash)) = files.get(KNOWLEDGE_FILE) else {
        return Ok(Knowledge::default());
    };
    let bytes = crate::cst::materialize_file(&repo.store, *kind, hash)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Filter facts by tag, applicable path, and free-text needle.
pub fn query<'a>(
    knowledge: &'a Knowledge,
    tag: Option<&str>,
    path: Option<&str>,
    needle: Option<&str>,
    include_retracted: bool,
) -> Vec<&'a Fact> {
    knowledge
        .facts
        .iter()
        .filter(|f| include_retracted || f.retracted.is_none())
        .filter(|f| tag.is_none_or(|t| f.tags.iter().any(|x| x == t)))
        .filter(|f| {
            path.is_none_or(|p| {
                f.scope.as_deref().is_none_or(|s| crate::gate::glob_match(s, p))
            })
        })
        .filter(|f| {
            needle.is_none_or(|n| {
                let n = n.to_lowercase();
                f.statement.to_lowercase().contains(&n) || f.id.to_lowercase().contains(&n)
            })
        })
        .collect()
}

/// Add or update a fact; the write lands as a change gated by policy (§3.8).
pub fn set_fact(
    repo: &Repo,
    id: &str,
    statement: &str,
    tags: Vec<String>,
    scope: Option<String>,
    runtime: &str,
) -> Result<Hash> {
    let provenance = inject_provenance(runtime, Vec::new());
    let mut knowledge = knowledge_at(repo, None)?;
    let fact = Fact {
        id: id.to_string(),
        statement: statement.to_string(),
        tags,
        scope,
        provenance: FactProvenance {
            author: provenance.author.clone(),
            session: provenance.session.clone(),
            when_unix: provenance.when_unix,
            runtime: provenance.runtime.clone(),
        },
        retracted: None,
    };
    match knowledge.facts.iter_mut().find(|f| f.id == id) {
        Some(existing) => *existing = fact,
        None => knowledge.facts.push(fact),
    }
    let goal = format!("knowledge: set fact `{id}`");
    land_knowledge(repo, knowledge, goal, provenance)
}

/// Retract a fact with a structured reason; the fact stays, marked retracted.
pub fn retract_fact(repo: &Repo, id: &str, reason: &str, runtime: &str) -> Result<Hash> {
    let provenance = inject_provenance(runtime, Vec::new());
    let mut knowledge = knowledge_at(repo, None)?;
    let Some(fact) = knowledge.facts.iter_mut().find(|f| f.id == id) else {
        bail!("no fact with id `{id}`");
    };
    if fact.retracted.is_some() {
        bail!("fact `{id}` is already retracted");
    }
    fact.retracted = Some(Retraction {
        who: provenance.author.clone(),
        when_unix: provenance.when_unix,
        reason: reason.to_string(),
    });
    let goal = format!("knowledge: retract fact `{id}` — {reason}");
    land_knowledge(repo, knowledge, goal, provenance)
}

/// Serialize, policy-gate, and land a knowledge-layer write.
fn land_knowledge(
    repo: &Repo,
    knowledge: Knowledge,
    goal: String,
    provenance: crate::change::Provenance,
) -> Result<Hash> {
    let bytes = serde_json::to_vec_pretty(&knowledge)?;
    let (kind, hash) = crate::cst::ingest_file(&repo.store, KNOWLEDGE_FILE, &bytes)?;
    let mut new_files = match repo.head()? {
        Some(head) => flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?,
        None => crate::snapshot::FileMap::new(),
    };
    new_files.insert(KNOWLEDGE_FILE.to_string(), (kind, hash));

    if let Some(head) = repo.head()? {
        let base_tree = repo.get_change(&head)?.tree.clone();
        let decision = crate::policy::evaluate_trees(
            repo,
            &provenance.author,
            &base_tree,
            &new_files,
            &[],
        )?;
        if decision.require_review || !decision.auto_land {
            bail!(
                "knowledge write refused by policy — submit it as a proposal (`lat propose`):\n  {}",
                decision.reasons.join("\n  ")
            );
        }
    }

    std::fs::write(repo.root.join(KNOWLEDGE_FILE), &bytes)?;
    let intent = Intent {
        goal,
        task: None,
        constraints: Vec::new(),
        claims: Vec::new(),
        resolves: None,
        retracts: None,
    };
    repo.land_files_with(new_files, intent, provenance)
}
