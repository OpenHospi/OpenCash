// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Recommand page of Koppelingen: the team that receives the vereniging's e-invoices over Peppol
//! (docs/ARCHITECTURE.md 5.3).

use serde_json::{Value, json};

use crate::models::{RecommandConnection, RecommandDocument, RecommandFetch, User};

/// The team, the Peppol IDs of its companies, how the last fetch ended and the documents the reader
/// refused. Null while Recommand is not linked.
pub(super) async fn details(user: &User) -> laravel::Result<Value> {
    let vereniging = user.vereniging_id;
    let Some(connection) = RecommandConnection::of(vereniging).await? else {
        return Ok(Value::Null);
    };
    let peppol_id = match &connection.peppol_id {
        Some(sealed) => Some(connection.decrypt_text("peppol_id", sealed).await?),
        None => None,
    };
    let mut refused = Vec::new();
    for document in RecommandDocument::refused(vereniging).await? {
        refused.push(json!({
            "id": document.id,
            "sender": document.decrypt_sender().await?,
            "reason": document.reason,
            "fetchedAt": document.fetched_at,
        }));
    }

    Ok(json!({
        "team": connection.decrypt_text("team_name", &connection.team_name).await?,
        "connectedAt": connection.connected_at,
        "peppolId": peppol_id,
        "fetchedAt": connection.fetched_at,
        "outcome": connection.fetch_outcome,
        "fetching": RecommandFetch::running(vereniging).await?,
        "relink": connection.relink(),
        "refused": refused,
    }))
}
