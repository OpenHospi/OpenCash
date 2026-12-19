// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Booking Mollie's proposals without a click, a setting the penningmeester turns on
//! (`docs/ARCHITECTURE.md` 4.12 and 5.1).

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::boekjaar::today;
use crate::models::{
    AuditAction, AuditRecord, Automatic, LedgerPolicy, MollieConnection, MollieDayBooking, MollieDayRow, MollieInvoice,
    MollieSettlement, MollieSettlementBooking, MollieTransaction, User, VerenigingId,
};

/// Turns booking Mollie's proposals without a click on or off.
#[laravel::input]
#[validate(authenticated)]
pub struct MollieAutomatic {
    #[serde(default)]
    pub on: bool,
}

impl MollieConnection {
    /// Turns booking the proposals of `actor`'s vereniging without a click on or off, with an
    /// audit record; turning it on records `actor` as who enabled it.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a `404` without a connection, and
    /// the database's error.
    // NOTE: owner decision of 2026-12-15 (docs/ARCHITECTURE.md 4.12): fully automatic booking is a
    // setting, off by default.
    pub async fn turn_automatic(actor: &User, form: MollieAutomatic, source: &str) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let mut connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if connection.automatic_by.is_some() == form.on {
            return Ok(());
        }
        let id = connection.id;
        update!(connection {
            automatic_by: form.on.then_some(actor.id),
            automatic_at: form.on.then(|| laravel::now().timestamp())
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::MollieAutomaticChanged, id, Some(source)).await
    }

    /// Books the proposals of `vereniging` that are whole, when the setting is on: each past day
    /// whose every movement has a coding, each settlement and invoice with a cost account. Each
    /// entry is posted by who turned the setting on and marked with its rule; a proposal the
    /// ledger refuses waits for the penningmeester.
    ///
    /// # Errors
    ///
    /// Returns the database's error and the errors of the bookings other than a refusal.
    // NOTE: a day books once it has ended in Europe/Amsterdam, so a day's payments make one entry;
    // our own design (docs/ARCHITECTURE.md 5.1, "Eén voorstel per dag").
    pub async fn book_automatically(vereniging: VerenigingId, source: &str) -> laravel::Result<()> {
        let Some(connection) = Self::of(vereniging).await? else {
            return Ok(());
        };
        let (Some(by), Some(_)) = (connection.automatic_by, connection.account_id) else {
            return Ok(());
        };
        let enabler = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::id.eq(by))
            .first_or_fail()
            .await?;
        // The rule books with the authority of who turned it on, so it stops when they no longer
        // hold the penningmeester role.
        if !enabler.can(LedgerPolicy::configure, ()).await? {
            return Ok(());
        }

        let today = today()?;
        for day in MollieTransaction::waiting_days(vereniging).await? {
            if day.on >= today {
                continue;
            }
            let Some(rows) = MollieTransaction::proposal(vereniging, day.on)
                .await?
                .into_iter()
                .map(|row| {
                    row.coding.map(|coding| MollieDayRow {
                        transaction: row.id,
                        account: Some(coding.account),
                        kostenplaats: coding.kostenplaats,
                        subkostenplaats: coding.subkostenplaats,
                        btw: coding.btw,
                        remember: false,
                    })
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let description = format!("Mollie-betalingen {}", day.on.strftime("%d-%m-%Y"));
            attempt(async || {
                MollieTransaction::confirm_day(
                    &enabler,
                    source,
                    day.on,
                    MollieDayBooking { rows },
                    description,
                    Some(Automatic::MollieDay),
                )
                .await
                .map(drop)
            })
            .await?;
        }
        for settlement in MollieSettlement::proposals(vereniging).await? {
            let Some(account) = settlement.account else {
                continue;
            };
            let form = MollieSettlementBooking {
                account,
                kostenplaats: settlement.kostenplaats,
                subkostenplaats: settlement.subkostenplaats,
            };
            attempt(async || {
                MollieSettlement::confirm(
                    &enabler,
                    source,
                    settlement.id,
                    form,
                    "Mollie-kosten van een uitbetaling".to_owned(),
                    Some(Automatic::MollieSettlement),
                )
                .await
                .map(drop)
            })
            .await?;
        }
        for invoice in MollieInvoice::proposals(vereniging).await? {
            let Some(account) = invoice.account else {
                continue;
            };
            let form = MollieSettlementBooking {
                account,
                kostenplaats: invoice.kostenplaats,
                subkostenplaats: invoice.subkostenplaats,
            };
            attempt(async || {
                MollieInvoice::confirm(
                    &enabler,
                    source,
                    invoice.id,
                    form,
                    "Btw op een Mollie-factuur".to_owned(),
                    Some(Automatic::MollieInvoice),
                )
                .await
                .map(drop)
            })
            .await?;
        }

        Ok(())
    }
}

/// Runs one booking in its own savepoint.
async fn attempt(booking: impl AsyncFnOnce() -> laravel::Result<()>) -> laravel::Result<()> {
    match db::transaction(async |_| booking().await).await {
        // NOTE: docs/ARCHITECTURE.md 4 ("people decide"): a proposal the ledger refuses (a closed
        // boekjaar, an aangegeven tijdvak, a disabled account) waits in Te verwerken for the
        // penningmeester, who sees the refusal on confirming; the savepoint undid its writes.
        Err(error) if error.status().as_u16() == 422 => Ok(()),
        other => other,
    }
}
