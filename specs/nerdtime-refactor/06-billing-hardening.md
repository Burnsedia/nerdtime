# Spec 06 — Billing Hardening

- **Phase:** 5 · **Branch:** `fix/billing-edge-cases` · **Depends on:** spec 01 (backend-only; may run in parallel with specs 03/04)
- **Goal:** make Stripe webhook handling grant entitlements only on settled, verified payments; store the right objects; respect the subscription period; stop swallowing DB errors; cover it with signed webhook tests.

## Background (verified findings, plan C10/C15)

- `checkout.session.completed` hardcodes `status = "active"` + `tier = "pro"` without checking `payment_status` — SEPA/BACS/declined-card flows fire this event unpaid and still grant pro.
- `stripe_subscription_id` stores the **checkout session id** (`cs_...`) instead of the subscription id.
- Any `customer.subscription.*` event sets `tier = pro` without verifying the price/plan — subscriptions to *other products* on a shared Stripe account entitle users.
- `is_active()` (subscriptions.rs:133-135) ignores `current_period_end`; the free tier is always active, so canceled users keep syncing.
- Webhook uses `if let Ok(existing)` — DB errors are swallowed; Stripe never retries.
- No signed-webhook tests; `BILLING_ENABLED` not templated into config YAMLs.

## Requirements

**R1 — Grant pro only on settled payment.**
`nerdtime-api/src/controllers/billing.rs` (`EventType::CheckoutSessionCompleted`, ~lines 123-162):

```rust
if session.payment_status != Some(stripe::CheckoutSessionPaymentStatus::Paid) {
    tracing::info!(payment_status = ?session.payment_status,
        "checkout completed but not paid — not activating subscription");
    return format::json(serde_json::json!({"received": true}));
}
```

**R2 — Store the real subscription id.**
`session.subscription` is an `Expandable<Subscription>` — extract the `Subscription::id` when present and store it in `stripe_subscription_id`. If the expand is `Uninitialized`, fall back to fetching it or log-and-keep-processing (document the choice in a comment). Keep the checkout id if the schema has a column for it; otherwise drop it.

**R3 — Verify the price/plan on subscription events.**
In `CustomerSubscriptionUpdated` / `CustomerSubscriptionCreated` (billing.rs:163-190): read `sub.items[].price.id` and only grant `pro` when it equals `settings.price_id` (load via `BillingSettings`); apply a status allowlist (`active`, `trialing`, `past_due` → keep limited) and write the real status verbatim as today.

**R4 — `is_active()` respects `current_period_end`.**
`nerdtime-api/src/models/subscriptions.rs:133-135`:

```rust
pub fn is_active(&self) -> bool {
    if self.tier == "free" { return true; } // free tier stays open by default (see R8)
    let not_expired = self.current_period_end
        .map_or(true, |end| end > chrono::Utc::now());
    (self.status == "active" || self.status == "trialing") && not_expired
}
```

Unit test: `status = "active"` with `current_period_end` in the past → `false`; trialing with future end → `true`; free → `true`.

**R5 — Webhook error propagation.**
Replace `if let Ok(existing) = ...` in the webhook (billing.rs:147-161, 175-189, 198-205) with a match: `DbErr::RecordNotFound` (or `ModelError::EntityNotFound` — check the actual variant) → log + ignore; any other `Err` → `return Err(e.into())` so Stripe retries on 5xx. Add idempotency **comment** (not code): the 5-min signature tolerance bounds replay; a `processed_events` table is deferred until billing is live.

**R6 — `BILLING_ENABLED` env templating.**
`nerdtime-api/config/development.yaml` and `test.yaml` (the `settings.billing` block):

```yaml
enabled: {{ get_env(name="BILLING_ENABLED", default="false") }}
```

**R7 — Signed webhook tests + gating tests.**
Create `nerdtime-api/tests/requests/billing_webhook.rs`. Add to the CI `test-api` job env (`.github/workflows/ci.yml`): `BILLING_ENABLED: "true"`, `STRIPE_WEBHOOK_SECRET: "whsec_test"`.

HMAC helper (secret known in-test):

```rust
fn signed_event(body: &str, secret: &str) -> (String, String) {
    let ts = chrono::Utc::now().timestamp();
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("{ts}.{body}").as_bytes());
    (format!("t={ts},v1={}", hex::encode(mac.finalize().into_bytes())), body.to_string())
}
```

(`hmac`/`sha2`/`hex` go in dev-dependencies if not already there.) Tests:
- Missing signature → 400; forged signature → 400.
- `checkout.session.completed` with `payment_status = "paid"` + `client_reference_id` → subscription `pro`/`active`.
- **`payment_status = "unpaid"` → subscription stays `free`** (guards R1).
- `customer.subscription.deleted` → tier `free`, status `canceled`.
- Billing gating (billing enabled): a user with `tier = "free"` and billing on → `/api/sync` blocked (verify `require_subscription` in `sync.rs` behaves — read it first; if free is always allowed by design, assert that instead and document).
- IDOR regression: user B syncs a payload with user A's session id → A's row unchanged (pairs with spec 02 R3).

**R8 — Free-tier semantics decision (needs user input, do not guess).**
Read the current `require_subscription` gate in `nerdtime-api/src/controllers/sync.rs`. Two outcomes:
- If the user decides billing gates a real feature (e.g. sync beyond N sessions/month): implement the limit and gate.
- Otherwise (patron/voluntary model): keep free-always-allowed, add a code comment: `// free tier is always allowed (patron model) — gate here if billing ever gates a feature` and close the R4 unit-test expectations accordingly.
Ask the user via PR discussion if unclear — do not invent a paywall.

**R9 — Sync/stats nits (C15).**
- `payload_too_large` / `upsert_sync`: clamp or reject `ended_at < started_at` (negative durations).
- Cap sessions per sync request at 500 (reject with 413).
- `stats_by_user`: optional SQL aggregation; at minimum add a `LIMIT`-safe pagination note. Keep behavior identical unless a test proves otherwise.

## Acceptance criteria

- All R7 tests green with `BILLING_ENABLED=true STRIPE_WEBHOOK_SECRET=whsec_test cargo test -p nerdtime-api`.
- Full API suite green (billing disabled default path unchanged).
- fmt + clippy clean.

## Pitfalls

- `async-stripe` 0.41 type names: verify `CheckoutSessionPaymentStatus`, `Expandable<Subscription>`, and the price-id accessor against the crate source before writing code.
- Do not break the billing-disabled path (`BILLING_ENABLED=false` is the default and the self-host mode).
- The webhook must always return 200 quickly for Stripe's retry semantics — only return `Err` for genuine processing failures (R5).
- `config/development.yaml` templating: verify `get_env` with `default=` is supported by loco 0.16's config loader; if `required=true` is unsupported, emulate fail-fast in code (read `BillingSettings::from_settings` and the JWT boot path).

## Commits

1. `fix: grant pro only on settled payment`
2. `fix: store subscription id, verify price/plan on subscription events`
3. `fix: is_active respects current_period_end`
4. `fix: propagate webhook DB errors for Stripe retries`
5. `chore: template BILLING_ENABLED into config yamls`
6. `test: signed webhook and billing-gating tests`
7. `fix: clamp sync durations and cap batch size`
