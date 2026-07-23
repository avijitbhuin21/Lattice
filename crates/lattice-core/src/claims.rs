//! Claim taxonomy (risk #4: "green" must mean something). A claim is either
//! MACHINE-CHECKABLE — its verdict is computed from gate evidence — or free
//! text, which is honest but counts for nothing. Checkable forms:
//!
//! - `verifier:<name>` — the named verifier must be green in this change's
//!   evidence (missing counts as failed: an uncheckable promise is not green).
//! - `metric:<verifier>/<metric><=<bound>` — the named advisory drift metric
//!   must be reported and within the bound (e.g. `metric:drift/complexity<=12`).
//!
//! A FAILED checkable claim always blocks auto-land (a change that lies about
//! its own evidence never lands itself). Unverifiable free-text claims block
//! only where policy demands checkable claims (`require_checkable_claims`).

use crate::change::VerificationResult;
use serde::Serialize;

/// Verdict for one claim against the change's evidence.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "check", content = "detail")]
pub enum ClaimCheck {
    Verified,
    Failed(String),
    /// Free text: honest, but no machine can vouch for it.
    Unverifiable,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClaimVerdict {
    pub claim: String,
    #[serde(flatten)]
    pub check: ClaimCheck,
}

fn check_verifier_claim(name: &str, evidence: &[VerificationResult]) -> ClaimCheck {
    match evidence.iter().find(|e| e.verifier == name) {
        Some(e) if e.passed => ClaimCheck::Verified,
        Some(_) => ClaimCheck::Failed(format!("verifier `{name}` is red")),
        None => ClaimCheck::Failed(format!("no evidence from verifier `{name}`")),
    }
}

fn check_metric_claim(body: &str, evidence: &[VerificationResult]) -> ClaimCheck {
    let Some((target, bound)) = body.split_once("<=") else {
        return ClaimCheck::Failed(format!("malformed metric claim `{body}` (want v/m<=N)"));
    };
    let Some((verifier, metric)) = target.split_once('/') else {
        return ClaimCheck::Failed(format!("malformed metric target `{target}` (want verifier/metric)"));
    };
    let Ok(bound) = bound.trim().parse::<f64>() else {
        return ClaimCheck::Failed(format!("non-numeric bound in `{body}`"));
    };
    let value = evidence
        .iter()
        .filter(|e| e.verifier == verifier)
        .find_map(|e| e.metrics.get(metric.trim()));
    match value {
        Some(v) if *v <= bound => ClaimCheck::Verified,
        Some(v) => ClaimCheck::Failed(format!("{verifier}/{metric} = {v}, claimed <= {bound}")),
        None => ClaimCheck::Failed(format!("no `{metric}` metric reported by `{verifier}`")),
    }
}

/// Check every claim against the evidence, per the taxonomy above.
pub fn check_claims(claims: &[String], evidence: &[VerificationResult]) -> Vec<ClaimVerdict> {
    claims
        .iter()
        .map(|claim| {
            let check = if let Some(name) = claim.strip_prefix("verifier:") {
                check_verifier_claim(name.trim(), evidence)
            } else if let Some(body) = claim.strip_prefix("metric:") {
                check_metric_claim(body.trim(), evidence)
            } else {
                ClaimCheck::Unverifiable
            };
            ClaimVerdict { claim: claim.clone(), check }
        })
        .collect()
}

/// Gate-side enforcement: failed checkable claims ALWAYS block; unverifiable
/// claims block when the policy demands machine-checkable claims. Returns
/// blocking reasons (empty = claims are no obstacle).
pub fn blocking_reasons(
    claims: &[String],
    evidence: &[VerificationResult],
    require_checkable: bool,
) -> Vec<String> {
    check_claims(claims, evidence)
        .into_iter()
        .filter_map(|v| match v.check {
            ClaimCheck::Failed(why) => Some(format!("claim `{}` failed: {why}", v.claim)),
            ClaimCheck::Unverifiable if require_checkable => Some(format!(
                "claim `{}` is not machine-checkable (policy requires checkable claims)",
                v.claim
            )),
            _ => None,
        })
        .collect()
}

/// Intent-record lint (risk #5): the schema is enforced socially, scored
/// mechanically. Findings feed an ADVISORY evidence entry — sloppy intent
/// never blocks a land, but it accumulates on the change graph, drags the
/// author's advisory record, and routes review.
pub fn lint_intent(intent: &crate::change::Intent) -> Vec<String> {
    let mut findings = Vec::new();
    let goal = intent.goal.trim();
    if goal.len() < 8 {
        findings.push(format!("goal too short to be useful: `{goal}`"));
    }
    const NOISE: &[&str] = &["wip", "fix", "fixes", "update", "updates", "changes", "stuff", "misc", "temp"];
    if NOISE.contains(&goal.to_lowercase().as_str()) {
        findings.push(format!("goal is a noise word: `{goal}` — say what and why"));
    }
    if !intent.claims.is_empty()
        && intent
            .claims
            .iter()
            .all(|c| !c.starts_with("verifier:") && !c.starts_with("metric:"))
    {
        findings.push("all claims are free text — none machine-checkable".into());
    }
    for claim in &intent.claims {
        if claim.trim().is_empty() {
            findings.push("empty claim".into());
        }
    }
    findings
}
