// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::model::{model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::models::btw_aangifte::is_aangegeven;
use crate::models::{Account, AuditAction, AuditRecord, BoekjaarPolicy, ShowWhen, User, Vereniging, VerenigingId};

super::id! {
    /// Identifies a row of the btw status.
    BtwStatusId
}

/// Whether a vereniging files btw aangifte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BtwPlicht {
    BtwPlichtig,
    /// Registered under the kleineondernemersregeling, which files no aangifte (Wet OB 1968
    /// art. 25a).
    Kor,
    NietBtwPlichtig,
}

/// The btw status of a vereniging from `ingangsdatum` on, until the next row. A vereniging without
/// a row is niet btw-plichtig.
#[model(table = "btw_status")]
pub struct BtwStatus {
    pub id: BtwStatusId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ingangsdatum: Date,
    pub status: BtwPlicht,
}

impl BtwStatus {
    /// Sets the btw status from `ingangsdatum` on; a row on the same date is replaced.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `ingangsdatum`
    /// inside a tijdvak marked as aangegeven, which the database refuses, and the database's error.
    pub async fn set(actor: &User, ingangsdatum: Date, status: BtwPlicht) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let set = Self::upsert(
            row!([Self { ingangsdatum, status }]),
            (Self::vereniging_id, Self::ingangsdatum),
            (Self::status,),
        )
        .await;
        match set {
            Err(error) if is_aangegeven(&error) => invalid!(ingangsdatum => "btwTijdvakAangegeven"),
            set => set?,
        };

        AuditRecord::write(
            Some(actor.id),
            AuditAction::BtwStatusChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }
    /// Tells whether `vereniging` is btw-plichtig on `day`: its last status from before or on that
    /// day says so. Without a status it is not.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn plichtig_on(vereniging: VerenigingId, day: Date) -> laravel::Result<bool> {
        let status = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::ingangsdatum.le(day))
            .order_by(Self::ingangsdatum.desc())
            .first()
            .await?;

        Ok(status.is_some_and(|status| status.status == BtwPlicht::BtwPlichtig))
    }

    /// Returns the first day `vereniging` was btw-plichtig, or none when it never was.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn plichtig_since(vereniging: VerenigingId) -> laravel::Result<Option<Date>> {
        Ok(Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::status.eq(BtwPlicht::BtwPlichtig))
            .order_by(Self::ingangsdatum)
            .first()
            .await?
            .map(|status| status.ingangsdatum))
    }
}

/// The switches that show the vpb, voorraad and boekverkoop accounts.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct FiscalSwitches {
    pub vpb_plichtig: bool,
    pub voorraad: bool,
    pub boekverkoop: bool,
}

impl Vereniging {
    /// Sets the switches of the actor's vereniging. Turning boekverkoop on enables its accounts.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn set_switches(actor: &User, switches: FiscalSwitches) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let FiscalSwitches {
            vpb_plichtig,
            voorraad,
            boekverkoop,
        } = switches;
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        update!(vereniging {
            vpb_plichtig,
            voorraad,
            boekverkoop
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::FiscalSwitchesChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await?;
        if !boekverkoop {
            return Ok(());
        }

        let off = Account::query()
            .filter(Account::vereniging_id.eq(actor.vereniging_id))
            .filter(Account::show_when.eq(ShowWhen::Boekverkoop))
            .filter(Account::enabled.eq(false))
            .get()
            .await?;
        for mut account in off {
            update!(account { enabled: true }).await?;
            AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account.id.into(), None).await?;
        }

        Ok(())
    }
}
