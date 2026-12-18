// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deduction ratios of a boekjaar that the herziening uses: the omzet pro rata OpenCash
//! proposes from the ledger, and what the penningmeester sets, with a reason when it differs.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::model;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::encryption::{self, KeyError};
use crate::models::{AuditAction, AuditRecord, Boekjaar, BoekjaarId, LedgerPolicy, User, UserId, VerenigingId};

super::super::id! {
    /// Identifies a deduction ratio of a boekjaar.
    HerzieningRatioId
}

/// What a ratio applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RatioBasis {
    /// The omzet pro rata, for roerende zaken and investeringsdiensten.
    Omzet,
    /// The werkelijk gebruik of the onroerende zaken (UB OB 1968 art. 11 lid 4).
    Onroerend,
}

/// A deduction ratio the penningmeester set for a boekjaar.
#[model(table = "herziening_ratios")]
pub struct HerzieningRatio {
    pub id: HerzieningRatioId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub basis: RatioBasis,
    pub percentage: i16,
    pub proposed: Option<i16>,
    /// Encrypted under the vereniging's key, as record `herziening_ratios/<id>/reason`.
    pub reason: Option<Vec<u8>>,
    pub set_by: UserId,
}

impl HerzieningRatio {
    /// Decrypts the reason, if one was given.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the reason does not decrypt for this ratio.
    pub async fn decrypt_reason(&self) -> laravel::Result<Option<String>> {
        let Some(reason) = &self.reason else {
            return Ok(None);
        };
        let reason = encryption::decrypt(self.vereniging_id, &reason_record(self.id), reason).await?;
        String::from_utf8(reason)
            .map(Some)
            .map_err(|_| KeyError::Undecryptable.into())
    }
}

/// The omzet of a boekjaar with and without a right to deduction, and the pro rata of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct ProRata {
    /// In cents: the vergoedingen in rubrieken 1a, 1b, 1c, 1e, 3a, 3b and 3c.
    pub taxed: i64,
    /// In cents: the omzet without a btw-code on the accounts marked vrijgesteld.
    pub exempt: i64,
}

impl ProRata {
    /// Sums the omzet of `boekjaar`, credit positive.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: besluit BWBR0044485 §3.3.4.1: the handelingen of Wet OB 1968 art. 15 lid 2 (rubriek 1e
    // and 3) count as taxed; rubriek 1d is privégebruik without a vergoeding, 2 and 4 are purchases.
    pub async fn of(boekjaar: &Boekjaar) -> laravel::Result<Self> {
        let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
        db::query!(
            "SELECT coalesce(sum(-l.amount) FILTER (WHERE c.rubriek IN ('1a', '1b', '1c', '1e', '3a', '3b', '3c')
                                                    AND k.rgs_code NOT IN ('BSchBepBtw', 'BSchBepBoo')), 0)::bigint AS taxed,
                    coalesce(sum(-l.amount) FILTER (WHERE l.btw_code IS NULL AND a.vrijgesteld), 0)::bigint AS exempt
               FROM journal_lines l
               JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
               JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
               LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = e.boekjaar_id
                                            AND s.account_id = l.account_id
               CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
               LEFT JOIN btw_codes c ON c.code = l.btw_code
              WHERE l.vereniging_id = {vereniging} AND e.boekjaar_id = {id}"
        )
        .select_one_as::<Self>()
        .await?
        .or_abort(500)
    }

    /// Returns the taxed share of all omzet in whole percent, rounded up; none without omzet or
    /// with a negative part.
    // NOTE: UB OB 1968 art. 11 lid 1 onder c; besluit BWBR0044485 §3.3.4.2: "op hele procenten naar
    // boven wordt afgerond".
    pub fn percentage(self) -> Option<i16> {
        let (taxed, exempt) = (i128::from(self.taxed), i128::from(self.exempt));
        let total = taxed + exempt;
        if taxed < 0 || exempt < 0 || total == 0 {
            return None;
        }
        i16::try_from((taxed * 100 + total - 1) / total).ok()
    }
}

/// The ratios set for a boekjaar, by basis.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ratios {
    pub omzet: Option<i64>,
    pub onroerend: Option<i64>,
}

/// Why OpenCash refuses a ratio.
#[derive(Debug, thiserror::Error, laravel::errors::Status)]
pub enum RatioError {
    #[error("a ratio that differs from the proposal needs a reason")]
    #[status(422)]
    NoReason,
}

impl HerzieningRatio {
    /// Reads the ratios set for `boekjaar`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(boekjaar: &Boekjaar) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(boekjaar.vereniging_id) & Self::boekjaar_id.eq(boekjaar.id))
            .order_by(Self::basis)
            .get()
            .await
    }

    /// Returns the percentages of `ratios` by basis.
    pub fn by_basis(ratios: &[Self]) -> Ratios {
        let pick = |basis| {
            ratios
                .iter()
                .find(|ratio| ratio.basis == basis)
                .map(|ratio| i64::from(ratio.percentage))
        };
        Ratios {
            omzet: pick(RatioBasis::Omzet),
            onroerend: pick(RatioBasis::Onroerend),
        }
    }

    /// Sets the ratio of `basis` in `boekjaar`, against the omzet pro rata of the moment for the
    /// omzet basis; a reason is needed unless the percentage follows that proposal.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, [`RatioError::NoReason`], the
    /// database's error and a [`KeyError`] when the reason cannot be encrypted.
    // NOTE: UB OB 1968 art. 11 lid 2 and lid 4 let the werkelijk gebruik decide over the pro rata;
    // the penningmeester decides and OpenCash keeps the reason (docs/ARCHITECTURE.md 4.7).
    pub async fn set(
        actor: &User,
        boekjaar: &Boekjaar,
        basis: RatioBasis,
        percentage: i16,
        reason: Option<&str>,
    ) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let proposed = match basis {
            RatioBasis::Omzet => ProRata::of(boekjaar).await?.percentage(),
            RatioBasis::Onroerend => None,
        };
        let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
        if reason.is_none() && proposed != Some(percentage) {
            return Err(RatioError::NoReason.into());
        }
        db::transaction(async |_| {
            // The boekjaar's lock keeps the id of its ratio stable, since the id is bound into
            // the ciphertext of the reason.
            Boekjaar::query()
                .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar.id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            let id = match Self::query()
                .filter(
                    Self::vereniging_id.eq(vereniging)
                        & Self::boekjaar_id.eq(boekjaar.id)
                        & Self::basis.eq(basis),
                )
                .first()
                .await?
            {
                Some(ratio) => ratio.id,
                None => db::query!("SELECT nextval('herziening_ratios_id_seq')")
                    .scalar::<HerzieningRatioId>()
                    .await?
                    .or_abort(500)?,
            };
            let reason = match reason {
                Some(reason) => Some(encryption::encrypt(vereniging, &reason_record(id), reason.as_bytes()).await?),
                None => None,
            };
            let (boekjaar, set_by) = (boekjaar.id, actor.id);
            db::query!(
                "INSERT INTO herziening_ratios (id, vereniging_id, boekjaar_id, basis, percentage, proposed, reason, set_by)
                 VALUES ({id}, {vereniging}, {boekjaar}, {basis}, {percentage}, {proposed}, {reason}, {set_by})
                 ON CONFLICT (vereniging_id, boekjaar_id, basis) DO UPDATE
                    SET percentage = EXCLUDED.percentage, proposed = EXCLUDED.proposed, reason = EXCLUDED.reason,
                        set_by = EXCLUDED.set_by, set_at = now()"
            )
            .insert()
            .await?;

            AuditRecord::write(Some(set_by), AuditAction::HerzieningRatioSet, id.into(), None).await
        })
        .await
    }
}

fn reason_record(id: HerzieningRatioId) -> String {
    format!("herziening_ratios/{id}/reason")
}
