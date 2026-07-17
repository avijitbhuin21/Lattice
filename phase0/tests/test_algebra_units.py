"""Unit tests for the flagship commutation consequences (SPEC §3.2)."""
from __future__ import annotations

from algebra.commute import commute
from algebra.merge import merge
from algebra.model import ROOT, Decl, make_state
from algebra.ops import (AddDecl, DeleteDecl, EditText, ModifyBody, Move,
                         Rename, apply, apply_all)


def base():
    """Build a small fixture state: two files, three declarations."""
    decls = {
        "getUser": Decl("getUser", ROOT, "get_user", "fn get_user() {}", frozenset()),
        "auth": Decl("auth", ROOT, "auth", "mod auth {}", frozenset()),
        "session": Decl("session", "auth", "session", "fn session() {}", frozenset(["getUser"])),
    }
    files = {"main.rs": ("fn main() {", "  get_user();", "}"),
             "lib.rs": ("pub mod auth;", "pub fn helper() {}")}
    return make_state(decls, files)


def test_rename_commutes_with_body_edit_same_decl():
    s = base()
    a = Rename("getUser", "fetch_user")
    b = ModifyBody("getUser", "fn get_user() { retry(); }", frozenset())
    assert commute(s, a, b) is True
    result = merge(s, (a,), (b,))
    assert result.clean, "rename vs body edit of the same symbol must merge (Git conflicts here)"
    merged = result.state.get("getUser")
    assert merged.name == "fetch_user"
    assert "retry" in merged.body


def test_two_additions_same_scope_commute():
    s = base()
    a = AddDecl("f1", ROOT, "new_fn_one", "fn new_fn_one() {}", frozenset())
    b = AddDecl("f2", ROOT, "new_fn_two", "fn new_fn_two() {}", frozenset())
    result = merge(s, (a,), (b,))
    assert result.clean, "two additions to one scope must merge (Git conflicts on adjacency)"


def test_rename_vs_new_callsite_other_file_diverges():
    s = base()
    a = Rename("getUser", "fetch_user")
    b = EditText("lib.rs", ("pub fn helper() {}",),
                 ("pub fn helper() { get_user(); }",), frozenset(["get_user"]))
    result = merge(s, (a,), (b,))
    assert result.divergences, "the hidden conflict Git silently mis-merges must diverge"


def test_delete_vs_edit_same_decl_diverges():
    s = base()
    a = DeleteDecl("getUser")
    b = ModifyBody("getUser", "fn get_user() { v2(); }", frozenset())
    s2 = apply(s, ModifyBody("session", "fn session() {}", frozenset()))
    result = merge(s2, (a,), (b,))
    assert result.divergences


def test_same_rename_both_sides_is_not_a_conflict():
    s = base()
    a = Rename("getUser", "fetch_user")
    result = merge(s, (a,), (a,))
    assert result.clean
    assert result.state.get("getUser").name == "fetch_user"


def test_colliding_renames_diverge():
    s = base()
    a = Rename("getUser", "taken")
    b = Rename("auth", "taken")
    result = merge(s, (a,), (b,))
    assert result.divergences, "two renames claiming one (scope, name) slot must diverge"


def test_move_vs_delete_target_scope_diverges():
    s = base()
    a = Move("getUser", "auth")
    s2 = apply_all(s, (Move("session", ROOT), ModifyBody("session", "x", frozenset())))
    b = DeleteDecl("auth")
    result = merge(s2, (a,), (b,))
    assert result.divergences


def test_disjoint_text_edits_commute():
    s = base()
    a = EditText("main.rs", ("fn main() {",), ("fn main() { // entry",), frozenset())
    b = EditText("main.rs", ("}",), ("}", "", "fn extra() {}"), frozenset())
    result = merge(s, (a,), (b,))
    assert result.clean
    assert count_lines(result.state, "main.rs") == 5


def count_lines(state, f):
    """Return the number of lines in a state file."""
    return len(state.file_map()[f])
