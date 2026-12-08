"""Have an independent LLM author RQ2 task groups from a neutral brief (no merge-tool hints).

    author.py <group_name> <lang> <domain> [--model M]

The brief asks for realistic concurrent feature work on a shared codebase. It deliberately does
not mention merge tools, renames, hidden-conflict checks or any interference pattern, so the
tasks are not shaped toward what any one tool detects.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

from llm import Client

HERE = Path(__file__).resolve().parent
LANG_RULES = {
    "python": "Python 3.12, stdlib only. Modules at the repo root, tests in tests/ using pytest, "
              "plus a pytest.ini containing '[pytest]\\npythonpath = .\\ntestpaths = tests'. "
              "Hidden test files are pytest modules.",
    "typescript": "TypeScript run directly by Node 26 (type stripping: no enums, namespaces or "
                  "parameter properties). Source in src/*.ts, imports with explicit .ts "
                  "extensions, tests in tests/*.test.ts using node:test and node:assert/strict, "
                  "a package.json with {\"type\": \"module\"}, no dependencies. Hidden test files "
                  "import from '../src/...'.",
    "rust": "A Rust library crate, edition 2021, no dependencies, Cargo.toml ending with an empty "
            "[workspace] table. Code in src/lib.rs and modules; visible tests in tests/*.rs. "
            "Hidden test files are integration tests using only the crate's public API.",
}
BRIEF = """You are writing a small benchmark for AI coding agents.

Produce a small {lang} project about: {domain}. It should be 150-300 lines over 3-4 source files,
with a visible test suite that passes. Then write 8 feature requests ("issues") that a product
team might plausibly file against this project in the same week. Different engineers will work
on them at the same time, each starting from the original project, so each issue must be
implementable on its own against the original code. As in real projects, several issues will
naturally touch the same modules and functions.

For every issue provide:
- issue: the text an engineer receives. Be precise about names, signatures, errors and output
  formats so it can be graded automatically.
- hidden_test: one test file that passes only when the issue is implemented. It must fail on
  the original project. It must not depend on any other issue being implemented.
- reference: a correct implementation, given as the COMPLETE new contents of every file it
  changes or adds (repo-relative paths). If the change breaks an existing visible test, update
  that test file too.

Language rules: {rules}

Reply with ONLY a JSON object (no markdown fences) of this exact shape:
{{"repo": {{"<path>": "<file contents>", ...}},
  "issues": [{{"id": "<snake_case>", "issue": "<text>", "hidden_test": "<file contents>",
              "reference": {{"<path>": "<file contents>", ...}}}}, ... 8 items]}}
"""
HIDDEN_EXT = {"python": "py", "typescript": "ts", "rust": "rs"}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("group")
    ap.add_argument("lang", choices=list(LANG_RULES))
    ap.add_argument("domain")
    ap.add_argument("--model", default=None, help="defaults to OPENROUTER_LLM_MODEL (GLM 5.3 Flash)")
    ap.add_argument("--budget", type=float, default=5.0)
    args = ap.parse_args()
    out = HERE / "tasks" / args.group
    if out.exists():
        print(f"{out} exists", file=sys.stderr)
        return 1
    client = Client(HERE / "results" / "author_ledger.jsonl", args.budget, model=args.model)
    prompt = BRIEF.format(lang=args.lang, domain=args.domain, rules=LANG_RULES[args.lang])
    msg = client.chat([{"role": "user", "content": prompt}], None,
                      tag={"phase": "author", "group": args.group}, temperature=0.4,
                      max_tokens=60000)
    text = (msg.get("content") or "").strip()
    text = re.sub(r"^```(?:json)?\s*|\s*```$", "", text)
    data = json.loads(text)
    issues = data["issues"]
    if len(issues) != 8:
        raise ValueError(f"expected 8 issues, got {len(issues)}")
    for rel, content in data["repo"].items():
        p = out / "repo" / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content)
    for it in issues:
        d = out / "issues" / it["id"]
        d.mkdir(parents=True, exist_ok=True)
        (d / "issue.md").write_text(it["issue"].strip() + "\n")
        (d / f"hidden.{HIDDEN_EXT[args.lang]}").write_text(it["hidden_test"])
        for rel, content in it["reference"].items():
            p = d / "reference" / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content)
    (out / "group.json").write_text(json.dumps(
        {"lang": args.lang, "title": args.domain, "author": client.model,
         "issues": [it["id"] for it in issues]}, indent=1))
    print(f"wrote {out} (${msg['_rec']['cost']:.3f})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
