// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The figures of the reports under Rapporten. The database sums the posted lines; nothing here
//! adds amounts up itself.
//!
//! A balance account carries its saldo from one boekjaar into the next; a result account starts
//! every boekjaar at zero.

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::{
    AccountId, AccountKind, Boekjaar, JournalEntryId, KostenplaatsId, SubkostenplaatsId, VerenigingId,
};

/// The saldo of one account at the end of a boekjaar, in cents, debit positive.
#[derive(Debug, db::FromRow)]
pub struct AccountSaldo {
    pub account_id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
    pub debit_credit: Option<String>,
    pub rubriek_debit_credit: Option<String>,
    pub cents: i64,
}

impl AccountSaldo {
    /// Returns the account's kind.
    pub fn kind(&self) -> AccountKind {
        AccountKind::of(
            &self.rgs_code,
            self.debit_credit.as_deref(),
            self.rubriek_debit_credit.as_deref(),
        )
    }
}

impl AccountKind {
    /// Returns the kind of an account with `rgs_code`, from the side of that code and the side of
    /// its rubriek.
    // NOTE: RGS 3.9, the D/C column of the workbook: a W code credit by nature is baten, the other
    // W codes lasten. A B code takes the side of its rubriek (level 2), so a contra account such as
    // cumulatieve afschrijvingen stays a bezitting; BEiv is the eigen vermogen.
    pub fn of(rgs_code: &str, debit_credit: Option<&str>, rubriek_debit_credit: Option<&str>) -> Self {
        if rgs_code.starts_with('W') {
            if debit_credit == Some("C") {
                Self::Baten
            } else {
                Self::Lasten
            }
        } else if rgs_code.starts_with("BEiv") {
            Self::EigenVermogen
        } else if rubriek_debit_credit == Some("D") {
            Self::Bezitting
        } else {
            Self::Schuld
        }
    }

    /// Tells whether a debit saldo is on the kind's own side: a bezitting or lasten.
    pub fn debit_side(self) -> bool {
        matches!(self, Self::Bezitting | Self::Lasten)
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

    /// Reads the nature of one account of the vereniging.
    ///
    /// # Errors
    ///
    /// Returns a `404` for an account of another vereniging, and the database's error.
    pub async fn of(vereniging: VerenigingId, account: AccountId) -> laravel::Result<Self> {
        db::query!(
            "SELECT a.rgs_code, r.debit_credit, rubriek.debit_credit AS rubriek_debit_credit
               FROM accounts a
               JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
               JOIN rgs_codes rubriek ON rubriek.version = a.rgs_version AND rubriek.code = left(a.rgs_code, 4)
              WHERE a.vereniging_id = {vereniging} AND a.id = {account}"
        )
        .select_as::<Self>()
        .await?
        .into_iter()
        .next()
        .or_abort(404)
    }
}

/// A line of an account in a boekjaar, with the saldo after it, debit positive.
#[derive(Debug, db::FromRow)]
pub struct AccountLine {
    pub journal_entry_id: JournalEntryId,
    pub number: i64,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub amount: i64,
    pub saldo: i64,
    /// The entry reverses another, or another reverses it.
    pub corrected: bool,
}

/// What the lines of one kostenplaats on result accounts add up to in a boekjaar.
#[derive(Debug, db::FromRow)]
pub struct KostenplaatsSaldo {
    pub kostenplaats_id: KostenplaatsId,
    pub baten: i64,
    pub lasten: i64,
    pub saldo: i64,
}

/// A line of a kostenplaats on a result account, as its effect on the saldo: baten positive.
#[derive(Debug, db::FromRow)]
pub struct KostenplaatsLine {
    pub journal_entry_id: JournalEntryId,
    pub number: i64,
    pub booked_on: Date,
    pub account_number: String,
    pub account_name: String,
    pub account_name_en: String,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub cents: i64,
}

/// Which lines of a kostenplaats to list.
#[derive(Clone, Copy, Debug)]
pub enum Lines {
    All,
    Without,
    Of(SubkostenplaatsId),
}

/// Lists the saldo of every account with a line up to the end of `boekjaar`, by number. A
/// balance account counts the lines of the boekjaren before; a result account only its own.
///
/// # Errors
///
/// Returns the database's error.
pub async fn saldi(boekjaar: &Boekjaar) -> laravel::Result<Vec<AccountSaldo>> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, a.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, sum(l.amount)::bigint AS cents
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN boekjaren y ON y.vereniging_id = e.vereniging_id AND y.id = e.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = a.rgs_version AND rubriek.code = left(a.rgs_code, 4)
          WHERE l.vereniging_id = {vereniging}
            AND (y.id = {id} OR (a.rgs_code LIKE 'B%' AND y.starts_on < {starts_on}))
          GROUP BY a.id, r.debit_credit, rubriek.debit_credit
          ORDER BY a.number"
    )
    .select_as::<AccountSaldo>()
    .await
}

/// Sums the result accounts of the boekjaren before `boekjaar`, debit positive: the result the
/// balance carries until a resultaatbestemming books it into the eigen vermogen.
///
/// # Errors
///
/// Returns the database's error.
pub async fn earlier_result(boekjaar: &Boekjaar) -> laravel::Result<i64> {
    let (vereniging, starts_on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN boekjaren y ON y.vereniging_id = e.vereniging_id AND y.id = e.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND a.rgs_code LIKE 'W%' AND y.starts_on < {starts_on}"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// Returns the beginsaldo of an account in `boekjaar`, debit positive: the lines of the boekjaren
/// before for a balance account, zero for a result account.
///
/// # Errors
///
/// Returns the database's error.
pub async fn beginsaldo(boekjaar: &Boekjaar, account: AccountId) -> laravel::Result<i64> {
    let (vereniging, starts_on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN boekjaren y ON y.vereniging_id = e.vereniging_id AND y.id = e.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND l.account_id = {account}
            AND a.rgs_code LIKE 'B%' AND y.starts_on < {starts_on}"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// Lists the lines of an account in `boekjaar` by date and entry number, each with the saldo
/// after it, starting from `begin`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn account_lines(boekjaar: &Boekjaar, account: AccountId, begin: i64) -> laravel::Result<Vec<AccountLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT e.id AS journal_entry_id, e.number, e.booked_on, l.kostenplaats_id, l.amount,
                ({begin} + sum(l.amount) OVER (ORDER BY e.booked_on, e.number, l.id))::bigint AS saldo,
                e.reverses IS NOT NULL OR EXISTS (
                    SELECT FROM journal_entries c WHERE c.vereniging_id = e.vereniging_id AND c.reverses = e.id
                ) AS corrected
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
          WHERE l.vereniging_id = {vereniging} AND l.account_id = {account} AND e.boekjaar_id = {id}
          ORDER BY e.booked_on, e.number, l.id"
    )
    .select_as::<AccountLine>()
    .await
}

/// Sums baten, lasten and saldo per kostenplaats in `boekjaar`, over the result accounts, as
/// [`Subkostenplaats::figures`](crate::models::Subkostenplaats::figures) splits them.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
pub async fn kostenplaats_saldi(boekjaar: &Boekjaar) -> laravel::Result<Vec<KostenplaatsSaldo>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT l.kostenplaats_id,
                coalesce(-sum(l.amount) FILTER (WHERE r.debit_credit = 'C'), 0)::bigint AS baten,
                coalesce(sum(l.amount) FILTER (WHERE r.debit_credit IS DISTINCT FROM 'C'), 0)::bigint AS lasten,
                (-sum(l.amount))::bigint AS saldo
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
          WHERE l.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
            AND a.rgs_code LIKE 'W%' AND l.kostenplaats_id IS NOT NULL
          GROUP BY l.kostenplaats_id"
    )
    .select_as::<KostenplaatsSaldo>()
    .await
}

/// Lists the lines of a kostenplaats on result accounts in `boekjaar`, the newest first.
///
/// # Errors
///
/// Returns the database's error.
pub async fn kostenplaats_lines(
    boekjaar: &Boekjaar,
    kostenplaats: KostenplaatsId,
    lines: Lines,
) -> laravel::Result<Vec<KostenplaatsLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let (all, sub) = match lines {
        Lines::All => (true, None),
        Lines::Without => (false, None),
        Lines::Of(sub) => (false, Some(sub)),
    };
    db::query!(
        "SELECT e.id AS journal_entry_id, e.number, e.booked_on, a.number AS account_number,
                a.name AS account_name, a.name_en AS account_name_en, l.subkostenplaats_id,
                (-l.amount)::bigint AS cents
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
            AND l.kostenplaats_id = {kostenplaats} AND a.rgs_code LIKE 'W%'
            AND ({all} OR l.subkostenplaats_id IS NOT DISTINCT FROM {sub})
          ORDER BY e.booked_on DESC, e.number DESC, l.id"
    )
    .select_as::<KostenplaatsLine>()
    .await
}

/// The two sides of the saldibalans, each a sum of positive cents.
#[derive(Debug, db::FromRow)]
pub struct Sides {
    pub debit: i64,
    pub credit: i64,
}

/// Sums the debit and the credit side of the saldibalans of `boekjaar`: every account's saldo, and
/// the result of the boekjaren before as one more saldo.
///
/// # Errors
///
/// Returns the database's error.
pub async fn saldibalans_totals(boekjaar: &Boekjaar) -> laravel::Result<Sides> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(cents) FILTER (WHERE cents > 0), 0)::bigint AS debit,
                coalesce(-sum(cents) FILTER (WHERE cents < 0), 0)::bigint AS credit
           FROM (SELECT sum(l.amount) AS cents
                   FROM journal_lines l
                   JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
                   JOIN boekjaren y ON y.vereniging_id = e.vereniging_id AND y.id = e.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
                  GROUP BY CASE WHEN y.id = {id} OR a.rgs_code LIKE 'B%' THEN a.id END) saldi"
    )
    .select_as::<Sides>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}

/// The baten, the lasten and their saldo, in positive cents for baten and lasten.
#[derive(Debug, db::FromRow)]
pub struct Resultaat {
    pub baten: i64,
    pub lasten: i64,
    pub saldo: i64,
}

/// Sums the baten, the lasten and the result of `boekjaar` over the result accounts.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
pub async fn result(boekjaar: &Boekjaar) -> laravel::Result<Resultaat> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT coalesce(-sum(l.amount) FILTER (WHERE r.debit_credit = 'C'), 0)::bigint AS baten,
                coalesce(sum(l.amount) FILTER (WHERE r.debit_credit IS DISTINCT FROM 'C'), 0)::bigint AS lasten,
                coalesce(-sum(l.amount), 0)::bigint AS saldo
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
          WHERE l.vereniging_id = {vereniging} AND e.boekjaar_id = {id} AND a.rgs_code LIKE 'W%'"
    )
    .select_as::<Resultaat>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}
