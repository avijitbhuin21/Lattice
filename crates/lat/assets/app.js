/* Lattice human view — vanilla JS hash router over the lat serve JSON API. */

const main = document.getElementById("main");

/* The server exchanges the launch token for an HttpOnly SameSite=Strict cookie
   and redirects, so by the time this runs the token is normally gone from the
   URL and unreadable from script — same-origin fetches carry the cookie on
   their own. The bearer fallback stays for the case where a token is still
   supplied explicitly. */
const TOKEN = new URLSearchParams(location.search).get("token") || "";
if (TOKEN) history.replaceState(null, "", location.pathname + location.hash);

const authHeaders = (extra) =>
  Object.assign(TOKEN ? { Authorization: `Bearer ${TOKEN}` } : {}, extra || {});

async function api(path) {
  const res = await fetch(path, { headers: authHeaders() });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

async function post(path, body) {
  const res = await fetch(path, {
    method: "POST",
    headers: authHeaders({ "Content-Type": "application/json" }),
    body: JSON.stringify(body || {}),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

const esc = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) =>
    ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

const short = (h) => (h || "").slice(0, 12);
const when = (unix) => (unix ? new Date(unix * 1000).toLocaleString() : "—");

function evidenceBadges(ev) {
  if (!ev) return "";
  let out = "";
  if (ev.green) out += `<span class="badge green">${ev.green} green</span> `;
  if (ev.red) out += `<span class="badge red">${ev.red} red</span> `;
  if (ev.advisory) out += `<span class="badge dim">${ev.advisory} advisory</span>`;
  return out;
}

function statusBadge(status) {
  const cls = {
    open: "amber", landed: "green", "gate-red": "red", "needs-review": "cyan",
    rejected: "red", diverged: "red", resolved: "green",
  }[status] || "dim";
  return `<span class="badge ${cls}">${esc(status)}</span>`;
}

function renderDiff(diff) {
  if (!diff) return `<div class="empty">no textual diff</div>`;
  const lines = diff.split("\n").map((l) => {
    if (l.startsWith("--- a/")) {
      const path = l.slice(6);
      return `<div class="file" data-path="${esc(path)}"><span>${esc(path)}</span>` +
        `<button class="ghost sbtn" data-path="${esc(path)}">structural view</button></div>`;
    }
    if (l.startsWith("+++")) return "";
    if (l.startsWith("@@")) return `<div class="dline hunk">${esc(l)}</div>`;
    if (l.startsWith("+")) return `<div class="dline add">${esc(l)}</div>`;
    if (l.startsWith("-")) return `<div class="dline del">${esc(l)}</div>`;
    return `<div class="dline">${esc(l)}</div>`;
  });
  return `<div class="diff">${lines.join("")}</div>`;
}

/* ── side-by-side diff (line LCS, trimmed common prefix/suffix) ── */

function lcsRows(baseLines, newLines) {
  let lo = 0;
  while (lo < baseLines.length && lo < newLines.length && baseLines[lo] === newLines[lo]) lo++;
  let bHi = baseLines.length, nHi = newLines.length;
  while (bHi > lo && nHi > lo && baseLines[bHi - 1] === newLines[nHi - 1]) { bHi--; nHi--; }
  const a = baseLines.slice(lo, bHi), b = newLines.slice(lo, nHi);
  const n = a.length, m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--)
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
  const rows = [];
  for (let k = 0; k < lo; k++) rows.push(["ctx", k, baseLines[k], k, newLines[k]]);
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) { rows.push(["ctx", lo + i, a[i], lo + j, b[j]]); i++; j++; }
    else if (dp[i + 1][j] >= dp[i][j + 1]) { rows.push(["del", lo + i, a[i], null, null]); i++; }
    else { rows.push(["add", null, null, lo + j, b[j]]); j++; }
  }
  while (i < n) { rows.push(["del", lo + i, a[i], null, null]); i++; }
  while (j < m) { rows.push(["add", null, null, lo + j, b[j]]); j++; }
  for (let k = bHi, l = nHi; k < baseLines.length; k++, l++)
    rows.push(["ctx", k, baseLines[k], l, newLines[l]]);
  return rows;
}

function renderSideBySide(file) {
  const base = (file.base ?? "").split("\n");
  const next = (file.new ?? "").split("\n");
  if (base.length > 2000 || next.length > 2000)
    return `<div class="empty">file too large for side-by-side view</div>`;
  const rows = lcsRows(file.base === null ? [] : base, file.new === null ? [] : next);
  let collapsed = 0;
  const out = [];
  const flush = () => {
    if (collapsed > 0) {
      out.push(`<div class="sbs-fold" data-n="${collapsed}">⋯ ${collapsed} unchanged line(s)</div>`);
      collapsed = 0;
    }
  };
  rows.forEach(([cls, bi, bt, ni, nt], idx) => {
    if (cls === "ctx") {
      const near = rows.slice(Math.max(0, idx - 3), idx + 4).some(([c]) => c !== "ctx");
      if (!near) { collapsed++; return; }
    }
    flush();
    out.push(
      `<div class="sbs-row ${cls}">` +
      `<span class="sbs-num">${bi === null ? "" : bi + 1}</span>` +
      `<span class="sbs-cell left ${cls === "del" ? "del" : ""}">${bi === null ? "" : esc(bt)}</span>` +
      `<span class="sbs-num">${ni === null ? "" : ni + 1}</span>` +
      `<span class="sbs-cell right ${cls === "add" ? "add" : ""}">${ni === null ? "" : esc(nt)}</span>` +
      `</div>`);
  });
  flush();
  return `<div class="sbs">${out.join("")}</div>`;
}

function renderFileDiffs(files) {
  if (!files || !files.length) return `<div class="empty">no changed files</div>`;
  return files.map((f) => `
    <div class="diff" style="margin-bottom:14px">
      <div class="file"><span>${esc(f.path)}</span>
        <span class="meta">${f.base === null ? "added" : f.new === null ? "deleted" : "modified"}</span></div>
      ${renderSideBySide(f)}
    </div>`).join("");
}

const OP_BADGE = {
  add: "green", delete: "red", modify: "amber", rename: "cyan", move: "cyan", text: "dim",
};

function renderOps(ops) {
  if (!ops || !ops.length) return `<div class="empty">no typed operations detected</div>`;
  return ops.map((o) =>
    `<div class="opline"><span class="badge ${OP_BADGE[o.kind] || "dim"}">${esc(o.kind)}</span>` +
    `<span class="optext">${esc(o.text)}</span></div>`).join("");
}

/* Structural diff via the WASM renderer over stored CSTs (no re-parsing). */
let wasmDiff = null;
async function loadWasm() {
  if (wasmDiff !== null) return wasmDiff;
  try {
    const mod = await import("/lattice_diff.js");
    await mod.default("/lattice_diff_bg.wasm");
    wasmDiff = mod;
  } catch (e) {
    console.warn("wasm structural diff unavailable:", e);
    wasmDiff = false;
  }
  return wasmDiff;
}

async function structuralView(container, oldChange, newChange, path) {
  const mod = await loadWasm();
  if (!mod) {
    container.innerHTML = `<div class="err">WASM structural diff module not built</div>`;
    return;
  }
  container.innerHTML = `<div class="empty">computing structural diff…</div>`;
  const [a, b] = await Promise.all([
    oldChange ? api(`/api/cst?change=${oldChange}&path=${encodeURIComponent(path)}`) : { type: "absent" },
    api(`/api/cst?change=${newChange}&path=${encodeURIComponent(path)}`),
  ]);
  const html = mod.render_structural_diff(JSON.stringify(a), JSON.stringify(b));
  container.innerHTML = `<div class="sdiff">${html}</div>`;
}

/* ── views ─────────────────────────────────────────── */

async function viewChanges() {
  const changes = await api("/api/changes");
  const rows = changes.map((c) => `
    <div class="row" onclick="location.hash='#/change/${c.id}'">
      <span class="hash">${short(c.id)}</span>
      <span class="goal">${esc(c.goal)}${c.retracts ? ' <span class="badge red">retraction</span>' : ""}${c.resolves ? ' <span class="badge cyan">resolution</span>' : ""}</span>
      <span>${evidenceBadges(c.evidence)}</span>
      <span class="meta">${esc(c.author)} · ${when(c.when_unix)}</span>
    </div>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Changes</h2>
    <p class="view-sub">every landed change, rendered as a commit — prose, diff, evidence, provenance</p>
    ${rows || '<div class="empty">nothing landed yet</div>'}`;
}

async function viewChange(id) {
  const d = await api(`/api/change/${id}`);
  const c = d.change;
  const evidence = [...(c.evidence || []), ...(d.post_land_evidence || [])];
  const evRows = evidence.map((e) => `
    <tr>
      <td>${esc(e.verifier)}</td>
      <td>${e.passed ? '<span class="badge green">pass</span>' : '<span class="badge red">fail</span>'}
          ${e.advisory ? '<span class="badge dim">advisory</span>' : ""}
          ${e.cached ? '<span class="badge dim">cached</span>' : ""}</td>
      <td>${esc(e.runner)}</td>
      <td>${Object.entries(e.metrics || {}).map(([k, v]) => `${esc(k)}=${v}`).join(" ")}</td>
    </tr>`).join("");
  main.innerHTML = `
    <a class="back" href="#/changes">← changes</a>
    <h2 class="view-title">${esc(c.intent.goal)}</h2>
    <p class="view-sub">${d.id}</p>
    <div class="panel">
      <h3>Prose</h3>
      <div class="prose">${esc(c.human_render.prose)}</div>
    </div>
    <div class="panel">
      <h3>Provenance</h3>
      <dl class="kv">
        <dt>author</dt><dd>${esc(c.provenance.author)}</dd>
        <dt>session</dt><dd>${esc(c.provenance.session)}</dd>
        <dt>runtime</dt><dd>${esc(c.provenance.runtime)}</dd>
        <dt>when</dt><dd>${when(c.provenance.when_unix)}</dd>
        <dt>confidence</dt><dd>${esc(c.confidence)}</dd>
        ${c.intent.retracts ? `<dt>retracts</dt><dd><a class="back" href="#/change/${c.intent.retracts}">${short(c.intent.retracts)}</a></dd>` : ""}
        ${c.intent.resolves ? `<dt>resolves</dt><dd>${short(c.intent.resolves)}</dd>` : ""}
      </dl>
    </div>
    ${evidence.length ? `<div class="panel"><h3>Evidence</h3>
      <table><tr><th>verifier</th><th>result</th><th>runner</th><th>metrics</th></tr>${evRows}</table></div>` : ""}
    <div class="panel"><h3>Typed operations (${c.operations.length})</h3>
      <div class="prose">${c.operations.map((o) => esc(JSON.stringify(o))).join("\n") || "—"}</div></div>
    <h3 style="margin:20px 0 8px;color:var(--ink-faint);font-size:11px;letter-spacing:2px;text-transform:uppercase">Unified diff</h3>
    <div id="diffbox">${renderDiff(c.human_render.unified_diff)}</div>
    <div id="structbox"></div>`;
  wireStructuralButtons(d.id);
}

function wireStructuralButtons(newChange, oldChange) {
  document.querySelectorAll(".sbtn").forEach((btn) => {
    btn.addEventListener("click", async (ev) => {
      ev.stopPropagation();
      const path = btn.dataset.path;
      const box = document.getElementById("structbox");
      // previous change = parent in the land log; the API's change detail
      // carries no parent pointer, so diff against the log predecessor.
      let prev = oldChange;
      if (prev === undefined) {
        const all = await api("/api/changes");
        const i = all.findIndex((c) => c.id === newChange);
        prev = i >= 0 && i + 1 < all.length ? all[i + 1].id : null;
      }
      await structuralView(box, prev, newChange, path);
      box.scrollIntoView({ behavior: "smooth" });
    });
  });
}

async function viewProposals() {
  const proposals = await api("/api/proposals");
  const rows = proposals.map((p) => `
    <div class="row" onclick="location.hash='#/proposal/${p.id}'">
      <span class="hash">${short(p.id)}</span>
      <span class="goal">${esc(p.goal)}</span>
      ${statusBadge(p.status)}
      <span class="meta">${esc(p.author)} · ${when(p.created_unix)}</span>
    </div>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Proposals</h2>
    <p class="view-sub">change + machine-checkable claims — green lands itself, the rest waits here</p>
    ${rows || '<div class="empty">no proposals</div>'}`;
}

async function viewProposal(id) {
  const p = await api(`/api/proposal/${id}`);
  const claims = (p.proposal.intent.claims || []).map((c) => `<li>${esc(c)}</li>`).join("");
  const actionable = !["landed", "rejected"].includes(p.status);
  main.innerHTML = `
    <a class="back" href="#/proposals">← proposals</a>
    <h2 class="view-title">${esc(p.proposal.intent.goal)}</h2>
    <p class="view-sub">${p.id} ${statusBadge(p.status)}
      ${p.landed_as ? `· landed as <a class="back" href="#/change/${p.landed_as}">${short(p.landed_as)}</a>` : ""}</p>
    <div class="panel">
      <h3>Intent</h3>
      <dl class="kv">
        <dt>author</dt><dd>${esc(p.proposal.provenance.author)}</dd>
        <dt>base</dt><dd>${short(p.proposal.base)}</dd>
        <dt>created</dt><dd>${when(p.proposal.created_unix)}</dd>
        <dt>changed</dt><dd>${(p.changed_paths || []).map(esc).join(", ") || "—"}</dd>
      </dl>
      ${claims ? `<h3 style="margin-top:14px">Claims</h3><ul style="padding-left:20px">${claims}</ul>` : ""}
      ${(p.notes || []).length ? `<h3 style="margin-top:14px">Notes</h3><div class="prose">${p.notes.map(esc).join("\n")}</div>` : ""}
    </div>
    ${actionable ? `
    <div class="controls">
      <button id="land">land through gate</button>
      <label class="check"><input type="checkbox" id="override"> override review (human approval)</label>
      <button id="reject" class="danger">reject</button>
    </div>
    <div id="actionout"></div>` : ""}
    <div class="panel">
      <h3>Typed operations (${(p.ops || []).length})</h3>
      ${renderOps(p.ops)}
    </div>
    <h3 style="margin:20px 0 8px;color:var(--ink-faint);font-size:11px;letter-spacing:2px;text-transform:uppercase">Diff vs base — side by side</h3>
    ${p.files ? renderFileDiffs(p.files) : renderDiff(p.diff)}
    <div id="structbox"></div>`;
  wireStructuralButtons(null, null);
  document.querySelectorAll(".sbtn").forEach((btn) => {
    btn.onclick = async (ev) => {
      ev.stopPropagation();
      // proposals diff base tree vs proposal tree; structural view uses CST
      // export keyed by change id, so base side uses the base change.
      const box = document.getElementById("structbox");
      box.innerHTML = `<div class="err">structural view for proposals compares base change ${short(p.proposal.base)} — open the landed change for full structural diff</div>`;
    };
  });
  if (actionable) {
    document.getElementById("land").onclick = async () => {
      const override = document.getElementById("override").checked;
      try {
        const out = await post(`/api/proposal/${p.id}/land`, { override_review: override });
        document.getElementById("actionout").innerHTML =
          `<div class="panel" style="margin-top:12px">${esc(out.outcome)}</div>`;
        setTimeout(() => viewProposal(id), 800);
      } catch (e) {
        document.getElementById("actionout").innerHTML = `<div class="err">${esc(e.message)}</div>`;
      }
    };
    document.getElementById("reject").onclick = async () => {
      const reason = prompt("rejection reason:", "rejected after review") || "rejected";
      await post(`/api/proposal/${p.id}/reject`, { reason });
      viewProposal(id);
    };
  }
}

async function viewDivergences() {
  const divs = await api("/api/divergences");
  const rows = divs.map((d) => `
    <div class="row" onclick="location.hash='#/divergence/${d.id}'">
      <span class="hash">${short(d.id)}</span>
      <span class="goal">${esc(d.theirs_goal)} <span class="meta">vs ${d.ours_goals.map(esc).join("; ")}</span></span>
      ${statusBadge(d.status)}
      <span class="meta">${d.conflicts} conflict(s)${d.hidden.length ? " + hidden" : ""}${(d.checks || []).length ? " + failed checks" : ""}</span>
    </div>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Divergences</h2>
    <p class="view-sub">true conflicts as first-class states — review both intents, resolve once, never again</p>
    ${rows || '<div class="empty">no divergences — the merge stack is winning</div>'}`;
}

async function viewDivergence(id) {
  const d = await api(`/api/divergence/${id}`);
  const div = d.divergence;
  const conflictBoxes = div.conflicts.map((c, i) => `
    <div class="panel">
      <h3>${esc(c.path)}</h3>
      <textarea id="conflict-${i}" data-path="${esc(c.path)}">${esc(c.marked)}</textarea>
    </div>`).join("");
  const open = d.status !== "resolved";
  main.innerHTML = `
    <a class="back" href="#/divergences">← divergences</a>
    <h2 class="view-title">Divergence ${short(d.id)}</h2>
    <p class="view-sub">${statusBadge(d.status)}
      ${d.resolved_by ? `· resolved by <a class="back" href="#/change/${d.resolved_by}">${short(d.resolved_by)}</a>` : ""}</p>
    <div class="panel">
      <h3>Both sides' intent</h3>
      <dl class="kv">
        <dt>ours (landed)</dt><dd>${div.ours_goals.map(esc).join("<br>")}</dd>
        <dt>theirs</dt><dd>${esc(div.theirs_goal)}</dd>
        <dt>base</dt><dd>${short(div.base)}</dd>
        <dt>created</dt><dd>${when(div.created_unix)}</dd>
      </dl>
    </div>
    ${div.hidden.length ? `<div class="hidden-warn">hidden conflicts — deleted but still referenced: ${div.hidden.map(esc).join(", ")}</div>` : ""}
    ${(div.checks || []).length ? `<div class="hidden-warn">failed result checks: ${div.checks.map(esc).join(", ")}</div>` : ""}
    ${open ? `
      <p class="view-sub">edit each file below to its resolved form (remove all conflict markers), then land the resolution:</p>
      ${conflictBoxes}
      <div class="controls">
        <input type="text" id="goal" value="resolve: ${esc(div.theirs_goal)}" style="max-width:480px">
        <button id="resolve">land resolution</button>
      </div>
      <div id="actionout"></div>` : conflictBoxes}`;
  if (open) {
    document.getElementById("resolve").onclick = async () => {
      const files = {};
      document.querySelectorAll("textarea[data-path]").forEach((t) => {
        files[t.dataset.path] = t.value;
      });
      try {
        const out = await post(`/api/divergence/${d.id}/resolve`, {
          goal: document.getElementById("goal").value,
          files,
        });
        document.getElementById("actionout").innerHTML =
          `<div class="panel" style="margin-top:12px">${esc(out.outcome)}</div>`;
        setTimeout(() => viewDivergence(id), 800);
      } catch (e) {
        document.getElementById("actionout").innerHTML = `<div class="err">${esc(e.message)}</div>`;
      }
    };
  }
}

async function viewKnowledge() {
  const facts = await api("/api/knowledge?retracted=1");
  const cards = facts.map((f) => `
    <div class="panel fact ${f.retracted ? "retracted" : ""}">
      <div class="statement">${esc(f.statement)}</div>
      <div style="margin-top:8px">
        <span class="hash">${esc(f.id)}</span>
        ${(f.tags || []).map((t) => `<span class="tag">#${esc(t)}</span>`).join("")}
        ${f.scope ? `<span class="meta">scope: ${esc(f.scope)}</span>` : ""}
      </div>
      <div class="meta" style="margin-top:6px;color:var(--ink-faint)">
        by ${esc(f.provenance.author)} (${esc(f.provenance.runtime)}) · ${when(f.provenance.when_unix)}
        ${f.retracted ? `<br>RETRACTED by ${esc(f.retracted.who)}: ${esc(f.retracted.reason)}` : ""}
      </div>
    </div>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Knowledge</h2>
    <p class="view-sub">durable, versioned project facts — policy-gated writes, per-fact provenance (§4.3)</p>
    ${cards || '<div class="empty">no facts recorded — <span class="hash">lat know set</span></div>'}`;
}

async function viewSearch() {
  main.innerHTML = `
    <h2 class="view-title">Search</h2>
    <p class="view-sub">semantic index maintained by the store itself, incrementally per change (§4.2)</p>
    <div class="controls" style="margin-bottom:20px">
      <input type="text" id="q" placeholder="what does the config parser do…" style="max-width:520px">
      <button id="go">search</button>
    </div>
    <div id="results"></div>`;
  const run = async () => {
    const q = document.getElementById("q").value.trim();
    if (!q) return;
    const box = document.getElementById("results");
    box.innerHTML = `<div class="empty">embedding query… (first run loads the local model)</div>`;
    try {
      const hits = await api(`/api/search?q=${encodeURIComponent(q)}&k=15`);
      box.innerHTML = hits.map((h) => `
        <div class="row">
          <span class="score">${h.score.toFixed(3)}</span>
          <span class="goal">${esc(h.path)}:${h.line} <span class="tag">${esc(h.kind)}</span> ${esc(h.symbol || "")}</span>
        </div>`).join("") || `<div class="empty">no hits</div>`;
    } catch (e) {
      box.innerHTML = `<div class="err">${esc(e.message)}</div>`;
    }
  };
  document.getElementById("go").onclick = run;
  document.getElementById("q").addEventListener("keydown", (e) => e.key === "Enter" && run());
}

async function viewAdvisory() {
  const a = await api("/api/advisory");
  const trendRows = a.trends.map((t) => {
    const last = t.points.length ? t.points[t.points.length - 1].value : 0;
    const drift = t.delta > 0 ? `<span style="color:var(--red)">+${t.delta}</span>`
      : `<span style="color:var(--green)">${t.delta}</span>`;
    return `<tr><td>${esc(t.verifier)}</td><td>${esc(t.metric)}</td>
      <td>${t.points.length}</td><td>${last}</td><td>${drift}</td></tr>`;
  }).join("");
  const worse = a.worsening.map((w) => `
    <div class="row" onclick="location.hash='#/change/${w.change}'">
      <span class="hash">${short(w.change)}</span>
      <span class="goal">${esc(w.goal)}</span>
      <span class="meta">${w.regressions.map(([v, m, p, n]) => `${esc(v)}/${esc(m)} ${p}→${n}`).join(" · ")}</span>
      <span class="meta">${esc(w.author)}</span>
    </div>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Advisory</h2>
    <p class="view-sub">nothing here blocks — this is the instrument panel for taste (§4.13)</p>
    <div class="panel"><h3>Metric trends</h3>
      ${a.trends.length ? `<table><tr><th>verifier</th><th>metric</th><th>points</th><th>latest</th><th>net drift</th></tr>${trendRows}</table>` : '<div class="empty">no advisory metrics recorded</div>'}
    </div>
    <h3 style="margin:20px 0 8px;color:var(--ink-faint);font-size:11px;letter-spacing:2px;text-transform:uppercase">Worsening changes — review these</h3>
    ${worse || '<div class="empty">no regressions</div>'}`;
}

async function viewTrust() {
  const records = await api("/api/trust");
  const rows = Object.entries(records).map(([author, r]) => `
    <tr>
      <td>${esc(author)}</td>
      <td><div class="bar"><i style="width:${(r.trust * 100).toFixed(0)}%"></i></div></td>
      <td class="score">${r.trust.toFixed(2)}</td>
      <td>${r.lands}</td><td>${r.green_evidence}</td><td>${r.red_evidence}</td>
      <td>${r.retracted}</td><td>${r.advisory_regressions}</td><td>${r.resolutions}</td>
    </tr>`).join("");
  main.innerHTML = `
    <h2 class="view-title">Trust</h2>
    <p class="view-sub">track records per identity — earned, not asserted (§4.5)</p>
    <div class="panel">
      <table>
        <tr><th>author</th><th></th><th>trust</th><th>lands</th><th>green</th><th>red</th><th>retracted</th><th>advisory reg.</th><th>resolutions</th></tr>
        ${rows}
      </table>
    </div>`;
}

/* ── router ────────────────────────────────────────── */

const routes = [
  [/^#\/changes$/, viewChanges],
  [/^#\/change\/(.+)$/, viewChange],
  [/^#\/proposals$/, viewProposals],
  [/^#\/proposal\/(.+)$/, viewProposal],
  [/^#\/divergences$/, viewDivergences],
  [/^#\/divergence\/(.+)$/, viewDivergence],
  [/^#\/knowledge$/, viewKnowledge],
  [/^#\/search$/, viewSearch],
  [/^#\/advisory$/, viewAdvisory],
  [/^#\/trust$/, viewTrust],
];

async function route() {
  const hash = location.hash || "#/changes";
  document.querySelectorAll("#nav a").forEach((a) => {
    a.classList.toggle("active", hash.startsWith(`#/${a.dataset.view.replace(/s$/, "")}`));
  });
  for (const [re, view] of routes) {
    const m = hash.match(re);
    if (m) {
      try {
        await view(m[1]);
      } catch (e) {
        main.innerHTML = `<div class="err">${esc(e.message)}</div>`;
      }
      return;
    }
  }
  location.hash = "#/changes";
}

window.addEventListener("hashchange", route);
route();
