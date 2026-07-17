//! Property tests for the ported merge algebra: commutation soundness (T1),
//! merge symmetry (T2), and clean-merge well-formedness — the Rust
//! counterpart of phase0 T1–T4.

use lattice_core::algebra::{apply, apply_all, commute, merge, Decl, Op, State, ROOT};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn base_state() -> State {
    let mut decls = BTreeMap::new();
    for (id, scope, name, body) in [
        ("d1", ROOT, "alpha", "body1"),
        ("d2", ROOT, "beta", "body2"),
        ("d3", "d1", "gamma", "body3"),
        ("d4", ROOT, "delta", "body4"),
    ] {
        decls.insert(
            id.to_string(),
            Decl {
                id: id.to_string(),
                scope: scope.to_string(),
                name: name.to_string(),
                body: body.to_string(),
                refs: BTreeSet::new(),
            },
        );
    }
    let mut files = BTreeMap::new();
    files.insert(
        "notes.txt".to_string(),
        vec!["line one".into(), "line two".into(), "line three".into(), "line four".into()],
    );
    State { decls, files }
}

fn arb_op() -> impl Strategy<Value = Op> {
    let ids = prop::sample::select(vec!["d1", "d2", "d3", "d4"]);
    let scopes = prop::sample::select(vec![ROOT, "d1", "d2"]);
    let names = prop::sample::select(vec!["alpha", "beta", "gamma", "delta", "eps", "zeta"]);
    let bodies = prop::sample::select(vec!["bodyX", "bodyY", "bodyZ"]);
    prop_oneof![
        (names.clone(), scopes.clone(), bodies.clone()).prop_map(|(n, s, b)| Op::AddDecl {
            id: format!("new-{n}"),
            scope: s.to_string(),
            name: n.to_string(),
            body: b.to_string(),
            refs: BTreeSet::new(),
        }),
        ids.clone().prop_map(|i| Op::DeleteDecl { id: i.to_string() }),
        (ids.clone(), bodies).prop_map(|(i, b)| Op::ModifyBody {
            id: i.to_string(),
            new_body: b.to_string(),
            new_refs: BTreeSet::new(),
        }),
        (ids.clone(), names.clone()).prop_map(|(i, n)| Op::Rename {
            id: i.to_string(),
            new_name: n.to_string(),
        }),
        (ids, scopes).prop_map(|(i, s)| Op::Move {
            id: i.to_string(),
            new_scope: s.to_string(),
        }),
        (
            prop::sample::select(vec!["line one", "line two", "line three", "line four"]),
            prop::sample::select(vec!["edited A", "edited B"]),
        )
            .prop_map(|(old, new)| Op::EditText {
                file: "notes.txt".to_string(),
                old_block: vec![old.to_string()],
                new_block: vec![new.to_string()],
                names_mentioned: BTreeSet::new(),
            }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// T1 (commutation soundness): if commute(a,b) and both orders apply,
    /// both orders yield the same state.
    #[test]
    fn t1_commute_implies_order_independence(a in arb_op(), b in arb_op()) {
        let base = base_state();
        prop_assume!(apply(&base, &a).is_ok() && apply(&base, &b).is_ok());
        if commute(&base, &a, &b, None, None) {
            let ab = apply(&base, &a).and_then(|s| apply(&s, &b));
            let ba = apply(&base, &b).and_then(|s| apply(&s, &a));
            if let (Ok(s1), Ok(s2)) = (ab, ba) {
                prop_assert_eq!(s1, s2, "commuting ops disagreed on final state");
            }
        }
    }

    /// T2 (merge symmetry): merge(base, A, B) succeeds iff merge(base, B, A)
    /// does, and clean merges agree on the state.
    #[test]
    fn t2_merge_symmetric(a in arb_op(), b in arb_op()) {
        let base = base_state();
        prop_assume!(apply(&base, &a).is_ok() && apply(&base, &b).is_ok());
        let ab = merge(&base, std::slice::from_ref(&a), std::slice::from_ref(&b)).unwrap();
        let ba = merge(&base, &[b], &[a]).unwrap();
        prop_assert_eq!(ab.clean(), ba.clean(), "merge cleanliness not symmetric");
        if ab.clean() {
            prop_assert_eq!(ab.state.unwrap(), ba.state.unwrap(), "clean merges disagreed");
        }
        prop_assert_eq!(ab.divergences, ba.divergences, "divergence sets differ");
    }

    /// Clean merges preserve well-formedness (W1–W3).
    #[test]
    fn t3_clean_merge_well_formed(a in arb_op(), b in arb_op()) {
        let base = base_state();
        prop_assume!(apply(&base, &a).is_ok() && apply(&base, &b).is_ok());
        let result = merge(&base, &[a], &[b]).unwrap();
        if let Some(state) = result.state {
            prop_assert!(state.well_formed(), "clean merge produced ill-formed state");
        }
    }

    /// Sequences: two-op changes with prefix contexts still merge symmetrically.
    #[test]
    fn t4_sequences_symmetric(
        a1 in arb_op(), a2 in arb_op(), b1 in arb_op(), b2 in arb_op()
    ) {
        let base = base_state();
        prop_assume!(apply_all(&base, &[a1.clone(), a2.clone()]).is_ok());
        prop_assume!(apply_all(&base, &[b1.clone(), b2.clone()]).is_ok());
        let ab = merge(&base, &[a1.clone(), a2.clone()], &[b1.clone(), b2.clone()]).unwrap();
        let ba = merge(&base, &[b1, b2], &[a1, a2]).unwrap();
        prop_assert_eq!(ab.clean(), ba.clean());
        if ab.clean() {
            prop_assert_eq!(ab.state.unwrap(), ba.state.unwrap());
        }
    }
}

/// Rename vs body-edit on the same declaration commutes (the flagship case).
#[test]
fn rename_and_modify_commute() {
    let base = base_state();
    let rename = Op::Rename { id: "d1".into(), new_name: "omega".into() };
    let modify = Op::ModifyBody {
        id: "d1".into(),
        new_body: "new body".into(),
        new_refs: BTreeSet::new(),
    };
    assert!(commute(&base, &rename, &modify, None, None));
    let result = merge(&base, &[rename], &[modify]).unwrap();
    assert!(result.clean());
    let merged = result.state.unwrap();
    assert_eq!(merged.decls["d1"].name, "omega");
    assert_eq!(merged.decls["d1"].body, "new body");
}

/// Same-slot name claims diverge (true conflict is caught).
#[test]
fn same_slot_claims_diverge() {
    let base = base_state();
    let a = Op::AddDecl {
        id: "na".into(),
        scope: ROOT.into(),
        name: "shared".into(),
        body: "1".into(),
        refs: BTreeSet::new(),
    };
    let b = Op::AddDecl {
        id: "nb".into(),
        scope: ROOT.into(),
        name: "shared".into(),
        body: "2".into(),
        refs: BTreeSet::new(),
    };
    let result = merge(&base, &[a], &[b]).unwrap();
    assert!(!result.clean());
    assert_eq!(result.divergences.len(), 1);
}

/// Delete vs new-reference-to-deleted is a hidden conflict, not a clean merge.
#[test]
fn delete_vs_new_ref_diverges() {
    let base = base_state();
    let del = Op::DeleteDecl { id: "d2".into() };
    let add_ref = Op::ModifyBody {
        id: "d4".into(),
        new_body: "calls beta".into(),
        new_refs: BTreeSet::from(["d2".to_string()]),
    };
    let result = merge(&base, &[del], &[add_ref]).unwrap();
    assert!(!result.clean(), "delete vs dangling new ref must diverge");
}

/// Text edit mentioning a renamed symbol's name diverges (hidden conflict).
#[test]
fn text_mentioning_renamed_name_diverges() {
    let base = base_state();
    let rename = Op::Rename { id: "d1".into(), new_name: "omega".into() };
    let text = Op::EditText {
        file: "notes.txt".into(),
        old_block: vec!["line one".into()],
        new_block: vec!["alpha is called here".into()],
        names_mentioned: BTreeSet::from(["alpha".to_string()]),
    };
    let result = merge(&base, &[rename], &[text]).unwrap();
    assert!(!result.clean());
}
