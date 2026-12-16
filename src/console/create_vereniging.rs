// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::encryption;
use crate::models::{
    Account, AuditAction, AuditRecord, Boekjaar, Commissie, Length, Role, RoleKind, User, Vereniging, VerenigingId,
};

/// Create a vereniging with the account of its first penningmeester, its first boekjaar and its
/// commissie Algemeen.
#[command("vereniging:create")]
async fn create_vereniging(
    /// The name of the vereniging.
    name: String,
    /// The name of the first penningmeester.
    penningmeester: String,
    /// The e-mail address of the first penningmeester.
    email: String,
    /// The first day of the first boekjaar, as the statuten set it (for example 2026-09-01).
    boekjaar_start: Date,
    /// The last day of a first boekjaar that runs from the founding and lasts longer or shorter
    /// than twelve months.
    #[arg(long)]
    first_ends_on: Option<Date>,
    console: &mut Console,
) -> laravel::Result<()> {
    // The id comes first, because the new row must already belong to the current vereniging.
    let id = db::query!("SELECT nextval('verenigingen_id_seq')")
        .scalar::<VerenigingId>()
        .await?
        .or_abort(500)?;

    id.scope(async || {
        create!(Vereniging { id, name }).await?;
        encryption::create_data_key(id).await?;
        let user = User::register(id, &penningmeester, &email).await?;
        let role = create!(Role {
            user_id: user.id,
            kind: RoleKind::Penningmeester,
            may_book: true
        })
        .await?;
        let length = first_ends_on.map_or(Length::TwelveMonths, |ends_on| Length::Until {
            ends_on,
            statuten_on: boekjaar_start,
        });
        Boekjaar::open_first(boekjaar_start, length).await?;
        Account::create_default().await?;
        create!(Commissie {
            name: "Algemeen",
            standard: true
        })
        .await?;

        AuditRecord::write(None, AuditAction::RoleGranted, role.id, Some("vereniging:create")).await
    })
    .await?;
    console.success(format!("Vereniging `{id}` created."));

    Ok(())
}
