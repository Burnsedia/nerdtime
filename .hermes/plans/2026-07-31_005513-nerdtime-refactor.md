# nerdtime.dev Refactor Plan — SeaORM + Command Pattern Edition (v2, review-informed)

> **For Hermes:** Use the `subagent-driven-development` skill to implement this plan phase-by-phase, with a fresh subagent per phase and two-stage review (spec compliance, then code quality) after each. Each phase is a separate branch + PR. **Plan only — no code changes until the user says go.**

**Goal:** (1) Restore green CI, (2) fix the verified data-loss and prod-config bugs first, (3) replace `rusqlite` with SeaORM, (4) introduce the Command pattern so CLI and MCP share one implementation, then (5) harden billing/auth, add tests, fix plugins/types/timezones, and sync docs.

**Architecture after this refactor:**

```
nerd (CLI)  ──┐
              ├──> nerdtime-commands (NEW: Command trait + one impl per operation)
nerdtime-mcp ─┘              │
                             └──> nerdtime-db (SeaORM entities + migrations, SQLite)
                                   │
                                   └──> nerdtime-core (shared serde types)

nerdtime-api (Loco + SeaORM + PostgreSQL) — unchanged structurally
```

- One ORM everywhere (API already uses SeaORM via Loco); the `rusqlite`/`sqlx-sqlite` version-compat quirk dies with `rusqlite`.
- The Command pattern deletes the duplicated logic that currently lives in `nerd/src/{main,advisor,devlog,github}.rs` (which contain their own rusqlite SQL on top of `nerdtime-db`) and in the MCP tools.
- The CLI becomes async (`#[tokio::main]`); the MCP server is already tokio-based and currently blocks its runtime with sync rusqlite calls.

**Tech Stack:** Rust workspace — clap 4, SeaORM 1.x (sqlx-sqlite), tokio, reqwest 0.12 async, ratatui 0.30 / Loco 0.16, Axum, async-stripe 0.41 / rmcp MCP / Lua + TS plugins / GitHub Actions + `gh`.

---

## Current State (verified 2026-07-31, incl. two independent deep-dive reviews)

| Check | Result |
|---|---|
| `cargo fmt` / `cargo clippy -D warnings` | PASS / PASS |
| `cargo test -p nerd` / `-p nerdtime-mcp` | PASS (47 / 11) |
| `cargo test -p nerdtime-core` / `-p nerdtime-db` | **0 tests** |
| `cargo test -p nerdtime-api` | **DOES NOT COMPILE (19 errors)** |
| CI (Burnsedia/nerdtime, master) | **RED — last 5 pushes; only `Test: API` fails** |

### Verified critical findings (from review + my own read of the code)

| # | Sev | Finding | Where |
|---|---|---|---|
| C1 | High | **Silent data loss:** `upsert_sync` and the `sessions` entity never write `task_id`/`estimated_seconds`/`labels` — migration m20260715 adds the columns and `SyncPayload` carries them, but they're dropped server-side; CLI marks sessions synced anyway | `nerdtime-api/src/models/_entities/sessions.rs` (8 cols only), `src/models/sessions.rs:39-48` |
| C2 | High | **MCP sync marks sessions synced on ANY HTTP response** (`Ok(_)` = "a response arrived", even 401/404/500) — sessions permanently lost from the cloud | `nerdtime-mcp/src/tools/sessions.rs:142-146` |
| C3 | High | **MCP sync posts to `/api/api/sync`** — config stores `api_url = http://localhost:3000/api` (CLI convention); MCP appends `/api/sync` → 404, which C2 then "confirms" as synced | `sessions.rs:101-107,136` vs `nerd/src/main.rs:978` (`{trim}/sync`) |
| C4 | High | **Prod container runs dev config:** no `production.yaml`; Dockerfile `CMD start` without `LOCO_ENV`; known JWT fallback `dev-only-change-me` + `localhost` binding in dev config | `nerdtime-api/config/` (only dev+test), `Dockerfile:21-22`, `docker-compose.yml` |
| C5 | High | **MCP `devlog_generate` = LLM-controlled arbitrary file write** (unvalidated `output_path`) | `nerdtime-mcp/src/tools/devlog.rs:93-107` |
| C6 | Med | **Cross-tenant overwrite:** upsert conflicts on `id` alone — a user knowing another's session UUID overwrites it | `src/models/sessions.rs:29` |
| C7 | Med | **Magic-link login bypasses the email-verified gate** that `login` enforces; also only `@example.com`/`@gmail.com` accepted (case-sensitive) | `src/controllers/auth.rs:226-245,203-210` |
| C8 | Med | MCP labels stored raw (CLI JSON-encodes) → `json_each` errors → **whole `nerd summary` breaks** | `sessions.rs:41-51`, `nerdtime-db/src/stats.rs` |
| C9 | Med | **MCP tests write to the real user DB** (`~/Library/Application Support/nerdtime/data.db`) — review run polluted the live store (`test-proj`, `list-test` sessions) | `nerdtime-mcp/tests/mcp.rs` |
| C10 | Med | Billing: grants `pro` without `payment_status`; stores checkout id as `stripe_subscription_id`; never verifies price/plan; `is_active()` lets canceled users sync (free tier always active) | `src/controllers/billing.rs`, `src/models/subscriptions.rs` |
| C11 | Med | API request tests use non-UUID session ids (`"sync-test-1"`) — serde 422s them; suite isn't actually green even after the compile fix | `nerdtime-api/tests/requests/sessions.rs` |
| C12 | Med/Low | Auth: no rate limiting; verification tokens never expire/consume; login timing leaks account existence; `register` returns 200 on failure; `current` 500s for deleted users; `before_save` can panic on partial updates | `auth.rs`, `users.rs` |
| C13 | Low | Plugins: nvim `auto_stop` dead (async `jobstart` killed at exit); VS Code status bar polls `nerd status --json` — **flag doesn't exist**; double `setup()` → E174; dispose/exit races | `plugin/*` |
| C14 | Low | MCP: `get_stats` ignores `days`/`project`; `devlog_query` ignores `limit`; unbounded `limit` (SQLite `LIMIT -1`); `task_matrix` shows completed tasks; quadrant mapping duplicated with divergent constants; estimates silently dropped; no HTTP timeout | `nerdtime-mcp/src/tools/*.rs` |
| C15 | Low | API: stats loads all rows + can return negative durations; no sync batch cap; schema drift (no PK/FK on sessions); dead code (`find_by_api_key`, duplicate customer-id extractors); webhook no idempotency (bounded by 5-min sig tolerance) | `sessions.rs`, `billing.rs`, `users.rs` |

CLI/DB/code review bottom line: in-scope crates are healthy (47/47, parameterized SQL, arg-list spawns, no injection surfaces); the API auth skeleton is solid (JWT-derived user_id everywhere, Argon2id); the weak spots are the billing layer, sync data integrity, and test/deploy hygiene.

---

## Git & GitHub Workflow (every phase — per AGENTS.md)

- One branch per phase, conventional commits, never force-push.
- After each phase: `cargo fmt --all -- --check` + `cargo clippy --all-features -- -D warnings` + affected tests, then `gh pr create` / wait for green / `gh pr merge --squash --delete-branch` (see github-repo-management skill).
- Local API tests need PostgreSQL: `make db-dev`, then `DATABASE_URL=postgres://loco:loco@localhost:5432/nerdtime-api_test cargo test -p nerdtime-api`.

---

## Phase 0 — Restore Green CI (`fix/api-tests`)

### Task 0.1: Fix the `auth_header` helper
**Files:** `nerdtime-api/tests/requests/prepare_data.rs:57-61`

```rust
pub fn auth_header(token: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("Bearer {}", token)).unwrap()
}
```
Update all 11 call sites in `nerdtime-api/tests/requests/{billing,sessions}.rs`:
```rust
.add_header("authorization", prepare_data::auth_header(&user.token))
```

### Task 0.2: Fix `_ctx` and unused import
`nerdtime-api/tests/requests/auth.rs:151` (`_ctx` → `ctx`); drop unused `insta::assert_debug_snapshot`.

### Task 0.3: Fix test payloads (C11)
**Files:** `nerdtime-api/tests/requests/sessions.rs:32-43, 68-73, 101-106, 134-139, 168-172`

Replace non-UUID ids (`"sync-test-1"`, `"limit-test-{i}"`) with real ones: `uuid::Uuid::new_v4().to_string()` or a fixed valid UUID per test. Otherwise serde 422s every payload and the suite stays red after Task 0.1.

### Task 0.4: Verify green
`cargo test -p nerdtime-api --no-run` → 0 errors; `make db-dev && cargo test -p nerdtime-api -- --nocapture` → all pass (fix any further assertions the run reveals — the suite hasn't run in weeks). Push branch; CI green; merge.
**Commit:** `fix: update API tests for axum-test 17 and real UUID payloads`

---

## Phase 1 — Critical Data-Loss & Prod-Config Fixes (`fix/critical`)

Small, surgical, independent of the big refactor. **Do these before anything else ships** — they destroy or endanger real data. Each is its own commit.

### Task 1.1: MCP sync — only mark synced on 2xx, correct URL, timeout (C2, C3)
**Files:** `nerdtime-mcp/src/tools/sessions.rs:100-150`

```rust
let api_url = state.config.api_url.as_deref().unwrap_or("http://localhost:3000/api");
let sync_url = format!("{}/sync", api_url.trim_end_matches('/')); // mirror CLI main.rs:978
let client = reqwest::Client::builder()
    .timeout(std::time::Duration::from_secs(30))
    .build()
    .map_err(wrap_err)?;

match client.post(&sync_url)
    .header("Authorization", format!("Bearer {}", token))
    .json(&payload)
    .send()
    .await
{
    Ok(resp) if resp.status().is_success() => {
        let conn = state.conn.lock().map_err(wrap_err)?;
        nerdtime_db::mark_synced(&conn).map_err(wrap_err)?;
        ok(format!("Synced {} sessions", payload.len()))
    }
    Ok(resp) => err(format!("Sync failed: HTTP {}", resp.status())),
    Err(e) => err(format!("Sync failed: {e}")),
}
```

**Verify:** unit test with a mock server (`axum` or `tiny_http` in dev-deps): 200 → sessions marked synced; 401/500 → sessions stay unsynced.
**Commit:** `fix: MCP sync marks synced only on 2xx, correct URL, timeout`

### Task 1.2: API — persist task_id / estimated_seconds / labels on sync (C1)
**Files:**
- Modify: `nerdtime-api/src/models/_entities/sessions.rs` — add the three columns to the entity (`task_id: Option<String>`, `estimated_seconds: Option<i64>`, `labels: Option<String>`).
- Modify: `nerdtime-api/src/models/sessions.rs:39-48` — set them in `upsert_sync` from the `SyncPayload`.
- Modify: `nerdtime-api/src/controllers/sync.rs:20-34` — extend `payload_too_large` with caps: `task_id` ≤ 64, `labels` ≤ 2000.

**Verify:** request test: sync a payload with `task_id`/`labels` set → GET `/api/sessions` returns them (this is the round-trip test the suite is missing — add it, C11).
**Commit:** `fix: persist task_id, estimated_seconds, labels on sync`

### Task 1.3: API — cross-tenant upsert protection (C6)
**Files:** `nerdtime-api/migration/src/m20260731_000001_upsert_ownership.rs` (new), `nerdtime-api/src/models/sessions.rs:29`

Migration: drop the id-only unique index (from m20260730), create a composite unique index on `(user_id, id)`. Then:
```rust
let mut conflict = OnConflict::columns([sessions::Column::UserId, sessions::Column::Id]);
conflict.update_columns([/* same columns as now */]);
```
Note: SQLite can't `ALTER TABLE ADD CONSTRAINT` for FKs — the sessions FK (C15) needs a table-rebuild migration; treat FK as optional/deferred (no user deletion exists today).

**Verify:** test: user B posts a sync with user A's session id → not overwritten (upsert creates a row for B or errors — assert A's row unchanged).
**Commit:** `fix: scope session upsert conflict to (user_id, id)`

### Task 1.4: Shared `labels_json` helper (C8)
**Files:** `nerdtime-db/src/util.rs` (new helper), `nerd/src/main.rs` start path, `nerdtime-mcp/src/tools/sessions.rs:41-51`

```rust
pub fn labels_json(labels: &[String]) -> String {
    serde_json::to_string(labels).unwrap_or_else(|_| "[]".to_string())
}
```
CLI and MCP both call it; MCP's `StartTrackingInput.label: Option<String>` gets JSON-encoded exactly like the CLI. **Verify:** `nerd summary --label X` works after an MCP-started session with labels.
**Commit:** `fix: JSON-encode labels in MCP start (shared helper)`

### Task 1.5: MCP `devlog_generate` path lockdown (C5)
**Files:** `nerdtime-mcp/src/tools/devlog.rs:93-107`

Drop the `output_path` parameter (write to `dirs::config_dir()/nerdtime/DEVLOG.md`), or resolve against that base and reject: absolute paths, `..` components, and non-`.md` extensions. Prefer dropping the parameter — agents don't need it and the CLI has `devlog generate` for local use.
**Commit:** `fix: restrict devlog_generate to the nerdtime config dir`

### Task 1.6: Ship a real production config (C4)
**Files:**
- Create: `nerdtime-api/config/production.yaml` — port `5150`, binding `0.0.0.0`, `auto_migrate: true`, prod log level, `settings.billing.enabled` from env, `auth.jwt.secret` from env **with fail-fast** (boot error if `JWT_SECRET` unset — never the known placeholder).
- Modify: `nerdtime-api/Dockerfile` / `docker-compose.yml` — set `ENV LOCO_ENV=production`, `PORT=5150`, and match Traefik/EXPOSE to the real port; pass `JWT_SECRET` + Stripe vars from the environment.

**Verify:** `docker compose up` boots with prod config (check logs); `/api/health` reachable through Traefik; `JWT_SECRET` missing → container fails fast.
**Commit:** `fix: production config with env-only secrets and fail-fast boot`

---

## Phase 2 — Migrate rusqlite → SeaORM (`refactor/seaorm-sqlite`)

(Full rationale in v1 of this plan; unchanged.) SeaORM over Diesel/raw sqlx: already the API's ORM, one mental model, entities + migrations + type-safe queries.

### Task 2.1: Swap dependencies
**Files:** `nerdtime-db/Cargo.toml` (drop `rusqlite`; add `sea-orm` with `sqlx-sqlite, runtime-tokio-rustls, macros, with-chrono, with-uuid`, `sea-orm-migration`, `tokio`), `nerd/Cargo.toml` (drop `rusqlite`, drop reqwest `blocking`, add `tokio macros`), `nerdtime-mcp/Cargo.toml` (add `sea-orm` for the connection type).

### Task 2.2: SeaORM entities for the local schema
**Files:** Create `nerdtime-db/src/entities/{mod,sessions,tasks,devlog_entries,cached_commits}.rs`

Mirror the current `init_schema` tables exactly (connection.rs:34-84), all legacy columns included. `id: String` (keep wire-compat), `DateTime<Utc>` timestamps (sqlx-sqlite stores RFC3339 TEXT — matches current writes; verified by Task 2.5's compat test). Example entity in v1 of this plan.

### Task 2.3: Rewrite nerdtime-db queries on the ORM
**Files:** `nerdtime-db/src/{sessions,devlog,tasks,stats,advisor,connection,git,util,lib}.rs`

`connection.rs`: keep `data_dir()` security bits (symlink guard, 0700/0600); replace with:
```rust
pub async fn connect() -> Result<DatabaseConnection> {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path()?.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await?;
    Migrator::up(&db, None).await?;
    Ok(db.into())
}
```
`max_connections(1)` avoids SQLite writer contention. Every function becomes `async fn (db: &DatabaseConnection, ...)`. Use the API's upsert-then-find pattern where you need the row back (or `.exec_with_returning()`).

### Task 2.4: sea-orm-migration replaces the hand-rolled schema
**Files:** Create `nerdtime-db/src/migration/{mod,m20260731_000001_initial,m20260731_000002_legacy_columns}.rs`

Initial migration: `Table::create().if_not_exists()` × 4. Legacy migration: idempotent column adds for existing DBs via `PRAGMA table_info` (complete sketch in v1 of this plan).

### Task 2.5: Data-compat test
**Files:** Create `nerdtime-db/tests/compat.rs` — build a fixture DB with the OLD schema+data (exact TEXT formats from the current code), run `Migrator::up`, write a new row via ORM, assert both read back as correct `Session` values. This is the safety net for real user data.

### Task 2.6: Async CLI + drop direct rusqlite in nerd/
**Files:** `nerd/src/main.rs` (`#[tokio::main]`, `.await` arms, inline rusqlite blocks at :355,388 move into nerdtime-db), `nerd/src/{advisor,devlog,github}.rs`, `nerd/src/auth.rs` (`reqwest::blocking` → async).

### Task 2.7: MCP on async SeaORM
**Files:** `nerdtime-mcp/src/state.rs`, `tools/*.rs` — `DatabaseConnection` in `AppState`; tool handlers properly async; remove any spawn_blocking shims.

**Verify (gate):** fmt + clippy clean; `cargo test -p nerd -p nerdtime-mcp` green; `grep -rn rusqlite */Cargo.toml` → none; API tests still green from Phase 0. PR + merge.

---

## Phase 3 — Command Pattern (`refactor/command-pattern`)

**Why a new crate:** MCP and CLI must share operations; commands can't live in a binary crate. `nerdtime-commands` mirrors the existing crate philosophy and makes every operation unit-testable on an in-memory DB. This phase also *inherently fixes* C14's duplication items (quadrant mapping, ignored params, task_id resolution) — port them correctly, don't re-copy the bugs.

### Task 3.1: Scaffold `nerdtime-commands`
**Files:** Create `nerdtime-commands/Cargo.toml` (deps: `nerdtime-db`, `nerdtime-core`, `sea-orm`, `clap` derive, `async-trait`, `anyhow`; dev: `tempfile`), register in workspace; `src/lib.rs` with `context`, `command`, `commands/*` modules.

```rust
// src/context.rs
pub struct AppContext {
    pub db: DatabaseConnection,
    pub config: Config, // nerdtime_db::Config after Phase 2
}
// src/command.rs
#[async_trait::async_trait]
pub trait Command {
    type Output;
    async fn execute(&self, ctx: &AppContext) -> Result<Self::Output>;
}
```

### Task 3.2: Port start/stop/status as the template
**Files:** `nerdtime-commands/src/commands/{start,stop,status}.rs` — structs derive `clap::Args`, implement `Command`, call nerdtime-db. Complete `StartCommand` example in v1 of this plan; adapt to `start_session`'s real post-Phase-2 signature.

### Task 3.3: Port the rest
**Files:** `commands/{log,heatmap,insights,devlog,tasks,estimate,summary,advisor}.rs` — move execution logic out of `nerd/src/main.rs` (giant match), `devlog.rs`, `tasks.rs`, `insights.rs`, `advisor.rs`. Commands return typed `Output`; printing stays in the CLI. **Include C14 fixes while porting:** clamp `limit` to `1..=100`, wire `days`/`project` filters into stats, resolve `task_id` via `resolve_task_id`, surface `parse_duration` errors, filter matrix to active tasks, use a shared `quadrant_to_urgency_importance` helper (add to nerdtime-db, use from both CLI and MCP).

### Task 3.4: CLI as thin dispatcher
**Files:** `nerd/src/main.rs` — parse → build `AppContext` → `cmd.execute(&ctx).await` → print. Login/signup/config prompts stay CLI-side.

### Task 3.5: MCP dispatches through commands
**Files:** `nerdtime-mcp/src/tools/*.rs` — tool handlers construct command structs and call `execute`. Deletes the duplicated logic; tool args now behave identically to CLI args by construction.

### Task 3.6: Command-level unit tests
**Files:** Create `nerdtime-commands/tests/commands.rs` — in-memory DB (`sqlite::memory:`); Start→Stop round-trip; AddTask→ListTasks ordering; each command gets a happy-path test.

**Verify (gate):** fmt + clippy clean; `cargo test -p nerd -p nerdtime-mcp -p nerdtime-commands` green. PR + merge.

---

## Phase 4 — Test the Shared Crates (`test/shared-crates`)

### Task 4.1: nerdtime-core serde contracts
**Files:** Create `nerdtime-core/tests/serde_roundtrip.rs` — round-trip `Session`, `DevlogEntry`, `TaskRow`; assert `tags` serializes as array.

### Task 4.2: nerdtime-db lifecycle + stats math
**Files:** Create `nerdtime-db/tests/{sessions,stats}.rs` — start/stop/overlap; heatmap/insights with **fixed timestamps** (no `now()`), including a midnight-crossing session and a DST day (catches Phase 8's Utc work).

### Task 4.3: MCP test isolation (C9 — reviewer's run polluted the real DB)
**Files:** `nerdtime-mcp/tests/mcp.rs:9-16,225-241`

Point the spawned binary at a temp config dir per test (same env-var mechanism the CLI tests use — `nerd/tests/sessions.rs:6` uses `tempfile::tempdir()`; find the env var the CLI honors for the config dir, likely `XDG_CONFIG_HOME`, and set it in the MCP tests). Assert on actual result text (not "any response"); drop the bogus `q1` arg in `test_mcp_advisor_decide`. **Also:** delete the `test-proj` / `list-test` sessions the review run left in the live DB (one-off manual cleanup: `nerd task`/SQL on `~/.config/nerdtime/data.db` — confirm with the user).

**Verify:** `cargo test -p nerdtime-core -p nerdtime-db -p nerdtime-mcp` green.
**Commit:** per task, `test:` prefix.

---

## Phase 5 — Billing Hardening (`fix/billing-edge-cases`)

Files: `nerdtime-api/src/controllers/billing.rs`, `src/models/subscriptions.rs`, `src/models/_entities/sessions.rs` (stats), config yamls. Do before taking real money.

### Task 5.1: Only grant paid access on settled payment (C10)
In `EventType::CheckoutSessionCompleted` (billing.rs:123-162):
```rust
if session.payment_status != Some(stripe::CheckoutSessionPaymentStatus::Paid) {
    tracing::info!(payment_status = ?session.payment_status,
        "checkout completed but not paid — not activating subscription");
    return format::json(serde_json::json!({"received": true}));
}
```

### Task 5.2: Store the real subscription id (C10)
`billing.rs:131` stores `session.id` (the `cs_...` checkout id). Extract from `session.subscription` (`Expandable<Subscription>`) instead; keep the checkout id in a new column or drop it.

### Task 5.3: Verify the price/plan on subscription events (C10)
In `CustomerSubscriptionUpdated/Created`, check `sub.items[].price.id == settings.price_id` (and an allowed-status allowlist) before granting `pro`. Prevents a shared Stripe account's *other products* from entitling users.

### Task 5.4: `is_active()` respects `current_period_end` + free-tier decision (C10)
`src/models/subscriptions.rs:133-135`:
```rust
pub fn is_active(&self) -> bool {
    if self.tier == "free" { return true; } // DECISION NEEDED: what does pro unlock?
    let not_expired = self.current_period_end.map_or(true, |end| end > chrono::Utc::now());
    (self.status == "active" || self.status == "trialing") && not_expired
}
```
Open question for the user: today nothing gates on tier beyond free-is-always-allowed, so billing is vacuous. Decide what `pro` buys (e.g. sync beyond N sessions/month, insights) and encode it in `require_subscription` (sync.rs:36-51), or keep billing as a pay-what-you-want patron model — in which case `is_active` semantics are fine as-is.

### Task 5.5: Webhook error propagation + idempotency
Replace `if let Ok(existing)` (billing.rs:147-161, 175-189, 198-205) with a match: `EntityNotFound` → log+ignore; other `Err` → `return Err(e.into())` (Stripe retries 5xx). Idempotency: skip (5-min signature tolerance bounds replay; a `processed_events` table is YAGNI until billing is live) — note in code comment.

### Task 5.6: Wire `BILLING_ENABLED` env into config templates
`development.yaml:106` hardcodes `enabled: false`:
```yaml
enabled: {{ get_env(name="BILLING_ENABLED", default="false") }}
```
in both `development.yaml` and `test.yaml`.

### Task 5.7: Signed webhook tests + billing-gating tests
**Files:** Create `nerdtime-api/tests/requests/billing_webhook.rs`; add `BILLING_ENABLED: "true"` + `STRIPE_WEBHOOK_SECRET: "whsec_test"` to the CI `test-api` env.

HMAC helper (complete in v1 of this plan): sign the raw body with the known secret (`t={ts},v1={hex}`). Tests: missing/forged signature → 400; paid checkout + `client_reference_id` → pro/active; **unpaid → still free** (5.1); `subscription.deleted` → free/canceled. Plus: gating tests with billing enabled (sync blocked for non-active), IDOR test (user B can't overwrite user A's session — pairs with Task 1.3).

### Task 5.8: Sync/stats nits (C15)
Clamp negative durations (`ended_at < started_at` → 0 or reject in `payload_too_large`), cap sessions per sync request (e.g. 500), and (optional) aggregate stats in SQL instead of loading all rows.

---

## Phase 6 — Auth Hygiene (`fix/auth-hygiene`)

Files: `nerdtime-api/src/controllers/auth.rs`, `src/models/users.rs`.

### Task 6.1: Magic-link must enforce the verified-email gate (C7)
`magic_link_verify` (auth.rs:226-245) issues a JWT without checking `email_verified_at`. Add the same check as `login` (auth.rs:159-165); remove the `@example.com|@gmail.com` allowlist and its regex machinery (auth.rs:15-24, 203-210). Optional future: config `settings.auth.magic_link_domains` (empty = allow all), case-normalized emails.

### Task 6.2: Verification tokens expire + are consumed (C12)
`find_by_verification_token` (users.rs:104-117): 24h expiry via `email_verification_sent_at` (mirror `find_by_reset_token`); `verified()` clears the token. Swap `Local::now()` → `Utc::now()` in this file in the same commit (fold in Task 8.2).

### Task 6.3: Rate-limit auth endpoints (C12)
`login|forgot|reset|magic-link|resend-verification-mail` are unthrottled. Check Loco's bundled middleware first (`grep -rn "rate" ~/.cargo/registry/src/*/loco-rs-*/src/`); else `tower-governor` on the `/api/auth` prefix. Verify: 30 rapid logins → 429.

### Task 6.4: Register reports failures + mailer ordering (C12)
`register` (auth.rs:56-66): match `EntityAlreadyExists` → 400, "password must be" → 400 with message, other → 500. Create the user only after the welcome mail is queued/sent (or accept the current create-then-mail and document the SMTP-down window — simplest correct option for now: keep create-then-mail, return 201/200 on success, and log loudly if the mail fails; the user still exists and can use resend-verification).

### Task 6.5: Login timing side-channel (C12)
`login` (auth.rs:141-156) short-circuits on missing user before the Argon2id compare. Verify against a static dummy hash when the user isn't found, then return the uniform error.

### Task 6.6: `current` 404/401 for deleted users (C15)
`current` (auth.rs:177-180) returns 500 when `find_by_pid` → `EntityNotFound`. Map to 401.

### Task 6.7: `before_save` partial-update panic guard (C12)
`users.rs:35-59` — `self.name.as_ref()` panics on `ActiveValue::NotSet`. Guard with `.take()`/defaults so a future partial update can't panic a request path. Also remove dead `find_by_api_key`/`Authenticable` impl (C15) or wire it up deliberately.

---

## Phase 7 — Plugin Fixes (`fix/plugins`)

Files: `plugin/nerdtime-nvim/lua/nerdtime/{init,commands}.lua`, `plugin/nerdtime-nvim/plugin/nerdtime.lua`, `plugin/nerdtime-vscode/src/{extension,statusBar,tracker}.ts`.

### Task 7.1: nvim auto-stop must be synchronous (C13)
`init.lua:38-45,86-99` — `VimLeavePre` spawns `jobstart`, which Neovim kills at exit before the CLI writes `ended_at`. Use blocking `vim.fn.system({ cli, 'stop' })` (arg-list form, no shell) in `VimLeavePre` — it's the last thing the editor does.

### Task 7.2: VS Code status bar needs a real `--json` flag (C13)
`statusBar.ts:36` polls `nerd status --json`, which doesn't exist. Add `--json` to the CLI `Status` command (emit `{project, started_at, elapsed_seconds}` — trivial in the commands crate from Phase 3, or directly in `nerd/src/main.rs` now), then the poll works. Alternatively parse human output — the flag is the cleaner fix and useful for scripts anyway.

### Task 7.3: Double `setup()` guard (C13)
`plugin/nerdtime.lua:8` calls `setup()` unconditionally; user config calls it again → E174. Guard with `vim.g.nerdtime_loaded` and/or `force = true` on the user commands.

### Task 7.4: VS Code exit/dispose races (C13)
`extension.ts:40-45` — use `execFileSync('stop')` (or await a promise) in `deactivate()`; `statusBar.ts:44-47` — guard the poll callback against a disposed `StatusBarItem`. Note multi-root first-folder behavior in the README (`tracker.ts:18-37` uses `folders[0]` and a blocking git call — acceptable, document it).

**Verify:** manual — open nvim, start, quit → `nerd status` shows nothing active; VS Code status bar shows elapsed; no E174 with user config.
**Commit:** per task, `fix:` prefix.

---

## Phase 8 — Type & Timezone Consistency (`refactor/core-types`)

### Task 8.1: Merge `SyncPayload` into `Session`
Grep usages first (`nerd/src/main.rs`, `nerd/src/tui/app.rs`, `nerdtime-api/src/controllers/sync.rs`). `#[serde(default, skip_serializing_if = "std::ops::Not::not")]` on `is_synced`; delete `SyncPayload`; update imports. Wire-compatible.

### Task 8.2: Utc everywhere in the users model
Replace all `Local::now()` in `users.rs` with `Utc::now()` (lines ~136, ~174, ~310, ~328, ~343, ~383). Fold into Task 6.2 if that phase ran first.

### Task 8.3: `TaskRow` dates as `DateTime<Utc>`
`TaskRow.created_at`/`completed_at` are `String` (core/lib.rs:48-49). Convert at the SQLite boundary; verify `nerd task list` output byte-identical (TUI + MCP consume this shape).

---

## Phase 9 — Docs Sync (`docs/update-agents`)

### Task 9.1: AGENTS.md
1. Architecture: add `nerdtime-commands`; note async CLI (tokio).
2. Quirks: **remove** the rusqlite/bundled/libsqlite3-sys bullet; add "local store is SeaORM (sqlx-sqlite), same ORM as the API".
3. MCP section: it says "planned / does not exist yet" — it exists; update the tool table from `nerdtime-mcp/src/tools/mod.rs`.
4. Billing: "raw `reqwest` calls to Stripe REST API (not the `stripe` crate)" → "`async-stripe` 0.41" (AGENTS.md:120 + DEVLOG claim the wrong thing).
5. Endpoint table: verify against each controller's `routes()`.

### Task 9.2: README/ROADMAP spot-check
Fix demonstrably stale claims only (MCP status, Stripe notes, command lists, plugin features).

---

## Phase 10 — Optional Repo Hardening (confirm before doing)

- Branch protection on `master` requiring the four CI checks (gh api — github-repo-management skill §6).
- `make test`: split into the same jobs CI runs (workspace test dies on the API crate until Phase 0; per-crate targets are clearer anyway).

---

## Risks & Open Questions

1. **ORM choice** — SeaORM recommended (already in workspace, one ORM everywhere). Diesel = second ORM; raw sqlx ≠ ORM. **Confirm before Phase 2.**
2. **Async CLI** — required by SeaORM; TUI is async-ready (crossterm event-stream); 47 CLI tests cover the reqwest transition. Blocking-facade alternative exists but is not recommended.
3. **Existing local DBs** — in-place upgrade via PRAGMA-based migration + compat test (Task 2.4/2.5). Pre-launch fallback: recreate. Decide after the compat test result.
4. **Free-tier semantics (Task 5.4)** — what does pro unlock? Billing gating is currently vacuous; needs a product decision.
5. **FK on sessions** — SQLite needs a table-rebuild migration; deferred (no user deletion exists). Composite unique `(user_id, id)` is the must-do (Task 1.3).
6. **Live-DB pollution** — the MCP review run wrote `test-proj`/`list-test` sessions into the real local store; clean up in Phase 4.3 (confirm with user before touching their DB).
7. **ModelError variant names / `start_session` signature** — read the pinned loco/sea-orm versions before writing code.
8. **Migration numbering** — use the API's `mYYYYMMDD_000000_name.rs` convention (or `sea-orm-cli migrate generate`).
9. **Ordering** — Phases 2+3 touch the same files (do ORM first, then commands). Phases 1, 5, 6, 7 are independent of 2-4 and can be interleaved if you want to parallelize.

## Final Verification Matrix

| Gate | Command | Expected |
|---|---|---|
| Format | `cargo fmt --all -- --check` | clean |
| Lint | `cargo clippy --all-features -- -D warnings` | clean |
| No rusqlite | `grep -rn rusqlite */Cargo.toml Cargo.toml` | no hits |
| CLI | `cargo test -p nerd` | 47+ pass (async) |
| Commands | `cargo test -p nerdtime-commands` | pass (new crate) |
| Shared crates | `cargo test -p nerdtime-core -p nerdtime-db` | pass (was 0 tests) |
| MCP | `cargo test -p nerdtime-mcp` | 11+ pass, isolated temp DB |
| API | `make db-dev && cargo test -p nerdtime-api` | pass (was compile error) |
| CI | `gh run list --limit 3` | all green |
