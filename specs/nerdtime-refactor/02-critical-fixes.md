# Spec 02 — Critical Data-Loss & Prod-Config Fixes

- **Phase:** 1 · **Branch:** `fix/critical` · **Depends on:** spec 01
- **Goal:** eliminate the verified data-loss bugs and the production-config hazard before any other work. Small, surgical, independent of the big refactor. One commit per task.

## Background

Review findings verified in code (see plan C1-C6, C8):

1. The API's `sessions` entity and `upsert_sync` never read/write `task_id`, `estimated_seconds`, `labels` — the columns exist (migration m20260715) and `SyncPayload` carries them, but they are silently dropped server-side while the CLI marks the session synced.
2. The MCP `sync` tool marks **all** unsynced sessions synced on any HTTP response (`Ok(_)`), and posts to `{api_url}/api/sync` where `api_url` already ends in `/api` (CLI convention, `nerd/src/config.rs:18`) — so every sync 404s and then "succeeds".
3. `upsert_sync` conflicts on `id` alone — a user who knows another user's session UUID can overwrite that row.
4. MCP stores labels raw (CLI JSON-encodes them) — `json_each()` then fails, breaking the entire `nerd summary` command for any user with MCP-started labeled sessions.
5. MCP `devlog_generate` accepts an arbitrary `output_path` — an LLM-controlled arbitrary file write.
6. No `production.yaml`; the Docker image runs `development.yaml` (localhost binding, known placeholder JWT secret fallback).

## Requirements

**R1 — MCP sync: only mark synced on 2xx, correct URL, timeout.**
File: `nerdtime-mcp/src/tools/sessions.rs` (`handle_sync`, ~lines 100-150). Replace the body of `handle_sync` after payload collection:

```rust
let api_url = state.config.api_url.as_deref().unwrap_or("http://localhost:3000/api");
let sync_url = format!("{}/sync", api_url.trim_end_matches('/')); // mirror nerd/src/main.rs:978
let client = reqwest::Client::builder()
    .timeout(std::time::Duration::from_secs(30))
    .build()
    .map_err(wrap_err)?;

match client
    .post(&sync_url)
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

Add a unit test with a local HTTP server (add `axum` or `tiny_http` to dev-dependencies):
- 200 response → all unsynced sessions become synced.
- 401 and 500 responses → sessions remain unsynced.

**R2 — API: persist the three dropped fields.**
- `nerdtime-api/src/models/_entities/sessions.rs`: add to `Model`:
  ```rust
  pub task_id: Option<String>,
  pub estimated_seconds: Option<i64>,
  pub labels: Option<String>,
  ```
- `nerdtime-api/src/models/sessions.rs` (`upsert_sync`): write all three from the payload's `task_id` / `estimated_seconds` / `labels` (read the current `ActiveModel` construction first; add `ActiveValue::Set(...)` for each).
- `nerdtime-api/src/controllers/sync.rs` (`payload_too_large`): add caps — `task_id` ≤ 64 chars, `labels` ≤ 2000 chars. Return 413 for violations like the existing caps do.
- Add a request test: sync a payload carrying `task_id`/`labels` → `GET /api/sessions` returns them.

**R3 — API: scope the upsert conflict to `(user_id, id)`.**
- New migration `nerdtime-api/migration/src/mYYYYMMDD_000001_upsert_ownership.rs` (today's date; register in `lib.rs`): drop the id-only unique index from m20260730, create a composite unique index on `(user_id, id)`.
- `upsert_sync`:
  ```rust
  let mut conflict = OnConflict::columns([sessions::Column::UserId, sessions::Column::Id]);
  conflict.update_columns([/* the same update columns as today */]);
  ```
- Test: register users A and B; B syncs a payload with A's session id → A's row is unchanged (assert A's `project_name`/timestamps intact after B's sync).

**R4 — Shared `labels_json` helper.**
- `nerdtime-db/src/util.rs`:
  ```rust
  pub fn labels_json(labels: &[String]) -> String {
      serde_json::to_string(labels).unwrap_or_else(|_| "[]".to_string())
  }
  ```
- CLI start path (`nerd/src/main.rs`) uses it; MCP `handle_start_tracking` (`nerdtime-mcp/src/tools/sessions.rs:41-51`) uses it instead of passing the raw string.
- Verify end-to-end: `nerd start proj --label dev`, stop, `nerd summary --label dev` works; same flow via an MCP-started session.

**R5 — MCP `devlog_generate` path lockdown.**
`nerdtime-mcp/src/tools/devlog.rs` (~lines 93-107): **remove the `output_path` parameter from the tool input schema and handler.** Write the markdown to `dirs::config_dir()/nerdtime/DEVLOG.md` (mirror the CLI's `devlog generate` behavior — read `nerd/src/devlog.rs` for the canonical output location and reuse it). Update the tool schema + `tools/mod.rs` registration if it enumerates params.

**R6 — Production config with fail-fast secrets.**
- Create `nerdtime-api/config/production.yaml`: port 5150, binding `0.0.0.0`, `auto_migrate: true`, production log level, `settings.billing.enabled` from `{{ get_env(name="BILLING_ENABLED", default="false") }}`, and JWT secret **required**:
  ```yaml
  auth:
    jwt:
      secret: "{{ get_env(name="JWT_SECRET", required=true) }}"
  ```
  (Verify the exact template syntax against `config/development.yaml` and loco-rs 0.16 config docs before writing; the goal is: unset `JWT_SECRET` ⇒ boot fails with a clear error.)
- `nerdtime-api/Dockerfile`: `ENV LOCO_ENV=production` (and match the port to 5150; update `EXPOSE`).
- `docker-compose.yml`: pass `LOCO_ENV`, `JWT_SECRET`, and Stripe vars from the environment (`${JWT_SECRET:-}` style, no secrets committed); align the Traefik route port with the real container port.
- Verify: `docker compose up` boots with prod config; container refuses to start when `JWT_SECRET` is unset.

## Acceptance criteria

- R1: mock-server test proves 401/500 never mark sessions synced; `handle_sync` posts to `.../api/sync` (no double `/api`).
- R2: round-trip test passes — synced `task_id`/`labels` come back from `/api/sessions`.
- R3: cross-tenant overwrite test passes.
- R4: `nerd summary --label` works after an MCP-started labeled session.
- R5: `devlog_generate` accepts no path argument; output lands in the nerdtime config dir.
- R6: prod container boots; fails fast without `JWT_SECRET`.
- Existing suites still green: `cargo test -p nerd -p nerdtime-mcp -p nerdtime-api`; fmt + clippy clean.

## Pitfalls

- Migration file naming `mYYYYMMDD_000001_upsert_ownership.rs`; register in `nerdtime-api/migration/src/lib.rs` or the migration never runs.
- SQLite cannot `ALTER TABLE ADD CONSTRAINT` — the sessions FK is out of scope; the composite unique index is the fix here.
- Do not change the CLI's own sync path — it is already correct (`main.rs:978`, `is_success` check at `main.rs:988`).
- `devlog_generate` is also touched again in spec 04 (command pattern); keep the fix minimal here.
- Never run the new MCP tests against the real DB (see overview convention 8).

## Commits

1. `fix: MCP sync marks synced only on 2xx, correct URL, timeout`
2. `fix: persist task_id, estimated_seconds, labels on sync`
3. `fix: scope session upsert conflict to (user_id, id)`
4. `fix: JSON-encode labels in MCP start (shared helper)`
5. `fix: restrict devlog_generate to the nerdtime config dir`
6. `fix: production config with env-only secrets and fail-fast boot`
