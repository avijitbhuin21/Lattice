"""Property tests for SPEC §3.4 theorems T1–T4."""
from __future__ import annotations

import itertools

from hypothesis import HealthCheck, assume, event, given, settings
from hypothesis import strategies as st

from algebra.commute import commute
from algebra.merge import merge
from algebra.ops import (AddDecl, DeleteDecl, EditText, ModifyBody, Rename,
                         applicable, apply, apply_all)
from strategies import changes_for, ops_for, states

RELAXED = settings(
    max_examples=400,
    deadline=None,
    suppress_health_check=[HealthCheck.filter_too_much, HealthCheck.too_slow],
)


@RELAXED
@given(data=st.data())
def test_t1_commutation_soundness(data):
    """T1: commute(a,b) implies both orders apply and agree, from any generated state."""
    s = data.draw(states())
    a = data.draw(ops_for(s))
    b = data.draw(ops_for(s))
    assume(a != b)
    if commute(s, a, b):
        event("commuted")
        r1 = apply(apply(s, a), b)
        r2 = apply(apply(s, b), a)
        assert r1 == r2
        assert r1.well_formed()
    else:
        event("diverged")


@RELAXED
@given(data=st.data())
def test_t2_merge_commutativity(data):
    """T2: merge(S,A,B) equals merge(S,B,A) in state and divergence set."""
    s = data.draw(states())
    a = data.draw(changes_for(s))
    b = data.draw(changes_for(s))
    m1 = merge(s, a, b)
    m2 = merge(s, b, a)
    assert m1.divergences == m2.divergences
    if m1.clean and m2.clean:
        event("clean")
        assert m1.state == m2.state
        assert m1.state.well_formed()
    else:
        event("diverged")


@settings(max_examples=200, deadline=None,
          suppress_health_check=[HealthCheck.filter_too_much, HealthCheck.too_slow])
@given(data=st.data())
def test_t3_merge_associativity(data):
    """T3: pairwise-commuting changes compose to one state under every application order."""
    s = data.draw(states())
    changes = [data.draw(changes_for(s, max_ops=2)) for _ in range(3)]
    for x, y in itertools.combinations(range(3), 2):
        for p in changes[x]:
            for q in changes[y]:
                assume(p == q or commute(s, p, q))
    results = []
    for order in itertools.permutations(range(3)):
        seen: list = []
        flat = []
        for i in order:
            for op in changes[i]:
                if op not in seen:
                    seen.append(op)
                    flat.append(op)
        results.append(apply_all(s, flat))
    assert all(r == results[0] for r in results)
    event("associative")


@RELAXED
@given(data=st.data())
def test_t4_rename_vs_name_mention_diverges(data):
    """T4a: a text edit mentioning a name the other side renames/deletes must diverge."""
    s = data.draw(states())
    dm = s.decl_map()
    assume(dm)
    did = data.draw(st.sampled_from(sorted(dm)))
    victim = dm[did]
    fm = s.file_map()
    f = data.draw(st.sampled_from(sorted(fm)))
    lines = fm[f]
    old = (lines[0],)
    assume(applicable(s, EditText(f, old, (), frozenset())) is None)
    text_op = EditText(f, old, (f"use({victim.name})",), frozenset([victim.name]))
    typed_op = data.draw(st.sampled_from([Rename(did, "other"), DeleteDecl(did)]))
    assume(applicable(s, typed_op) is None)
    result = merge(s, (typed_op,), (text_op,))
    assert result.divergences, "hidden conflict silently merged"


@RELAXED
@given(data=st.data())
def test_t4_delete_vs_new_reference_diverges(data):
    """T4b: adding a reference to a declaration the other side deletes must diverge."""
    s = data.draw(states())
    dm = s.decl_map()
    assume(dm)
    victim = data.draw(st.sampled_from(sorted(dm)))
    delete = DeleteDecl(victim)
    assume(applicable(s, delete) is None)
    add = AddDecl("n0", "ROOT", "newfn", "b1", frozenset([victim]))
    assume(applicable(s, add) is None)
    modify_targets = [d for d in sorted(dm) if d != victim]
    ops = [add]
    if modify_targets:
        ops.append(ModifyBody(modify_targets[0], "b2", frozenset([victim])))
    for op in ops:
        result = merge(s, (delete,), (op,))
        assert result.divergences, f"hidden conflict silently merged for {op!r}"
