"""State model for the Phase 0 merge algebra: declarations plus text files (SPEC §1)."""
from __future__ import annotations

from dataclasses import dataclass, field
from typing import Dict, FrozenSet, Tuple

ROOT = "ROOT"


@dataclass(frozen=True)
class Decl:
    """A declaration with a stable identity that survives rename and move."""

    id: str
    scope: str
    name: str
    body: str
    refs: FrozenSet[str] = frozenset()


@dataclass(frozen=True)
class State:
    """Immutable project state: declarations by id plus line-based text files."""

    decls: Tuple[Decl, ...] = ()
    files: Tuple[Tuple[str, Tuple[str, ...]], ...] = ()

    def decl_map(self) -> Dict[str, Decl]:
        """Return declarations keyed by id."""
        return {d.id: d for d in self.decls}

    def file_map(self) -> Dict[str, Tuple[str, ...]]:
        """Return files keyed by file id."""
        return dict(self.files)

    def live(self, decl_id: str) -> bool:
        """Return True if the id is ROOT or a live declaration."""
        return decl_id == ROOT or decl_id in self.decl_map()

    def get(self, decl_id: str) -> Decl:
        """Return the declaration with the given id."""
        return self.decl_map()[decl_id]

    def children(self, scope: str) -> Tuple[Decl, ...]:
        """Return declarations whose scope is the given id."""
        return tuple(d for d in self.decls if d.scope == scope)

    def name_taken(self, scope: str, name: str, excluding: str | None = None) -> bool:
        """Return True if a declaration other than `excluding` uses `name` in `scope`."""
        return any(
            d.scope == scope and d.name == name and d.id != excluding for d in self.decls
        )

    def descendants(self, decl_id: str) -> FrozenSet[str]:
        """Return ids of all transitive scope-descendants of the given id."""
        out, frontier = set(), {decl_id}
        while frontier:
            nxt = {d.id for d in self.decls if d.scope in frontier} - out
            out |= nxt
            frontier = nxt
        return frozenset(out)

    def referenced_by(self, decl_id: str) -> FrozenSet[str]:
        """Return ids of declarations whose refs include the given id."""
        return frozenset(d.id for d in self.decls if decl_id in d.refs)

    def with_decls(self, decls: Dict[str, Decl]) -> "State":
        """Return a copy of this state with the declaration map replaced."""
        return State(decls=tuple(sorted(decls.values(), key=lambda d: d.id)), files=self.files)

    def with_files(self, files: Dict[str, Tuple[str, ...]]) -> "State":
        """Return a copy of this state with the file map replaced."""
        return State(decls=self.decls, files=tuple(sorted(files.items())))

    def well_formed(self) -> bool:
        """Check invariants W1 (unique names per scope), W2 (live edges), W3 (acyclic scopes)."""
        dm = self.decl_map()
        seen = set()
        for d in self.decls:
            if (d.scope, d.name) in seen:
                return False
            seen.add((d.scope, d.name))
            if d.scope != ROOT and d.scope not in dm:
                return False
            if any(r not in dm for r in d.refs):
                return False
        for d in self.decls:
            cur, hops = d.scope, 0
            while cur != ROOT:
                if cur == d.id or hops > len(self.decls):
                    return False
                cur = dm[cur].scope
                hops += 1
        return True


def make_state(decls: Dict[str, Decl] | None = None,
               files: Dict[str, Tuple[str, ...]] | None = None) -> State:
    """Construct a State from plain dicts."""
    s = State()
    if decls:
        s = s.with_decls(decls)
    if files:
        s = s.with_files(files)
    return s
