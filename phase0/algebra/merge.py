"""Merge of two changes from a common base: commuting ops compose, the rest diverge (SPEC §3.3)."""
from __future__ import annotations

from dataclasses import dataclass
from typing import FrozenSet, Optional, Tuple

from .commute import commute
from .model import State
from .ops import Op, apply, apply_all


@dataclass(frozen=True)
class MergeResult:
    """Outcome of merging two changes: a merged state, or the set of divergences."""

    state: Optional[State]
    divergences: FrozenSet[FrozenSet[Op]]

    @property
    def clean(self) -> bool:
        """Return True when the merge produced a state with no divergences."""
        return self.state is not None and not self.divergences


def merge(base: State, change_a: Tuple[Op, ...], change_b: Tuple[Op, ...]) -> MergeResult:
    """Merge two changes from `base`; non-commuting cross pairs become divergences."""
    a_ops = list(change_a)
    b_ops = list(change_b)
    ctx_a, cur = [], base
    for op in a_ops:
        ctx_a.append(cur)
        cur = apply(cur, op)
    ctx_b, cur = [], base
    for op in b_ops:
        ctx_b.append(cur)
        cur = apply(cur, op)
    divergences = frozenset(
        frozenset((a, b))
        for i, a in enumerate(a_ops)
        for j, b in enumerate(b_ops)
        if a != b and not commute(base, a, b, ctx_a=ctx_a[i], ctx_b=ctx_b[j])
    )
    if divergences:
        return MergeResult(state=None, divergences=divergences)
    b_rest = [op for op in b_ops if op not in a_ops]
    return MergeResult(state=apply_all(apply_all(base, a_ops), b_rest), divergences=frozenset())
