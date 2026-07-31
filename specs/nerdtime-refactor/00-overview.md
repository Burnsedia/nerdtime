# Spec Set — nerdtime.dev Refactor (2026-07-31)

Consumes: `.hermes/plans/2026-07-31_005513-nerdtime-refactor.md` (v2, review-informed).

These specs are the implementation contract. Each numbered file is the spec for one phase, written to be executed by a fresh subagent with no conversation history. The plan is the rationale; the specs are the requirements. If they disagree, **the spec wins** — fix the plan, not the code.

## Execution model

- One fresh subagent per spec, in phase order (see dependency table).
- **Two-stage review after every phase:**
  - Stage A — spec compliance: walk each requirement number, mark pass/fail with evidence (file:line).
  - Stage B — code quality: the same gates as CI (fmt, clippy) plus a read of the diff for regressions.
- The `subagent-driven-development` skill referenced in the plan header does **not exist** in this profile — use the two-stage review above and the per-spec acceptance criteria instead.
- No phase starts until the previous one's PR is merged and CI is green.

## Dependency order

| # | Spec | Branch | Depends on |
|---|---|---|---|
| 01 | API tests green | `fix/api-tests` | — |
| 02 | Critical data-loss + prod config | `fix/critical` | 01 |
| 03 | rusqlite → SeaORM + async | `refactor/seaorm-sqlite` | 02 |
| 04 | Command pattern | `refactor/command-pattern` | 03 |
| 05 | Shared-crate tests + MCP isolation | `test/shared-crates` | 04 |
| 06 | Billing hardening | `fix/billing-edge-cases` | 01 (backend-only; may run in parallel with 03/04) |
| 07 | Auth hygiene | `fix/auth-hygiene` | 01 (backend-only; may run in parallel with 03/04) |
| 08 | Plugin fixes | `fix/plugins` | 04 (needs `nerd status --json` from... no — 08 includes that CLI flag itself; depends on 01 only if tests touch API) |
| 09 | Core types & timezones | `refactor/core-types` | 03, 04 |
| 10 | Docs sync | `docs/update-agents` | 02..09 (last — docs describe the finished state) |
| 11 | Optional hardening | — | 01 (needs green CI) |

## Cross-cutting conventions (mandatory in every phase)

1. **License:** every new or modified source file (`*.rs`) starts with `// SPDX-License-Identifier: AGPL-3.0-only` on line 1. `Cargo.toml` manifests carry `license = "AGPL-3.0-only"`.
2. **Format:** `cargo fmt --all -- --check` clean (`.rustfmt.toml` sets `max_width = 100`).
3. **Lint:** `cargo clippy --all-features -- -D warnings` clean.
4. **Git:** one branch per phase (names above), conventional commits (`feat:`/`fix:`/`refactor:`/`test:`/`docs:`/`chore:`), never force-push, never amend pushed commits. Review `git status` / `git diff` / `git log --oneline -5` before committing; stage only intended files.
5. **PR:** open via `gh pr create` (body: "Spec N — <phase title>. Closes phase N of the refactor plan."), wait for CI green, merge with `gh pr merge --squash --delete-branch`.
6. **Tests:** local API tests need PostgreSQL — `make db-dev` then `DATABASE_URL=postgres://loco:loco@localhost:5432/nerdtime-api_test cargo test -p nerdtime-api`.
7. **Scope discipline:** a spec's phase touches only the files listed in it. If an unrelated bug is discovered, note it in the PR description — do not fix it in that phase.
8. **Data safety:** never run tests against the real `~/.config/nerdtime/data.db` (or `~/Library/Application Support/nerdtime/data.db` on macOS). Any test that writes a DB must use a temp dir (see spec 05 R3).

## Definition of Done (all phases)

- [ ] All requirements numbered R1..Rn implemented, each evidenced by a code pointer in the PR description.
- [ ] Acceptance criteria pass (commands from the spec run and produce the stated output).
- [ ] Two-stage review completed; Stage A checklist and Stage B notes appended to the PR.
- [ ] fmt + clippy clean; affected test suites green; CI green on the branch.
- [ ] PR merged with `--squash`, branch deleted.

## Final verification matrix (whole program)

| Gate | Command | Expected |
|---|---|---|
| Format | `cargo fmt --all -- --check` | clean |
| Lint | `cargo clippy --all-features -- -D warnings` | clean |
| No rusqlite | `grep -rn rusqlite */Cargo.toml Cargo.toml` | no hits |
| CLI | `cargo test -p nerd` | 47+ pass (async) |
| Commands | `cargo test -p nerdtime-commands` | pass (new crate) |
| Shared crates | `cargo test -p nerdtime-core -p nerdtime-db` | pass (was 0 tests) |
| MCP | `cargo test -p nerdtime-mcp` | pass, isolated temp DB |
| API | `make db-dev && cargo test -p nerdtime-api` | pass (was compile error) |
| CI | `gh run list --limit 3` | all green |
