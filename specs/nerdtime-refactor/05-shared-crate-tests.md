# Spec 05 — Test the Shared Crates + Isolate MCP Tests

- **Phase:** 4 · **Branch:** `test/shared-crates` · **Depends on:** spec 04
- **Goal:** real test coverage for `nerdtime-core` and `nerdtime-db` (currently **zero tests**), and stop the MCP test suite from writing to the real user database.

## Background

The MCP test suite spawns the real binary, which resolves its DB via `dirs::config_dir()` (`nerdtime-db/src/connection.rs`) — on macOS that is `~/Library/Application Support/nerdtime/data.db`. A review run wrote `test-proj` / `list-test` sessions into the developer's live store. The CLI DB-level tests are already isolated (they open a temp file directly), but they were converted to async in spec 03 — the MCP tests need their own isolation.

## Requirements

**R1 — `nerdtime-core` serde contracts.**
Create `nerdtime-core/tests/serde_roundtrip.rs`:
- `Session` JSON round-trip: serialize → deserialize → equal (include `None` optional fields and set `is_synced`).
- `DevlogEntry` round-trip; assert `tags` serializes as a JSON array.
- `TaskRow` round-trip.
- Assert a serialized `Session` with `is_synced: false` **omits** the field (wire-compat contract with the API) — after spec 09 merges `SyncPayload`, adjust if the serde attributes change.

**R2 — `nerdtime-db` lifecycle + stats math.**
Create `nerdtime-db/tests/sessions.rs` and `nerdtime-db/tests/stats.rs` (async, temp-file DBs):
- start → status shows it; start again (already active) → error, first session intact; stop → `ended_at` set; stop with nothing active → error.
- `list_sessions` ordering and limit; `mark_synced` returns the unsynced count and flips only unsynced rows.
- `heatmap_data`: fixed timestamps (no `now()`!) spanning multiple weeks, including a session crossing midnight and a session on a DST-transition day (use explicit RFC3339 strings with offsets). Assert the week×hour grid cell placement.
- `insights_data(days, project)`: fixed timestamps; assert totals, per-project filtering, and a day with zero sessions.
- `label_summary`: sessions with JSON-encoded labels (spec 02 R4 helper) — assert per-label totals; a session with `labels = "[]"` doesn't break the query.
- `parse_duration` / `fmt_duration` round-trips: `"2h"`, `"90m"`, `"1h30m"`, garbage input → error.

**R3 — MCP test isolation.**
`nerdtime-mcp/tests/mcp.rs`:
- Before spawning the binary in each test, set the environment variable `dirs::config_dir()` honors for a temp dir. On macOS that is `HOME` (`$HOME/Library/Application Support`); verify against the platform and set it in the `Command`'s env (`cmd.env("HOME", tempdir.path())` or the equivalent). Each test gets its own `tempfile::TempDir`.
- Assert on **actual result text** (e.g. tool result contains the session id / project name), not merely "any response" — `test_mcp_sync` currently passes on failures.
- Remove the bogus `"q1": true` argument from `test_mcp_advisor_decide` (the schema ignores it).
- Add a test: sync tool against an unreachable URL → tool returns an error result and sessions remain unsynced (guards spec 02 R1).

**R4 — Clean up the polluted live DB (with user confirmation).**
The review run left `test-proj` / `list-test` sessions in the developer's real `data.db`. **Do not touch the DB automatically.** Steps:
1. Run a read-only query listing the suspect sessions (project names `test-proj`, `list-test`, and any session whose id matches the review timestamps) — print the list.
2. Ask the user to confirm deletion, then delete via the ORM's `delete_session` (or SQL) on a backup of the DB first.
3. This is a one-off manual task — it may be done at the start or end of this phase; note the outcome in the PR description.

## Acceptance criteria

- `cargo test -p nerdtime-core` and `cargo test -p nerdtime-db` green with real assertions (no `#[ignore]`, no vacuous tests).
- `cargo test -p nerdtime-mcp` green and provably isolated: run it once with a sentinel file placed at the real `data.db` path (e.g. a session row `sentinel-proj`), assert the sentinel is untouched afterward. Remove the sentinel after the check.
- `cargo test -p nerd` still green.
- fmt + clippy clean.

## Pitfalls

- **Never** run the MCP suite without the HOME override — the whole point of R3 is that a forgotten override cannot happen again; consider a `#[ctor]`-style setup or a shared helper `spawn_isolated_binary()` that every test uses.
- Fixed timestamps: use `chrono::TimeZone` (`Utc.with_ymd_and_hms(...)`) with explicit offsets; DST math must not depend on the machine's local timezone (spec 09 makes everything Utc — write the tests so they pass regardless).
- `tempfile::TempDir` must outlive the spawned process (keep it in scope).
- Tests run in parallel by default — each test needs its own temp dir; do not share paths.

## Commits

1. `test: cover core serde contracts`
2. `test: cover DB lifecycle, heatmap/insights math with fixed timestamps`
3. `test: isolate MCP tests from the real config dir`
4. `chore: remove review-polluted test sessions from local DB (manual)`
