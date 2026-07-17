"""Constructed hidden-conflict suite: cases Git merges cleanly but that break the build."""
from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class HiddenCase:
    """One two-file scenario: base, left change, right change, and the expected verdict."""

    name: str
    lang: str
    base: dict
    left: dict
    right: dict
    is_real_conflict: bool


def _rs(defs: str, callers: str) -> dict:
    return {"defs.rs": defs, "callers.rs": callers}


CASES = [
    HiddenCase(
        name="rust_rename_fn_vs_new_callsite",
        lang="rust",
        base=_rs("pub fn get_user() -> u32 { 1 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub fn fetch_user() -> u32 { 1 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub fn get_user() -> u32 { 1 }\n",
                  "pub fn page() -> u32 { get_user() }\n"),
        is_real_conflict=True,
    ),
    HiddenCase(
        name="rust_delete_fn_vs_new_callsite",
        lang="rust",
        base=_rs("pub fn legacy() -> u32 { 1 }\npub fn keep() -> u32 { 2 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub fn keep() -> u32 { 2 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub fn legacy() -> u32 { 1 }\npub fn keep() -> u32 { 2 }\n",
                  "pub fn page() -> u32 { legacy() }\n"),
        is_real_conflict=True,
    ),
    HiddenCase(
        name="rust_rename_struct_vs_new_usage",
        lang="rust",
        base=_rs("pub struct Config { pub n: u32 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub struct Settings { pub n: u32 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub struct Config { pub n: u32 }\n",
                  "pub fn page() -> u32 { let c = Config { n: 1 }; c.n }\n"),
        is_real_conflict=True,
    ),
    HiddenCase(
        name="rust_rename_const_vs_new_use",
        lang="rust",
        base=_rs("pub const LIMIT: u32 = 10;\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub const MAX_LIMIT: u32 = 10;\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub const LIMIT: u32 = 10;\n",
                  "pub fn page() -> u32 { LIMIT }\n"),
        is_real_conflict=True,
    ),
    HiddenCase(
        name="rust_rename_same_file_disjoint_regions",
        lang="rust",
        base={"one.rs": "pub fn top() -> u32 { 1 }\n\npub fn mid() -> u32 { 2 }\n\npub fn low() -> u32 { 3 }\n"},
        left={"one.rs": "pub fn top_v2() -> u32 { 1 }\n\npub fn mid() -> u32 { 2 }\n\npub fn low() -> u32 { 3 }\n"},
        right={"one.rs": "pub fn top() -> u32 { 1 }\n\npub fn mid() -> u32 { 2 }\n\npub fn low() -> u32 { top() + 3 }\n"},
        is_real_conflict=True,
    ),
    HiddenCase(
        name="ts_rename_fn_vs_new_callsite",
        lang="typescript",
        base={"defs.ts": "export function getUser(): number { return 1; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        left={"defs.ts": "export function fetchUser(): number { return 1; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        right={"defs.ts": "export function getUser(): number { return 1; }\n",
               "callers.ts": "export function page(): number { return getUser(); }\n"},
        is_real_conflict=True,
    ),
    HiddenCase(
        name="ts_delete_class_vs_new_usage",
        lang="typescript",
        base={"defs.ts": "export class Session { id = 1; }\nexport class Keep { id = 2; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        left={"defs.ts": "export class Keep { id = 2; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        right={"defs.ts": "export class Session { id = 1; }\nexport class Keep { id = 2; }\n",
               "callers.ts": "export function page(): number { return new Session().id; }\n"},
        is_real_conflict=True,
    ),
    HiddenCase(
        name="ts_rename_interface_vs_new_usage",
        lang="typescript",
        base={"defs.ts": "export interface User { id: number; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        left={"defs.ts": "export interface Account { id: number; }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        right={"defs.ts": "export interface User { id: number; }\n",
               "callers.ts": "export function page(u: User): number { return u.id; }\n"},
        is_real_conflict=True,
    ),
    HiddenCase(
        name="ts_rename_enum_vs_new_usage",
        lang="typescript",
        base={"defs.ts": "export enum Mode { A, B }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        left={"defs.ts": "export enum RunMode { A, B }\n",
              "callers.ts": "export function page(): number { return 0; }\n"},
        right={"defs.ts": "export enum Mode { A, B }\n",
               "callers.ts": "export function page(): Mode { return Mode.A; }\n"},
        is_real_conflict=True,
    ),
    HiddenCase(
        name="rust_arity_change_vs_new_callsite",
        lang="rust",
        base=_rs("pub fn send(a: u32) -> u32 { a }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub fn send(a: u32, retries: u32) -> u32 { a + retries }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub fn send(a: u32) -> u32 { a }\n",
                  "pub fn page() -> u32 { send(1) }\n"),
        is_real_conflict=True,
    ),
    HiddenCase(
        name="control_unrelated_additions",
        lang="rust",
        base=_rs("pub fn stable() -> u32 { 1 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        left=_rs("pub fn stable() -> u32 { 1 }\npub fn extra_left() -> u32 { 5 }\n",
                 "pub fn page() -> u32 { 0 }\n"),
        right=_rs("pub fn stable() -> u32 { 1 }\n",
                  "pub fn page() -> u32 { 0 }\npub fn extra_right() -> u32 { 6 }\n"),
        is_real_conflict=False,
    ),
    HiddenCase(
        name="control_rename_with_all_callsites_updated",
        lang="rust",
        base=_rs("pub fn old_name() -> u32 { 1 }\n",
                 "pub fn page() -> u32 { old_name() }\n\npub fn mid() -> u32 { 2 }\n\npub fn tail() -> u32 { 3 }\n"),
        left=_rs("pub fn new_name() -> u32 { 1 }\n",
                 "pub fn page() -> u32 { new_name() }\n\npub fn mid() -> u32 { 2 }\n\npub fn tail() -> u32 { 3 }\n"),
        right=_rs("pub fn old_name() -> u32 { 1 }\n",
                  "pub fn page() -> u32 { old_name() }\n\npub fn mid() -> u32 { 2 }\n\npub fn tail() -> u32 { 3 }\n\npub fn other() -> u32 { 7 }\n"),
        is_real_conflict=False,
    ),
]
