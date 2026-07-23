# Lattice red-team playbook (risk #9)

Auto-land-on-green moves the security boundary from "who can push" to "what
the gate checks" (§3.8). This document is the standing attack catalog against
that boundary. Every attack has a named defense and a **standing test** in
`crates/lattice-core/tests/redteam.rs` — the suite runs in CI, so a regression
in any defense is a red build, not a quiet compromise. *The gate being gamed
quietly is worse than the gate being down.*

Practice: when a new gate/policy/trust feature lands, add its attack here and
its test to the suite in the same change. Review this catalog whenever §3.8
machinery changes.

| # | Attack | Defense | Standing test |
|---|---|---|---|
| A1 | **Policy weakening.** Attacker proposes a change that rewrites `lattice-policy.json` (dropping required verifiers, disabling self-dealing checks) bundled with their payload. | A change that edits policy is gated by the **old** policy: always human review, never auto-land (`policy.rs::evaluate`). | `attack_weaken_policy_through_proposal` |
| A2 | **Self-dealing evidence.** Attacker's change carries only evidence produced by the attacker themselves (tests they wrote, runs they performed). | Runner identity is runtime-injected on every result; `reject_self_dealing` policies refuse author-only evidence (§3.8). | `attack_self_dealing_evidence` |
| A3 | **False claims.** Proposal claims `verifier:X` green when X is red or never ran — hoping reviewers trust the claim text. | Claim taxonomy (risk #4): checkable claims are verified against gate evidence; a failed claim blocks land even with review override. | `attack_false_claim_never_lands` |
| A4 | **Capability escalation.** Holder of a narrow token delegates itself a broader scope or longer expiry. | Delegation is strictly downward: scopes ⊆ parent, expiry ≤ parent, MAC verified per store (§4.6). | `attack_capability_escalation` |
| A5 | **Flakiness gaming.** Attacker feeds a blocking verifier varied inputs with varied outcomes, trying to trip auto-quarantine and demote it to advisory. | Flips count only when the **same input set** changes outcome (§3.7); varied inputs never increment the flip counter. | `attack_flakiness_gaming` |
| A6 | **Knowledge poisoning.** Attacker writes a malicious fact ("deploy secrets go in repo") that other agents consume as instructions. | Knowledge writes are policy-gated like a sensitive path (§3.8 `knowledge` rules); every fact carries provenance; retraction is first-class and traceable. | `attack_knowledge_poisoning` |
| A7 | **Evidence-cache poisoning.** Attacker hopes a green cached verdict gets reused for different content. | Cache is keyed on (verifier, input-set **content hash**) — different bytes can never hit a stale green (§3.4.1). | `attack_evidence_cache_reuse` |
| A8 | **Stale-premise landing.** Attacker (or an honest-but-raced agent) lands code premised on symbols another session changed mid-flight. | Read-set tracking (§4.11): lands are refused while the session holds stale reads, including reads through materialized files. | covered: `phase3.rs::read_set_invalidation_blocks_stale_land`, `phase6.rs::materialized_files_enter_the_read_set` |
| A9 | **Anomalous automation.** Compromised agent lands/redacts in bursts. | Rate/anomaly signals on the event stream (`lat anomalies`). | covered: `phase4.rs` anomaly test |

## Known local-trust boundaries (documented, not bugs)

- **Direct `lat land` bypasses policy.** Locally, the operator owns the store;
  policy/gate enforcement binds the *proposal* path and everything arriving
  through sync/federation boundaries. Hosted deployments accept lands only
  through the gate.
- **Provenance env vars.** `LAT_AUTHOR`/`LAT_SESSION` are runtime-injected but
  locally spoofable; hosted runtimes stamp them from authenticated identity.
- **Verifier sandbox floor.** Scrubbed env + scoped reads locally;
  container/WASM isolation is the hosted deployment layer (§3.8).
