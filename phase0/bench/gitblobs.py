"""Batched blob access for blobless clones.

Reading one revision of one path with `git show` costs a network round trip per blob on a
`--filter=blob:none` clone (measured: 570 ms/blob). Resolving the blob OIDs from the trees,
which are already local, then fetching the missing ones in a single request and reading them
through one `git cat-file --batch` process, is two orders of magnitude cheaper (measured:
1.1 s per case plus ~5 ms/blob). Corpus build and corpus restore both go through here so
they agree byte-for-byte on what a case contains.

Fetching blobs by OID is not universally available: GitHub honours it for some repositories
(cargo, tokio, numpy) and answers "bad revision / did not send all necessary objects" for
others (helix, nest, svelte, vue-core, webpack), even though every clone here is a promisor
clone with the same configuration. Git's own lazy fetch does work for those repositories, at
roughly a second per object, so reads fall back to it for whatever the batch fetch could not
deliver. Measured gaps are small enough for that to be affordable: 0 missing blobs per case
for vue-core, 9 for svelte, 16 for webpack, 20 for nest, 46 for helix.
"""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

OID_CHUNK = 100
FETCH_TIMEOUT_S = 120
READ_TIMEOUT_S = 120
LAZY_PER_BLOB_S = 4
LAZY_TIMEOUT_CAP_S = 300
LAZY_MAX_BLOBS = 160
LAZY_CHUNK = 20

STALL_OPTS = ("-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=30")

_PREFETCH_REFUSED: dict[str, bool] = {}


def _env(no_lazy_fetch: bool) -> dict[str, str]:
    """Environment that never blocks on a credential prompt, optionally never lazy-fetches.

    Auto-maintenance is turned off through GIT_CONFIG_* so the setting also reaches the git
    processes git spawns itself. Every lazy fetch lands a fresh pack, which otherwise trips
    `gc --auto` into repacking the whole clone between cases and dominates the runtime.
    """
    env = {
        **os.environ,
        "GIT_TERMINAL_PROMPT": "0",
        "GCM_INTERACTIVE": "never",
        "GIT_CONFIG_COUNT": "3",
        "GIT_CONFIG_KEY_0": "gc.auto", "GIT_CONFIG_VALUE_0": "0",
        "GIT_CONFIG_KEY_1": "maintenance.auto", "GIT_CONFIG_VALUE_1": "false",
        "GIT_CONFIG_KEY_2": "fetch.writeCommitGraph", "GIT_CONFIG_VALUE_2": "false",
    }
    if no_lazy_fetch:
        env["GIT_NO_LAZY_FETCH"] = "1"
    return env


def _kill_tree(proc: subprocess.Popen) -> None:
    """Kill a git process and its transport children.

    `git fetch` spawns `git-remote-https`, which inherits the parent's stdio handles. Killing
    only the direct child therefore leaves the grandchild holding those handles, and any wait
    on them blocks forever — that is what defeated an earlier timeout and wedged a build run
    for minutes at a time. The whole tree has to go.
    """
    if sys.platform == "win32":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)],
                       capture_output=True, check=False)
    else:
        proc.kill()
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        pass


def _run(repo: Path, args: tuple[str, ...], stdin: bytes | None,
         no_lazy_fetch: bool, timeout: int) -> tuple[int, bytes, str]:
    """Run git with stdio on temp files, returning (returncode, stdout bytes, stderr text).

    Nothing is wired to a pipe: an inherited pipe handle is exactly what makes a killed git
    fetch unkillable on Windows, so input and output both go through files instead.
    """
    with tempfile.TemporaryDirectory(prefix="gitblobs-") as td:
        out_path = Path(td) / "out"
        err_path = Path(td) / "err"
        in_path = Path(td) / "in"
        in_path.write_bytes(stdin or b"")
        with open(in_path, "rb") as fin, open(out_path, "wb") as fout, \
                open(err_path, "wb") as ferr:
            proc = subprocess.Popen(
                ["git", "-C", str(repo), *args],
                stdin=fin, stdout=fout, stderr=ferr, env=_env(no_lazy_fetch),
            )
            try:
                rc = proc.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                _kill_tree(proc)
                rc = 124
        err = err_path.read_bytes().decode("utf-8", "replace")
        return rc, out_path.read_bytes(), err


def git(repo: Path, *args: str, stdin: str | None = None,
        no_lazy_fetch: bool = False,
        timeout: int = READ_TIMEOUT_S) -> subprocess.CompletedProcess:
    """Run a git command against a clone, capturing text output, never hanging forever."""
    rc, out, err = _run(repo, args, (stdin or "").encode("utf-8"), no_lazy_fetch, timeout)
    return subprocess.CompletedProcess(
        args=args, returncode=rc, stdout=out.decode("utf-8", "replace"), stderr=err)


def resolve_oids(repo: Path, rev: str, paths: list[str]) -> dict[str, str]:
    """Map path -> blob OID at a revision, omitting paths absent there."""
    if not paths:
        return {}
    out: dict[str, str] = {}
    for i in range(0, len(paths), 200):
        chunk = paths[i:i + 200]
        proc = git(repo, "ls-tree", "-r", "-z", rev, "--", *chunk)
        if proc.returncode != 0:
            continue
        for record in proc.stdout.split("\0"):
            if not record.strip():
                continue
            meta, _, path = record.partition("\t")
            parts = meta.split()
            if len(parts) >= 3 and parts[1] == "blob":
                out[path] = parts[2]
    return out


def missing_oids(repo: Path, oids: list[str]) -> list[str]:
    """Which of these OIDs are not present locally, without triggering a lazy fetch."""
    if not oids:
        return []
    proc = git(repo, "cat-file", "--batch-check", stdin="\n".join(oids) + "\n",
               no_lazy_fetch=True)
    absent = []
    for line in proc.stdout.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1] == "missing":
            absent.append(parts[0])
    return absent


def prefetch(repo: Path, oids: list[str]) -> bool:
    """Fetch every missing blob among these OIDs in as few requests as possible.

    The OIDs go in on stdin: passing a blob OID as a command-line argument makes git resolve
    it locally first and fail with "bad revision", since the whole point is that the object is
    not here yet. `http.lowSpeed*` makes git abort a transfer that has stopped making
    progress, so a stalled connection fails in seconds instead of sitting on the timeout.
    """
    absent = missing_oids(repo, oids)
    if not absent:
        return True
    if _PREFETCH_REFUSED.get(str(repo)):
        return False
    ok = True
    for i in range(0, len(absent), OID_CHUNK):
        chunk = absent[i:i + OID_CHUNK]
        proc = git(repo, *STALL_OPTS, "fetch", "--no-tags", "--no-write-fetch-head",
                   "--no-progress", "--filter=blob:none", "origin", "--stdin",
                   stdin="\n".join(chunk) + "\n", timeout=FETCH_TIMEOUT_S)
        if proc.returncode != 0:
            if i == 0:
                _PREFETCH_REFUSED[str(repo)] = True
            ok = False
            break
        ok &= True
    return ok


def _parse_batch(data: bytes) -> dict[str, str]:
    """Parse `cat-file --batch` output into OID -> text, skipping objects reported missing."""
    out: dict[str, str] = {}
    pos = 0
    while pos < len(data):
        nl = data.find(b"\n", pos)
        if nl == -1:
            break
        header = data[pos:nl].decode("ascii", "replace").split()
        pos = nl + 1
        if len(header) < 3:
            continue
        oid, size = header[0], int(header[2])
        out[oid] = data[pos:pos + size].decode("utf-8", "replace")
        pos += size + 1
    return out


def read_blobs(repo: Path, oids: list[str]) -> dict[str, str]:
    """Read many blobs through one `cat-file --batch` process.

    Lazy fetching is disabled for the read: a blob the prefetch failed to bring in must be
    reported as absent rather than silently triggering a per-object network fetch, which is
    what wedged an earlier run with no timeout and no diagnosis.
    """
    wanted = sorted(set(oids))
    if not wanted:
        return {}
    rc, data, _ = _run(repo, ("cat-file", "--batch"),
                       ("\n".join(wanted) + "\n").encode("ascii"),
                       no_lazy_fetch=True, timeout=READ_TIMEOUT_S)
    if rc == 124:
        return {}
    return _parse_batch(data)


def read_blobs_lazy(repo: Path, oids: list[str]) -> dict[str, str]:
    """Read blobs allowing git's own promisor fetch to bring in whatever is missing.

    Some GitHub repositories refuse a blob-OID want outright ("bad revision"), yet git's
    internal lazy fetch retrieves those same blobs happily. Lazy fetch costs about a second
    per object, so it is only ever used for the handful of blobs an explicit batch fetch could
    not deliver, and the batch is capped so one pathological case cannot stall a whole run.

    The read is chunked because a timeout on one `cat-file --batch` loses everything that
    process had already decoded. Fetched objects stay in the clone either way, so a chunk that
    stalls costs only its own blobs and a later case reusing them pays nothing.
    """
    wanted = sorted(set(oids))
    if not wanted or len(wanted) > LAZY_MAX_BLOBS:
        return {}
    out: dict[str, str] = {}
    for i in range(0, len(wanted), LAZY_CHUNK):
        chunk = wanted[i:i + LAZY_CHUNK]
        budget = min(LAZY_TIMEOUT_CAP_S, 30 + LAZY_PER_BLOB_S * len(chunk))
        rc, data, _ = _run(repo, ("cat-file", "--batch"),
                           ("\n".join(chunk) + "\n").encode("ascii"),
                           no_lazy_fetch=False, timeout=budget)
        if rc == 124:
            continue
        out.update(_parse_batch(data))
    return out


def case_texts(repo: Path, revs: dict[str, str],
               paths: list[str]) -> tuple[dict[str, dict[str, str | None]], list[tuple[str, str]]]:
    """Every revision of every path for one case, plus any blob that could not be read.

    Blob OIDs come from local trees, all missing blobs are fetched in one batch, and the
    reads happen in a single `cat-file` pass — so a case costs about one network round trip
    rather than one per blob. A path that exists in a revision but whose blob could not be
    obtained is returned in the second element instead of being silently reported as absent,
    because "absent" and "unavailable" mean opposite things to the merge under test.
    """
    per_rev_oids = {label: resolve_oids(repo, rev, paths) for label, rev in revs.items()}
    every = [oid for m in per_rev_oids.values() for oid in m.values()]
    prefetch(repo, every)
    blobs = read_blobs(repo, every)
    gaps = [oid for oid in set(every) if oid not in blobs]
    if gaps:
        blobs.update(read_blobs_lazy(repo, gaps))
    out: dict[str, dict[str, str | None]] = {}
    unavailable: list[tuple[str, str]] = []
    for path in paths:
        out[path] = {}
        for label in revs:
            oid = per_rev_oids[label].get(path)
            if oid is None:
                out[path][label] = None
                continue
            text = blobs.get(oid)
            if text is None:
                unavailable.append((path, label))
            out[path][label] = text
    return out, unavailable
