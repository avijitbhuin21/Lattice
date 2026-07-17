"""Three-way structural merge on tree-sitter CSTs: hunk strategies + declaration-level merge."""
from __future__ import annotations

from collections import Counter
from dataclasses import dataclass, field

from .linemerge import Hunk, line_merge, parse_markers, render
from .parsers import (COMMUTATIVE_PARENTS, TRIVIA_TYPES, parse, parses_clean,
                      rough_tokens)


@dataclass
class MergeOutcome:
    """Result of a structural file merge."""

    status: str
    text: str
    strategies: Counter = field(default_factory=Counter)


def _base_prefix_lines(doc, upto) -> list[str]:
    """Reconstruct the base-file lines preceding the hunk at index `upto`."""
    out: list[str] = []
    for seg in doc[:upto]:
        out.extend(seg.base if isinstance(seg, Hunk) else seg)
    return out


def _enclosing_commutative(base_tree, offset: int, lang: str) -> bool:
    """Return True when byte `offset` in the base file sits inside a commutative container."""
    node = base_tree.root_node.descendant_for_byte_range(offset, offset)
    while node is not None:
        if node.type in COMMUTATIVE_PARENTS[lang]:
            return True
        if node.type not in TRIVIA_TYPES and node.child_count > 0 and node.parent is not None:
            pass
        node = node.parent
    return False


def _resolve_hunk(hunk: Hunk, doc, idx, base_tree, lang: str, stats: Counter) -> list[str] | None:
    """Try SPEC §4 hunk strategies; return merged lines or None if unresolved."""
    if hunk.ours == hunk.theirs:
        stats["identical"] += 1
        return hunk.ours
    ours_t, base_t, theirs_t = (rough_tokens("\n".join(x))
                                for x in (hunk.ours, hunk.base, hunk.theirs))
    if ours_t == base_t:
        stats["format_only"] += 1
        return hunk.theirs
    if theirs_t == base_t:
        stats["format_only"] += 1
        return hunk.ours
    if ours_t == theirs_t:
        stats["format_only"] += 1
        return hunk.ours
    if not hunk.base:
        prefix = "\n".join(_base_prefix_lines(doc, idx))
        offset = len(prefix.encode("utf-8", "replace")) + (1 if prefix else 0)
        if _enclosing_commutative(base_tree, offset, lang):
            stats["commutative_insert"] += 1
            return hunk.ours + hunk.theirs
    return None


def _node_key(node, src, lang: str) -> tuple[str, bool]:
    """Derive a stable identity key for a top-level node; True flag = content-derived (anon)."""
    if node.type == "export_statement":
        decl = node.child_by_field_name("declaration")
        if decl is None:
            decl = next((c for c in node.named_children
                         if c.type.endswith(("declaration", "_statement", "function", "class"))
                         and c.type != "string"), None)
        if decl is not None:
            inner, anon = _node_key(decl, src, lang)
            return f"export+{inner}", anon
    name_node = node.child_by_field_name("name")
    if name_node is not None:
        return f"{node.type}:{src[name_node.start_byte:name_node.end_byte].decode('utf-8', 'replace')}", False
    if node.type in ("impl_item",):
        body = node.child_by_field_name("body")
        header_end = body.start_byte if body is not None else node.end_byte
        header = " ".join(src[node.start_byte:header_end].decode("utf-8", "replace").split())
        return f"{node.type}:{header}", False
    toks = " ".join(rough_tokens(src[node.start_byte:node.end_byte].decode("utf-8", "replace")))
    return f"{node.type}:{toks}", True


def _decl_chunks(lang: str, text: str) -> list[tuple[str, str, bool]] | None:
    """Split a file into (key, chunk-text, is_anon) at top-level declarations, trivia attached."""
    tree = parse(lang, text)
    if tree.root_node.has_error:
        return None
    src = text.encode("utf-8", "replace")
    chunks: list[tuple[str, str, bool]] = []
    seen: Counter = Counter()
    start = 0
    for node in tree.root_node.children:
        if node.type in TRIVIA_TYPES:
            continue
        key, is_anon = _node_key(node, src, lang)
        seen[key] += 1
        if seen[key] > 1:
            key = f"{key}#{seen[key]}"
        chunk_text = src[start:node.end_byte].decode("utf-8", "replace")
        chunks.append((key, chunk_text, is_anon))
        start = node.end_byte
    tail = src[start:].decode("utf-8", "replace")
    if tail:
        chunks.append(("__tail__", tail, False))
    return chunks


def _decl_merge(lang: str, base: str, left: str, right: str, stats: Counter) -> str | None:
    """Whole-file declaration-level 3-way merge for disjoint declaration edits."""
    cb, cl, cr = (_decl_chunks(lang, t) for t in (base, left, right))
    if cb is None or cl is None or cr is None:
        return None
    mb = {k: t for k, t, _ in cb}
    ml = {k: t for k, t, _ in cl}
    mr = {k: t for k, t, _ in cr}
    if len(mb) != len(cb) or len(ml) != len(cl) or len(mr) != len(cr):
        return None
    anon_b = {k for k, _, a in cb if a}
    anon_l = {k for k, _, a in cl if a}
    anon_r = {k for k, _, a in cr if a}
    if anon_b != anon_l and anon_b != anon_r:
        return None
    merged: dict[str, str] = {}
    for key in set(mb) | set(ml) | set(mr):
        b, l, r = mb.get(key), ml.get(key), mr.get(key)
        if l == r:
            if l is not None:
                merged[key] = l
            continue
        if b == l:
            if r is not None:
                merged[key] = r
            continue
        if b == r:
            if l is not None:
                merged[key] = l
            continue
        return None
    order: list[str] = []
    keys_l = [k for k, _, _ in cl]
    keys_r = [k for k, _, _ in cr]
    for k, _, _ in cb:
        if k in merged and k not in order:
            order.append(k)
    for side_keys in (keys_l, keys_r):
        for i, k in enumerate(side_keys):
            if k in merged and k not in order:
                anchor = next((p for p in reversed(side_keys[:i]) if p in order), None)
                if anchor is None:
                    order.insert(0, k)
                else:
                    order.insert(order.index(anchor) + 1, k)
    if "__tail__" in order:
        order.remove("__tail__")
        order.append("__tail__")
    stats["decl_merge"] += 1
    return "".join(merged[k] for k in order)


def merge_file(lang: str, base: str, left: str, right: str) -> MergeOutcome:
    """Full SPEC §4 pipeline: line merge fast path, hunk strategies, then decl-level merge."""
    stats: Counter = Counter()
    conflicts, marked = line_merge(base, left, right)
    if conflicts == 0:
        stats["line_clean"] += 1
        return MergeOutcome("clean", marked, stats)
    base_ok = parses_clean(lang, base)
    left_ok = parses_clean(lang, left)
    right_ok = parses_clean(lang, right)
    if not (base_ok and left_ok and right_ok):
        return MergeOutcome("parse_fallback", marked, stats)
    base_tree = parse(lang, base)
    doc = parse_markers(marked)
    resolved_doc, unresolved = [], 0
    for idx, seg in enumerate(doc):
        if isinstance(seg, Hunk):
            fixed = _resolve_hunk(seg, doc, idx, base_tree, lang, stats)
            if fixed is None:
                unresolved += 1
                resolved_doc.append(seg)
            else:
                resolved_doc.append(fixed)
        else:
            resolved_doc.append(seg)
    if unresolved == 0:
        text = render(resolved_doc, trailing_newline=base.endswith("\n"))
        if parses_clean(lang, text):
            return MergeOutcome("clean", text, stats)
        stats["downgraded_parse"] += 1
    decl = _decl_merge(lang, base, left, right, stats)
    if decl is not None and parses_clean(lang, decl):
        return MergeOutcome("clean", decl, stats)
    stats["true_conflict"] += 1
    return MergeOutcome("conflict", marked, stats)
