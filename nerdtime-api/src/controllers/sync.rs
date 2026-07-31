// SPDX-License-Identifier: AGPL-3.0-only
use loco_rs::prelude::*;
use nerdtime_core::SyncPayload;
use uuid::Uuid;

use crate::models::{
    sessions,
    subscriptions::{self, BillingSettings},
};

/// Maximum lengths for user-supplied sync fields (rejects oversized payloads
/// before they reach the database).
const MAX_PROJECT_LEN: usize = 200;
const MAX_BRANCH_LEN: usize = 200;
const MAX_COMMIT_LEN: usize = 64;
const MAX_DESC_LEN: usize = 5000;
/// Upper bound for `?limit=` on list endpoints.
const MAX_LIMIT: u64 = 1000;

fn payload_too_large(session: &SyncPayload) -> bool {
    session.project_name.len() > MAX_PROJECT_LEN
        || session
            .branch_name
            .as_deref()
            .is_some_and(|v| v.len() > MAX_BRANCH_LEN)
        || session
            .commit_hash
            .as_deref()
            .is_some_and(|v| v.len() > MAX_COMMIT_LEN)
        || session
            .description
            .as_deref()
            .is_some_and(|v| v.len() > MAX_DESC_LEN)
}

async fn require_subscription(ctx: &AppContext, user_id: Uuid) -> Result<()> {
    let settings = BillingSettings::from_settings(&ctx.config.settings);
    if !settings.enabled {
        return Ok(()); // billing off — allow
    }

    let sub = subscriptions::Model::find_or_create(&ctx.db, user_id).await?;
    // Free tier is always allowed; paid tiers must have an active status.
    if sub.is_active() {
        Ok(())
    } else {
        Err(Error::Unauthorized(
            "an active subscription is required to sync".to_string(),
        ))
    }
}

pub async fn sync_sessions(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Json(payload): Json<Vec<SyncPayload>>,
) -> Result<Response> {
    let user_id = match Uuid::parse_str(&auth.claims.pid) {
        Ok(id) => id,
        Err(_) => return unauthorized("invalid user"),
    };

    require_subscription(&ctx, user_id).await?;

    for session in &payload {
        if payload_too_large(session) {
            return bad_request("session fields exceed the maximum allowed length");
        }
        sessions::Model::upsert_sync(&ctx.db, user_id, session).await?;
    }

    format::json(serde_json::json!({"status": "ok", "count": payload.len()}))
}

pub async fn list_sessions(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Query(params): Query<ListParams>,
) -> Result<Response> {
    let user_id = match Uuid::parse_str(&auth.claims.pid) {
        Ok(id) => id,
        Err(_) => return unauthorized("invalid user"),
    };

    require_subscription(&ctx, user_id).await?;

    let sessions = sessions::Model::find_by_user(
        &ctx.db,
        user_id,
        params.project.as_deref(),
        params.limit.unwrap_or(50).min(MAX_LIMIT),
    )
    .await?;

    format::json(sessions)
}

pub async fn get_stats(auth: auth::JWT, State(ctx): State<AppContext>) -> Result<Response> {
    let user_id = match Uuid::parse_str(&auth.claims.pid) {
        Ok(id) => id,
        Err(_) => return unauthorized("invalid user"),
    };

    require_subscription(&ctx, user_id).await?;

    let stats = sessions::Model::stats_by_user(&ctx.db, user_id).await?;
    format::json(stats)
}

pub async fn health() -> Result<Response> {
    format::json(serde_json::json!({"status": "ok"}))
}

#[derive(Debug, serde::Deserialize)]
pub struct ListParams {
    pub project: Option<String>,
    pub limit: Option<u64>,
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/sync", post(sync_sessions))
        .add("/sessions", get(list_sessions))
        .add("/stats", get(get_stats))
        .add("/health", get(health))
}
