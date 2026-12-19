// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus page of Koppelingen: the saved API key, how the last invoice sync ended, and the
//! members the member sync reads (docs/ARCHITECTURE.md 4.4).

use serde_json::{Value, json};

use crate::models::{
    Admission, CongressusInvoice, CongressusKey, Issuer, IssuerKind, Relatie, User, VerenigingId,
};

/// When the key was saved, how the last syncs ended and the member settings, never the key itself;
/// null without a key.
pub(super) async fn details(vereniging: VerenigingId) -> laravel::Result<Value> {
    let Some(key) = CongressusKey::of(vereniging).await? else {
        return Ok(Value::Null);
    };
    let (statuses, statuses_error) = match key.api().await?.member_statuses().await {
        Ok(listed) => (Some(listed.items), None),
        Err(error) => (None, Some(error.key())),
    };
    let issuer = Issuer::of(vereniging)
        .await?
        .is_some_and(|issuer| issuer.kind == IssuerKind::Congressus);

    Ok(json!({
        "savedAt": key.saved_at,
        "syncOutcome": key.sync_outcome,
        "syncedAt": key.synced_at,
        "syncAttemptedAt": key.sync_attempted_at,
        "refused": key.refused,
        "invoices": CongressusInvoice::query()
            .filter(CongressusInvoice::vereniging_id.eq(vereniging))
            .count()
            .await?,
        "members": {
            "statuses": statuses,
            "statusesError": statuses_error,
            "chosen": key.member_statuses,
            "signIn": key.members_sign_in,
            "issuer": issuer,
            "outcome": key.member_sync_outcome,
            "syncedAt": key.members_synced_at,
            "relaties": Relatie::query()
                .filter(Relatie::vereniging_id.eq(vereniging) & Relatie::inactive.eq(false))
                .filter(!Relatie::congressus_member_index.is_null())
                .count()
                .await?,
            "users": User::query()
                .filter(User::vereniging_id.eq(vereniging) & User::admitted_by.eq(Admission::Congressus))
                .filter(User::left_at.is_null())
                .count()
                .await?,
        },
    }))
}
