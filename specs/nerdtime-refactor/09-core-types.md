# Spec 09 — Type & Timezone Consistency

- **Phase:** 8 · **Branch:** `refactor/core-types` · **Depends on:** specs 03, 04 (async nerdtime-db + commands crate)
- **Goal:** one session type instead of two, UTC everywhere, and typed task dates — without breaking the wire format or any output.

## Background (verified findings)

- `nerdtime-core/src/lib.rs` defines both `Session` and `SyncPayload` — near-duplicate structs (the API's `sync.rs` takes `SyncPayload`; the local store and CLI use `Session`). Merging them removes the drift that caused spec 02 R2's data loss.
- `nerdtime-api/src/models/users.rs` mixes `chrono::offset::Local` with UTC `TimestampWithTimeZone` columns — timestamps flip between zones depending on which code path ran.
- `TaskRow.created_at` / `completed_at` are `String` (core/lib.rs:48-49) — consumers must parse ad hoc.

## Requirements

**R1 — Merge `SyncPayload` into `Session`.**
- Grep every use of `SyncPayload` first: `nerd/src/main.rs`, `nerd/src/tui/app.rs`, `nerdtime-mcp/src/tools/sessions.rs`, `nerdtime-api/src/controllers/sync.rs`.
- On `Session`, ensure `is_synced` is `#[serde(default, skip_serializing_if = "std::ops::Not::not")]` — serialized only when true (matches what the API accepts; `default` keeps deserialization compatible).
- Delete `SyncPayload`. Update the API's `sync.rs` to accept `Vec<Session>` (or keep the endpoint body type as an alias `pub type SyncPayload = Session;` if the route signature benefits — choose the simplest that compiles cleanly).
- Wire-compat proof: the pre-merge JSON shape must parse post-merge and vice versa — a request body written with the old shape (all fields present, `is_synced` absent) deserializes fine.

**R2 — UTC everywhere in the users model.**
`nerdtime-api/src/models/users.rs`: replace every `chrono::offset::Local::now()` with `Utc::now()` (lines ~136, ~174, ~310, ~328, ~343, ~383). If spec 07 ran first, verify no `Local` remains: `grep -rn "Local" nerdtime-api/src/models/users.rs` → no hits. Also sweep `nerdtime-api/src` for other `Local` uses and convert any that touch DB columns; leave `Local` only where a human-facing clock genuinely needs it (none expected).

**R3 — `TaskRow` dates as `DateTime<Utc>`.**
- `nerdtime-core`: `TaskRow.created_at` / `completed_at` → `DateTime<Utc>` (with the `chrono` serde feature already enabled).
- Grep consumers: `nerd/src/tasks.rs`, `nerdtime-mcp/src/tools/tasks.rs`, `nerd/src/main.rs` (`task list`/`matrix` output), `nerdtime-db/src/tasks.rs`.
- Convert at the SQLite boundary: the DB layer returns `DateTime<Utc>` parsed from the stored TEXT (parse via `DateTime::parse_from_rfc3339`), and the CLI's human formatter renders it exactly as it does today (`fmt` the same way the current `String` → display path does — verify byte-identical output with a golden test: run `nerd task list` before and after on the same temp DB).
- MCP note: tool input/output schemas derive from these types via `schemars` — verify `DateTime<Utc>` implements `JsonSchema` (schemars has chrono support behind a feature; enable it in `nerdtime-core`/`nerdtime-mcp` if needed).

## Acceptance criteria

- `cargo test --workspace` green (per-crate: nerd, nerdtime-commands, nerdtime-db, nerdtime-core, nerdtime-mcp, nerdtime-api).
- `grep -rn "SyncPayload" --include="*.rs" .` → no hits (or only the alias line if you chose the alias).
- `grep -rn "Local::now\|offset::Local" nerdtime-api/src` → no hits.
- `nerd task list` / `nerd task matrix` output byte-identical to pre-change (golden assertion in a test, or manual diff on a temp DB — put it in a test).
- A sync request body in the old wire shape still deserializes (test in nerdtime-api or nerdtime-core).

## Pitfalls

- Serde attributes on `Session`: `is_synced` omission-on-false is a **behavioral contract** — the API's sync controller and the CLI both rely on it; keep it.
- `TaskRow` date display: the CLI formats the `String` today — find the exact format function (`fmt_duration`-style helper or inline) and keep the rendered text identical; tests are the oracle.
- schemarsh: if `DateTime<Utc>` breaks the MCP schema generation, enable the chrono feature rather than reverting to `String`.
- Do not reformat the TUI output — `tui/app.rs` consumes `Session` fields; only the type change may ripple there, not the rendering.

## Commits

1. `refactor: merge SyncPayload into Session`
2. `refactor: Utc everywhere in the users model`
3. `refactor: TaskRow dates as DateTime<Utc>`
