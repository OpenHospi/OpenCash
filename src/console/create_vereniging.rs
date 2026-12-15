// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{AuditAction, AuditRecord, Role, RoleKind, User, Vereniging, VerenigingId};

/// Create a vereniging with the account of its first penningmeester.
#[command("vereniging:create")]
async fn create_vereniging(
    /// The name of the vereniging.
    name: String,
    /// The name of the first penningmeester.
    penningmeester: String,
    /// The e-mail address of the first penningmeester.
    email: String,
    console: &mut Console,
) -> laravel::Result<()> {
    // The id comes first, because the new row must already belong to the current vereniging.
    let id = db::query!("SELECT nextval('verenigingen_id_seq')")
        .scalar::<VerenigingId>()
        .await?
        .or_abort(500)?;

    id.scope(async || {
        create!(Vereniging { id, name }).await?;
        let user = create!(User {
            name: penningmeester,
            email
        })
        .await?;
        let role = create!(Role {
            user_id: user.id,
            kind: RoleKind::Penningmeester,
            may_book: true
        })
        .await?;

        AuditRecord::write(None, AuditAction::RoleGranted, role.id).await
    })
    .await?;
    console.success(format!("Vereniging `{id}` created."));

    Ok(())
}
