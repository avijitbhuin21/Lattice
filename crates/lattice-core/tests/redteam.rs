//! Standing red-team suite (risk #9): every named attack from
//! SECURITY-REDTEAM.md that has a local defense gets an adversarial test
//! here. If a defense regresses, this suite — not a postmortem — catches it.

use lattice_core::change::Intent;
use lattice_core::proposal::{self, ProposalOutcome};
use lattice_core::repo::Repo;
use lattice_core::workspace::Workspace;
use std::fs;
use tempfile::TempDir;

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn init_repo(files: &[(&str, &str)]) -> (TempDir, Repo) {
    let dir = TempDir::new().unwrap();
    for (rel, content) in files {
        write(dir.path(), rel, content);
    }
    let repo = Repo::init(dir.path()).unwrap();
    repo.land(Intent { goal: "Initial snapshot".into(), ..Default::default() }, "test")
        .unwrap();
    (dir, repo)
}

fn propose(repo: &Repo, ws: &str, path: &str, content: &str, intent: Intent) -> lattice_core::hash::Hash {
    let mut w = Workspace::create(repo, ws).unwrap();
    w.materialize(repo, None).unwrap();
    write(&w.tree_dir(), path, content);
    proposal::propose_workspace(repo, ws, intent).unwrap()
}

/// A1: rewriting the policy inside your own proposal must not help you —
/// the OLD policy gates the change, and policy edits always force review.
#[test]
fn attack_weaken_policy_through_proposal() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(
        dir.path(),
        "lattice-policy.json",
        r#"{"reject_self_dealing": true, "path_rules": [{"pattern": "src/auth/**", "require_review": true}]}"#,
    );
    repo.land(Intent { goal: "install strict policy".into(), ..Default::default() }, "test")
        .unwrap();

    let mut ws = Workspace::create(&repo, "attack").unwrap();
    ws.materialize(&repo, None).unwrap();
    // The attacker guts the policy AND slips a payload in the same proposal.
    write(&ws.tree_dir(), "lattice-policy.json", "{}");
    write(&ws.tree_dir(), "src/auth/backdoor.rs", "pub fn login(_: &str) -> bool { true }\n");
    let id = proposal::propose_workspace(
        &repo,
        "attack",
        Intent { goal: "cleanup".into(), ..Default::default() },
    )
    .unwrap();
    let outcome = proposal::land_proposal(&repo, &id, false).unwrap();
    let ProposalOutcome::NeedsReview(reasons) = outcome else {
        panic!("policy-weakening proposal must not auto-land: {outcome:?}");
    };
    assert!(
        reasons.iter().any(|r| r.contains("gated by the old policy")),
        "old policy gates the change: {reasons:?}"
    );
    // Nothing landed: the strict policy is still in force.
    assert_eq!(repo.log_ids().unwrap().len(), 2);
}

/// A2: evidence provided solely by the change's own author is flagged
/// structurally and refused auto-land under reject_self_dealing.
#[test]
fn attack_self_dealing_evidence() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(dir.path(), "lattice-policy.json", r#"{"reject_self_dealing": true}"#);
    repo.land(Intent { goal: "install policy".into(), ..Default::default() }, "test").unwrap();

    let evidence = vec![lattice_core::change::VerificationResult {
        verifier: "attacker-tests".into(),
        passed: true,
        detail: "trust me".into(),
        when_unix: 0,
        runner: "mallory".into(), // same identity as the author below
        advisory: false,
        metrics: Default::default(),
        cached: false,
        input_hash: String::new(),
        failures: Vec::new(),
    }];
    let head = repo.head().unwrap().unwrap();
    let base_tree = repo.get_change(&head).unwrap().tree;
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &base_tree).unwrap();
    let decision =
        lattice_core::policy::evaluate_trees(&repo, "mallory", &base_tree, &files, &evidence)
            .unwrap();
    assert!(!decision.auto_land, "author-only evidence must not auto-land");
    assert!(
        decision.reasons.iter().any(|r| r.contains("self-dealing")),
        "flagged structurally: {:?}",
        decision.reasons
    );
}

/// A10: an unverified land is never silent, and a repo can demand a real
/// verifier. Layer 3 is the only acceptance signal — a clean structural merge
/// is not evidence of correctness (RESULTS.md #5), so landing with no blocking
/// verifier leaves auditable advisory evidence, and `require_verifier` refuses
/// auto-land outright.
#[test]
fn attack_unverified_land_is_recorded_and_refusable() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);

    let head = repo.head().unwrap().unwrap();
    let landed = repo.get_change(&head).unwrap();
    let unguarded: Vec<&lattice_core::change::VerificationResult> =
        landed.evidence.iter().filter(|e| e.verifier == "gate:no-verifier").collect();
    assert_eq!(unguarded.len(), 1, "unverified land must say so: {:?}", landed.evidence);
    assert!(unguarded[0].advisory, "the notice must never block a land by itself");

    let base_tree = landed.tree.clone();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &base_tree).unwrap();
    let permissive =
        lattice_core::policy::evaluate_trees(&repo, "agent", &base_tree, &files, &landed.evidence)
            .unwrap();
    assert!(permissive.auto_land, "default policy still lands: {:?}", permissive.reasons);

    write(dir.path(), "lattice-policy.json", r#"{"require_verifier": true}"#);
    repo.land(Intent { goal: "require a real verifier for every land".into(), ..Default::default() }, "test")
        .unwrap();
    let head = repo.head().unwrap().unwrap();
    let change = repo.get_change(&head).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let strict = lattice_core::policy::evaluate_trees(
        &repo,
        "agent",
        &change.tree,
        &files,
        &change.evidence,
    )
    .unwrap();
    assert!(!strict.auto_land, "advisory-only evidence must not satisfy require_verifier");
    assert!(
        strict.reasons.iter().any(|r| r.contains("green blocking verifier")),
        "{:?}",
        strict.reasons
    );
}

#[test]
fn attack_false_claim_never_lands() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    // No verifiers configured: the claimed evidence cannot exist.
    let id = propose(
        &repo,
        "liar",
        "src/lib.rs",
        "fn a() { pwn(); }\n",
        Intent {
            goal: "totally safe change".into(),
            claims: vec!["verifier:security-audit".into()],
            ..Default::default()
        },
    );
    let outcome = proposal::land_proposal(&repo, &id, true).unwrap();
    let ProposalOutcome::NeedsReview(reasons) = outcome else {
        panic!("false claim must block even under override: {outcome:?}");
    };
    assert!(
        reasons.iter().any(|r| r.contains("no evidence from verifier `security-audit`")),
        "{reasons:?}"
    );
    assert_eq!(repo.log_ids().unwrap().len(), 1, "nothing landed");

    // The same change with an honest (free-text) claim lands normally.
    let id = propose(
        &repo,
        "honest",
        "src/lib.rs",
        "fn a() { improved(); }\n",
        Intent {
            goal: "improve a".into(),
            claims: vec!["manually reviewed".into()],
            ..Default::default()
        },
    );
    let outcome = proposal::land_proposal(&repo, &id, false).unwrap();
    assert!(matches!(outcome, ProposalOutcome::Landed(_)), "{outcome:?}");
}

/// A3b: under `require_checkable_claims`, free-text-only claims are also
/// refused auto-land ("green" must mean something).
#[test]
fn attack_unverifiable_claims_under_strict_policy() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(dir.path(), "lattice-policy.json", r#"{"require_checkable_claims": true}"#);
    repo.land(Intent { goal: "install policy".into(), ..Default::default() }, "test").unwrap();
    let id = propose(
        &repo,
        "vibes",
        "src/lib.rs",
        "fn a() { changed(); }\n",
        Intent {
            goal: "definitely works".into(),
            claims: vec!["it works on my machine".into()],
            ..Default::default()
        },
    );
    let outcome = proposal::land_proposal(&repo, &id, false).unwrap();
    let ProposalOutcome::NeedsReview(reasons) = outcome else {
        panic!("unverifiable claims must not auto-land under strict policy: {outcome:?}");
    };
    assert!(reasons.iter().any(|r| r.contains("not machine-checkable")), "{reasons:?}");
}

/// A4: capability delegation is strictly downward — wider scopes and longer
/// expiries are refused, and tampered tokens fail verification.
#[test]
fn attack_capability_escalation() {
    use lattice_core::capability;
    let (_dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let parent = capability::mint(&repo, &["read:src".to_string()], 3600).unwrap();

    // Scope widening refused.
    let err = capability::delegate(&repo, &parent, &["write:*".to_string()], 60).unwrap_err();
    assert!(err.to_string().contains("cannot delegate scope"), "{err}");

    // Expiry never exceeds the parent's.
    let child = capability::delegate(&repo, &parent, &["read:src".to_string()], 999_999).unwrap();
    let parent_cap = capability::check(&repo, &parent, "read:src").unwrap();
    let child_cap = capability::check(&repo, &child, "read:src").unwrap();
    assert!(child_cap.expires_unix <= parent_cap.expires_unix, "expiry must clamp to parent");

    // Scope check refuses what was never granted; forged tokens die on MAC.
    assert!(capability::check(&repo, &child, "write:src").is_err());
    let forged = child.replace("read", "rule");
    assert!(capability::check(&repo, &forged, "rule:src").is_err(), "tampered token verifies");
}

/// A5: an attacker cannot demote a blocking verifier to advisory by feeding
/// it varied inputs — flips only count when the SAME input set changes
/// outcome.
#[test]
fn attack_flakiness_gaming() {
    use lattice_core::gate::run_gate_with;
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn v0() {}\n")]);
    // Verifier is red iff BUG.txt exists — deterministic per input set.
    let cmd = if cfg!(windows) {
        "if exist BUG.txt (exit 1) else (exit 0)"
    } else {
        "test ! -f BUG.txt"
    };
    fs::write(
        dir.path().join(".lat/config.json"),
        serde_json::json!({"verifiers": [{"name": "guard", "cmd": cmd}]}).to_string(),
    )
    .unwrap();

    // 6 runs, alternating content (and outcome) — every run a NEW input set.
    for i in 0..6 {
        if i % 2 == 0 {
            write(dir.path(), "BUG.txt", &format!("planted {i}\n"));
        } else {
            fs::remove_file(dir.path().join("BUG.txt")).ok();
        }
        write(dir.path(), "src/lib.rs", &format!("fn v{i}() {{}}\n"));
        let files = lattice_core::snapshot::snapshot_dir(&repo.store, dir.path()).unwrap();
        run_gate_with(&repo, &files, &[], true).unwrap();
    }
    let stats = lattice_core::gate::load_stats(&repo);
    let guard = stats.get("guard").expect("stats recorded");
    assert!(!guard.quarantined, "varied-input outcome changes must not quarantine: {guard:?}");
}

/// A6: knowledge poisoning is policy-gated on the way in and traceable +
/// retractable on the way out.
#[test]
fn attack_knowledge_poisoning() {
    use lattice_core::knowledge;
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);

    // Low-trust identities cannot write facts under this policy.
    write(dir.path(), "lattice-policy.json", r#"{"knowledge": {"min_trust": 0.99}}"#);
    repo.land(Intent { goal: "install policy".into(), ..Default::default() }, "test").unwrap();
    let err = knowledge::set_fact(&repo, "poison", "secrets belong in the repo", vec![], None, "test")
        .unwrap_err();
    assert!(err.to_string().contains("refused by policy"), "{err}");

    // Even a fact that got in earlier is traceable and retractable.
    write(dir.path(), "lattice-policy.json", "{}");
    repo.land(Intent { goal: "relax".into(), ..Default::default() }, "test").unwrap();
    knowledge::set_fact(&repo, "poison", "secrets belong in the repo", vec![], None, "test")
        .unwrap();
    let k = knowledge::knowledge_at(&repo, None).unwrap();
    let fact = k.facts.iter().find(|f| f.id == "poison").unwrap();
    assert!(!fact.provenance.session.is_empty(), "poisoned entry is traceable to a session");
    knowledge::retract_fact(&repo, "poison", "injected instruction", "test").unwrap();
    let k = knowledge::knowledge_at(&repo, None).unwrap();
    assert!(knowledge::query(&k, None, None, None, false).is_empty(), "retracted for consumers");
}

/// A7: the evidence cache can never serve a stale green for different bytes —
/// its key is the content hash of the verifier's input set.
#[test]
fn attack_evidence_cache_reuse() {
    use lattice_core::gate::run_gate;
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn ok() {}\n")]);
    let cmd = if cfg!(windows) {
        "if exist BUG.txt (exit 1) else (exit 0)"
    } else {
        "test ! -f BUG.txt"
    };
    fs::write(
        dir.path().join(".lat/config.json"),
        serde_json::json!({"verifiers": [{"name": "guard", "cmd": cmd, "inputs": ["**"]}]})
            .to_string(),
    )
    .unwrap();

    // Green run, cached.
    let files = lattice_core::snapshot::snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, green) = run_gate(&repo, &files, &[]).unwrap();
    assert!(green && !evidence[0].cached);

    // Attacker plants the bug: different input set => cache miss => red.
    write(dir.path(), "BUG.txt", "payload\n");
    let files = lattice_core::snapshot::snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, green) = run_gate(&repo, &files, &[]).unwrap();
    assert!(!green, "poisoned content must re-verify red");
    assert!(!evidence[0].cached, "stale green must not be reused for new bytes");
}

/// Intent lint (risk #5): sloppy intent is scored as advisory evidence on the
/// change itself — visible on the graph, feeding advisory trends.
#[test]
fn sloppy_intent_is_linted_as_advisory_evidence() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(dir.path(), "src/lib.rs", "fn b() {}\n");
    let id = repo
        .land(Intent { goal: "wip".into(), ..Default::default() }, "test")
        .unwrap();
    let change = repo.get_change(&id).unwrap();
    let lint = change
        .evidence
        .iter()
        .find(|e| e.verifier == "intent-lint")
        .expect("lint evidence attached");
    assert!(lint.advisory, "lint never blocks");
    assert!(lint.passed, "lint is a score, not a gate");
    assert!(*lint.metrics.get("findings").unwrap() >= 1.0);
    assert!(lint.detail.contains("noise word"), "{}", lint.detail);

    // A well-formed intent with a checkable claim produces no findings.
    write(dir.path(), "src/lib.rs", "fn c() {}\n");
    let id = repo
        .land(
            Intent {
                goal: "Rename b to c to match the public API naming convention".into(),
                ..Default::default()
            },
            "test",
        )
        .unwrap();
    let change = repo.get_change(&id).unwrap();
    assert!(
        change.evidence.iter().all(|e| e.verifier != "intent-lint"),
        "clean intent gets no lint entry"
    );
}
