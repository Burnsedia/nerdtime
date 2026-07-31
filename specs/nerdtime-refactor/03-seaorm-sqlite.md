# Spec 03 — Migrate rusqlite → SeaORM (local store) + async CLI/MCP

- **Phase:** 2 · **Branch:** `refactor/seaorm-sqlite` · **Depends on:** spec 02
- **Goal:** replace every `rusqlite` use in the workspace with SeaORM (`sqlx-sqlite`) and make the CLI + MCP async. Zero `rusqlite` remains in any `Cargo.toml` or `.rs` file (Cargo.lock entries may linger).

## Background

The local store lives in `nerdtime-db` (raw `rusqlite` SQL + hand-rolled `init_schema`/`ALTER TABLE` migrations) and is used by the sync CLI `nerd` (which also has direct rusqlite queries in `main.rs`, `advisor.rs`, `devlog.rs`, `github.rs`) and the async MCP server (which blocks its tokio runtime on sync rusqlite). The API already uses SeaORM — this unifies the project on one ORM. SeaORM is async; therefore the CLI becomes `#[tokio::main]` and `reqwest::blocking` becomes async reqwest.

## Current nerdtime-db public surface (must all become async, `conn: &Connection` → `db: &DatabaseConnection`)

- `connection.rs`: `db_path()`, `init_schema()`, `get_connection()` — replaced by async `connect() -> Result<DatabaseConnection>` (runs migrations).
- `sessions.rs`: `start_session`, `stop_session`, `show_status`, `list_sessions`, `get_unsynced_sessions`, `mark_synced`, `delete_session`, `stats_by_project`.
- `tasks.rs`: `resolve_task_id`, `add_task`, `find_task_by_github_issue`, `list_tasks`, `complete_task`, `cancel_task`, `delete_task`, `edit_task`, `task_estimate`, `get_task_labels`, `get_task_github_info`, `unsynced_active_tasks`.
- `devlog.rs`: `insert_devlog_entry`, `update_devlog_entry`, `get_devlog_entry`, `list_devlog_entries`, `search_devlog_entries`, `cache_commit`, `get_cached_commits`, `get_used_commit_shas`, `get_last_devlog_date`, `render_devlog_md`, `get_cached_commit_map`.
- `stats.rs`: `heatmap_data`, `insights_data`, `label_summary`; `advisor.rs`: `decide`; `util.rs`: `parse_duration`, `fmt_duration` (pure, stay sync); `git.rs`: `git_branch`, `git_commit_hash` (pure, stay sync).

Keep every function's name, parameters (minus the connection), return type, and semantics identical — this phase is a transport swap, not a redesign.

## Requirements

**R1 — Dependency swaps.**
- `nerdtime-db/Cargo.toml`: remove `rusqlite`; add
  ```toml
  sea-orm = { version = "1", features = ["sqlx-sqlite", "runtime-tokio-rustls", "macros", "with-chrono", "with-uuid"] }
  sea-orm-migration = { version = "1", features = ["sqlx-sqlite"] }
  tokio = { version = "1", features = ["rt-multi-thread"] }
  ```
- `nerd/Cargo.toml`: remove `rusqlite`; drop the `blocking` feature from `reqwest`; add `tokio = { version = "1", features = ["macros", "rt-multi-thread"] }`.
- `nerdtime-mcp/Cargo.toml`: add `sea-orm` (same features as nerdtime-db).
- `nerd/tests/*.rs` use `rusqlite::params!` and `Connection::open` directly — plan for R11.

**R2 — Entities.**
Create `nerdtime-db/src/entities/{mod,sessions,tasks,devlog_entries,cached_commits}.rs`. Table/column names must match `init_schema` exactly (`nerdtime-db/src/connection.rs:34-84`) — read it first. All legacy columns included: `sessions.task_id/estimated_seconds/labels`; `tasks.github_repo/github_issue_number`. `id: String` (primary key, auto_increment = false). Timestamps `DateTime<Utc>` via `with-chrono`. Full example entity in the plan (v2) — reuse it. Wire `pub mod entities;` into `lib.rs`.

**R3 — `connection.rs` rewrite.**
Keep `data_dir()` security behavior (symlink guard, 0700 dir / 0600 file perms — port the current logic). Replace `get_connection`/`init_schema` with:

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

`max_connections(1)` is deliberate (single SQLite writer, avoids `database is locked` from the async pool). `lib.rs`: drop `pub use rusqlite::Connection;`, re-export `sea_orm::DatabaseConnection` + entities. Update all downstream `use nerdtime_db::Connection` imports (nerd, nerdtime-mcp, tests).

**R4 — Rewrite all queries as async SeaORM.**
Port every function in the surface list. Reference style: the API's `models/sessions.rs` `upsert_sync` (SeaORM `Entity`/`Query`). For inserts that need the row back, use `.exec_with_returning()` (sqlx SQLite supports RETURNING) or insert-then-find. Preserve behavior exactly — including `mark_synced` returning the count of affected rows, `list_sessions` ordering, `heatmap_data`'s week-grid shape, `insights_data`'s output, `label_summary`'s `json_each` usage (labels are JSON-encoded per spec 02 R4).

**R5 — Migrations module.**
Create `nerdtime-db/src/migration/{mod,mYYYYMMDD_000001_initial,mYYYYMMDD_000002_legacy_columns}.rs`. Initial: `Table::create().if_not_exists()` × 4 tables. Legacy: idempotent column adds for DBs created by the old `init_schema` — check `PRAGMA table_info(<table>)` (complete sketch in plan v2 Task 2.4) and `ALTER TABLE ADD COLUMN` only for missing columns. Call `Migrator::up` from `connect()` (R3).

**R6 — Data-compat test.**
`nerdtime-db/tests/compat.rs`: build a temp DB using the **old** schema DDL + one row with `started_at`/`ended_at` written exactly as the old code writes them (check the current TEXT format in `nerdtime-db/src/sessions.rs` first — RFC3339 vs chrono default matters). Run `Migrator::up`, insert a second session through the ORM, assert both read back as correct `Session` values. This is the safety net for existing user data.

**R7 — CLI becomes async.**
`nerd/src/main.rs`: `#[tokio::main] async fn main()`; every `match` arm `.await`s its nerdtime-db call; the inline rusqlite blocks at `main.rs:355,388` move into nerdtime-db functions (they are duplicated logic — add proper `pub async fn`s and call them). `nerd/src/{advisor,devlog,github}.rs`: drop `rusqlite`, call the async nerdtime-db functions. `nerd/src/auth.rs` (and any other `reqwest::blocking`): convert to async reqwest (`.send().await`, `.json().await`). The TUI (`nerd/src/tui/`) stays as-is; crossterm's `event-stream` is already async-friendly — if the TUI spawns blocking calls, adapt minimally to keep compiling.

**R8 — MCP becomes properly async.**
`nerdtime-mcp/src/state.rs`: `AppState` holds `DatabaseConnection` instead of the sync connection; tool handlers in `nerdtime-mcp/src/tools/*.rs` become async where needed and call the async nerdtime-db functions. Remove any `spawn_blocking`/mutex shims that existed only to wrap sync rusqlite.

**R9 — MCP tests stay green.**
The 11 MCP tests must pass with the async store (they spawn the binary — behavior must be unchanged).

**R10 — Rewrite the DB-level CLI tests.**
`nerd/tests/sessions.rs` (and siblings that use `Connection::open` + `rusqlite::params!`) — convert to the async SeaORM API: open a temp SQLite file (or `sqlite::memory:`) via `SqliteConnectOptions`, `Migrator::up`, then call the async functions. Keep every assertion identical. These tests currently bypass the config dir via a temp DB file — preserve that isolation property.

**R11 — Phase gate.**
- `cargo fmt --all -- --check` clean; `cargo clippy --all-features -- -D warnings` clean.
- `cargo test -p nerd -p nerdtime-mcp -p nerdtime-db -p nerdtime-core` green; `cargo test -p nerdtime-api` still green (untouched).
- `grep -rn rusqlite */Cargo.toml Cargo.toml` → no hits; `grep -rn rusqlite --include="*.rs" .` → no hits.
- Manual: `nerd start smoke && nerd status && nerd stop` against a temp config dir works.
- PR description must include the async function inventory (old sync name → new async name) for review.

## Acceptance criteria

Per R1-R11 above; the two greps returning nothing is the hard gate. The existing `data.db` on the developer machine (or a copy) upgrades in place with no data loss — prove with the R6 compat test, not by running against the real DB.

## Pitfalls

- **Do not change behavior or output formats** — the CLI tests compare output strings.
- SQLite timestamps are TEXT; SeaORM `DateTime<Utc>` maps to RFC3339 — verify against the legacy write format before writing the compat fixture.
- `Insert` without `.exec_with_returning()` returns only affected-rows on SQLite — use it or a follow-up `find` wherever the inserted row is needed.
- `dirs::config_dir()` behavior is unchanged — do not add env overrides here (spec 05 handles test isolation).
- tokio: the CLI needs `rt-multi-thread` (reqwest + potential TUI); don't silently use `current_thread`.
- Keep the `.rustfmt.toml` `max_width = 100`; run `cargo fmt` after each file.
- If a query's semantics are ambiguous (ordering, NULL handling), read the old SQL and preserve it byte-for-byte in behavior — the tests are the oracle.

## Commits

1. `chore: add sea-orm deps, drop rusqlite`
2. `feat: SeaORM entities for local schema`
3. `refactor: nerdtime-db on SeaORM (async)`
4. `feat: sea-orm-migration for local schema with legacy upgrade`
5. `test: legacy DB fixture readable after ORM migration`
6. `refactor: async CLI with SeaORM-backed store`
7. `refactor: MCP server on async SeaORM store`
8. `test: convert DB-level CLI tests to async SeaORM`
