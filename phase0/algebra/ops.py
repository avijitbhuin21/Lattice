"""Typed operation set for the Phase 0 merge algebra (SPEC §2)."""
from __future__ import annotations

from dataclasses import dataclass
from typing import FrozenSet, Tuple

from .model import ROOT, Decl, State


class NotApplicable(Exception):
    """Raised when an operation's preconditions fail against a state."""


@dataclass(frozen=True)
class AddDecl:
    """Add a new declaration with a fresh identity."""

    id: str
    scope: str
    name: str
    body: str
    refs: FrozenSet[str] = frozenset()


@dataclass(frozen=True)
class DeleteDecl:
    """Delete an unreferenced, childless declaration."""

    id: str


@dataclass(frozen=True)
class ModifyBody:
    """Replace a declaration's body and reference edges."""

    id: str
    new_body: str
    new_refs: FrozenSet[str] = frozenset()


@dataclass(frozen=True)
class Rename:
    """Rename a declaration; identity and reference edges are untouched (metadata only)."""

    id: str
    new_name: str


@dataclass(frozen=True)
class Move:
    """Reparent a declaration into a new scope."""

    id: str
    new_scope: str


@dataclass(frozen=True)
class EditText:
    """Content-anchored fallback text edit: replace one unique occurrence of a line block."""

    file: str
    old_block: Tuple[str, ...]
    new_block: Tuple[str, ...]
    names_mentioned: FrozenSet[str] = frozenset()


Op = AddDecl | DeleteDecl | ModifyBody | Rename | Move | EditText

TYPED_OPS = (AddDecl, DeleteDecl, ModifyBody, Rename, Move)


def count_block(lines: Tuple[str, ...], block: Tuple[str, ...]) -> int:
    """Count contiguous occurrences of `block` inside `lines`."""
    if not block or len(block) > len(lines):
        return 0
    return sum(
        1 for i in range(len(lines) - len(block) + 1) if tuple(lines[i:i + len(block)]) == block
    )


def applicable(state: State, op: Op) -> str | None:
    """Return None if `op` applies to `state`, else a human-readable reason it cannot."""
    dm = state.decl_map()
    if isinstance(op, AddDecl):
        if op.id in dm:
            return "id exists"
        if not state.live(op.scope):
            return "scope dead"
        if state.name_taken(op.scope, op.name):
            return "name collision"
        if any(r not in dm for r in op.refs):
            return "dangling ref"
        return None
    if isinstance(op, DeleteDecl):
        if op.id not in dm:
            return "id dead"
        if state.referenced_by(op.id):
            return "still referenced"
        if state.children(op.id):
            return "has children"
        return None
    if isinstance(op, ModifyBody):
        if op.id not in dm:
            return "id dead"
        if any(r not in dm for r in op.new_refs):
            return "dangling ref"
        return None
    if isinstance(op, Rename):
        if op.id not in dm:
            return "id dead"
        if state.name_taken(dm[op.id].scope, op.new_name, excluding=op.id):
            return "name collision"
        return None
    if isinstance(op, Move):
        if op.id not in dm:
            return "id dead"
        if not state.live(op.new_scope):
            return "scope dead"
        if op.new_scope == op.id or op.new_scope in state.descendants(op.id):
            return "scope cycle"
        if state.name_taken(op.new_scope, dm[op.id].name, excluding=op.id):
            return "name collision"
        return None
    if isinstance(op, EditText):
        fm = state.file_map()
        if op.file not in fm:
            return "file missing"
        if not op.old_block:
            return "empty anchor"
        if count_block(fm[op.file], op.old_block) != 1:
            return "anchor not unique"
        return None
    return f"unknown op {op!r}"


def apply(state: State, op: Op) -> State:
    """Apply `op` to `state`, raising NotApplicable if preconditions fail."""
    reason = applicable(state, op)
    if reason is not None:
        raise NotApplicable(f"{type(op).__name__}: {reason}")
    dm = state.decl_map()
    if isinstance(op, AddDecl):
        dm[op.id] = Decl(op.id, op.scope, op.name, op.body, op.refs)
        return state.with_decls(dm)
    if isinstance(op, DeleteDecl):
        del dm[op.id]
        return state.with_decls(dm)
    if isinstance(op, ModifyBody):
        d = dm[op.id]
        dm[op.id] = Decl(d.id, d.scope, d.name, op.new_body, op.new_refs)
        return state.with_decls(dm)
    if isinstance(op, Rename):
        d = dm[op.id]
        dm[op.id] = Decl(d.id, d.scope, op.new_name, d.body, d.refs)
        return state.with_decls(dm)
    if isinstance(op, Move):
        d = dm[op.id]
        dm[op.id] = Decl(d.id, op.new_scope, d.name, d.body, d.refs)
        return state.with_decls(dm)
    if isinstance(op, EditText):
        fm = state.file_map()
        lines = fm[op.file]
        n = len(op.old_block)
        for i in range(len(lines) - n + 1):
            if tuple(lines[i:i + n]) == op.old_block:
                fm[op.file] = tuple(lines[:i]) + op.new_block + tuple(lines[i + n:])
                break
        return state.with_files(fm)
    raise NotApplicable(f"unknown op {op!r}")


def apply_all(state: State, ops) -> State:
    """Apply a sequence of operations in order."""
    for op in ops:
        state = apply(state, op)
    return state
