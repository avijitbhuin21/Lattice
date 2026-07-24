//! Git interop (§3.9): one-way history import and the continuous, one-way,
//! read-only export mirror with fidelity verification. Shells out to the
//! `git` CLI — the mirror is an ordinary Git repository.

use crate::change::{Intent, Provenance};
use crate::cst::materialize_file;
use crate::repo::Repo;
use crate::snapshot::{flatten_tree, snapshot_dir};
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().context("failed to spawn git — is it installed?")?;
    if !out.status.success() {
        bail!(
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Import a Git repository's first-parent history as Lattice changes, oldest
/// first. One commit becomes one change; provenance carries the git author.
pub fn import_git(repo: &Repo, source: &Path) -> Result<usize> {
    let shas_raw = git(source, &["rev-list", "--reverse", "--first-parent", "HEAD"], &[])?;
    let shas: Vec<&str> = shas_raw.lines().filter(|l| !l.is_empty()).collect();
    if shas.is_empty() {
        bail!("source repository has no commits");
    }
    let tmp = repo.lat_dir().join("import-tmp");
    if tmp.exists() {
        fs::remove_dir_all(&tmp)?;
    }
    let source_abs = fs::canonicalize(source)?;
    let source_str = source_abs.to_string_lossy();
    let source_clean = source_str.strip_prefix(r"\\?\").unwrap_or(&source_str).to_string();
    let out = Command::new("git")
        .args(["clone", "--no-checkout", "--quiet"])
        .arg(&source_clean)
        .arg(&tmp)
        .output()?;
    if !out.status.success() {
        bail!("git clone failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    let mut imported = 0usize;
    for sha in &shas {
        git(&tmp, &["checkout", "--quiet", "--force", sha], &[])?;
        let meta = git(&tmp, &["log", "-1", "--format=%an%n%at%n%s", sha], &[])?;
        let mut lines = meta.lines();
        let author = lines.next().unwrap_or("unknown").to_string();
        let when: u64 = lines.next().unwrap_or("0").parse().unwrap_or(0);
        let subject = lines.next().unwrap_or("").to_string();
        let files = snapshot_dir(&repo.store, &tmp)?;
        let intent = Intent {
            goal: format!("[git-import {}] {subject}", &sha[..10.min(sha.len())]),
            ..Default::default()
        };
        let provenance = Provenance {
            author,
            session: format!("git:{sha}"),
            parent_changes: Vec::new(),
            when_unix: when,
            runtime: "git-import".into(),
        };
        match repo.land_files_with(files, intent, provenance) {
            Ok(_) => imported += 1,
            Err(e) if e.to_string().contains("nothing to land") => continue,
            Err(e) => return Err(e),
        }
    }
    fs::remove_dir_all(&tmp).ok();
    Ok(imported)
}

fn mirror_dir(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("mirror")
}

fn clear_worktree(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Continuous one-way export (§3.9): render every landed change not yet
/// mirrored as a commit in `.lat/mirror`. Returns the number of new commits.
pub fn export_mirror(repo: &Repo) -> Result<usize> {
    let dir = mirror_dir(repo);
    if !dir.exists() {
        fs::create_dir_all(&dir)?;
        git(&dir, &["init", "--quiet"], &[])?;
        git(&dir, &["config", "user.name", "lattice-mirror"], &[])?;
        git(&dir, &["config", "user.email", "mirror@lattice.local"], &[])?;
        git(&dir, &["config", "core.autocrlf", "false"], &[])?;
    }
    let state_path = repo.lat_dir().join("mirror_head");
    let last: Option<String> = fs::read_to_string(&state_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let ids = repo.log_ids()?;
    let start = match &last {
        None => 0,
        Some(last) => match ids.iter().position(|h| h.0 == *last) {
            Some(i) => i + 1,
            None => bail!("mirror state {last} not in log — mirror needs a rebuild"),
        },
    };
    let mut exported = 0usize;
    for change_id in &ids[start..] {
        let change = repo.get_change(change_id)?;
        clear_worktree(&dir)?;
        let files = flatten_tree(&repo.store, &change.tree)?;
        for (path, (kind, hash)) in &files {
            let bytes = materialize_file(&repo.store, *kind, hash)?;
            let target = dir.join(path);
            fs::create_dir_all(target.parent().context("file has parent")?)?;
            fs::write(target, bytes)?;
        }
        git(&dir, &["add", "-A"], &[])?;
        let message = format!(
            "{}\n\nlattice-change: {}\n",
            change.human_render.prose, change_id
        );
        let author = format!("{} <{}@lattice.local>", change.provenance.author, change.provenance.runtime);
        let date = format!("{} +0000", change.provenance.when_unix);
        git(
            &dir,
            &["commit", "--quiet", "--allow-empty", "-m", &message, "--author", &author],
            &[("GIT_AUTHOR_DATE", &date), ("GIT_COMMITTER_DATE", &date)],
        )?;
        fs::write(&state_path, format!("{change_id}\n"))?;
        exported += 1;
    }
    Ok(exported)
}

/// Export any unmirrored changes, then push the mirror to a remote. `remote`
/// is either a configured remote name or a URL/path (stored as `origin`).
/// Returns the remote name pushed to.
pub fn push_mirror(repo: &Repo, remote: &str) -> Result<String> {
    export_mirror(repo)?;
    let dir = mirror_dir(repo);
    if !dir.exists() {
        bail!("no mirror exists — land a change first");
    }
    let looks_like_url = remote.contains("://")
        || remote.contains('@')
        || remote.ends_with(".git")
        || Path::new(remote).is_absolute();
    let name = if looks_like_url {
        let existing = git(&dir, &["remote"], &[])?;
        if existing.lines().any(|l| l.trim() == "origin") {
            git(&dir, &["remote", "set-url", "origin", remote], &[])?;
        } else {
            git(&dir, &["remote", "add", "origin", remote], &[])?;
        }
        "origin".to_string()
    } else {
        remote.to_string()
    };
    git(&dir, &["push", "-u", &name, "HEAD"], &[])?;
    Ok(name)
}

/// Fidelity verifier: assert the mirror checkout is byte-identical to the
/// materialized HEAD state. Returns the list of mismatched paths (empty =
/// green).
pub fn verify_mirror(repo: &Repo) -> Result<Vec<String>> {
    let dir = mirror_dir(repo);
    if !dir.exists() {
        bail!("no mirror exists — run export first");
    }
    let Some(head) = repo.head()? else {
        bail!("no HEAD to verify against");
    };
    let change = repo.get_change(&head)?;
    let files = flatten_tree(&repo.store, &change.tree)?;
    let mut mismatches = Vec::new();
    for (path, (kind, hash)) in &files {
        let expected = materialize_file(&repo.store, *kind, hash)?;
        match fs::read(dir.join(path)) {
            Ok(actual) if actual == expected => {}
            Ok(_) => mismatches.push(format!("{path}: content differs")),
            Err(_) => mismatches.push(format!("{path}: missing from mirror")),
        }
    }
    let walker = walkdir::WalkDir::new(&dir).into_iter().filter_entry(|e| {
        !(e.file_type().is_dir() && e.file_name() == ".git")
    });
    for entry in walker {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(&dir)?.to_string_lossy().replace('\\', "/");
        if !files.contains_key(&rel) {
            mismatches.push(format!("{rel}: extra file in mirror"));
        }
    }
    Ok(mismatches)
}
