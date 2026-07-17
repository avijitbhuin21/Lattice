"""Hypothesis strategies generating well-formed states and applicable operations."""
from __future__ import annotations

from hypothesis import assume
from hypothesis import strategies as st

from algebra.model import ROOT, Decl, State, make_state
from algebra.ops import (AddDecl, DeleteDecl, EditText, ModifyBody, Move,
                         Rename, applicable, apply, count_block)

NAMES = ["alpha", "beta", "gamma", "delta", "eps", "zeta"]
BODIES = ["b1", "b2", "b3"]
LINE_POOL = ["x = 1", "y = 2", "call(alpha)", "return", "", "z += 1", "log()"]
FILES = ["f0", "f1"]


@st.composite
def states(draw) -> State:
    """Generate a small well-formed state with declarations, refs, and text files."""
    decls: dict[str, Decl] = {}
    n = draw(st.integers(min_value=2, max_value=6))
    for i in range(n):
        did = f"d{i}"
        scope_pool = [ROOT] + [d for d in decls if len(decls) < 4]
        scope = draw(st.sampled_from(scope_pool))
        free = [nm for nm in NAMES
                if not any(d.scope == scope and d.name == nm for d in decls.values())]
        if not free:
            continue
        name = draw(st.sampled_from(free))
        refs = frozenset(draw(st.sets(st.sampled_from(sorted(decls)), max_size=2))) if decls else frozenset()
        decls[did] = Decl(did, scope, name, draw(st.sampled_from(BODIES)), refs)
    files = {}
    for f in FILES[: draw(st.integers(min_value=1, max_value=2))]:
        files[f] = tuple(draw(st.lists(st.sampled_from(LINE_POOL), min_size=3, max_size=8)))
    state = make_state(decls, files)
    assume(state.well_formed())
    return state


@st.composite
def ops_for(draw, state: State):
    """Generate one operation applicable to `state`."""
    dm = state.decl_map()
    kinds = ["add", "modify", "rename", "move", "delete", "text"]
    kind = draw(st.sampled_from(kinds))
    op = None
    if kind == "add":
        fresh = f"n{draw(st.integers(min_value=0, max_value=9))}"
        assume(fresh not in dm)
        scope = draw(st.sampled_from([ROOT] + sorted(dm)))
        name = draw(st.sampled_from(NAMES))
        refs = frozenset(draw(st.sets(st.sampled_from(sorted(dm)), max_size=2))) if dm else frozenset()
        op = AddDecl(fresh, scope, name, draw(st.sampled_from(BODIES)), refs)
    elif kind == "modify" and dm:
        did = draw(st.sampled_from(sorted(dm)))
        refs = frozenset(draw(st.sets(st.sampled_from(sorted(dm)), max_size=2)))
        op = ModifyBody(did, draw(st.sampled_from(BODIES)), refs)
    elif kind == "rename" and dm:
        did = draw(st.sampled_from(sorted(dm)))
        op = Rename(did, draw(st.sampled_from(NAMES)))
    elif kind == "move" and dm:
        did = draw(st.sampled_from(sorted(dm)))
        op = Move(did, draw(st.sampled_from([ROOT] + sorted(dm))))
    elif kind == "delete" and dm:
        op = DeleteDecl(draw(st.sampled_from(sorted(dm))))
    elif kind == "text":
        fm = state.file_map()
        f = draw(st.sampled_from(sorted(fm)))
        lines = fm[f]
        assume(len(lines) >= 1)
        start = draw(st.integers(min_value=0, max_value=len(lines) - 1))
        length = draw(st.integers(min_value=1, max_value=min(3, len(lines) - start)))
        old = tuple(lines[start:start + length])
        assume(count_block(lines, old) == 1)
        new = tuple(draw(st.lists(st.sampled_from(LINE_POOL), max_size=3)))
        names = frozenset(draw(st.sets(st.sampled_from(NAMES), max_size=2)))
        op = EditText(f, old, new, names)
    assume(op is not None)
    assume(applicable(state, op) is None)
    return op


@st.composite
def changes_for(draw, state: State, max_ops: int = 3):
    """Generate a change: a short op sequence, each op applicable at base AND sequentially."""
    n = draw(st.integers(min_value=1, max_value=max_ops))
    ops, cur = [], state
    for _ in range(n):
        op = draw(ops_for(state))
        assume(applicable(cur, op) is None)
        cur = apply(cur, op)
        ops.append(op)
    return tuple(ops)
