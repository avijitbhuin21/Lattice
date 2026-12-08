# RQ2 — merge tools under concurrent coding agents

Agents (OpenRouter, `OPENROUTER_LLM_MODEL`) each solve one issue in their own copy of a
small repo. Their branches are then landed one by one onto `main` with **git**, **Mergiraf** or
**Lattice**. Tests decide whether each landing broke something that worked on both sides
(Schesch et al.'s *incorrect* merge), was refused (*unhandled*, then resolved by an agent whose
cost is measured), or was clean and correct.

## Task group format

```
tasks/<group>/
  group.json            {"lang": "python"|"typescript"|"rust", "title": "...",
                         "issues": ["a", "b", ... 8 ids]}
  repo/                 base repo; visible tests must pass on it
  issues/<id>/issue.md  the issue text the agent receives
  issues/<id>/hidden.*  hidden acceptance test (one file)
  issues/<id>/reference/<repo paths>  reference solution: full replacement files
```

Hidden test lands at `tests/test_hidden_<id>.py` / `tests/hidden_<id>.test.ts` /
`tests/hidden_<id>.rs`.

- Python: plain modules plus pytest in `tests/`.
- TypeScript: Node 26 runs `.ts` directly. Use `node:test` + `node:assert/strict`, with imports
  written as `../src/x.ts`, and no dependencies.
- Rust: a library crate (`src/lib.rs`) with no dependencies. Hidden tests are integration tests
  that use the crate's public API. The oracle runs the visible suite with the hidden files
  removed, then `cargo test --offline --test hidden_<id>` for each issue, so a hidden test that
  doesn't compile only fails its own issue.

Design rule: the 8 issues of a group must be **independently valid but touch shared code**. They
should be a mix of:
- edits to the same functions or files,
- signature or behaviour changes that other issues' code relies on,
- additions to the same registries, enums or match arms,
- renames that a concurrent issue's new code would still call by the old name.

That interference is what the experiment measures.

Two rules keep the measurement honest:
- **Prefer cross-file semantic interference.** Same-function edits produce textual conflicts that
  every tool refuses, so they can't separate the tools. Most issues should make edits that are
  textually disjoint but semantically coupled: one issue renames or changes a signature, while
  another adds a *new* caller in a different file or function.
- **Hidden tests use only APIs that no issue in the group renames or removes.** Go through a
  stable entry point (a CLI, a top-level function). Otherwise two correct issues can't both pass
  after merging, whatever the tool does, and the noise counts against every tool.

## Commands

```
venv/bin/python experiments/rq2/validate.py [group ...]      # check task groups
venv/bin/python experiments/rq2/run.py gen --seeds 0 1 2      # agent branches (LLM spend)
venv/bin/python experiments/rq2/run.py land --seeds 0 1 2     # merge + resolve (LLM spend)
venv/bin/python experiments/rq2/report.py                     # metrics + bootstrap CIs
```

## Externally authored groups (`ext_*`)

`author.py` asks GLM 5.3 Flash, the same model as the agents (project rule: GLM 5.3 Flash only),
to write a group from a neutral brief. The brief never mentions merge tools, renames or
interference patterns, and the authoring call never sees our 6 groups. Acceptance rule, applied
identically to every group:
- A draft that is malformed (not exactly 8 issues, invalid JSON) or fails `validate.py` is moved
  to `results/rejected_<group>_v1/` and re-authored **once** with the same brief.
- If the second draft also fails, the group is **dropped**.
- We never edit generated tasks by hand. Outcomes are logged in `results/authoring.md`.

Earlier drafts authored by other models are kept in `results/excluded_nonglm/` and are not
evidence.
