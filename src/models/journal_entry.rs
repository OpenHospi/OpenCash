// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db::{self, DatabaseError};
use laravel::errors::Status;
use laravel::model::{create, model, row};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::{Balance, Cents, Overflow, Side, Signed};

use crate::encryption;
use crate::models::{
    AccountId, AuditAction, AuditRecord, BoekjaarId, KostenplaatsId, LedgerPolicy, SubkostenplaatsId, User, UserId,
    VerenigingId,
};

super::id! {
    /// Identifies a journal entry.
    JournalEntryId
}

/// Why an entry cannot be posted.
#[derive(Debug, thiserror::Error, Status)]
pub enum PostingError {
    #[error("an entry needs a description")]
    #[status(422)]
    NoDescription,
    #[error("an entry needs lines, each with an amount")]
    #[status(422)]
    NoAmount,
    #[error("the debits and credits differ by {0} cents")]
    #[status(422)]
    Unbalanced(i64),
    #[error("the amounts are too large to add up")]
    #[status(422)]
    Overflow(#[from] Overflow),
    #[error("no open boekjaar of the vereniging holds {0}")]
    #[status(422)]
    NoOpenBoekjaar(Date),
}

/// A line of an entry still to be posted.
#[derive(Clone, Debug)]
pub struct NewLine {
    pub account: AccountId,
    pub booking: Signed,
    /// Required on a result account; the database fills in Algemeen when it is missing there.
    pub kostenplaats: Option<KostenplaatsId>,
    /// Optional, and only one under `kostenplaats`, which the database checks.
    pub subkostenplaats: Option<SubkostenplaatsId>,
    pub btw_code: Option<String>,
    /// The RGS mutatie code: a level-5 code under the code of a balans account, which the database
    /// checks.
    pub rgs_mutatie: Option<String>,
}

/// An entry that balances, ready to post. Only [`NewEntry::new`] makes one.
#[derive(Debug)]
pub struct NewEntry {
    booked_on: Date,
    description: String,
    lines: Vec<NewLine>,
    line_count: i32,
}

impl NewEntry {
    /// Checks that the lines balance.
    ///
    /// # Errors
    ///
    /// Returns a [`PostingError`] for a blank description, no lines or a line of zero, and for
    /// debits and credits that differ.
    pub fn new(booked_on: Date, description: String, lines: Vec<NewLine>) -> Result<Self, PostingError> {
        if description.trim().is_empty() {
            return Err(PostingError::NoDescription);
        }
        if lines.is_empty() || lines.iter().any(|line| line.booking.amount.get() == 0) {
            return Err(PostingError::NoAmount);
        }
        let balance = lines
            .iter()
            .try_fold(Balance::ZERO, |balance, line| balance.checked_post(line.booking))?;
        if !balance.is_zero() {
            return Err(PostingError::Unbalanced(balance.cents().get()));
        }
        let line_count = i32::try_from(lines.len()).map_err(|_| Overflow)?;

        Ok(Self {
            booked_on,
            description,
            lines,
            line_count,
        })
    }
}

/// A posted journal entry. The database numbers it in its boekjaar and refuses to change it.
#[model(table = "journal_entries")]
pub struct JournalEntry {
    pub id: JournalEntryId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The boekjaar that holds `booked_on`.
    #[default]
    pub boekjaar_id: BoekjaarId,
    /// The number in its boekjaar, without gaps.
    #[default]
    pub number: i64,
    pub booked_on: Date,
    /// Encrypted under the vereniging's key, as record `journal_entries/<id>/description`.
    pub description: Vec<u8>,
    pub posted_by: UserId,
    /// The entry this one reverses.
    pub reverses: Option<JournalEntryId>,
    pub line_count: i32,
}

/// A line of a posted journal entry.
#[model(table = "journal_lines")]
pub struct JournalLine {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub journal_entry_id: JournalEntryId,
    pub account_id: AccountId,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    /// Cents, debit positive and credit negative.
    pub amount: i64,
    pub btw_code: Option<String>,
    /// The RGS version of `rgs_mutatie`: the account's when the line was posted.
    pub rgs_version: Option<String>,
    pub rgs_mutatie: Option<String>,
}

impl JournalEntry {
    /// Posts an entry in the open boekjaar that holds its date. `source` names the request, job
    /// or command, for the audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, [`PostingError::NoOpenBoekjaar`], a
    /// [`KeyError`](crate::encryption::KeyError), and the database's refusal of an account or
    /// kostenplaats of another vereniging.
    pub async fn post(actor: &User, source: &str, entry: NewEntry) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;

        Self::book(actor, source, entry, None).await
    }

    /// Posts the entry that reverses `original`: the same lines on the other side, on
    /// `booked_on`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` when the vereniging has no such entry,
    /// and the errors of [`JournalEntry::post`].
    pub async fn reverse(
        actor: &User,
        source: &str,
        original: JournalEntryId,
        booked_on: Date,
        description: String,
    ) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let lines = JournalLine::query()
            .filter(JournalLine::vereniging_id.eq(actor.vereniging_id))
            .filter(JournalLine::journal_entry_id.eq(original))
            .order_by(JournalLine::id)
            .get()
            .await?;
        (!lines.is_empty()).then_some(()).or_abort(404)?;
        let lines = lines
            .into_iter()
            .map(|line| {
                let cents = Cents::new(line.amount)?;
                let side = if cents.get() > 0 { Side::Credit } else { Side::Debit };

                Ok(NewLine {
                    account: line.account_id,
                    booking: Signed::new(side, cents.magnitude()),
                    kostenplaats: line.kostenplaats_id,
                    subkostenplaats: line.subkostenplaats_id,
                    btw_code: line.btw_code,
                    rgs_mutatie: line.rgs_mutatie,
                })
            })
            .collect::<Result<Vec<_>, Overflow>>()
            .map_err(PostingError::from)?;

        Self::book(
            actor,
            source,
            NewEntry::new(booked_on, description, lines)?,
            Some(original),
        )
        .await
    }

    /// Decrypts the description.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the description does not decrypt
    /// for this entry.
    pub async fn decrypt_description(&self) -> laravel::Result<String> {
        let record = format!("journal_entries/{}/description", self.id);
        let plaintext = encryption::decrypt(self.vereniging_id, &record, &self.description).await?;

        String::from_utf8(plaintext).map_err(|_| encryption::KeyError::Undecryptable.into())
    }

    async fn book(
        actor: &User,
        source: &str,
        entry: NewEntry,
        reverses: Option<JournalEntryId>,
    ) -> laravel::Result<Self> {
        let vereniging = actor.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('journal_entries_id_seq')")
            .scalar::<JournalEntryId>()
            .await?
            .or_abort(500)?;
        let record = format!("journal_entries/{id}/description");
        let booked_on = entry.booked_on;
        let posted = create!(JournalEntry {
            id,
            vereniging_id: vereniging,
            booked_on,
            description: encryption::encrypt(vereniging, &record, entry.description.as_bytes()).await?,
            posted_by: actor.id,
            reverses,
            line_count: entry.line_count,
        })
        .await
        .map_err(|error| {
            let constraint = error
                .downcast_ref::<DatabaseError>()
                .and_then(DatabaseError::as_server_error)
                .and_then(|server| server.constraint.as_deref());
            if constraint == Some("open_boekjaar") {
                PostingError::NoOpenBoekjaar(booked_on).into()
            } else {
                error
            }
        })?;
        let lines = entry
            .lines
            .into_iter()
            .map(|line| {
                row!(JournalLine {
                    vereniging_id: vereniging,
                    journal_entry_id: id,
                    account_id: line.account,
                    kostenplaats_id: line.kostenplaats,
                    subkostenplaats_id: line.subkostenplaats,
                    amount: line.booking.cents().get(),
                    btw_code: line.btw_code,
                    rgs_version: None,
                    rgs_mutatie: line.rgs_mutatie,
                })
            })
            .collect::<Vec<_>>();
        JournalLine::insert(lines).await?;
        let action = if reverses.is_some() {
            AuditAction::JournalEntryReversed
        } else {
            AuditAction::JournalEntryPosted
        };
        AuditRecord::write(Some(actor.id), action, id.into(), Some(source)).await?;

        Ok(posted)
    }
}
