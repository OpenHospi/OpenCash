// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kasopname: whoever books counts the money in a kas, and OpenCash books the difference with
//! the books on Kasverschillen, with the reason the counter gives.

use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use opencash_money::{Amount, Cents, Side, Signed};

use crate::models::{
    Account, AccountId, Boekjaar, BoekjaarId, BoekjaarState, JournalEntry, JournalEntryId, LedgerPolicy, NewEntry,
    NewLine, PostingError, User, UserId, VerenigingId, today,
};

super::id! {
    /// Identifies one count of a kas.
    KasopnameId
}

/// The RGS code of the kas accounts.
// NOTE: RGS 3.9: BLimKas holds the kasmiddelen.
pub const KAS: &str = "BLimKas";

/// The RGS code of the account a difference goes to.
// NOTE: RGS 3.9: WBedAdlKav is Kasverschillen; #1057 (2026-12-19): a surplus credits it, a
// shortage debits it.
pub const KASVERSCHILLEN: &str = "WBedAdlKav";

/// Why a count cannot be booked.
#[derive(Debug, thiserror::Error, Status)]
pub enum KasopnameError {
    #[error("the account is not a kas of the vereniging")]
    #[status(404)]
    NotAKas,
    #[error("a difference needs a reason")]
    #[status(422)]
    NoReason,
    /// The vereniging has an account for kasverschillen, but it is off: its number and name.
    #[error("the kasverschillen account {0} is off")]
    #[status(422)]
    AccountOff(String),
    #[error("the vereniging has no kasverschillen account")]
    #[status(422)]
    NoAccount,
}

/// One count of a kas: what was counted, what the books held that day, and the entry that booked
/// the difference.
#[model(table = "kasopnames")]
pub struct Kasopname {
    pub id: KasopnameId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub account_id: AccountId,
    pub counted_on: Date,
    pub counted: Cents,
    /// The saldo of the kas in the books on `counted_on`, debit positive.
    pub books: Cents,
    /// The entry that booked `counted - books`; none without a difference.
    pub journal_entry_id: Option<JournalEntryId>,
    pub counted_by: UserId,
    #[default]
    pub counted_at: Timestamp,
}

/// A count to keep.
pub struct Count {
    pub account: AccountId,
    pub counted: Amount,
    pub reason: Option<String>,
    /// The description of the entry that books a difference, in the counter's language.
    pub description: String,
}

impl Kasopname {
    /// Lists the enabled kas accounts of the vereniging by number.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn kassen(vereniging: VerenigingId) -> laravel::Result<Vec<Account>> {
        Account::query()
            .filter(
                Account::vereniging_id.eq(vereniging) & Account::enabled.eq(true) & Account::rgs_code.starts_with(KAS),
            )
            .order_by(Account::number)
            .get()
            .await
    }

    /// Returns the saldo of `account` in the books up to and including `on`, debit positive.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn saldo_on(vereniging: VerenigingId, account: AccountId, on: Date) -> laravel::Result<Cents> {
        db::query!(
            "SELECT coalesce(sum(l.amount), 0)::bigint
               FROM ledger_lines l
              WHERE l.vereniging_id = {vereniging} AND l.account_id = {account} AND l.booked_on <= {on}"
        )
        .scalar::<Cents>()
        .await
        .map(Option::unwrap_or_default)
    }

    /// Lists the counts of the vereniging, the newest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn history(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::counted_on.desc())
            .order_by(Self::id.desc())
            .get()
            .await
    }

    /// Returns `counted - books`: positive when the kas holds more than the books.
    ///
    /// # Errors
    ///
    /// Returns an overflow error.
    pub fn difference(&self) -> laravel::Result<Cents> {
        Ok(self.counted.checked_sub(self.books)?)
    }

    /// Keeps a count of today and books a difference on Kasverschillen, under the kostenplaats of
    /// the kas when it has one.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, [`KasopnameError`], [`PostingError::NoOpenBoekjaar`]
    /// when no open boekjaar holds today, and the errors of [`JournalEntry::post`].
    pub async fn keep(actor: &User, source: &str, count: Count) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let kas = Self::kassen(vereniging)
            .await?
            .into_iter()
            .find(|kas| kas.id == count.account)
            .ok_or(KasopnameError::NotAKas)?;
        let on = today()?;
        let boekjaar = Boekjaar::query()
            .filter(
                Boekjaar::vereniging_id.eq(vereniging)
                    & Boekjaar::starts_on.le(on)
                    & Boekjaar::ends_on.ge(on)
                    & Boekjaar::state.eq(BoekjaarState::Open),
            )
            .first()
            .await?
            .ok_or(PostingError::NoOpenBoekjaar(on))?;
        let books = Self::saldo_on(vereniging, kas.id, on).await?;
        let counted = count.counted.cents();
        let difference = counted.checked_sub(books)?;
        let entry = if difference == Cents::ZERO {
            None
        } else {
            let reason = count
                .reason
                .map(|reason| reason.trim().to_owned())
                .filter(|reason| !reason.is_empty())
                .ok_or(KasopnameError::NoReason)?;
            let verschillen = kasverschillen(vereniging).await?;
            let side = if difference.get() > 0 {
                Side::Debit
            } else {
                Side::Credit
            };
            let amount = difference.magnitude();
            let line = |account: AccountId, side: Side, kostenplaats| NewLine {
                account,
                booking: Signed::new(side, amount),
                kostenplaats,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            };
            let lines = vec![
                line(kas.id, side, None),
                line(verschillen, side.opposite(), kas.kostenplaats_id),
            ];
            let entry = NewEntry::new(on, count.description, lines)?.because(reason);
            Some(JournalEntry::post(actor, source, entry).await?.id)
        };

        create!(Kasopname {
            boekjaar_id: boekjaar.id,
            account_id: kas.id,
            counted_on: on,
            counted,
            books,
            journal_entry_id: entry,
            counted_by: actor.id,
        })
        .await
    }

    /// Returns the date of the last count of each kas in `boekjaar`, by account.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn last_counts(boekjaar: &Boekjaar) -> laravel::Result<Vec<(AccountId, Date)>> {
        let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
        db::query!(
            "SELECT account_id, max(counted_on) AS counted_on
               FROM kasopnames
              WHERE vereniging_id = {vereniging} AND boekjaar_id = {id}
              GROUP BY account_id"
        )
        .select_as::<(AccountId, Date)>()
        .await
    }
}

/// The enabled Kasverschillen account with the lowest number.
async fn kasverschillen(vereniging: VerenigingId) -> laravel::Result<AccountId> {
    let accounts = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::rgs_code.eq(KASVERSCHILLEN))
        .order_by(Account::number)
        .get()
        .await?;
    if let Some(account) = accounts.iter().find(|account| account.enabled) {
        return Ok(account.id);
    }
    match accounts.first() {
        Some(account) => {
            let (name, _) = account.names().await?;
            Err(KasopnameError::AccountOff(format!("{} {name}", account.number)).into())
        }
        None => Err(KasopnameError::NoAccount.into()),
    }
}
