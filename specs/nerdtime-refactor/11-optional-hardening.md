# Spec 11 — Optional Repo Hardening

- **Phase:** 10 · **Branch:** `chore/repo-hardening` · **Depends on:** spec 01 (needs green CI) — **confirm with the user before starting; both requirements touch repo settings / shared tooling**
- **Goal:** make the repo's guardrails match its CI reality.

## Background

- CI runs three checks (Format, Clippy, Test: API — see `.github/workflows/ci.yml`) but master has no branch protection; a red master is currently possible and has happened (5 consecutive red pushes before spec 01).
- `make test` runs `cargo test --workspace`, which mixes per-crate results and dies on the API crate when PostgreSQL isn't running — the same failure mode that made the broken API suite invisible.

## Requirements

**R1 — Branch protection on `master` (needs repo admin).**
Via `gh api` (see the github-repo-management skill §6):

```bash
gh api repos/Burnsedia/nerdtime/branches/master/protection \
  --method PUT \
  -f required_status_checks[strict]=false \
  -f required_status_checks[contexts][]=Format \
  -f required_status_checks[contexts][]=Clippy \
  -f required_status_checks[contexts][]=Test \
  -f enforce_admins=true \
  -f required_pull_request_reviews[required_approving_review_count]=1 \
  -f required_pull_request_reviews[dismiss_stale_reviews]=true
```

(Adjust the job/context names to what `.github/workflows/ci.yml` actually defines; confirm the exact repo slug with `git remote get-url origin` — do not assume `Burnsedia/nerdtime`.) Verify with `gh api repos/<owner>/<repo>/branches/master/protection`. If the user lacks admin rights, produce the command for them instead of failing.

**R2 — `make test` runs the same gates as CI.**
Replace the single `cargo test --workspace` target with per-crate targets that mirror CI (and keep a `make test-all` that requires PostgreSQL + Redis):

```make
test:
	cargo fmt --all -- --check
	cargo clippy --all-features -- -D warnings
	cargo test -p nerdtime-core -p nerdtime-db -p nerdtime-commands -p nerd -p nerdtime-mcp
```
The API crate stays behind `make test-api` (documented: needs `make db-dev`) so local `make test` never silently skips or silently dies on it. Keep existing targets' names where scripts depend on them.

## Acceptance criteria

- R1: `gh api .../branches/master/protection` returns the configured rules; a force-push to master is rejected (do not actually force-push — verify via the API response `enforce_admins`).
- R2: `make test` exits 0 on a clean tree **without** PostgreSQL running; `make test-api` documented next to `make db-dev` in the Makefile header.
- CI still green after the workflow/`make test` change (workflow unchanged unless job names changed).

## Pitfalls

- Do not create the protection rule without confirming the required-context names — a typo makes CI permanently "pending" and blocks every PR.
- `make test` must stay fast (no API crate → no Postgres dependency); the 47 CLI tests plus new command/db tests should stay well under a minute.
- This phase touches repo settings — anything you cannot change (admin-only) must be handed to the user as an exact command, not skipped silently.

## Commits

1. `chore: protect master with CI status checks and review requirement`
2. `chore: make test mirrors CI gates, API tests behind test-api`
