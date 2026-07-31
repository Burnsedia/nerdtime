# Spec 04 — Command Pattern (shared CLI + MCP operations)

- **Phase:** 3 · **Branch:** `refactor/command-pattern` · **Depends on:** spec 03
- **Goal:** one `Command` trait and one struct per operation in a new `nerdtime-commands` lib crate; the CLI becomes a thin dispatcher; the MCP tools construct and execute the same commands. This deletes the duplicated logic between `nerd/src/*` and `nerdtime-mcp/src/tools/*` and fixes the MCP correctness gaps (plan C14) by construction.

## Current duplication (verified)

- `nerd/src/main.rs` has a ~1000-line clap `Commands` enum + match: `Start`, `Stop`, `Status`, `Sync`, `Log`, `Login`, `Signup`, `Logout`, `Config`, `Heatmap`, `Insights`, `Devlog` (subcommands), `Task(TaskCommands: Add/List/Matrix/Complete/Cancel/Edit/...), `Estimate`, `Summary`, `WhatShouldIWorkOn`, `Tui`.
- `nerdtime-mcp/src/tools/` re-implements a subset: `sessions.rs` (start_tracking, list_sessions, get_stats, sync), `tasks.rs` (task_list, task_create, task_matrix), `devlog.rs` (devlog_log, devlog_query, devlog_generate), `advisor.rs` (advisor).
- Known divergences to fix while porting: unbounded/negative `limit` (`LIMIT -1`), `get_stats` ignoring `days`/`project`, `devlog_query` ignoring `limit`, `task_matrix` showing completed tasks (CLI filters `active`), duplicated Eisenhower quadrant mapping with divergent constants (CLI q1→(5,5), MCP q1→(4,4)), estimates silently dropped, `task_id` never resolved.

## Requirements

**R1 — Scaffold the crate.**
`nerdtime-commands/Cargo.toml`: deps `nerdtime-db`, `nerdtime-core`, `sea-orm`, `clap` (derive), `async-trait`, `anyhow`; dev-deps `tempfile`, `tokio` (macros, rt-multi-thread). `license = "AGPL-3.0-only"`. Register in the workspace `Cargo.toml`. Modules:

```rust
// src/lib.rs
pub mod command;
pub mod commands;
pub mod context;

// src/context.rs
pub struct AppContext {
    pub db: sea_orm::DatabaseConnection,
    pub config: nerdtime_db::Config, // existing config type after spec 03
}

// src/command.rs
#[async_trait::async_trait]
pub trait Command {
    type Output;
    async fn execute(&self, ctx: &AppContext) -> Result<Self::Output>;
}
```

**R2 — Port start/stop/status as the template** (first commit).
`commands/{start,stop,status}.rs`: structs derive `clap::Args` with the exact flags the CLI currently has (read the current `Commands::Start` etc. in `nerd/src/main.rs` — project, `-d/--desc`, `-t/--task`, `-e/--estimate`, `-l/--label`, `-i/--issue` for Start; whatever Stop/Status take), implement `Command`, and call the async nerdtime-db functions from spec 03. `StartCommand::Output = Session`, `StopCommand::Output = Session`, `StatusCommand::Output = Option<Session>`.

**R3 — Port every remaining operation.**
Commands: `SyncCommand`, `LogCommand` (list + filters), `HeatmapCommand`, `InsightsCommand`, `DevlogNewCommand`, `DevlogListCommand`, `DevlogQueryCommand`, `DevlogEditCommand`, `DevlogShowCommand`, `DevlogGenerateCommand`, `DevlogCacheCommitCommand`, `TaskCommand` (enum over Add/List/Matrix/Complete/Cancel/Edit/Estimate — map 1:1 from `TaskCommands`), `SummaryCommand` (label aggregation), `WhatShouldIWorkOnCommand` (advisor). Move the execution logic from `nerd/src/main.rs`, `nerd/src/devlog.rs`, `nerd/src/tasks.rs`, `nerd/src/insights.rs`, `nerd/src/advisor.rs` into the structs.
**Stay in the CLI** (interactive/presentation only): `Login`, `Signup`, `Logout`, `Config`, `Tui`, and all printing/colored output. Commands return typed `Output`; the CLI formats it.

**R4 — C14 correctness fixes (mandatory while porting).**
- `LogCommand`/`ListSessions`: clamp `limit` to `1..=100`; reject negative.
- `StatsCommand`/`get_stats`: wire `days` and `project` into the query (add the parameters to the nerdtime-db stats function if missing).
- `DevlogQueryCommand`: honor `limit` (`limit.min(50)` into `search_devlog_entries`).
- `TaskMatrixCommand`: filter to active tasks (`list_tasks(..., Some("active"))` — mirror `nerd/src/main.rs:622`).
- Add `quadrant_to_urgency_importance(q) -> (u8, u8)` to `nerdtime-db/src/tasks.rs` (single source of truth; verify the CLI's current constants at `main.rs:746-757` and make the helper match — CLI behavior wins).
- `parse_duration` errors: return a `Command` error, don't silently drop.
- Resolve `task_id` via `nerdtime_db::resolve_task_id` before starting (mirror the CLI).

**R5 — CLI rewired as a thin dispatcher.**
`nerd/src/main.rs`: `Commands` enum variants flatten into or hold the command structs (e.g. `Start(StartCommand)`); `main` becomes: parse → load config → `AppContext { db: nerdtime_db::connect().await?, config }` → `cmd.execute(&ctx).await` → print. Keep `#[tokio::main]` from spec 03. Delete the now-unused logic modules if fully absorbed (check `nerd/src/{tasks,insights,advisor}.rs` — move, don't copy; the CLI must no longer contain a second implementation).

**R6 — MCP dispatches through commands.**
`nerdtime-mcp/src/tools/*.rs`: each handler constructs the matching command struct and calls `execute` on an `AppContext` built from `AppState` (keep the config-dir DB; keep the `state.conn` field only if still needed for `mark_synced`-style flows — prefer commands everywhere). Tool → command mapping: start_tracking→`StartCommand`, list_sessions→`LogCommand`, get_stats→`StatsCommand`, sync→`SyncCommand`, advisor→`WhatShouldIWorkOnCommand`, task_list/create/matrix→`TaskCommand`, devlog_log/query/generate→devlog commands. Remove the now-dead local logic (including the raw-label path from spec 02 R4 — the command path JSON-encodes).

**R7 — Unit tests.**
`nerdtime-commands/tests/commands.rs`: in-memory DB (`sqlite::memory:` via `SqliteConnectOptions`), `Migrator::up`, build `AppContext`. Happy paths: Start→Stop round-trip (assert `ended_at` set, duration ≥ 0); AddTask→ListTasks ordering + Matrix filters completed; DevlogNew→Query with tags and limit; SyncCommand against a mock server (200 → rows synced; 500 → unsynced). Every command gets at least one test.

## Acceptance criteria

- `cargo test -p nerdtime-commands` green (new tests).
- `cargo test -p nerd` green — the 47 existing CLI tests pass through the new dispatcher unchanged (they are the behavior oracle).
- `cargo test -p nerdtime-mcp` green — tools behave identically, now with bounded limits and real filters.
- Behavior parity spot-check: run `nerd task matrix` and the MCP `task_matrix` tool against the same temp DB → same rows (both filtered to active).
- `grep -rn "rusqlite\|Connection::open" nerd/src nerdtime-commands nerdtime-mcp/src` → no hits.
- fmt + clippy clean.

## Pitfalls

- `clap::Args` on command structs: keep flag names/shorts identical to today or user muscle-memory breaks — the CLI tests (assert_cmd) will catch regressions.
- `async_trait` — needed because `Command::execute` is async over a reference; if a future refactor makes commands own their context, drop it then.
- `DevlogEditCommand` opens `$EDITOR` — that's process I/O, fine in a command; keep it, but the command must return the saved entry.
- The TUI stays in `nerd`; do not move `ratatui` code into commands.
- Sync URL construction must stay `{api_url.trim_end_matches('/')}/sync` (spec 02 R1) — the shared `SyncCommand` is where it now lives; the CLI and MCP both use it.

## Commits

1. `feat: commands crate with Command trait, context, and start/stop/status`
2. `feat: port all CLI operations to command structs`
3. `refactor: CLI as thin command dispatcher`
4. `refactor: MCP tools dispatch through shared commands`
5. `fix: clamp limits, wire filters, resolve task ids in shared commands`
6. `test: command-level integration tests on in-memory DB`
