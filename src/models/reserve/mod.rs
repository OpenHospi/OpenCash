// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reserves of the eigen vermogen: their purpose and decision, their releases and
//! redesignations, and the resultaatbestemming that moves the result into them
//! (docs/ARCHITECTURE.md 4.8 and 4.12).

mod bestemming;
mod movement;

pub use bestemming::{Bestemming, BestemmingError, BestemmingLine, BestemmingProposal, Resultaatbestemming};
pub use movement::{EquityRow, Movement, NamedReserve, ReserveAccount, equity, movements, reserve_accounts};

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::{Amount, Side, Signed};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, JournalEntry, JournalEntryId, Kostenplaats, KostenplaatsId,
    LedgerPolicy, NewAccount, NewEntry, NewLine, User, VerenigingId,
};

/// Who decided a reserve or a transfer between reserves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    Alv,
    Bestuur,
}

/// What a transfer between reserves is: a release to the algemene reserve, or a redesignation to
/// another bestemmingsreserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransferKind {
    Vrijval,
    Herbestemming,
}

/// The purpose and the decision of a reserve account.
#[model(table = "reserves")]
pub struct Reserve {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub account_id: AccountId,
    /// Encrypted under the vereniging's key, as record `reserves/<id>/purpose`.
    pub purpose: Vec<u8>,
    pub decided_by: DecidedBy,
    pub decided_on: Date,
    /// The kostenplaats whose costs the resultaatbestemming proposes to withdraw.
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// A release or a redesignation: the entry between two reserve accounts on the decision date.
#[model(table = "reserve_transfers")]
pub struct ReserveTransfer {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub journal_entry_id: JournalEntryId,
    pub from_account: AccountId,
    pub to_account: AccountId,
    pub kind: TransferKind,
    pub decided_by: DecidedBy,
    /// Encrypted under the vereniging's key, as record `reserve_transfers/<id>/reason`.
    pub reason: Vec<u8>,
}

/// The details of a reserve the penningmeester records.
#[derive(Debug)]
pub struct ReserveDetails {
    pub purpose: String,
    pub decided_by: DecidedBy,
    pub decided_on: Date,
    pub kostenplaats: Option<KostenplaatsId>,
}

/// Where a release or a redesignation goes.
#[derive(Debug)]
pub enum Target {
    /// An existing reserve account.
    Account(AccountId),
    /// A new bestemmingsreserve, with its number, name and purpose.
    New {
        number: String,
        name: String,
        purpose: String,
    },
}

/// A release or a redesignation to post.
#[derive(Debug)]
pub struct Transfer {
    pub from: AccountId,
    pub target: Target,
    pub cents: i64,
    pub reason: String,
    pub decided_by: DecidedBy,
    pub decided_on: Date,
}

/// Why a transfer between reserves cannot be posted.
#[derive(Debug, thiserror::Error, Status)]
pub enum TransferError {
    #[error("a transfer moves at least one cent and at most the {0} cents the reserve holds")]
    #[status(422)]
    Amount(i64),
    #[error("a transfer goes to another reserve")]
    #[status(422)]
    SameReserve,
}

/// The RGS code of a new bestemmingsreserve.
const BESTEMMINGSRESERVE: &str = "BEivBerBer";

impl Reserve {
    /// Decrypts the purpose.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when the purpose does not decrypt for this reserve.
    pub async fn decrypt_purpose(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("reserves", self.id, "purpose"),
            &self.purpose,
        )
        .await
    }

    /// Records the purpose and the decision of the reserve on `account`, or changes them.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when `account` is no reserve
    /// account of the vereniging, a [`encryption::KeyError`] and the database's error, such as a kostenplaats
    /// of another vereniging.
    pub async fn set(actor: &User, account: AccountId, details: ReserveDetails) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        reserve_account(vereniging, account).await?;
        if let Some(kostenplaats) = details.kostenplaats {
            Kostenplaats::query()
                .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.eq(kostenplaats))
                .first()
                .await?
                .or_abort(404)?;
        }
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::account_id.eq(account))
            .first()
            .await?;
        let id = match &existing {
            Some(reserve) => reserve.id,
            // The id comes first, because it is bound into the ciphertext.
            None => db::query!("SELECT nextval('reserves_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?,
        };
        let purpose = encryption::encrypt(
            vereniging,
            &encryption::record("reserves", id, "purpose"),
            details.purpose.trim().as_bytes(),
        )
        .await?;
        let (decided_by, decided_on, kostenplaats_id) = (details.decided_by, details.decided_on, details.kostenplaats);
        if existing.is_some() {
            let reserve = Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id));
            update!(reserve {
                purpose,
                decided_by,
                decided_on,
                kostenplaats_id
            })
            .await?;
        } else {
            create!(Self {
                id,
                account_id: account,
                purpose,
                decided_by,
                decided_on,
                kostenplaats_id,
            })
            .await?;
        }

        AuditRecord::write(Some(actor.id), AuditAction::ReserveSet, account.into(), None).await
    }

    /// Posts a release or a redesignation on the decision date: the amount leaves `from` and goes
    /// to the target, a new bestemmingsreserve made first when asked. The result does not change.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when an account is no
    /// reserve account of the vereniging, a [`TransferError`], the errors of
    /// [`JournalEntry::post`], and the errors of [`Account::add`] for a new reserve.
    // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-16): a release or a redesignation is a transfer
    // between two reserves on the decision date, outside the result; BW 2:378 lid 1 onder b shows it
    // apart in the movement of the eigen vermogen.
    pub async fn transfer(actor: &User, source: &str, transfer: Transfer) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let from = reserve_account(vereniging, transfer.from).await?;
        let balance = movement::balance_on(vereniging, from.id, transfer.decided_on)
            .await?
            .get();
        if transfer.cents < 1 || transfer.cents > balance {
            return Err(TransferError::Amount(balance).into());
        }
        let to = match transfer.target {
            Target::Account(id) => reserve_account(vereniging, id).await?,
            Target::New { number, name, purpose } => {
                let account = Account::add(
                    actor,
                    NewAccount {
                        number,
                        name: name.clone(),
                        name_en: name,
                        rgs_code: BESTEMMINGSRESERVE.to_owned(),
                        kostenplaats_id: None,
                    },
                )
                .await?;
                Self::set(
                    actor,
                    account.id,
                    ReserveDetails {
                        purpose,
                        decided_by: transfer.decided_by,
                        decided_on: transfer.decided_on,
                        kostenplaats: None,
                    },
                )
                .await?;
                ReserveAccount {
                    id: account.id,
                    rgs_code: account.rgs_code,
                }
            }
        };
        if to.id == from.id {
            return Err(TransferError::SameReserve.into());
        }
        let kind = if to.rgs_code == movement::ALGEMENE_RESERVE {
            TransferKind::Vrijval
        } else {
            TransferKind::Herbestemming
        };
        let amount = Amount::new(transfer.cents).ok().or_abort(500)?;
        let lines = vec![
            NewLine {
                account: from.id,
                booking: Signed::new(Side::Debit, amount),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: mutatie(&from.rgs_code, Flow::Out, Via::Transfer),
                relatie: None,
            },
            NewLine {
                account: to.id,
                booking: Signed::new(Side::Credit, amount),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: mutatie(&to.rgs_code, Flow::In, Via::Transfer),
                relatie: None,
            },
        ];
        let reason = transfer.reason.trim();
        let entry = NewEntry::new(transfer.decided_on, reason.to_owned(), lines)?;
        let posted = JournalEntry::post(actor, source, entry).await?;
        let id = db::query!("SELECT nextval('reserve_transfers_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        create!(ReserveTransfer {
            id,
            journal_entry_id: posted.id,
            from_account: from.id,
            to_account: to.id,
            kind,
            decided_by: transfer.decided_by,
            reason: encryption::encrypt(
                vereniging,
                &encryption::record("reserve_transfers", id, "reason"),
                reason.as_bytes()
            )
            .await?,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::ReserveTransferred, id, Some(source)).await?;

        Ok(posted)
    }
}

impl ReserveTransfer {
    /// Decrypts the reason.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when the reason does not decrypt for this transfer.
    pub async fn decrypt_reason(&self) -> laravel::Result<String> {
        let record = encryption::record("reserve_transfers", self.id, "reason");
        encryption::decrypt_text(self.vereniging_id, &record, &self.reason).await
    }
}

/// Finds a reserve account of the vereniging: one of the eigen vermogen other than the account of
/// the result.
async fn reserve_account(vereniging: VerenigingId, account: AccountId) -> laravel::Result<ReserveAccount> {
    reserve_accounts(vereniging)
        .await?
        .into_iter()
        .find(|reserve| reserve.id == account)
        .map(|reserve| ReserveAccount {
            id: reserve.id,
            rgs_code: reserve.rgs_code,
        })
        .or_abort(404)
}

/// Which way a line moves a reserve.
#[derive(Clone, Copy)]
enum Flow {
    In,
    Out,
}

/// What moves a reserve: the resultaatbestemming or a transfer between reserves.
#[derive(Clone, Copy)]
enum Via {
    Bestemming,
    Transfer,
}

/// Returns the RGS mutatie code of a line on an account with `rgs_code`, where RGS 3.9 has one.
// NOTE: RGS 3.9: BEivBerBerAvh (resultaatbestemming), BEivBerBerTad and BEivBerBerOad, BEivBefBefDot and
// BEivBefBefOnt, BEivOvrCorToe and BEivOvrCorOnt, BEivOvrAlrAvh and BEivOreRvhAll (allocatie van
// het resultaat) and BEivOvrAlrOve and BEivOvrCorOve (overboekingen).
fn mutatie(rgs_code: &str, flow: Flow, via: Via) -> Option<String> {
    let code = match (rgs_code, via, flow) {
        ("BEivOvrAlr", Via::Bestemming, _) => "BEivOvrAlrAvh",
        ("BEivOreRvh", Via::Bestemming, _) => "BEivOreRvhAll",
        ("BEivOvrAlr", Via::Transfer, _) => "BEivOvrAlrOve",
        ("BEivOvrCor", Via::Transfer, _) => "BEivOvrCorOve",
        ("BEivBerBer", Via::Bestemming, Flow::In) => "BEivBerBerAvh",
        ("BEivBerBer", Via::Transfer, Flow::In) => "BEivBerBerTad",
        ("BEivBerBer", _, Flow::Out) => "BEivBerBerOad",
        ("BEivBefBef", _, Flow::In) => "BEivBefBefDot",
        ("BEivBefBef", _, Flow::Out) => "BEivBefBefOnt",
        ("BEivOvrCor", Via::Bestemming, Flow::In) => "BEivOvrCorToe",
        ("BEivOvrCor", Via::Bestemming, Flow::Out) => "BEivOvrCorOnt",
        _ => return None,
    };

    Some(code.to_owned())
}

#[cfg(test)]
mod tests;
