"""Cross-file hidden-conflict detection: references to symbols that vanished in the merge."""
from __future__ import annotations

from .parsers import parse

DEF_NAME_TYPES = {
    "rust": {"function_item", "struct_item", "enum_item", "trait_item", "const_item",
             "static_item", "type_item", "mod_item", "union_item", "macro_definition",
             "function_signature_item"},
    "typescript": {"function_declaration", "class_declaration", "abstract_class_declaration",
                   "interface_declaration", "enum_declaration", "type_alias_declaration",
                   "method_definition", "variable_declarator", "function_signature",
                   "public_field_definition"},
}
DEF_NAME_TYPES["tsx"] = DEF_NAME_TYPES["typescript"]

IDENT_TYPES = {"identifier", "type_identifier", "field_identifier", "property_identifier",
               "shorthand_property_identifier"}


def defined_names(lang: str, text: str) -> set[str]:
    """Collect names of declarations anywhere in the file (top-level and nested)."""
    tree = parse(lang, text)
    src = text.encode("utf-8", "replace")
    names: set[str] = set()
    stack = [tree.root_node]
    while stack:
        node = stack.pop()
        if node.type in DEF_NAME_TYPES[lang]:
            name = node.child_by_field_name("name")
            if name is not None:
                names.add(src[name.start_byte:name.end_byte].decode("utf-8", "replace"))
        stack.extend(node.children)
    return names


def referenced_names(lang: str, text: str) -> set[str]:
    """Collect identifier leaves that are not themselves declaration names."""
    tree = parse(lang, text)
    src = text.encode("utf-8", "replace")
    refs: set[str] = set()
    stack = [tree.root_node]
    while stack:
        node = stack.pop()
        if node.child_count == 0 and node.type in IDENT_TYPES:
            parent = node.parent
            is_def_name = (parent is not None
                           and parent.type in DEF_NAME_TYPES[lang]
                           and parent.child_by_field_name("name") == node)
            if not is_def_name:
                refs.add(src[node.start_byte:node.end_byte].decode("utf-8", "replace"))
        stack.extend(node.children)
    return refs


def hidden_conflicts(lang: str, base_files: dict[str, str],
                     merged_files: dict[str, str]) -> set[str]:
    """Report names that were defined in base, vanished in the merge, yet are still referenced."""
    base_defined = set().union(*(defined_names(lang, t) for t in base_files.values())) \
        if base_files else set()
    merged_defined = set().union(*(defined_names(lang, t) for t in merged_files.values())) \
        if merged_files else set()
    merged_refs = set().union(*(referenced_names(lang, t) for t in merged_files.values())) \
        if merged_files else set()
    vanished = base_defined - merged_defined
    return vanished & merged_refs
