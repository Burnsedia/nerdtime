// SPDX-License-Identifier: AGPL-3.0-only
use sea_orm_migration::prelude::*;

/// Adds unique constraints that close the TOCTOU races in the sync and
/// subscription flows:
///
/// - `idx_sessions_id_unique` — session ids are client-generated UUIDs; a
///   concurrent sync of the same id previously raced find-then-insert.
/// - `idx_subscriptions_user_id_unique` — one subscription row per user;
///   `find_or_create` races could previously produce duplicate rows.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_index(
            Index::create()
                .name("idx_sessions_id_unique")
                .table(Alias::new("sessions"))
                .col(Alias::new("id"))
                .unique()
                .to_owned(),
        )
        .await?;

        m.create_index(
            Index::create()
                .name("idx_subscriptions_user_id_unique")
                .table(Alias::new("subscriptions"))
                .col(Alias::new("user_id"))
                .unique()
                .to_owned(),
        )
        .await?;

        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.drop_index(
            Index::drop()
                .name("idx_sessions_id_unique")
                .table(Alias::new("sessions"))
                .to_owned(),
        )
        .await?;

        m.drop_index(
            Index::drop()
                .name("idx_subscriptions_user_id_unique")
                .table(Alias::new("subscriptions"))
                .to_owned(),
        )
        .await?;

        Ok(())
    }
}
