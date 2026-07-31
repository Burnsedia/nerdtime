# Spec 10 — Docs Sync

- **Phase:** 9 · **Branch:** `docs/update-agents` · **Depends on:** specs 02-09 (last — documents the finished state)
- **Goal:** AGENTS.md reflects the actual code, dependencies, and architecture; README/ROADMAP stale claims fixed. No product-copy rewrites.

## Background (verified drift)

- AGENTS.md:120 (and the DEVLOG) claim Stripe uses "raw `reqwest` calls… `hmac` + `sha2` + `hex`" — the code uses `async-stripe 0.41`.
- AGENTS.md "MCP Server (Planned)" section says it does not exist yet — it does (10 tools in `nerdtime-mcp/src/tools/`).
- AGENTS.md Quirks documents the `rusqlite`/`sqlx-sqlite`/`libsqlite3-sys` version constraint — rusqlite is gone after spec 03.
- The command list in AGENTS.md may lag the actual clap surface (e.g. `nerd status --json` from spec 08, `nerdtime-commands` crate).

## Requirements

**R1 — AGENTS.md updates (enumerate and fix each):**
1. Project intro: add `nerdtime-commands/` to the crate list with one line: "shared Command-pattern implementations of CLI/MCP operations".
2. Architecture section: note the CLI is async (`#[tokio::main]`, SeaORM-backed local store); update the data flow line (`nerd → nerdtime-commands → nerdtime-db`).
3. Commands section: verify each `cargo run -p nerd -- ...` line still exists in the clap surface; add `status --json`; fix any renamed flags.
4. Billing section: "raw reqwest calls to Stripe REST API (not the `stripe` crate)" → "`async-stripe` 0.41"; drop the `hmac`/`sha2`/`hex` claim (verify whether those deps remain for other purposes before removing the sentence entirely).
5. MCP section: replace "Planned / does not exist yet" with the real tool table — enumerate the 10 tools from `nerdtime-mcp/src/tools/` (start_tracking, list_sessions, get_stats, sync, advisor, task_list, task_create, task_matrix, devlog_log, devlog_query, devlog_generate) and note it shares `nerdtime-db` + the commands crate with the CLI.
6. Quirks: **delete** the rusqlite/bundled/libsqlite3-sys bullet; add "local store is SeaORM (sqlx-sqlite) — same ORM as the API (SeaORM + sqlx-postgres)".
7. API Endpoints table: verify every row against the controllers' `routes()` (billing endpoints exist per `billing.rs`; confirm `/api/auth/*` list matches); note `BILLING_ENABLED` is templated in config yamls (spec 06).
8. MCP/ORM mention in the "MCP Server (Planned)" tools list — remove the stale "proposed tools" block if it duplicates the now-real table.

**R2 — README / ROADMAP spot-check.**
- Fix demonstrably stale claims only: MCP status, Stripe notes, rusqlite mentions, plugin feature claims that spec 08 changed (auto-stop now works, status bar works, `--json`).
- Do **not** rewrite marketing copy, feature promises, or the business plan sections.
- Grep for `rusqlite` and "planned"/"soon" claims about MCP and fix each hit or justify keeping it in the PR description.

## Acceptance criteria

- `grep -rn "rusqlite" AGENTS.md README.md ROADMAP.md` → no hits.
- `grep -rn "raw.*reqwest\|hmac.*sha2" AGENTS.md` → no hits.
- AGENTS.md MCP section describes the actual 10 tools; the crate list includes `nerdtime-commands`; the command list includes `status --json`.
- No source files changed in this phase (docs only) — `git diff --stat` shows only `.md` files.

## Pitfalls

- AGENTS.md is the agent-facing contract — keep its structure (sections/headings) intact; only fix content.
- The migration note "New migration files go in `nerdtime-api/migration/src/`" stays true — the new `nerdtime-db/src/migration/` module deserves its own one-line mention in Quirks.
- Licensing section: unchanged (AGPL-3.0-only everywhere, including the new crate — verify `nerdtime-commands/Cargo.toml` actually carries `license`; if not, that's a spec 04 gap, fix it here as a docs-adjacent chore and note it).

## Commits

1. `docs: sync AGENTS.md with actual code, deps, and MCP surface`
2. `docs: fix stale claims in README and ROADMAP`
