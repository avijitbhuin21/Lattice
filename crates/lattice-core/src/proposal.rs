//! Proposals (the PR successor): a change plus machine-checkable claims,
//! auto-landing when the gate is green and the policy allows. Includes
//! batched speculative verification with bisect-on-red (§3.4.1) and
//! tournament merges (§4.4).

use crate::change::{Confidence, Intent, Provenance};
use crate::gate::run_gate;
use crate::hash::Hash;
use crate::merge_stack::{merge_trees, MergeResult};
use crate::object::Object;
use crate::policy;
use crate::repo::{inject_provenance, Repo};
use crate::snapshot::{build_tree, flatten_tree, FileMap};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;

/// A proposal: base + proposed tree + intent (with claims) + provenance.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Proposal {
    pub base: Hash,
    pub tree: Hash,
    pub intent: Intent,
    pub provenance: Provenance,
    pub created_unix: u64,
}

/// Proposal index entry.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProposalEntry {
    pub id: Hash,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landed_as: Option<Hash>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

fn index_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("proposals.json")
}

fn load_index(repo: &Repo) -> Result<Vec<ProposalEntry>> {
    let path = index_path(repo);
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn save_index(repo: &Repo, index: &[ProposalEntry]) -> Result<()> {
    fs::write(index_path(repo), serde_json::to_vec_pretty(index)?)?;
    Ok(())
}

fn update_entry(repo: &Repo, id: &Hash, f: impl FnOnce(&mut ProposalEntry)) -> Result<()> {
    let mut index = load_index(repo)?;
    if let Some(entry) = index.iter_mut().find(|e| e.id == *id) {
        f(entry);
    }
    save_index(repo, &index)
}

/// List all proposals.
pub fn list(repo: &Repo) -> Result<Vec<ProposalEntry>> {
    load_index(repo)
}

/// Fetch a proposal object.
pub fn get(repo: &Repo, id: &Hash) -> Result<Proposal> {
    match repo.store.get(id)? {
        Object::Proposal(p) => Ok(*p),
        other => bail!("{id} is not a proposal ({other:?})"),
    }
}

/// Create a proposal from a workspace's current state.
pub fn propose_workspace(repo: &Repo, ws_name: &str, intent: Intent) -> Result<Hash> {
    let mut ws = crate::workspace::Workspace::open(repo, ws_name)?;
    let files = ws.effective_files(repo)?;
    let tree = build_tree(&repo.store, &files)?;
    let base = ws.manifest.base.clone();
    let proposal = Proposal {
        base,
        tree,
        intent,
        provenance: inject_provenance("proposal", Vec::new()),
        created_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    };
    let id = repo.store.put(&Object::Proposal(Box::new(proposal)))?;
    let mut index = load_index(repo)?;
    if !index.iter().any(|e| e.id == id) {
        index.push(ProposalEntry { id: id.clone(), status: "open".into(), landed_as: None, notes: Vec::new() });
        save_index(repo, &index)?;
    }
    crate::events::emit(repo, "proposal", serde_json::json!({"id": id.0}))?;
    Ok(id)
}

/// Create a proposal directly from a base change + result tree (used by
/// federation's review boundary and cross-store coordination).
pub fn propose_tree(repo: &Repo, base: Hash, tree: Hash, intent: Intent) -> Result<Hash> {
    let proposal = Proposal {
        base,
        tree,
        intent,
        provenance: inject_provenance("proposal", Vec::new()),
        created_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    };
    let id = repo.store.put(&Object::Proposal(Box::new(proposal)))?;
    let mut index = load_index(repo)?;
    if !index.iter().any(|e| e.id == id) {
        index.push(ProposalEntry { id: id.clone(), status: "open".into(), landed_as: None, notes: Vec::new() });
        save_index(repo, &index)?;
    }
    crate::events::emit(repo, "proposal", serde_json::json!({"id": id.0}))?;
    Ok(id)
}

/// A phase-1-prepared land (§4.12): merge done, gate green, policy cleared —
/// everything short of appending to the land log.
pub struct PreparedLand {
    pub head_at_prepare: Hash,
    pub files: crate::snapshot::FileMap,
    pub evidence: Vec<crate::change::VerificationResult>,
}

/// Outcome of phase 1.
pub enum PrepareOutcome {
    Ready(Box<PreparedLand>),
    Diverged(Hash),
    GateRed(Vec<String>),
    NeedsReview(Vec<String>),
}

/// Phase 1 of a two-phase land: verify the proposal end-to-end WITHOUT
/// landing. Nothing is written to the land log.
pub fn prepare_land(repo: &Repo, id: &Hash, override_review: bool) -> Result<PrepareOutcome> {
    let _lock = repo.lock()?;
    let proposal = get(repo, id)?;
    let head = repo.head()?.context("no HEAD")?;
    let merged = match speculative_merge(repo, &proposal)? {
        MergeResult::Diverged(div) => {
            let div_id = repo.store.put(&Object::Divergence(div))?;
            return Ok(PrepareOutcome::Diverged(div_id));
        }
        MergeResult::Merged { files, derived, .. } => (files, derived),
    };
    let (files, evidence, green) = run_gate(repo, &merged.0, &merged.1)?;
    if !green {
        let reds = evidence
            .iter()
            .filter(|e| !e.passed && !e.advisory)
            .map(|e| e.verifier.clone())
            .collect();
        return Ok(PrepareOutcome::GateRed(reds));
    }
    let decision = policy::evaluate_trees(
        repo,
        &proposal.provenance.author,
        &repo.get_change(&proposal.base)?.tree,
        &files,
        &evidence,
    )?;
    // Claim taxonomy (risk #4): failed checkable claims always block;
    // unverifiable ones block under `require_checkable_claims`.
    let claim_blocks = crate::claims::blocking_reasons(
        &proposal.intent.claims,
        &evidence,
        policy::effective_policy(repo)?.require_checkable_claims,
    );
    if !claim_blocks.is_empty() {
        update_entry(repo, id, |e| {
            e.status = "claims-unverified".into();
            e.notes = claim_blocks.clone();
        })?;
        return Ok(PrepareOutcome::NeedsReview(claim_blocks));
    }
    if !decision.auto_land && !override_review {
        return Ok(PrepareOutcome::NeedsReview(decision.reasons));
    }
    Ok(PrepareOutcome::Ready(Box::new(PreparedLand {
        head_at_prepare: head,
        files,
        evidence,
    })))
}

/// Phase 2: land a prepared proposal. Refused when HEAD moved since phase 1
/// (the coordinator must re-prepare — the verification no longer describes
/// the state it would land onto).
pub fn commit_prepared(repo: &Repo, id: &Hash, prepared: PreparedLand) -> Result<Hash> {
    let _lock = repo.lock()?;
    let head = repo.head()?.context("no HEAD")?;
    if head != prepared.head_at_prepare {
        bail!(
            "HEAD moved since prepare ({} -> {}) — re-prepare required",
            prepared.head_at_prepare.short(),
            head.short()
        );
    }
    let proposal = get(repo, id)?;
    let change = land_merged(repo, &proposal, prepared.files, prepared.evidence)?;
    update_entry(repo, id, |e| {
        e.status = "landed".into();
        e.landed_as = Some(change.clone());
    })?;
    Ok(change)
}

/// Outcome of trying to land one proposal.
#[derive(Debug)]
pub enum ProposalOutcome {
    Landed(Hash),
    Diverged(Hash),
    GateRed(Vec<String>),
    NeedsReview(Vec<String>),
}

/// Speculatively merge a proposal against HEAD; no land, no state change.
fn speculative_merge(repo: &Repo, proposal: &Proposal) -> Result<MergeResult> {
    let head = repo.head()?.context("no HEAD")?;
    let theirs = flatten_tree(&repo.store, &proposal.tree)?;
    if head == proposal.base {
        return Ok(MergeResult::Merged {
            files: theirs,
            strategies: Default::default(),
            derived: Vec::new(),
        });
    }
    let base_files = flatten_tree(&repo.store, &repo.get_change(&proposal.base)?.tree)?;
    let ours = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
    merge_trees(
        repo,
        &base_files,
        &ours,
        &theirs,
        vec![],
        proposal.intent.goal.clone(),
        &proposal.base,
        &head,
    )
}

fn land_merged(
    repo: &Repo,
    proposal: &Proposal,
    files: FileMap,
    evidence: Vec<crate::change::VerificationResult>,
) -> Result<Hash> {
    repo.land_files_full(
        files,
        proposal.intent.clone(),
        proposal.provenance.clone(),
        evidence,
        Confidence::Normal,
    )
}

/// Land one proposal through merge + gate + policy. `override_review` lands
/// even when policy demands review (the human clicking approve).
pub fn land_proposal(repo: &Repo, id: &Hash, override_review: bool) -> Result<ProposalOutcome> {
    let _lock = repo.lock()?;
    let proposal = get(repo, id)?;
    let merged = match speculative_merge(repo, &proposal)? {
        MergeResult::Diverged(div) => {
            let div_id = repo.store.put(&Object::Divergence(div))?;
            update_entry(repo, id, |e| {
                e.status = "diverged".into();
                e.notes.push(format!("divergence {}", div_id.short()));
            })?;
            return Ok(ProposalOutcome::Diverged(div_id));
        }
        MergeResult::Merged { files, derived, .. } => (files, derived),
    };
    let (files, evidence, green) = run_gate(repo, &merged.0, &merged.1)?;
    if !green {
        let reds: Vec<String> = evidence
            .iter()
            .filter(|e| !e.passed && !e.advisory)
            .map(|e| e.verifier.clone())
            .collect();
        update_entry(repo, id, |e| {
            e.status = "gate-red".into();
            e.notes.push(format!("red: {reds:?}"));
        })?;
        return Ok(ProposalOutcome::GateRed(reds));
    }
    let decision = policy::evaluate_trees(
        repo,
        &proposal.provenance.author,
        &repo.get_change(&proposal.base)?.tree,
        &files,
        &evidence,
    )?;
    // Claim taxonomy (risk #4): failed checkable claims always block — even
    // an override lands only after the lie is removed from the intent.
    let claim_blocks = crate::claims::blocking_reasons(
        &proposal.intent.claims,
        &evidence,
        policy::effective_policy(repo)?.require_checkable_claims,
    );
    if !claim_blocks.is_empty() {
        update_entry(repo, id, |e| {
            e.status = "claims-unverified".into();
            e.notes = claim_blocks.clone();
        })?;
        return Ok(ProposalOutcome::NeedsReview(claim_blocks));
    }
    if !decision.auto_land && !override_review {
        update_entry(repo, id, |e| {
            e.status = "needs-review".into();
            e.notes = decision.reasons.clone();
        })?;
        return Ok(ProposalOutcome::NeedsReview(decision.reasons));
    }
    let change = land_merged(repo, &proposal, files, evidence)?;
    update_entry(repo, id, |e| {
        e.status = "landed".into();
        e.landed_as = Some(change.clone());
    })?;
    Ok(ProposalOutcome::Landed(change))
}

/// Reject a proposal with a structured reason (human governance control).
pub fn reject(repo: &Repo, id: &Hash, reason: &str) -> Result<()> {
    update_entry(repo, id, |e| {
        e.status = "rejected".into();
        e.notes.push(format!("rejected: {reason}"));
    })
}

/// Auto-land every open proposal that is green and policy-allowed.
pub fn auto_land(repo: &Repo) -> Result<Vec<(Hash, String)>> {
    let mut out = Vec::new();
    for entry in load_index(repo)? {
        if entry.status != "open" {
            continue;
        }
        let outcome = land_proposal(repo, &entry.id, false)?;
        out.push((entry.id, format!("{outcome:?}")));
    }
    Ok(out)
}

/// Batched speculative verification (§3.4.1): merge the batch into one
/// state, verify once; on red, bisect to isolate offenders (O(log N) gate
/// runs), land the green subset as one batch change.
pub fn batch_land(repo: &Repo, ids: &[Hash]) -> Result<(Option<Hash>, Vec<Hash>)> {
    let proposals: Vec<(Hash, Proposal)> = ids
        .iter()
        .map(|id| get(repo, id).map(|p| (id.clone(), p)))
        .collect::<Result<_>>()?;

    fn try_subset(repo: &Repo, subset: &[(Hash, Proposal)]) -> Result<Option<FileMap>> {
        // Merge the subset onto HEAD sequentially; verify the combined state once.
        let head = repo.head()?.context("no HEAD")?;
        let mut accumulated = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
        for (_, proposal) in subset {
            let base_files = flatten_tree(&repo.store, &repo.get_change(&proposal.base)?.tree)?;
            let theirs = flatten_tree(&repo.store, &proposal.tree)?;
            match merge_trees(
                repo,
                &base_files,
                &accumulated,
                &theirs,
                vec![],
                proposal.intent.goal.clone(),
                &proposal.base,
                &head,
            )? {
                MergeResult::Merged { files, .. } => accumulated = files,
                MergeResult::Diverged(_) => return Ok(None),
            }
        }
        let (files, _evidence, green) = run_gate(repo, &accumulated, &[])?;
        Ok(if green { Some(files) } else { None })
    }

    fn bisect(repo: &Repo, subset: &[(Hash, Proposal)], offenders: &mut Vec<Hash>) -> Result<Vec<(Hash, Proposal)>> {
        if subset.is_empty() {
            return Ok(Vec::new());
        }
        if try_subset(repo, subset)?.is_some() {
            return Ok(subset.to_vec());
        }
        if subset.len() == 1 {
            offenders.push(subset[0].0.clone());
            return Ok(Vec::new());
        }
        let mid = subset.len() / 2;
        let mut green = bisect(repo, &subset[..mid], offenders)?;
        green.extend(bisect(repo, &subset[mid..], offenders)?);
        Ok(green)
    }

    let mut offenders = Vec::new();
    let green = bisect(repo, &proposals, &mut offenders)?;
    for offender in &offenders {
        update_entry(repo, offender, |e| {
            e.status = "gate-red".into();
            e.notes.push("isolated by batch bisect".into());
        })?;
    }
    if green.is_empty() {
        return Ok((None, offenders));
    }
    let files = try_subset(repo, &green)?.context("green subset must verify")?;
    let (files, evidence, _) = run_gate(repo, &files, &[])?;
    let goals: Vec<String> = green.iter().map(|(_, p)| p.intent.goal.clone()).collect();
    let intent = Intent {
        goal: format!("Batch land: {}", goals.join(" + ")),
        ..Default::default()
    };
    let change = repo.land_files_full(
        files,
        intent,
        inject_provenance("batch", Vec::new()),
        evidence,
        Confidence::Normal,
    )?;
    for (id, _) in &green {
        update_entry(repo, id, |e| {
            e.status = "landed".into();
            e.landed_as = Some(change.clone());
        })?;
    }
    Ok((Some(change), offenders))
}

/// Tournament scoreboard: (candidate, score, passed-the-gate).
pub type TournamentScores = Vec<(Hash, i64, bool)>;

/// Tournament merge (§4.4): speculatively merge + verify every candidate,
/// score by declared criteria (blocking greens minus reds), land the best.
pub fn tournament(repo: &Repo, ids: &[Hash]) -> Result<(Hash, TournamentScores)> {
    let mut scored: TournamentScores = Vec::new();
    for id in ids {
        let proposal = get(repo, id)?;
        let (score, viable) = match speculative_merge(repo, &proposal)? {
            MergeResult::Diverged(_) => (i64::MIN, false),
            MergeResult::Merged { files, derived, .. } => {
                let (_, evidence, green) = run_gate(repo, &files, &derived)?;
                let greens = evidence.iter().filter(|e| e.passed && !e.advisory).count() as i64;
                let reds = evidence.iter().filter(|e| !e.passed && !e.advisory).count() as i64;
                (greens - reds * 100, green)
            }
        };
        scored.push((id.clone(), score, viable));
    }
    let winner = scored
        .iter()
        .filter(|(_, _, viable)| *viable)
        .max_by_key(|(_, score, _)| *score)
        .map(|(id, _, _)| id.clone())
        .context("tournament: no candidate passed the gate")?;
    let outcome = land_proposal(repo, &winner, false)?;
    let change = match outcome {
        ProposalOutcome::Landed(change) => change,
        other => bail!("tournament winner failed to land: {other:?}"),
    };
    for (id, _, _) in &scored {
        if *id != winner {
            update_entry(repo, id, |e| {
                e.notes.push(format!("lost tournament to {}", winner.short()));
            })?;
        }
    }
    Ok((change, scored))
}
