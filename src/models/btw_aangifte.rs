// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw tijdvakken the penningmeester marked as aangegeven. Such a tijdvak takes no new journal
//! line with a btw-code, and no btw status starts inside it; the database refuses both.

use laravel::auth::Authorizable;
use laravel::db::{self, DatabaseError};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::models::{AuditAction, AuditRecord, BoekjaarPolicy, User, VerenigingId};

super::id! {
    /// Identifies a tijdvak marked as aangegeven.
    BtwAangifteId
}

/// A btw tijdvak, from `starts_on` to `ends_on`, that the penningmeester marked as aangegeven on
/// `aangegeven_on`, or that was filed `elsewhere` before a switch to OpenCash, on a date the
/// penningmeester may not know.
#[model(table = "btw_aangiften")]
pub struct BtwAangifte {
    pub id: BtwAangifteId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub starts_on: Date,
    pub ends_on: Date,
    pub aangegeven_on: Option<Date>,
    #[default]
    pub elsewhere: bool,
}

/// A btw tijdvak of the vereniging, with its mark when the penningmeester marked it.
#[derive(Debug, db::FromRow)]
pub struct Tijdvak {
    pub starts_on: Date,
    pub ends_on: Date,
    pub aangifte: Option<BtwAangifteId>,
    pub aangegeven_on: Option<Date>,
    /// Filed from the package before a switch to OpenCash.
    pub elsewhere: bool,
}

impl BtwAangifte {
    /// Marks the tijdvak that starts on `starts_on` as aangegeven on `aangegeven_on`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `tijdvak` when
    /// no tijdvak of the vereniging starts on `starts_on` or it is marked already, and the
    /// database's error.
    // NOTE: docs/ARCHITECTURE.md 4.7 and 4.12 (owner, 2026-12-14): an aangegeven tijdvak takes no
    // new entries with a btw-code; a later correction goes into the next aangifte or a suppletie.
    pub async fn mark(actor: &User, starts_on: Date, aangegeven_on: Date) -> laravel::Result<Self> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let Some(ends_on) = db::query!(
            "SELECT (upper(t) - 1)::date FROM btw_tijdvakken({starts_on}, {starts_on}) t
              WHERE lower(t) = {starts_on}"
        )
        .scalar::<Date>()
        .await?
        else {
            invalid!(tijdvak => "btwTijdvak");
        };
        let marked = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::starts_on.eq(starts_on))
            .exists()
            .await?;
        if marked {
            invalid!(tijdvak => "btwTijdvakAangegeven");
        }
        let aangifte = create!(BtwAangifte {
            starts_on,
            ends_on,
            aangegeven_on: Some(aangegeven_on)
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::BtwTijdvakAangegeven,
            actor.vereniging_id.into(),
            None,
        )
        .await?;

        Ok(aangifte)
    }

    /// Takes the mark off the tijdvak, which then takes entries with a btw-code again.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a mark of another
    /// vereniging, and the database's error.
    pub async fn unmark(actor: &User, id: BtwAangifteId) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let removed = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .delete()
            .await?;
        (removed > 0).then_some(()).or_abort(404)?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::BtwTijdvakHeropend,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }

    /// Lists the btw tijdvakken from the first day the vereniging was btw-plichtig to the one that
    /// holds `today`, the latest first, each with its mark.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn tijdvakken(vereniging: VerenigingId, today: Date) -> laravel::Result<Vec<Tijdvak>> {
        db::query!(
            "SELECT lower(t)::date AS starts_on, (upper(t) - 1)::date AS ends_on,
                    a.id AS aangifte, a.aangegeven_on, coalesce(a.elsewhere, false) AS elsewhere
               FROM (SELECT min(ingangsdatum) AS since FROM btw_status
                      WHERE vereniging_id = {vereniging} AND status = 'btw_plichtig') s,
                    btw_tijdvakken(s.since, greatest(s.since, {today})) t
               LEFT JOIN btw_aangiften a ON a.vereniging_id = {vereniging} AND a.starts_on = lower(t)
              ORDER BY lower(t) DESC"
        )
        .select_as::<Tijdvak>()
        .await
    }
}

/// Tells whether `error` is the database refusing a btw-code or a btw status inside an aangegeven
/// tijdvak.
pub(crate) fn is_aangegeven(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
        .is_some_and(|constraint| constraint == "btw_tijdvak_aangegeven")
}
