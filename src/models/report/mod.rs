// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The figures of the reports under Rapporten. The database sums the posted lines and the history
//! of a switch (`ledger_lines`); nothing here adds amounts up itself.
//!
//! A balance account carries its saldo from one boekjaar into the next; a result account starts
//! every boekjaar at zero.

use std::collections::HashMap;

use laravel::db;
use laravel::errors::Status;
use laravel::prelude::*;

use crate::models::{AccountId, AccountKind, Boekjaar, JournalEntry, JournalEntryId, VerenigingId, XafLine, XafLineId};

mod account_lines;
mod btw;
mod kostenplaatsen;
mod saldi;
mod statements;

pub use account_lines::{AccountLine, Selection, account_lines, opening};
pub use btw::{BtwFigure, BtwLine, btw_figures, btw_lines, btw_tijdvakken};
pub use kostenplaatsen::{KostenplaatsLine, KostenplaatsSaldo, Lines, kostenplaats_lines, kostenplaats_saldi};
pub use saldi::{AccountSaldo, OpeningSaldo, beginbalans, earlier_result, opening_saldi, result_account, saldi};
pub(crate) use saldi::{SaldoRow, decrypted};
pub use statements::{
    BALANS_CATEGORIES, Bestemming, CATEGORIES, Contributie, EntrySummary, RECEIVABLE, Resultaat, Sides, category,
    contributie, entry_summaries, money, receivable, result, resultaatbestemming, saldibalans_totals,
};

/// The entry a listed line belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A journal entry posted in OpenCash.
    Entry { id: JournalEntryId, number: i64 },
    /// A transaction of the XAF the vereniging switched to OpenCash with: history, kept as it came.
    Xaf { line: XafLineId, transaction: String },
}

impl Source {
    /// Returns the posted entry, none for history.
    #[must_use]
    pub fn entry(&self) -> Option<JournalEntryId> {
        match self {
            Self::Entry { id, .. } => Some(*id),
            Self::Xaf { .. } => None,
        }
    }

    /// Returns the number the reports show: the entry's number in `boekjaar`, or the transaction
    /// of the XAF marked as such.
    #[must_use]
    pub fn label(&self, boekjaar: Option<&Boekjaar>) -> String {
        match (self, boekjaar) {
            (Self::Entry { number, .. }, Some(boekjaar)) => boekjaar.entry_number(*number),
            (Self::Entry { number, .. }, None) => number.to_string(),
            (Self::Xaf { transaction, .. }, _) => format!("XAF {transaction}"),
        }
    }
}

/// The decrypted descriptions of the entries and history lines a report lists.
#[derive(Debug, Default)]
pub struct Descriptions {
    entries: HashMap<JournalEntryId, String>,
    lines: HashMap<XafLineId, String>,
}

impl Descriptions {
    /// Decrypts the description of each source: the entry's, or the history line's.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a
    /// description does not decrypt.
    pub async fn of<'a>(vereniging: VerenigingId, sources: impl Iterator<Item = &'a Source>) -> laravel::Result<Self> {
        let (mut entries, mut lines) = (Vec::new(), Vec::new());
        for source in sources {
            match source {
                Source::Entry { id, .. } => entries.push(*id),
                Source::Xaf { line, .. } => lines.push(*line),
            }
        }
        let mut found = Self::default();
        for entry in JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&entries))
            .get()
            .await?
        {
            found.entries.insert(entry.id, entry.decrypt_description().await?);
        }
        for line in XafLine::query()
            .filter(XafLine::vereniging_id.eq(vereniging) & XafLine::id.is_in(&lines))
            .get()
            .await?
        {
            found.lines.insert(line.id, line.decrypt_description().await?);
        }

        Ok(found)
    }

    /// Returns the description of `source`.
    ///
    /// # Errors
    ///
    /// Returns a `500` for a source [`Self::of`] did not read.
    pub fn get(&self, source: &Source) -> laravel::Result<&str> {
        match source {
            Source::Entry { id, .. } => self.entries.get(id),
            Source::Xaf { line, .. } => self.lines.get(line),
        }
        .map(String::as_str)
        .or_abort(500)
    }
}

/// Returns where a line of `ledger_lines` comes from, as the view gives it: an entry with its
/// number, or a history line with its transaction.
fn source(
    entry: Option<JournalEntryId>,
    number: Option<i64>,
    line: Option<XafLineId>,
    transaction: Option<String>,
) -> laravel::Result<Source> {
    match (entry, number, line, transaction) {
        (Some(id), Some(number), None, None) => Ok(Source::Entry { id, number }),
        (None, None, Some(line), Some(transaction)) => Ok(Source::Xaf { line, transaction }),
        _ => None.or_abort(500),
    }
}

/// What decides an account's kind: its RGS code, that code's side and the side of its rubriek.
#[derive(Debug, db::FromRow)]
pub struct Nature {
    pub rgs_code: String,
    pub debit_credit: Option<String>,
    pub rubriek_debit_credit: Option<String>,
}

impl Nature {
    /// Returns the account's kind.
    pub fn kind(&self) -> AccountKind {
        AccountKind::of(
            &self.rgs_code,
            self.debit_credit.as_deref(),
            self.rubriek_debit_credit.as_deref(),
        )
    }

    /// Reads the nature of one account of the vereniging under the RGS code `boekjaar` holds.
    ///
    /// # Errors
    ///
    /// Returns a `404` for an account of another vereniging, and the database's error.
    pub async fn of(boekjaar: &Boekjaar, account: AccountId) -> laravel::Result<Self> {
        let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
        db::query!(
            "SELECT k.rgs_code, r.debit_credit, rubriek.debit_credit AS rubriek_debit_credit
               FROM accounts a
               LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                            AND s.account_id = a.id
               CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                                  coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
               JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
               JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
              WHERE a.vereniging_id = {vereniging} AND a.id = {account}"
        )
        .select_as::<Self>()
        .await?
        .into_iter()
        .next()
        .or_abort(404)
    }
}

/// Why a report cannot be made.
#[derive(Debug, thiserror::Error, Status)]
pub enum ReportError {
    #[error("no account carries RGS BEivOreRvh for the result of earlier boekjaren")]
    #[status(500)]
    NoResultAccount,
}
