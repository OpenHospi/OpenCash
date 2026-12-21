// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The lines of one account in a boekjaar, with the saldo after each.

use laravel::db;
use laravel::time::civil::Date;

use super::{Source, result_account, source};
use crate::models::{AccountId, Boekjaar, JournalEntryId, KostenplaatsId, XafLineId};
use opencash_money::Cents;

/// A line of an account in a boekjaar, debit positive.
#[derive(Debug)]
pub struct AccountLine {
    pub source: Source,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub amount: Cents,
    /// The entry reverses another, or another reverses it.
    pub corrected: bool,
}

#[derive(db::FromRow)]
struct AccountLineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    kostenplaats_id: Option<KostenplaatsId>,
    amount: Cents,
    corrected: bool,
}

/// The saldo of an account before a day, split by kostenplaats and by whether the entry is
/// corrected, so a page adds up the parts its filters keep.
#[derive(Debug)]
pub struct Opening(Vec<OpeningPart>);

#[derive(Debug, db::FromRow)]
struct OpeningPart {
    kostenplaats_id: Option<KostenplaatsId>,
    corrected: bool,
    amount: Cents,
}

impl Opening {
    /// Adds up the parts whose kostenplaats (`None` for none) and correction `keeps` passes.
    ///
    /// # Errors
    ///
    /// Returns an error when the sum overflows.
    pub fn of(&self, keeps: impl Fn(Option<KostenplaatsId>, bool) -> bool) -> laravel::Result<Cents> {
        self.0
            .iter()
            .filter(|part| keeps(part.kostenplaats_id, part.corrected))
            .try_fold(Cents::ZERO, |sum, part| Ok(sum.checked_add(part.amount)?))
    }
}

/// Returns the saldo of an account before `from`, debit positive: the lines of the boekjaren
/// before for a balance account, with the earlier result on the account of the result of the
/// boekjaar, the beginbalans, and the lines of the boekjaar before `from`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn opening(boekjaar: &Boekjaar, account: AccountId, from: Date) -> laravel::Result<Opening> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let carries = result_account(boekjaar).await? == Some(account);
    let parts = db::query!(
        "SELECT l.kostenplaats_id, l.corrected, sum(l.amount)::bigint AS amount
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
          WHERE l.vereniging_id = {vereniging}
            AND ((y.starts_on < {starts_on}
                  AND ((l.account_id = {account} AND k.rgs_code LIKE 'B%') OR ({carries} AND k.rgs_code LIKE 'W%')))
                 OR (y.id = {id} AND l.account_id = {account} AND (l.booked_on < {from} OR l.opens)))
          GROUP BY l.kostenplaats_id, l.corrected"
    )
    .select_as::<OpeningPart>()
    .await?;

    Ok(Opening(parts))
}

/// Lists the lines of an account in `boekjaar` from `from` to `to` by date and entry number; the
/// beginbalans is in [`opening`].
///
/// # Errors
///
/// Returns the database's error.
pub async fn account_lines(
    boekjaar: &Boekjaar,
    account: AccountId,
    from: Date,
    to: Date,
) -> laravel::Result<Vec<AccountLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT journal_entry_id, number, xaf_line_id, transaction, booked_on, kostenplaats_id, amount, corrected
           FROM ledger_lines l
          WHERE l.vereniging_id = {vereniging} AND l.account_id = {account} AND l.boekjaar_id = {id}
            AND NOT l.opens AND l.booked_on BETWEEN {from} AND {to}
          ORDER BY booked_on, number NULLS FIRST, id"
    )
    .select_as::<AccountLineRow>()
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(AccountLine {
                source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
                booked_on: row.booked_on,
                kostenplaats_id: row.kostenplaats_id,
                amount: row.amount,
                corrected: row.corrected,
            })
        })
        .collect()
}
