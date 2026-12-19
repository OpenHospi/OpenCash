// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus page of Koppelingen: the saved API key and how the last invoice sync ended
//! (docs/ARCHITECTURE.md 4.4).

use serde_json::{Value, json};

use crate::models::{CongressusInvoice, CongressusKey, VerenigingId};

/// When the key was saved and how the last sync ended, never the key itself; null without a key.
pub(super) async fn details(vereniging: VerenigingId) -> laravel::Result<Value> {
    let Some(key) = CongressusKey::of(vereniging).await? else {
        return Ok(Value::Null);
    };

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
    }))
}
