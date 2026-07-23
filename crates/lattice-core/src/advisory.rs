//! Advisory verifiers, the drift dashboard (§4.13): verifiers check
//! correctness, advisory metrics check taste. Advisory results never block
//! the gate; their metrics accumulate on the change graph, feed the trust
//! model (§4.5), and route human review toward landed changes with worsening
//! trends. Convention: higher metric value = worse.

use crate::hash::Hash;
use crate::repo::Repo;
use anyhow::Result;
use serde::Serialize;
use std::collections::BTreeMap;

/// One observation of one advisory metric on one landed change.
#[derive(Clone, Debug, Serialize)]
pub struct MetricPoint {
    pub change: Hash,
    pub author: String,
    pub when_unix: u64,
    pub value: f64,
}

/// The full history of one (verifier, metric) series over the land log.
#[derive(Clone, Debug, Serialize)]
pub struct Trend {
    pub verifier: String,
    pub metric: String,
    pub points: Vec<MetricPoint>,
    /// Net drift: last observed value minus first.
    pub delta: f64,
}

/// A landed change that worsened at least one advisory metric — the review
/// routing signal ("show me landed changes with worsening advisory trends").
#[derive(Clone, Debug, Serialize)]
pub struct ReviewCandidate {
    pub change: Hash,
    pub author: String,
    pub goal: String,
    pub when_unix: u64,
    /// (verifier, metric, previous value, new value) per regression.
    pub regressions: Vec<(String, String, f64, f64)>,
}

/// Advisory metric series over the land log, oldest point first.
pub fn trends(repo: &Repo) -> Result<Vec<Trend>> {
    let evidence_index = crate::events::load_evidence_index(repo)?;
    let mut series: BTreeMap<(String, String), Vec<MetricPoint>> = BTreeMap::new();
    for id in repo.log_ids()? {
        let change = repo.get_change(&id)?;
        let mut all_evidence = change.evidence.clone();
        if let Some(extra) = evidence_index.get(&id.0) {
            all_evidence.extend(extra.clone());
        }
        for result in all_evidence.iter().filter(|e| e.advisory) {
            for (metric, value) in &result.metrics {
                series.entry((result.verifier.clone(), metric.clone())).or_default().push(
                    MetricPoint {
                        change: id.clone(),
                        author: change.provenance.author.clone(),
                        when_unix: change.provenance.when_unix,
                        value: *value,
                    },
                );
            }
        }
    }
    Ok(series
        .into_iter()
        .map(|((verifier, metric), points)| {
            let delta = match (points.first(), points.last()) {
                (Some(first), Some(last)) => last.value - first.value,
                _ => 0.0,
            };
            Trend { verifier, metric, points, delta }
        })
        .collect())
}

/// Landed changes that worsened any advisory metric relative to the previous
/// observation of that metric, newest first.
pub fn worsening(repo: &Repo) -> Result<Vec<ReviewCandidate>> {
    let mut by_change: BTreeMap<String, ReviewCandidate> = BTreeMap::new();
    for trend in trends(repo)? {
        for pair in trend.points.windows(2) {
            let (prev, cur) = (&pair[0], &pair[1]);
            if cur.value > prev.value {
                let entry = by_change.entry(cur.change.0.clone()).or_insert_with(|| {
                    ReviewCandidate {
                        change: cur.change.clone(),
                        author: cur.author.clone(),
                        goal: String::new(),
                        when_unix: cur.when_unix,
                        regressions: Vec::new(),
                    }
                });
                entry.regressions.push((
                    trend.verifier.clone(),
                    trend.metric.clone(),
                    prev.value,
                    cur.value,
                ));
            }
        }
    }
    let mut candidates: Vec<ReviewCandidate> = by_change.into_values().collect();
    for candidate in &mut candidates {
        candidate.goal = repo.get_change(&candidate.change)?.intent.goal;
    }
    candidates.sort_by(|a, b| b.when_unix.cmp(&a.when_unix));
    Ok(candidates)
}

/// Advisory regressions per author — the trust-model feed (§4.5).
pub fn regressions_by_author(repo: &Repo) -> Result<BTreeMap<String, u64>> {
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for candidate in worsening(repo)? {
        *counts.entry(candidate.author).or_default() += candidate.regressions.len() as u64;
    }
    Ok(counts)
}
