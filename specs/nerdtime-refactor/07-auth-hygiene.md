# Spec 07 — Auth Hygiene

- **Phase:** 6 · **Branch:** `fix/auth-hygiene` · **Depends on:** spec 01 (backend-only; may run in parallel with specs 03/04)
- **Goal:** close the auth gaps found in review: magic-link bypassing the verified-email gate, a demo domain allowlist, non-expiring verification tokens, no rate limiting, enumeration side-channels, and panic-prone model code.

## Background (verified findings, plan C7/C12/C15)

- `magic_link_verify` (auth.rs:226-245) issues a JWT without checking `email_verified_at` — the M7 gate `login` enforces (auth.rs:159-165) is bypassable.
- Magic-link only accepts `@example.com` / `@gmail.com` (auth.rs:203-210, case-sensitive regex) — every other registered domain cannot use it.
- `find_by_verification_token` (users.rs:104-117) never expires tokens; `verified()` never clears them — a leaked link works forever and replays.
- No rate limiting on any auth endpoint (auth.rs:279-291).
- `register` (auth.rs:56-66) returns 200-empty on every failure.
- `login` short-circuits on missing user before the Argon2id compare — timing leaks account existence.
- `current` (auth.rs:177-180) returns 500 for a deleted user.
- `before_save` (users.rs:35-59) can panic on `ActiveValue::NotSet`; dead `find_by_api_key` + `Authenticable` impl.

## Requirements

**R1 — Magic-link enforces the verified-email gate; remove the allowlist.**
- `magic_link_verify`: after resolving the user, apply the same `email_verified_at` check `login` uses (read auth.rs:159-165 and mirror it).
- Delete the domain-allowlist machinery: `EMAIL_DOMAIN_RE` / the `get_allow_email_domain_re()` helper and its use at auth.rs:203-210. Passwordless login then works for any registered, verified email.
- Case-normalize emails at registration/lookup (`to_lowercase()`) — check whether `users::find_by_email` already normalizes; if not, normalize at the `register`/`login`/`magic_link` boundaries.
- Optional (skip unless trivial): a config block `settings.auth.magic_link_domains: []` meaning "allow all".

**R2 — Verification tokens expire and are consumed.**
- `find_by_verification_token` (users.rs:104-117): add a 24h expiry — compare `email_verification_sent_at` against `Utc::now()` (mirror `find_by_reset_token` at users.rs:160-190). Expired → treat as not found (same error path, no leak).
- `verified()`: after setting `email_verified_at`, set `email_verification_token = ActiveValue::Set(None)`.
- Fold the `Local::now()` → `Utc::now()` swap in this file into this commit (lines ~136, ~174, ~310, ~328, ~343, ~383).

**R3 — Rate limit the auth endpoints.**
Check whether loco-rs 0.16 ships rate limiting (`grep -rn "rate" ~/.cargo/registry/src/*/loco-rs-*/src/`). If yes, use it on `/api/auth/*`. If no, add `tower-governor` to `nerdtime-api/Cargo.toml` and apply it to the `/api/auth` prefix in `src/app.rs` (per-IP; per-email is a bonus if the middleware supports keying). Manual verify: 30 rapid `POST /api/auth/login` calls → a 429 appears; the normal flow (register → verify → login) is unaffected.

**R4 — Register reports failures.**
`register` (auth.rs:56-66): match the error —
```rust
Err(ModelError::EntityAlreadyExists {}) => return bad_request("an account with this email already exists"),
Err(ModelError::msg(msg)) if msg.contains("password must be") => return bad_request(&msg),
Err(err) => { tracing::error!(...); return Err(Error::InternalServerError); }
```
(Verify the actual `ModelError` variants in the pinned loco version.) Keep create-then-mail ordering (user exists even if SMTP fails; `resend-verification-mail` covers it) and log loudly when the welcome mail fails — do not roll back the user.

**R5 — Login timing side-channel.**
`login` (auth.rs:141-156): when `find_by_email` returns not-found, run `verify_password` against a **static dummy Argon2id hash** (constant, of a known password, hardcoded in the test/helper module), then return the uniform error. This equalizes timing without adding a DB round-trip.

**R6 — `current` maps deleted users to 401.**
`current` (auth.rs:177-180): catch `EntityNotFound` → `unauthorized()` instead of a 500.

**R7 — `before_save` panic guard + dead code removal.**
- `users.rs:35-59`: make validation resilient to `ActiveValue::NotSet` (e.g. `self.name.take()` returns `Option`, skip validation for unset fields — match how the reset/verify flows update partial models).
- Remove `find_by_api_key` + the `Authenticable` impl (users.rs:62-79) if truly unreferenced (`grep -rn "find_by_api_key\|Authenticable" nerdtime-api/src` → only the definition). If referenced anywhere, keep and note it.

## Acceptance criteria

- Auth request tests green; add/update tests:
  - register `test@example.org` (a non-allowlisted domain) → verify → magic link → login works (guards R1).
  - verification link older than 24h → rejected; second use of a consumed token → rejected (guards R2).
  - `current` with a deleted user → 401 (guards R6).
  - register with an existing email → 400 (guards R4).
- `cargo test -p nerdtime-api` fully green; fmt + clippy clean.
- Rate limiting verified manually (R3) — a scripted 30-request burst, noted in the PR description.

## Pitfalls

- Do not weaken the existing M7 gate in `login` — R1 only makes magic-link match it.
- Argon2id dummy hash: must be a **valid** Argon2id PHC string (generate once with the same params the model uses; the cost should be comparable to real hashes or the side-channel returns).
- Email normalization: changing stored emails is a migration — normalize only at input boundaries unless the model already stores lowercase.
- `verify_password` for a nonexistent user must not hit the DB twice (the dummy-hash path replaces the early return, not adds work).

## Commits

1. `fix: magic-link enforces verified-email gate, drop domain allowlist`
2. `fix: verification tokens expire in 24h and are consumed on use`
3. `feat: rate-limit auth endpoints`
4. `fix: register returns proper errors, login timing equalized`
5. `fix: current maps deleted users to 401, before_save partial-update guard`
