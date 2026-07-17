"""Commutation predicate implementing the SPEC §3.1 matrix, conservatively."""
from __future__ import annotations

from .model import State
from .ops import (AddDecl, DeleteDecl, EditText, ModifyBody, Move,
                  NotApplicable, Op, Rename, apply)


def _target_id(op: Op) -> str | None:
    """Return the declaration id a typed op targets, or None for text ops."""
    return getattr(op, "id", None)


def _claim(state: State, op: Op) -> tuple[str, str] | None:
    """Return the (scope, name) slot the op claims, if any."""
    dm = state.decl_map()
    if isinstance(op, AddDecl):
        return (op.scope, op.name)
    if isinstance(op, Rename) and op.id in dm:
        return (dm[op.id].scope, op.new_name)
    if isinstance(op, Move) and op.id in dm:
        return (op.new_scope, dm[op.id].name)
    return None


def _new_refs(op: Op) -> frozenset:
    """Return the set of declaration ids the op introduces references to."""
    if isinstance(op, AddDecl):
        return op.refs
    if isinstance(op, ModifyBody):
        return op.new_refs
    return frozenset()


def _claimed_scope(op: Op) -> str | None:
    """Return the scope id the op places a declaration into, if any."""
    if isinstance(op, AddDecl):
        return op.scope
    if isinstance(op, Move):
        return op.new_scope
    return None


def _typed_typed(sa: State, sb: State, a: Op, b: Op) -> bool:
    """Commutation for two typed ops; each op's attributes read from its own change context."""
    xa, xb = _target_id(a), _target_id(b)
    if xa == xb:
        kinds = {type(a), type(b)}
        return kinds in ({Rename, ModifyBody}, {ModifyBody, Move})
    ca, cb = _claim(sa, a), _claim(sb, b)
    if ca is not None and ca == cb:
        return False
    for (p, sp, xp), (q, sq, xq) in (((a, sa, xa), (b, sb, xb)), ((b, sb, xb), (a, sa, xa))):
        if isinstance(p, DeleteDecl):
            if xp in _new_refs(q):
                return False
            if _claimed_scope(q) == xp:
                return False
            if isinstance(q, DeleteDecl):
                dmp, dmq = sp.decl_map(), sq.decl_map()
                if xq in dmq and xp in dmq[xq].refs:
                    return False
                if xp in dmp and dmp[xp].scope == xq:
                    return False
        if isinstance(p, Move) and isinstance(q, Move):
            if p.new_scope == xq or p.new_scope in sq.descendants(xq):
                return False
    return True


def _text_typed(ctx_p: State, t: EditText, p: Op) -> bool:
    """Commutation for a text op against a typed op: the name-mention hidden-conflict rule."""
    dm = ctx_p.decl_map()
    if isinstance(p, (Rename, DeleteDecl)) and _target_id(p) in dm:
        if dm[_target_id(p)].name in t.names_mentioned:
            return False
    if isinstance(p, Rename) and p.new_name in t.names_mentioned:
        return False
    return True


def _text_text(state: State, a: EditText, b: EditText) -> bool:
    """Commutation for two content-anchored text ops (E5): decided by two-order simulation."""
    if a.file != b.file:
        return True
    try:
        s1 = apply(apply(state, a), b)
        s2 = apply(apply(state, b), a)
    except NotApplicable:
        return False
    return s1 == s2


def commute(state: State, a: Op, b: Op,
            ctx_a: State | None = None, ctx_b: State | None = None) -> bool:
    """Return True iff `a` and `b` commute; contexts default to the shared base state."""
    if a == b:
        return True
    sa = ctx_a if ctx_a is not None else state
    sb = ctx_b if ctx_b is not None else state
    a_text, b_text = isinstance(a, EditText), isinstance(b, EditText)
    if a_text and b_text:
        return _text_text(state, a, b)
    if a_text:
        return _text_typed(sb, a, b)
    if b_text:
        return _text_typed(sa, b, a)
    return _typed_typed(sa, sb, a, b)
