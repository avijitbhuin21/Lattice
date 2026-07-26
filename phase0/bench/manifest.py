"""Extract a pinned, committed corpus manifest from the recorded phase-0 baseline.

The 224-case corpus was never committed and its scratch directory was deleted, but
`phase0/bench_results.json` records enough per case to rebuild it exactly: the repo, the
merge commit SHA prefix, the file path, and a prefix of the content hash over
(path, base, left, right). Addressing cases by merge SHA rather than by `rev-list HEAD`
makes the corpus stable against upstream history advancing.

Usage: python phase0/bench/manifest.py [--out phase0/bench/corpus_manifest.json]
"""
from __future__ import annotations

import argparse
import collections
import json
import re
import sys
from pathlib import Path

BASELINE = Path("phase0/bench_results.json")

REPO_URLS = {
    "cargo": "https://github.com/rust-lang/cargo",
    "tokio": "https://github.com/tokio-rs/tokio",
    "helix": "https://github.com/helix-editor/helix",
    "core": "https://github.com/vuejs/core",
    "vue-core": "https://github.com/vuejs/core",
    "nest": "https://github.com/nestjs/nest",
    "svelte": "https://github.com/sveltejs/svelte",
}

CASE_RE = re.compile(r"^(?P<merge>[0-9a-f]{10})_(?P<key>[0-9a-f]{8})$")


def parse_case(case: str) -> tuple[str, str, str]:
    """Split a recorded case path into (repo, merge-sha-prefix, content-key-prefix)."""
    parts = case.replace("\\", "/").rstrip("/").split("/")
    if len(parts) < 2:
        raise ValueError(f"case path too short: {case!r}")
    leaf = parts[-1]
    m = CASE_RE.match(leaf)
    if not m:
        raise ValueError(f"unrecognised case leaf: {leaf!r}")
    return parts[-2], m.group("merge"), m.group("key")


def build(baseline: Path) -> dict:
    """Build the manifest dict from a recorded bench_results.json."""
    data = json.loads(baseline.read_text(encoding="utf-8"))
    rows = data["rows"]
    cases = []
    per_repo: collections.Counter = collections.Counter()
    for row in rows:
        repo, merge, key = parse_case(row["case"])
        per_repo[repo] += 1
        cases.append({
            "repo": repo,
            "merge": merge,
            "key": key,
            "path": row["path"],
            "lang": row["lang"],
            "recorded": {"lattice": row["lattice"], "mergiraf": row["mergiraf"]},
        })
    cases.sort(key=lambda c: (c["repo"], c["merge"], c["key"]))
    repos = {}
    for name in sorted(per_repo):
        repos[name] = {"url": REPO_URLS.get(name), "cases": per_repo[name]}
    return {
        "schema": 1,
        "generated_from": str(baseline).replace("\\", "/"),
        "note": (
            "Cases are addressed by merge commit SHA prefix, not by rev-list HEAD, so this "
            "manifest is stable as upstream history advances. 'key' is the first 8 hex of "
            "sha1(NUL.join((path, base, left, right))) and is the integrity check that a "
            "restored case is byte-identical to the one originally measured. 'recorded' holds "
            "the original per-case verdicts so a restore can assert baseline_drift=0."
        ),
        "repos": repos,
        "cases": cases,
    }


def main() -> int:
    """Write the corpus manifest and report coverage."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--baseline", default=str(BASELINE))
    ap.add_argument("--out", default="phase0/bench/corpus_manifest.json")
    args = ap.parse_args()

    baseline = Path(args.baseline)
    if not baseline.exists():
        print(f"ERROR: baseline not found: {baseline}", file=sys.stderr)
        return 1

    manifest = build(baseline)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(manifest, indent=1) + "\n", encoding="utf-8")

    langs = collections.Counter(c["lang"] for c in manifest["cases"])
    lat = collections.Counter(c["recorded"]["lattice"] for c in manifest["cases"])
    mer = collections.Counter(c["recorded"]["mergiraf"] for c in manifest["cases"])
    unmapped = [n for n, r in manifest["repos"].items() if not r["url"]]

    print(f"wrote {out} with {len(manifest['cases'])} cases")
    print("per repo :", {n: r["cases"] for n, r in manifest["repos"].items()})
    print("per lang :", dict(langs))
    print("lattice  :", dict(lat))
    print("mergiraf :", dict(mer))
    if unmapped:
        print("WARNING unmapped repo dirs (add to REPO_URLS):", unmapped)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
