// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Export en opzeggen, and the full export of a boekjaar as a ZIP
//! (docs/ARCHITECTURE.md 4.11).

mod archive;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::{AuditAction, AuditRecord, BoekjaarId, Boekjaren, LedgerPolicy, RolePolicy, User};

/// Picks the boekjaar to export.
#[laravel::query]
pub struct ExportQuery {
    boekjaar: Option<BoekjaarId>,
}

/// Shows the boekjaren to export, without one asked the one that holds today.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ExportQuery>,
) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;

    Ok(inertia::render(
        "Settings/Export",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            canExport => user.can(LedgerPolicy::export, ()).await?,
        },
    ))
}

/// Sends the full export of a boekjaar of the user's vereniging, and records who took it.
// NOTE: docs/ARCHITECTURE.md 4.11 ("Wie exporteert"): the penningmeester and the other
// bestuursleden export, and every export stands in the audit log.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
    request: Request,
) -> laravel::Result<Download> {
    user.authorize(LedgerPolicy::export, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, Some(id)).await?;
    let boekjaar = boekjaren.shown();
    let zip = archive::write(boekjaar, Locale::of(&request)).await?;
    AuditRecord::write(Some(user.id), AuditAction::BoekjaarExported, id.into(), None).await?;

    Ok(Download::new(format!("OpenCash {}.zip", boekjaar.label()), zip))
}
