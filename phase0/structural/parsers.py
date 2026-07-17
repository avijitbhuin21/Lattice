"""Tree-sitter parsing helpers and language profiles for Rust and TypeScript."""
from __future__ import annotations

import re

import tree_sitter_rust
import tree_sitter_typescript
from tree_sitter import Language, Parser, Tree

LANGS = {
    "rust": Language(tree_sitter_rust.language()),
    "typescript": Language(tree_sitter_typescript.language_typescript()),
    "tsx": Language(tree_sitter_typescript.language_tsx()),
}

EXT_TO_LANG = {".rs": "rust", ".ts": "typescript", ".tsx": "tsx"}

COMMUTATIVE_PARENTS = {
    "rust": {"source_file", "declaration_list", "field_declaration_list", "enum_variant_list"},
    "typescript": {"program", "class_body", "enum_body", "object_type", "interface_body"},
    "tsx": {"program", "class_body", "enum_body", "object_type", "interface_body"},
}

TRIVIA_TYPES = {"line_comment", "block_comment", "comment", "attribute_item", "inner_attribute_item"}

NAMED_DECL_TYPES = {
    "rust": {"function_item", "struct_item", "enum_item", "union_item", "trait_item",
             "mod_item", "const_item", "static_item", "type_item", "macro_definition"},
    "typescript": {"function_declaration", "class_declaration", "abstract_class_declaration",
                   "interface_declaration", "enum_declaration", "type_alias_declaration",
                   "module", "internal_module", "function_signature", "method_definition"},
}
NAMED_DECL_TYPES["tsx"] = NAMED_DECL_TYPES["typescript"]


def parse(lang: str, text: str) -> Tree:
    """Parse source text with the given language grammar."""
    return Parser(LANGS[lang]).parse(text.encode("utf-8", errors="replace"))


def parses_clean(lang: str, text: str) -> bool:
    """Return True when the text parses without ERROR or MISSING nodes."""
    return not parse(lang, text).root_node.has_error


def leaf_tokens(lang: str, text: str) -> list[tuple[str, str]]:
    """Return the (type, text) stream of CST leaves — the formatting-insensitive fingerprint."""
    tree = parse(lang, text)
    src = text.encode("utf-8", errors="replace")
    out: list[tuple[str, str]] = []
    stack = [tree.root_node]
    while stack:
        node = stack.pop()
        if node.child_count == 0:
            out.append((node.type, src[node.start_byte:node.end_byte].decode("utf-8", "replace")))
        else:
            stack.extend(reversed(node.children))
    return out


def structurally_equal(lang: str, a: str, b: str) -> bool:
    """Return True when two sources have identical leaf-token streams (layout ignored)."""
    return leaf_tokens(lang, a) == leaf_tokens(lang, b)


_TOKEN_RE = re.compile(r"\w+|[^\w\s]")


def rough_tokens(text: str) -> list[str]:
    """Language-agnostic token stream for cheap formatting-only checks on hunks."""
    return _TOKEN_RE.findall(text)
