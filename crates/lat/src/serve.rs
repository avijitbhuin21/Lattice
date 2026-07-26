//! `lat serve`: the human view (Phase 5). A localhost HTTP server rendering
//! the store for people — changes as commits with prose + diffs, proposals as
//! PR-like pages, divergence review with governance controls — plus JSON APIs
//! for knowledge, semantic search, advisory trends, trust, and raw stored
//! CSTs (consumed by the client-side WASM structural diff renderer).

use anyhow::Result;
use axum::extract::{Path as AxPath, Query, State};
use axum::http::{header, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use lattice_core::change::render_unified_diff;
use lattice_core::hash::Hash;
use lattice_core::repo::Repo;
use lattice_core::snapshot::{flatten_tree, text_contents};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

struct ServeState {
    root: PathBuf,
    embedder: Mutex<Option<lattice_core::search::FastEmbedder>>,
    token: String,
}

/// True when `Host` names this machine: a browser page on another origin can
/// reach a loopback port, but not while claiming a loopback host, so this
/// closes the DNS-rebinding path into the human view. `0.0.0.0` is excluded:
/// it is not a name any legitimate loopback client sends, but it is reachable
/// as a rebinding target on some stacks.
fn host_is_local(host: &str) -> bool {
    let host = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
    let host = host.trim_start_matches('[').trim_end_matches(']');
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// Name of the session cookie the launch token is exchanged for (SEC-7).
const SESSION_COOKIE: &str = "lat_token";

/// The `token=` value in the query string, if present.
fn query_token(request: &axum::http::Request<axum::body::Body>) -> Option<String> {
    request
        .uri()
        .query()
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "token")
        .map(|(_, value)| value.to_string())
}

/// The `lat_token` value in the `Cookie` header, if present.
fn cookie_token(request: &axum::http::Request<axum::body::Body>) -> Option<String> {
    request
        .headers()
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == SESSION_COOKIE)
        .map(|(_, value)| value.to_string())
}

/// Extract the presented token from `Authorization: Bearer`, the session
/// cookie, or `?token=` — in that order.
fn presented_token(request: &axum::http::Request<axum::body::Body>) -> String {
    if let Some(value) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        return value.trim().to_string();
    }
    cookie_token(request)
        .or_else(|| query_token(request))
        .unwrap_or_default()
}

/// The request path with the `token=` pair dropped from the query.
fn path_without_token(request: &axum::http::Request<axum::body::Body>) -> String {
    let kept: Vec<&str> = request
        .uri()
        .query()
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("token="))
        .collect();
    if kept.is_empty() {
        request.uri().path().to_string()
    } else {
        format!("{}?{}", request.uri().path(), kept.join("&"))
    }
}


/// Reject cross-origin hosts everywhere, and untokened callers on `/api`.
async fn guard(
    State(state): State<AppState>,
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !host_is_local(&host) {
        return (StatusCode::FORBIDDEN, "host not allowed\n").into_response();
    }
    // Exchange a valid launch token for an HttpOnly cookie and redirect to the
    // clean URL (SEC-7). After this one hop the token is no longer in the
    // address bar, so it cannot reach browser history, and `HttpOnly` keeps it
    // out of reach of any script on the page. `/api` still accepts `?token=`
    // so shell clients keep working; only the human view is redirected.
    let is_page = !request.uri().path().starts_with("/api") && request.method() == Method::GET;
    if is_page {
        if let Some(presented) = query_token(&request) {
            if lattice_core::authtoken::matches(&state.token, &presented) {
                return (
                    StatusCode::SEE_OTHER,
                    [
                        (header::LOCATION, path_without_token(&request)),
                        (
                            header::SET_COOKIE,
                            format!(
                                "{SESSION_COOKIE}={presented}; Path=/; HttpOnly; SameSite=Strict"
                            ),
                        ),
                    ],
                )
                    .into_response();
            }
        }
    }
    if request.uri().path().starts_with("/api")
        && !lattice_core::authtoken::matches(&state.token, &presented_token(&request))
    {
        return (
            StatusCode::UNAUTHORIZED,
            "unauthorized: pass the token from .lat/token as ?token= or a bearer header\n",
        )
            .into_response();
    }
    // The token may arrive as `?token=`, so any outbound link on the page
    // would otherwise leak it through the Referer header (SEC-7).
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    response
}

type AppState = std::sync::Arc<ServeState>;

struct AppError(anyhow::Error);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // The chain names repository paths and internal state; it belongs in
        // the operator's log, not in a response any page on this machine can
        // read back (SEC-11).
        eprintln!("lat serve: request failed: {:#}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, "internal error\n").into_response()
    }
}

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

type ApiResult = std::result::Result<Json<Value>, AppError>;

fn repo(state: &AppState) -> Result<Repo> {
    Repo::open(&state.root)
}

fn full_id(repo: &Repo, prefix: &str) -> Result<Hash> {
    let matches: Vec<Hash> =
        repo.log_ids()?.into_iter().filter(|h| h.0.starts_with(prefix)).collect();
    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Hash::parse(prefix),
    }
}

fn evidence_summary(evidence: &[lattice_core::change::VerificationResult]) -> Value {
    json!({
        "green": evidence.iter().filter(|e| e.passed && !e.advisory).count(),
        "red": evidence.iter().filter(|e| !e.passed && !e.advisory).count(),
        "advisory": evidence.iter().filter(|e| e.advisory).count(),
    })
}

async fn changes(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    let evidence_index = lattice_core::events::load_evidence_index(&repo)?;
    let mut out = Vec::new();
    for id in repo.log_ids()?.into_iter().rev() {
        let change = repo.get_change(&id)?;
        let mut evidence = change.evidence.clone();
        if let Some(extra) = evidence_index.get(&id.0) {
            evidence.extend(extra.clone());
        }
        out.push(json!({
            "id": id.0,
            "goal": change.intent.goal,
            "author": change.provenance.author,
            "when_unix": change.provenance.when_unix,
            "runtime": change.provenance.runtime,
            "confidence": change.confidence,
            "retracts": change.intent.retracts.as_ref().map(|h| h.0.clone()),
            "resolves": change.intent.resolves.as_ref().map(|h| h.0.clone()),
            "ops": change.operations.len(),
            "evidence": evidence_summary(&evidence),
        }));
    }
    Ok(Json(json!(out)))
}

async fn change_detail(State(state): State<AppState>, AxPath(id): AxPath<String>) -> ApiResult {
    let repo = repo(&state)?;
    let id = full_id(&repo, &id)?;
    let change = repo.get_change(&id)?;
    let extra = lattice_core::events::load_evidence_index(&repo)?
        .get(&id.0)
        .cloned()
        .unwrap_or_default();
    Ok(Json(json!({
        "id": id.0,
        "change": change,
        "post_land_evidence": extra,
    })))
}

async fn proposals(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    let mut out = Vec::new();
    for entry in lattice_core::proposal::list(&repo)? {
        let proposal = lattice_core::proposal::get(&repo, &entry.id)?;
        out.push(json!({
            "id": entry.id.0,
            "status": entry.status,
            "landed_as": entry.landed_as.as_ref().map(|h| h.0.clone()),
            "notes": entry.notes,
            "goal": proposal.intent.goal,
            "claims": proposal.intent.claims,
            "author": proposal.provenance.author,
            "created_unix": proposal.created_unix,
        }));
    }
    Ok(Json(json!(out)))
}

async fn proposal_detail(State(state): State<AppState>, AxPath(id): AxPath<String>) -> ApiResult {
    let repo = repo(&state)?;
    let entry = lattice_core::proposal::list(&repo)?
        .into_iter()
        .find(|e| e.id.0.starts_with(&id))
        .ok_or_else(|| anyhow::anyhow!("no proposal {id}"))?;
    let proposal = lattice_core::proposal::get(&repo, &entry.id)?;
    let base_files = flatten_tree(&repo.store, &repo.get_change(&proposal.base)?.tree)?;
    let new_files = flatten_tree(&repo.store, &proposal.tree)?;
    let base_texts = text_contents(&repo.store, &base_files)?;
    let new_texts = text_contents(&repo.store, &new_files)?;
    let diff = render_unified_diff(&base_texts, &new_texts);
    let changed = lattice_core::policy::changed_paths(&base_files, &new_files);
    // Typed-op summary: structural diff against the base identity frame.
    let mut extracted = std::collections::BTreeMap::new();
    for (path, text) in &base_texts {
        let name = path.rsplit('/').next().unwrap_or(path);
        extracted.insert(path.clone(), lattice_core::symbols::extract_decls(name, text));
    }
    let mut table = lattice_core::symbols::SymbolTable::default();
    table.reconcile(&extracted);
    let ops: Vec<Value> = lattice_core::snapshot::diff_to_ops(&base_texts, &new_texts, &mut table)
        .iter()
        .map(|op| {
            json!({
                "kind": op_kind(op),
                "text": lattice_core::repo::describe_op(op),
            })
        })
        .collect();
    // Per-file base/new texts feeding the client-side side-by-side renderer.
    let files: Vec<Value> = changed
        .iter()
        .map(|p| {
            json!({
                "path": p,
                "base": base_texts.get(p),
                "new": new_texts.get(p),
            })
        })
        .collect();
    Ok(Json(json!({
        "id": entry.id.0,
        "status": entry.status,
        "landed_as": entry.landed_as.as_ref().map(|h| h.0.clone()),
        "notes": entry.notes,
        "proposal": proposal,
        "changed_paths": changed,
        "diff": diff,
        "ops": ops,
        "files": files,
    })))
}

/// Stable kind tag for a typed op, used as a badge class in the UI.
fn op_kind(op: &lattice_core::algebra::Op) -> &'static str {
    use lattice_core::algebra::Op;
    match op {
        Op::AddDecl { .. } => "add",
        Op::DeleteDecl { .. } => "delete",
        Op::ModifyBody { .. } => "modify",
        Op::Rename { .. } => "rename",
        Op::Move { .. } => "move",
        Op::EditText { .. } => "text",
    }
}

async fn proposal_land(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let repo = repo(&state)?;
    let entry = lattice_core::proposal::list(&repo)?
        .into_iter()
        .find(|e| e.id.0.starts_with(&id))
        .ok_or_else(|| anyhow::anyhow!("no proposal {id}"))?;
    let override_review = body.get("override_review").and_then(Value::as_bool).unwrap_or(false);
    let outcome = lattice_core::proposal::land_proposal(&repo, &entry.id, override_review)?;
    Ok(Json(json!({ "outcome": format!("{outcome:?}") })))
}

async fn proposal_reject(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let repo = repo(&state)?;
    let entry = lattice_core::proposal::list(&repo)?
        .into_iter()
        .find(|e| e.id.0.starts_with(&id))
        .ok_or_else(|| anyhow::anyhow!("no proposal {id}"))?;
    let reason = body.get("reason").and_then(Value::as_str).unwrap_or("rejected via web UI");
    lattice_core::proposal::reject(&repo, &entry.id, reason)?;
    Ok(Json(json!({ "status": "rejected" })))
}

async fn divergences(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    let mut out = Vec::new();
    for entry in lattice_core::merge_stack::list_divergences(&repo)? {
        let div = lattice_core::merge_stack::get_divergence(&repo, &entry.id)?;
        out.push(json!({
            "id": entry.id.0,
            "status": entry.status,
            "resolved_by": entry.resolved_by.as_ref().map(|h| h.0.clone()),
            "ours_goals": div.ours_goals,
            "theirs_goal": div.theirs_goal,
            "conflicts": div.conflicts.len(),
            "hidden": div.hidden,
            "checks": div.checks,
            "created_unix": div.created_unix,
        }));
    }
    Ok(Json(json!(out)))
}

async fn divergence_detail(State(state): State<AppState>, AxPath(id): AxPath<String>) -> ApiResult {
    let repo = repo(&state)?;
    let entry = lattice_core::merge_stack::list_divergences(&repo)?
        .into_iter()
        .find(|e| e.id.0.starts_with(&id))
        .ok_or_else(|| anyhow::anyhow!("no divergence {id}"))?;
    let div = lattice_core::merge_stack::get_divergence(&repo, &entry.id)?;
    Ok(Json(json!({
        "id": entry.id.0,
        "status": entry.status,
        "resolved_by": entry.resolved_by.as_ref().map(|h| h.0.clone()),
        "divergence": div,
    })))
}

async fn divergence_resolve(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let repo = repo(&state)?;
    let entry = lattice_core::merge_stack::list_divergences(&repo)?
        .into_iter()
        .find(|e| e.id.0.starts_with(&id))
        .ok_or_else(|| anyhow::anyhow!("no divergence {id}"))?;
    let goal = body
        .get("goal")
        .and_then(Value::as_str)
        .unwrap_or("resolve divergence via web UI")
        .to_string();
    let files: HashMap<String, String> = body
        .get("files")
        .cloned()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    let dir = lattice_core::merge_stack::open_resolution(&repo, &entry.id)?;
    for (path, text) in files {
        let target = dir.join(&path);
        std::fs::create_dir_all(target.parent().unwrap_or(&dir))?;
        std::fs::write(target, text)?;
    }
    let outcome = lattice_core::merge_stack::finish_resolution(&repo, &entry.id, goal)?;
    let outcome = match outcome {
        lattice_core::merge_stack::LandOutcome::Landed(h) => format!("landed as {h}"),
        lattice_core::merge_stack::LandOutcome::Diverged(h) => format!("still diverged: {h}"),
        lattice_core::merge_stack::LandOutcome::GateFailed(ev) => {
            let reds: Vec<&str> = ev
                .iter()
                .filter(|e| !e.passed && !e.advisory)
                .map(|e| e.verifier.as_str())
                .collect();
            format!("gate red: {reds:?}")
        }
    };
    Ok(Json(json!({ "outcome": outcome })))
}

async fn knowledge(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let repo = repo(&state)?;
    let as_of = params.get("as_of").map(|p| full_id(&repo, p)).transpose()?;
    let k = lattice_core::knowledge::knowledge_at(&repo, as_of.as_ref())?;
    let facts = lattice_core::knowledge::query(
        &k,
        params.get("tag").map(String::as_str),
        params.get("path").map(String::as_str),
        params.get("find").map(String::as_str),
        params.contains_key("retracted"),
    );
    Ok(Json(serde_json::to_value(facts)?))
}

async fn search(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let repo = repo(&state)?;
    let q = params.get("q").cloned().unwrap_or_default();
    let k: usize = params.get("k").and_then(|s| s.parse().ok()).unwrap_or(10);
    let mut guard = state.embedder.lock().unwrap();
    if guard.is_none() {
        *guard = Some(lattice_core::search::FastEmbedder::new(&repo)?);
    }
    let hits = lattice_core::search::search(&repo, guard.as_mut().unwrap(), &q, k)?;
    Ok(Json(serde_json::to_value(hits)?))
}

async fn advisory(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    Ok(Json(json!({
        "trends": lattice_core::advisory::trends(&repo)?,
        "worsening": lattice_core::advisory::worsening(&repo)?,
    })))
}

async fn trust(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    Ok(Json(serde_json::to_value(lattice_core::trust::track_records(&repo)?)?))
}

async fn policy(State(state): State<AppState>) -> ApiResult {
    let repo = repo(&state)?;
    Ok(Json(serde_json::to_value(lattice_core::policy::effective_policy(&repo)?)?))
}

/// Raw stored CST for one file at one change — the WASM diff renderer's feed.
async fn cst(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let repo = repo(&state)?;
    let change = params.get("change").ok_or_else(|| anyhow::anyhow!("missing ?change="))?;
    let path = params.get("path").ok_or_else(|| anyhow::anyhow!("missing ?path="))?;
    let id = full_id(&repo, change)?;
    let files = flatten_tree(&repo.store, &repo.get_change(&id)?.tree)?;
    match files.get(path) {
        None => Ok(Json(json!({ "type": "absent" }))),
        Some((kind, hash)) => {
            Ok(Json(lattice_core::cst::export_json(&repo.store, *kind, hash)?))
        }
    }
}

async fn asset(AxPath(name): AxPath<String>) -> Response {
    serve_asset(&name)
}

async fn index() -> Response {
    serve_asset("index.html")
}

fn serve_asset(name: &str) -> Response {
    let (bytes, mime): (&[u8], &str) = match name {
        "index.html" => (include_bytes!("../assets/index.html"), "text/html; charset=utf-8"),
        "app.js" => (include_bytes!("../assets/app.js"), "text/javascript"),
        "style.css" => (include_bytes!("../assets/style.css"), "text/css"),
        "lattice_diff.js" => {
            (include_bytes!("../assets/wasm/lattice_diff.js"), "text/javascript")
        }
        "lattice_diff_bg.wasm" => {
            (include_bytes!("../assets/wasm/lattice_diff_bg.wasm"), "application/wasm")
        }
        _ => return (StatusCode::NOT_FOUND, "not found").into_response(),
    };
    ([(header::CONTENT_TYPE, mime)], bytes).into_response()
}

/// Run the human-view server on localhost.
pub fn run(root: PathBuf, port: u16) -> Result<()> {
    let token = lattice_core::authtoken::load_or_create(&root.join(".lat"))?;
    let state: AppState = std::sync::Arc::new(ServeState {
        root,
        embedder: Mutex::new(None),
        token: token.clone(),
    });
    let app = Router::new()
        .route("/", get(index))
        .route("/{name}", get(asset))
        .route("/api/changes", get(changes))
        .route("/api/change/{id}", get(change_detail))
        .route("/api/proposals", get(proposals))
        .route("/api/proposal/{id}", get(proposal_detail))
        .route("/api/proposal/{id}/land", post(proposal_land))
        .route("/api/proposal/{id}/reject", post(proposal_reject))
        .route("/api/divergences", get(divergences))
        .route("/api/divergence/{id}", get(divergence_detail))
        .route("/api/divergence/{id}/resolve", post(divergence_resolve))
        .route("/api/knowledge", get(knowledge))
        .route("/api/search", get(search))
        .route("/api/advisory", get(advisory))
        .route("/api/trust", get(trust))
        .route("/api/policy", get(policy))
        .route("/api/cst", get(cst))
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state);
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        println!("lat serve: http://{}/?token={token}", listener.local_addr()?);
        axum::serve(listener, app).await?;
        Ok(())
    })
}
