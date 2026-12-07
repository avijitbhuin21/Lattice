"""Tool-loop coding agent: solves one issue in its own workspace, or resolves a refused merge."""
from __future__ import annotations

import json
from pathlib import Path

from llm import BudgetExceeded, Client
from oracle import SKIP_DIRS, run_visible

MAX_OUT = 6000

TOOLS = [
    {"type": "function", "function": {
        "name": "list_files", "description": "List every file in the repository.",
        "parameters": {"type": "object", "properties": {}}}},
    {"type": "function", "function": {
        "name": "read_file", "description": "Read a file (path relative to repo root).",
        "parameters": {"type": "object", "properties": {"path": {"type": "string"}},
                       "required": ["path"]}}},
    {"type": "function", "function": {
        "name": "write_file", "description": "Create or overwrite a file with full content.",
        "parameters": {"type": "object", "properties": {
            "path": {"type": "string"}, "content": {"type": "string"}},
            "required": ["path", "content"]}}},
    {"type": "function", "function": {
        "name": "edit_file",
        "description": "Replace exactly one occurrence of old_string with new_string.",
        "parameters": {"type": "object", "properties": {
            "path": {"type": "string"}, "old_string": {"type": "string"},
            "new_string": {"type": "string"}},
            "required": ["path", "old_string", "new_string"]}}},
    {"type": "function", "function": {
        "name": "run_tests", "description": "Run the repository's test suite.",
        "parameters": {"type": "object", "properties": {}}}},
    {"type": "function", "function": {
        "name": "done", "description": "Finish. Call once your change is complete.",
        "parameters": {"type": "object", "properties": {"summary": {"type": "string"}},
                       "required": ["summary"]}}},
]

SOLVE_SYSTEM = (
    "You are a careful software engineer. You are given one issue to implement in a small "
    "{lang} repository. Read the relevant code first, make the smallest change that fully "
    "implements the issue, keep existing behaviour and public APIs working unless the issue "
    "says otherwise, add or update tests for your change, run the test suite, and call done. "
    "Use only the provided tools.")

RESOLVE_SYSTEM = (
    "You are integrating an incoming branch into main in a small {lang} repository. The "
    "working tree is the merge tool's output. Both sides' changes must be preserved: main "
    "already contains other engineers' finished work, and the incoming branch implements the "
    "issue described below. Fix the working tree so that it is a correct combination of both "
    "(remove every conflict marker), run the tests, and call done. Use only the provided tools.")


def _safe(ws: Path, rel: str) -> Path:
    """Resolve a tool path inside the workspace or raise."""
    p = (ws / rel).resolve()
    if ws.resolve() not in p.parents and p != ws.resolve():
        raise ValueError("path escapes the repository")
    if set(Path(rel).parts) & SKIP_DIRS:
        raise ValueError("path is in an ignored directory")
    return p


def _tool(ws: Path, lang: str, name: str, args: dict, cargo_target: Path | None) -> str:
    """Execute one tool call and return its textual result."""
    if name == "list_files":
        return "\n".join(sorted(str(p.relative_to(ws)) for p in ws.rglob("*")
                                if p.is_file() and not (set(p.relative_to(ws).parts) & SKIP_DIRS)))
    if name == "read_file":
        p = _safe(ws, args["path"])
        return p.read_text(errors="replace")[:20000] if p.exists() else "ERROR: no such file"
    if name == "write_file":
        p = _safe(ws, args["path"])
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(args["content"], encoding="utf-8")
        return f"wrote {args['path']}"
    if name == "edit_file":
        p = _safe(ws, args["path"])
        if not p.exists():
            return "ERROR: no such file"
        text = p.read_text(errors="replace")
        n = text.count(args["old_string"])
        if n != 1:
            return f"ERROR: old_string found {n} times; it must match exactly once"
        p.write_text(text.replace(args["old_string"], args["new_string"], 1), encoding="utf-8")
        return f"edited {args['path']}"
    if name == "run_tests":
        ok, out = run_visible(ws, lang, cargo_target)
        tail = out[-MAX_OUT:]
        return ("PASS\n" if ok else "FAIL\n") + tail
    return f"ERROR: unknown tool {name}"


def run_agent(client: Client, ws: Path, lang: str, task: str, *, mode: str, tag: dict,
              seed: int, max_turns: int, cargo_target: Path | None = None) -> dict:
    """Drive the tool loop until `done` or the turn cap. Returns turn and outcome stats."""
    system = (SOLVE_SYSTEM if mode == "solve" else RESOLVE_SYSTEM).format(lang=lang)
    messages = [{"role": "system", "content": system}, {"role": "user", "content": task}]
    turns, finished, error, tool_calls = 0, False, None, 0
    usage = {"prompt_tokens": 0, "completion_tokens": 0, "cost": 0.0}
    try:
        while turns < max_turns and not finished:
            turns += 1
            msg = client.chat(messages, TOOLS, tag={**tag, "turn": turns}, seed=seed + turns)
            for k in usage:
                usage[k] += msg["_rec"].get(k, 0) or 0
            calls = msg.get("tool_calls") or []
            messages.append({"role": "assistant", "content": msg.get("content") or "",
                             **({"tool_calls": calls} if calls else {})})
            if not calls:
                messages.append({"role": "user", "content":
                                 "Continue using the tools. Call done when finished."})
                continue
            for call in calls:
                tool_calls += 1
                fn = call["function"]["name"]
                try:
                    args = json.loads(call["function"].get("arguments") or "{}")
                    result = "ok" if fn == "done" else _tool(ws, lang, fn, args, cargo_target)
                except Exception as e:  # bad JSON args or tool failure
                    result = f"ERROR: {e}"
                if fn == "done":
                    finished = True
                messages.append({"role": "tool", "tool_call_id": call["id"],
                                 "content": result[:MAX_OUT]})
    except BudgetExceeded:
        raise
    except Exception as e:  # provider failure; record and stop this agent
        error = str(e)[:300]
    return {"turns": turns, "tool_calls": tool_calls, "finished": finished, "error": error,
            **usage}
