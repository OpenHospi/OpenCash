// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Export en opzeggen, and the full export of a boekjaar as a ZIP
//! (docs/ARCHITECTURE.md 4.11).

mod archive;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::{Streamed, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::task;
use tokio::sync::oneshot;

use crate::models::Locale;
use crate::models::{
    AuditAction, AuditRecord, BoekjaarId, Boekjaren, LeavePolicy, LedgerPolicy, RolePolicy, User, Vereniging, today,
};

/// Shows the export of the boekjaar the top bar shows, and the end date of a vereniging that
/// leaves.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let today = today()?;
    let read_only_until = vereniging.read_only_until(today)?;
    let can_leave = user.can(LeavePolicy::leave, ()).await?;

    Ok(inertia::render(
        "Settings/Export",
        props! {
            canExport => user.can(LedgerPolicy::export, ()).await?,
            leaving => serde_json::json!({
                "leavesOn": vereniging.leaves_on,
                "readOnlyUntil": read_only_until,
            }),
            canWithdraw => can_leave && vereniging.withdraws_on(today),
            canLeave => can_leave,
        },
    ))
}

/// Sends the full export of a boekjaar of the user's vereniging as it is written, and records who
/// took it.
// NOTE: docs/ARCHITECTURE.md 4.11 ("Wie exporteert"): the penningmeester, the other bestuursleden
// and the aspirant-penningmeester export, and every export stands in the audit log.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BoekjaarId>,
    request: Request,
) -> laravel::Result<Streamed> {
    user.authorize(LedgerPolicy::export, ()).await?;
    let boekjaar = Boekjaren::of(user.vereniging_id, Some(id)).await?.into_shown();
    AuditRecord::write(Some(user.id), AuditAction::BoekjaarExported, id.into(), None).await?;
    let locale = Locale::of(&request);
    let attachment = format!("attachment; filename=\"OpenCash {}.zip\"", boekjaar.label());

    Ok(Streamed::channel(move |sender| async move {
        let (done, written) = oneshot::channel();
        // The request's transaction is still open while the ZIP goes out, so it is written in a
        // transaction of its own outside the request.
        task::background(async move {
            let result = boekjaar
                .vereniging_id
                .scope(async || archive::write(&boekjaar, locale, sender).await)
                .await;
            // NOTE: a client that left waits for nothing, so its result goes nowhere.
            drop(done.send(result));
            Ok(())
        })?;

        written.await.map_err(|_| laravel::abort(500))?
    })
    .content_type("application/zip")
    .with_header(header::CONTENT_DISPOSITION, attachment))
}
