"""Hidden-conflict suite runner: Git merges these cleanly; measure what we detect."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bench"))

from hidden_cases import CASES
from structural.linemerge import line_merge
from structural.refcheck import hidden_conflicts


def _merge_case(case):
    """Line-merge every file of a case; assert Git sees no textual conflict."""
    merged = {}
    for f in case.base:
        conflicts, text = line_merge(case.base[f], case.left[f], case.right[f])
        assert conflicts == 0, f"{case.name}/{f}: premise broken — Git conflicts textually"
        merged[f] = text
    return merged


def test_all_cases_merge_cleanly_in_git():
    for case in CASES:
        _merge_case(case)


def test_detection_on_constructed_suite():
    misses, false_positives, detected = [], [], []
    for case in CASES:
        merged = _merge_case(case)
        flagged = hidden_conflicts(case.lang, case.base, merged)
        if case.is_real_conflict and flagged:
            detected.append(case.name)
        elif case.is_real_conflict and not flagged:
            misses.append(case.name)
        elif not case.is_real_conflict and flagged:
            false_positives.append(case.name)
    assert not false_positives, f"controls flagged: {false_positives}"
    real = [c for c in CASES if c.is_real_conflict]
    assert len(detected) >= len(real) - 1, f"too many misses: {misses}"
    known_limits = {"rust_arity_change_vs_new_callsite"}
    assert set(misses) <= known_limits, f"unexpected misses: {misses}"


def print_metrics():
    """Emit suite metrics for RESULTS.md."""
    real = [c for c in CASES if c.is_real_conflict]
    controls = [c for c in CASES if not c.is_real_conflict]
    detected, misses, fps = [], [], []
    for case in CASES:
        merged = _merge_case(case)
        flagged = hidden_conflicts(case.lang, case.base, merged)
        if case.is_real_conflict:
            (detected if flagged else misses).append(case.name)
        elif flagged:
            fps.append(case.name)
    print(f"real hidden conflicts: {len(real)}")
    print(f"detected:             {len(detected)} ({100 * len(detected) / len(real):.0f}%)")
    print(f"missed:               {misses}")
    print(f"controls:             {len(controls)}, false positives: {fps}")
    print("git baseline detects:  0 (merges all cases cleanly by construction)")


if __name__ == "__main__":
    print_metrics()
