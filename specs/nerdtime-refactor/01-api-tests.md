# Spec 01 — Restore Green CI

- **Phase:** 0 · **Branch:** `fix/api-tests` · **Depends on:** none
- **Goal:** `cargo test -p nerdtime-api` compiles and passes; CI `Test: API` job goes green.

## Background

`Cargo.lock` pins `axum-test 17.3.0` (deliberate — do not downgrade), whose `add_header` takes `(name, value)` as two arguments. The test suite passes a pre-built tuple, so the suite does not compile (19 errors). Additionally, request-test payloads use non-UUID session ids that serde rejects with 422 — the suite would fail at runtime even after the compile fix. Root-caused by review; fix only the tests in this phase.

## Scope

**In:** `nerdtime-api/tests/**`. **Out:** all source in `nerdtime-api/src/**` — if a test exposes an app bug (e.g. a 500 where 200 is expected), document it in the PR description and move on; it belongs to a later spec.

## Requirements

**R1 — `auth_header` returns a `HeaderValue`.**
File: `nerdtime-api/tests/requests/prepare_data.rs` (~line 57).

```rust
pub fn auth_header(token: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("Bearer {}", token)).unwrap()
}
```

**R2 — Update every call site.**
Grep `add_header(prepare_data::auth_header(` across `nerdtime-api/tests/requests/` (~11 sites in `billing.rs` and `sessions.rs`). Convert each to:

```rust
.add_header("authorization", prepare_data::auth_header(&user.token))
```

Also fix any remaining `add_header(tuple)` calls that don't go through the helper.

**R3 — Fix the `ctx` typo.**
`nerdtime-api/tests/requests/auth.rs:151` — the closure parameter is named `_ctx` but the body references `ctx`. Rename the parameter to `ctx`.

**R4 — Remove the unused `insta` import** in the same test file if present.

**R5 — Real UUIDs in sync payloads.**
`nerdtime-api/tests/requests/sessions.rs` — replace string ids like `"sync-test-1"` and `"limit-test-{i}"` (lines ~32-43, 68-73, 101-106, 134-139, 168-172) with valid `uuid::Uuid` values: `uuid::Uuid::new_v4().to_string()` per request, or fixed valid UUIDs per test. Assertions that reference the sent id must keep working (use the same variable you generated).

**R6 — Suite actually green.**
Run the full API suite (`make db-dev` first):

```bash
DATABASE_URL=postgres://loco:loco@localhost:5432/nerdtime-api_test cargo test -p nerdtime-api -- --nocapture
```

The suite hasn't run in weeks — it will likely surface more failures (assertion drift, response-shape changes). Fix test-level issues; log app-level issues in the PR description per Scope.

## Acceptance criteria

- `cargo test -p nerdtime-api --no-run` → 0 errors.
- Full API suite passes (with PostgreSQL running).
- `cargo test -p nerd -p nerdtime-mcp` still green (untouched by this phase).
- CI `Test: API` job green on the branch.

## Pitfalls

- Do **not** touch `Cargo.lock` or downgrade `axum-test`.
- Do **not** modify `prepare_data.rs`'s registration/login helpers unless broken — they are shared fixtures.
- `cargo test --workspace` from the repo root may still fail for unrelated reasons (e.g. missing Redis) — the acceptance gate is the per-crate command above plus CI.

## Commit

`fix: update API tests for axum-test 17 and real UUID payloads`
