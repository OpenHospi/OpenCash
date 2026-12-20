// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register of fixed assets: each one made from a debit line on an asset account or from the
//! beginbalans, depreciated straight-line in one entry a year, and disposed of with the difference
//! to its book value booked as a gain or a loss (docs/ARCHITECTURE.md 4.12).

mod booking;
mod herziening;
mod overview;
mod pro_rata;
mod register;
pub mod schedule;

use laravel::auth::Authorizable;
use laravel::db::{self, DatabaseError};
use laravel::errors::Status;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, BoekjaarId, BtwPlicht, BtwStatus, JournalEntryId, KostenplaatsId, LedgerPolicy, User,
    UserId, VerenigingId,
};

pub use booking::{DepreciationProposal, Disposal, ProposedLine};
pub use herziening::HerzieningRow;
use opencash_money::Cents;
pub use overview::GroupMovement;
pub use pro_rata::{HerzieningRatio, HerzieningRatioId, ProRata, RatioBasis, RatioError, Ratios};
pub use register::{Pending, Reconciled, Registered};
use schedule::Straight;

super::id! {
    /// Identifies a fixed asset.
    AssetId
}

/// What the btw takes an asset for (Uitvoeringsbeschikking OB 1968 art. 13 lid 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    OnroerendeZaak,
    RoerendeZaak,
    Investeringsdienst,
}

/// Why OpenCash refuses a change to the register.
#[derive(Debug, thiserror::Error, Status)]
pub enum AssetError {
    #[error("the line is no standing debit on an asset account, or holds an asset already")]
    #[status(422)]
    NotAnAssetLine,
    #[error("the assets of a beginbalans line exceed it, or start on or after the beginbalans")]
    #[status(422)]
    OpeningExceeded,
    #[error("the vereniging has no account with RGS code {0}")]
    #[status(422)]
    NoAccount(String),
    #[error("a disposal is dated before the asset's line or its last booked depreciation")]
    #[status(422)]
    TooEarly,
    #[error("proceeds need the account they are received on, a balans account")]
    #[status(422)]
    NoProceedsAccount,
    #[error("the asset is disposed of or written off in a booked entry")]
    #[status(422)]
    Kept,
    #[error("a btw-plichtige vereniging states the btw on the purchase and the part deducted")]
    #[status(422)]
    BtwRequired,
}

/// A fixed asset of a vereniging.
#[model(table = "assets")]
pub struct Asset {
    pub id: AssetId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub journal_line_id: i64,
    /// Encrypted under the vereniging's key, as record `assets/<id>/name`.
    pub name: Vec<u8>,
    pub kind: AssetKind,
    pub kostenplaats_id: KostenplaatsId,
    pub in_use_on: Date,
    /// The date of its line's entry, from which it is depreciated.
    #[default]
    pub booked_on: Date,
    pub cost: Cents,
    pub residual: Cents,
    pub life_years: i16,
    /// What the vereniging wrote off before its beginbalans in OpenCash.
    pub depreciated_before: Cents,
    /// The voorbelasting on the purchase, and the part of it deducted.
    pub btw: Cents,
    pub btw_deducted: Cents,
    pub made_by: UserId,
    pub disposed_on: Option<Date>,
    pub proceeds: Option<Cents>,
    pub sale_taxed: bool,
    pub disposal_entry_id: Option<JournalEntryId>,
}

/// One year's depreciation of an asset, booked in a journal entry.
#[model(table = "asset_depreciations")]
pub struct AssetDepreciation {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub asset_id: AssetId,
    pub boekjaar_id: BoekjaarId,
    pub journal_entry_id: JournalEntryId,
    pub amount: Cents,
}

/// An asset still to make from a line.
#[derive(Debug)]
pub struct NewAsset {
    pub name: String,
    pub kind: AssetKind,
    pub kostenplaats: KostenplaatsId,
    pub life_years: i16,
    pub residual: i64,
    /// The voorbelasting on the purchase and the part of it deducted; a btw-plichtige vereniging
    /// states both, for another they are zero.
    pub btw: Option<i64>,
    pub btw_deducted: Option<i64>,
    /// For a line of the beginbalans, which holds what is left of older purchases.
    pub opening: Option<Opening>,
}

/// What a beginbalans line cannot tell of an asset bought before it.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub in_use_on: Date,
    pub cost: i64,
    pub depreciated_before: i64,
}

/// The activeringsgrens and the afschrijvingstermijn of a vereniging.
#[derive(Clone, Copy, Debug, Default, Serialize, db::FromRow)]
pub struct AssetSettings {
    /// Purchases from this amount in cents on are activated.
    pub activeringsgrens: Option<Cents>,
    /// The useful life a new asset proposes, in years.
    pub afschrijvingstermijn: Option<i16>,
}

impl Asset {
    /// Makes an asset of the debit line `line` on an asset account. A purchase takes the line's
    /// amount and date; a beginbalans line takes the cost, date and depreciation of `opening`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, or for a beginbalans line is not the
    /// penningmeester, [`AssetError::NotAnAssetLine`], [`AssetError::OpeningExceeded`], a `404` for
    /// a line of another vereniging, and a [`KeyError`](encryption::KeyError) when the name cannot be encrypted.
    pub async fn make(actor: &User, line: i64, asset: NewAsset) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let found = db::query!(
            "SELECT l.amount, e.booked_on, e.opening FROM journal_lines l
               JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
              WHERE l.vereniging_id = {vereniging} AND l.id = {line}"
        )
        .select_as::<LineFacts>()
        .await?;
        let LineFacts {
            amount,
            booked_on,
            opening,
        } = *found.first().or_abort(404)?;
        let (in_use_on, cost, depreciated_before) = match (opening, asset.opening) {
            (true, Some(opening)) => {
                actor.authorize(LedgerPolicy::configure, ()).await?;
                (opening.in_use_on, opening.cost, opening.depreciated_before)
            }
            (false, None) => (booked_on, amount.get(), 0),
            (true, None) => return Err(AssetError::OpeningExceeded.into()),
            (false, Some(_)) => return Err(AssetError::NotAnAssetLine.into()),
        };
        // NOTE: Uitvoeringsbeschikking OB 1968 art. 13: the herziening needs the voorbelasting
        // of a btw-plichtige vereniging, so it is stated, never assumed.
        let (btw, btw_deducted) = if BtwStatus::plichtig_on(vereniging, booked_on).await? {
            match (asset.btw, asset.btw_deducted) {
                (Some(btw), Some(deducted)) => (btw, deducted),
                _ => return Err(AssetError::BtwRequired.into()),
            }
        } else {
            (asset.btw.unwrap_or(0), asset.btw_deducted.unwrap_or(0))
        };
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('assets_id_seq')")
            .scalar::<AssetId>()
            .await?
            .or_abort(500)?;
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("assets", id, "name"),
            asset.name.trim().as_bytes(),
        )
        .await?;
        let made = create!(Asset {
            id,
            vereniging_id: vereniging,
            journal_line_id: line,
            name,
            kind: asset.kind,
            kostenplaats_id: asset.kostenplaats,
            in_use_on,
            cost: Cents::new(cost)?,
            residual: Cents::new(asset.residual)?,
            life_years: asset.life_years,
            depreciated_before: Cents::new(depreciated_before)?,
            btw: Cents::new(btw)?,
            btw_deducted: Cents::new(btw_deducted)?,
            made_by: actor.id,
            disposed_on: None,
            proceeds: None,
            sale_taxed: false,
            disposal_entry_id: None,
        })
        .await
        .map_err(|error| match constraint(&error) {
            Some("assets_line") => AssetError::NotAnAssetLine.into(),
            Some("assets_opening") => AssetError::OpeningExceeded.into(),
            _ => error,
        })?;
        AuditRecord::write(Some(actor.id), AuditAction::AssetMade, id.into(), None).await?;

        Ok(made)
    }

    /// Removes an asset nothing was booked for yet, so its line can take another.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for an asset of another vereniging, and
    /// [`AssetError::Kept`] once a depreciation or the disposal of it is booked.
    pub async fn remove(actor: &User, id: AssetId) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let asset = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        let booked = AssetDepreciation::query()
            .filter(AssetDepreciation::vereniging_id.eq(vereniging) & AssetDepreciation::asset_id.eq(id))
            .exists()
            .await?;
        if booked || asset.disposed_on.is_some() {
            return Err(AssetError::Kept.into());
        }
        asset.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::AssetRemoved, id.into(), None).await
    }

    /// Whether an account with RGS code `rgs_code` holds the cost of fixed assets: a level-4
    /// `Vvp` code under the materiële or immateriële vaste activa.
    pub fn on_asset_account(rgs_code: &str) -> bool {
        let Some(group) = rgs_code.strip_suffix("Vvp") else {
            return false;
        };
        let suffix = group.strip_prefix("BMva").or_else(|| group.strip_prefix("BIva"));

        suffix.is_some_and(|suffix| {
            let mut letters = suffix.chars();
            suffix.len() == 3
                && letters.next().is_some_and(|c| c.is_ascii_uppercase())
                && letters.all(|c| c.is_ascii_lowercase())
        })
    }

    /// Whether an account with RGS code `rgs_code` holds the small purchases of inventaris booked
    /// as costs at once (RGS `WBedEemKai`, Kleine aanschaffingen).
    pub fn on_small_purchases(rgs_code: &str) -> bool {
        rgs_code.starts_with("WBedEemKai")
    }

    /// Returns whether the vereniging was btw-plichtig on the date of debit line `line` (for the
    /// beginbalans, whose purchases predate OpenCash: ever btw-plichtig), and the
    /// voorbelasting its entry booked when the line is the entry's only purchase, so an asset
    /// made of it takes that btw; `None` when the entry holds more purchases.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a `404` for a line of another vereniging.
    pub async fn btw_of_line(vereniging: VerenigingId, line: i64) -> laravel::Result<(bool, Option<Cents>)> {
        let found = db::query!(
            "SELECT e.booked_on, e.opening,
                    count(*) FILTER (WHERE o.id <> l.id AND o.amount > 0 AND a.rgs_code <> 'BSchBepBoo') = 0 AS alone,
                    coalesce(sum(o.amount) FILTER (WHERE o.amount > 0 AND a.rgs_code = 'BSchBepBoo'), 0)::bigint AS btw
               FROM journal_lines l
               JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
               JOIN journal_lines o ON o.vereniging_id = l.vereniging_id AND o.journal_entry_id = l.journal_entry_id
               JOIN accounts a ON a.vereniging_id = o.vereniging_id AND a.id = o.account_id
              WHERE l.vereniging_id = {vereniging} AND l.id = {line}
              GROUP BY e.booked_on, e.opening"
        )
        .select_as::<LineBtw>()
        .await?;
        let LineBtw {
            booked_on,
            opening,
            alone,
            btw,
        } = *found.first().or_abort(404)?;
        let plichtig = if opening {
            BtwStatus::query()
                .filter(BtwStatus::vereniging_id.eq(vereniging) & BtwStatus::status.eq(BtwPlicht::BtwPlichtig))
                .exists()
                .await?
        } else {
            BtwStatus::plichtig_on(vereniging, booked_on).await?
        };

        Ok((plichtig, alone.then_some(btw)))
    }

    /// Decrypts the name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt for this asset.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("assets", self.id, "name"),
            &self.name,
        )
        .await
    }

    /// Returns how the asset depreciates.
    ///
    /// # Errors
    ///
    /// Returns an overflow for a life too long to count in months.
    pub fn straight(&self) -> laravel::Result<Straight> {
        let depreciable = self.cost.checked_sub(self.residual)?;

        Ok(Straight::new(
            depreciable.get(),
            self.depreciated_before.get(),
            self.in_use_on,
            self.booked_on,
            self.life_years,
        )?)
    }

    /// Returns the activeringsgrens and the afschrijvingstermijn of the vereniging.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn settings(vereniging: VerenigingId) -> laravel::Result<AssetSettings> {
        let found =
            db::query!("SELECT activeringsgrens, afschrijvingstermijn FROM verenigingen WHERE id = {vereniging}")
                .select_as::<AssetSettings>()
                .await?;

        Ok(found.into_iter().next().unwrap_or_default())
    }

    /// Sets the activeringsgrens and the afschrijvingstermijn, or clears either with `None`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's refusal of a
    /// grens of zero or less or a termijn outside 1 to 50 years.
    pub async fn set_settings(actor: &User, settings: AssetSettings) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let id = actor.vereniging_id;
        let AssetSettings {
            activeringsgrens,
            afschrijvingstermijn,
        } = settings;
        db::query!(
            "UPDATE verenigingen SET activeringsgrens = {activeringsgrens}, afschrijvingstermijn = {afschrijvingstermijn}
              WHERE id = {id}"
        )
        .update()
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::AssetSettingsSet, id.into(), None).await
    }
}

#[derive(Clone, Copy, db::FromRow)]
struct LineBtw {
    booked_on: Date,
    opening: bool,
    alone: bool,
    btw: Cents,
}

#[derive(Clone, Copy, db::FromRow)]
struct LineFacts {
    amount: Cents,
    booked_on: Date,
    opening: bool,
}

fn constraint(error: &laravel::Error) -> Option<&str> {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
}
