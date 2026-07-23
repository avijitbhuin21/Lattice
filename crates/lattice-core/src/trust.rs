//! Trust & track-record model (§4.5): a per-author score computed from the
//! change graph — landed changes, evidence outcomes, retractions (the
//! strongest negative signal), and divergences caused.

use crate::repo::Repo;
use anyhow::Result;
use serde::Serialize;
use std::collections::BTreeMap;

/// One author's track record.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TrackRecord {
    pub lands: u64,
    pub green_evidence: u64,
    pub red_evidence: u64,
    pub retracted: u64,
    pub retractions_authored: u64,
    pub resolutions: u64,
    pub command_originated: u64,
    /// Advisory-metric regressions caused (§4.13): a mild negative signal —
    /// green-but-rotting changes still cost trust.
    pub advisory_regressions: u64,
    /// Trust score in [0, 1].
    pub trust: f64,
}

/// Compute track records for every author from the stored history.
pub fn track_records(repo: &Repo) -> Result<BTreeMap<String, TrackRecord>> {
    let mut records: BTreeMap<String, TrackRecord> = BTreeMap::new();
    let evidence_index = crate::events::load_evidence_index(repo)?;
    let ids = repo.log_ids()?;
    let mut author_of: BTreeMap<String, String> = BTreeMap::new();
    for id in &ids {
        let change = repo.get_change(id)?;
        let author = change.provenance.author.clone();
        author_of.insert(id.0.clone(), author.clone());
        let record = records.entry(author).or_default();
        record.lands += 1;
        if change.confidence == crate::change::Confidence::CommandOriginated {
            record.command_originated += 1;
        }
        if change.intent.resolves.is_some() {
            record.resolutions += 1;
        }
        let mut all_evidence = change.evidence.clone();
        if let Some(extra) = evidence_index.get(&id.0) {
            all_evidence.extend(extra.clone());
        }
        for result in &all_evidence {
            if result.advisory {
                continue;
            }
            if result.passed {
                record.green_evidence += 1;
            } else {
                record.red_evidence += 1;
            }
        }
        if let Some(target) = &change.intent.retracts {
            let retractor = records.entry(change.provenance.author.clone()).or_default();
            retractor.retractions_authored += 1;
            if let Some(original_author) = author_of.get(&target.0) {
                records.entry(original_author.clone()).or_default().retracted += 1;
            }
        }
    }
    for (author, regressions) in crate::advisory::regressions_by_author(repo)? {
        records.entry(author).or_default().advisory_regressions = regressions;
    }
    for record in records.values_mut() {
        let score = record.lands as f64 * 0.5 + record.green_evidence as f64 * 1.0
            + record.resolutions as f64 * 1.0
            - record.red_evidence as f64 * 1.0
            - record.advisory_regressions as f64 * 0.5
            - record.retracted as f64 * 5.0;
        // Logistic squash: new identities start near 0.5 and earn their way.
        record.trust = 1.0 / (1.0 + (-score / 10.0).exp());
    }
    Ok(records)
}

/// Trust score for one author (0.5 for unknown identities).
pub fn trust_of(repo: &Repo, author: &str) -> Result<f64> {
    Ok(track_records(repo)?.get(author).map(|r| r.trust).unwrap_or(0.5))
}
