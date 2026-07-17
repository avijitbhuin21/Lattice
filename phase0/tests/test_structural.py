"""Unit tests for the structural CST merge on Rust and TypeScript sources."""
from __future__ import annotations

import textwrap

from structural.structural_merge import merge_file

RS_BASE = textwrap.dedent("""\
    use std::io;

    fn alpha() -> u32 {
        1
    }

    fn omega() -> u32 {
        9
    }
""")


def test_adjacent_function_additions_merge_rust():
    left = RS_BASE.replace("fn omega", "fn added_left() -> u32 {\n    2\n}\n\nfn omega")
    right = RS_BASE.replace("fn omega", "fn added_right() -> u32 {\n    3\n}\n\nfn omega")
    out = merge_file("rust", RS_BASE, left, right)
    assert out.status == "clean", out.text
    assert "added_left" in out.text and "added_right" in out.text
    assert "omega" in out.text


def test_disjoint_function_edits_merge_rust():
    left = RS_BASE.replace("    1\n", "    10\n")
    right = RS_BASE.replace("    9\n", "    90\n")
    out = merge_file("rust", RS_BASE, left, right)
    assert out.status == "clean", out.text
    assert "10" in out.text and "90" in out.text


def test_format_only_vs_content_edit_rust():
    left = RS_BASE.replace("fn alpha() -> u32 {\n    1\n}", "fn alpha() -> u32 { 1 }")
    right = RS_BASE.replace("    1\n", "    42\n")
    out = merge_file("rust", RS_BASE, left, right)
    assert out.status == "clean", out.text
    assert "42" in out.text


def test_true_conflict_stays_conflict_rust():
    left = RS_BASE.replace("    1\n", "    111\n")
    right = RS_BASE.replace("    1\n", "    222\n")
    out = merge_file("rust", RS_BASE, left, right)
    assert out.status == "conflict"


TS_BASE = textwrap.dedent("""\
    import { api } from "./api";

    export function alpha(): number {
        return 1;
    }

    export function omega(): number {
        return 9;
    }
""")


def test_adjacent_function_additions_merge_ts():
    left = TS_BASE.replace("export function omega",
                           "export function addedLeft(): number {\n    return 2;\n}\n\nexport function omega")
    right = TS_BASE.replace("export function omega",
                            "export function addedRight(): number {\n    return 3;\n}\n\nexport function omega")
    out = merge_file("typescript", TS_BASE, left, right)
    assert out.status == "clean", out.text
    assert "addedLeft" in out.text and "addedRight" in out.text


def test_disjoint_edits_merge_ts():
    left = TS_BASE.replace("return 1;", "return 10;")
    right = TS_BASE.replace("return 9;", "return 90;")
    out = merge_file("typescript", TS_BASE, left, right)
    assert out.status == "clean", out.text
    assert "return 10;" in out.text and "return 90;" in out.text


def test_broken_syntax_falls_back():
    broken = RS_BASE.replace("fn alpha() -> u32 {", "fn alpha( -> {{{")
    left = broken.replace("    1\n", "    111\n")
    right = broken.replace("    1\n", "    222\n")
    out = merge_file("rust", broken, left, right)
    assert out.status in ("parse_fallback", "conflict")


def test_merged_output_must_parse():
    left = RS_BASE.replace("    1\n", "    (\n")
    right = RS_BASE.replace("    9\n", "    90\n")
    out = merge_file("rust", RS_BASE, left, right)
    assert out.status in ("clean", "conflict", "parse_fallback")
    if out.status == "clean" and not out.strategies.get("line_clean"):
        from structural.parsers import parses_clean
        assert parses_clean("rust", out.text)
