// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The lines of one account in a boekjaar, with the saldo after each.

use laravel::db;
use laravel::time::civil::Date;

use super::{Source, result_account, source};
use crate::models::{AccountId, Boekjaar, JournalEntryId, KostenplaatsId, XafLineId};
use opencash_money::Cents;

/// A line of an account in a boekjaar, with the saldo after it, debit positive.
#[derive(Debug)]
pub struct AccountLine {
    pub source: Source,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub amount: Cents,
    pub saldo: Cents,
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
    saldo: Cents,
    corrected: bool,
}

/// Which lines of an account the page shows: a period of the boekjaar, one kostenplaats, and
/// whether corrected entries stay out.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub from: Date,
    pub to: Date,
    pub kostenplaats: Option<KostenplaatsId>,
    pub hide_corrected: bool,
}

impl Selection {
    /// Selects every line of the boekjaar.
    pub fn whole(boekjaar: &Boekjaar) -> Self {
        Self {
            from: boekjaar.starts_on,
            to: boekjaar.ends_on,
            kostenplaats: None,
            hide_corrected: false,
        }
    }
}

/// Returns the saldo of the selected lines of an account before `selection.from`, debit
/// positive: those of the boekjaren before for a balance account, with the earlier result on the
/// account of the result of the boekjaar, the beginbalans, and those of the boekjaar before the
/// period.
///
/// # Errors
///
/// Returns the database's error.
pub async fn opening(boekjaar: &Boekjaar, account: AccountId, selection: &Selection) -> laravel::Result<Cents> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let carries = result_account(boekjaar).await? == Some(account);
    let Selection {
        from,
        kostenplaats,
        hide_corrected,
        ..
    } = *selection;
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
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
            AND ({kostenplaats}::bigint IS NULL OR l.kostenplaats_id = {kostenplaats})
            AND NOT ({hide_corrected} AND l.corrected)"
    )
    .scalar::<Cents>()
    .await
    .map(Option::unwrap_or_default)
}

/// Lists the selected lines of an account in `boekjaar` by date and entry number, each with the
/// saldo after it, starting from `begin`; the beginbalans is in `begin`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn account_lines(
    boekjaar: &Boekjaar,
    account: AccountId,
    selection: &Selection,
    begin: Cents,
) -> laravel::Result<Vec<AccountLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let Selection {
        from,
        to,
        kostenplaats,
        hide_corrected,
    } = *selection;
    let rows = db::query!(
        "SELECT journal_entry_id, number, xaf_line_id, transaction, booked_on, kostenplaats_id, amount,
                ({begin} + sum(amount) OVER (ORDER BY booked_on, number NULLS FIRST, id))::bigint AS saldo,
                corrected
           FROM ledger_lines l
          WHERE l.vereniging_id = {vereniging} AND l.account_id = {account} AND l.boekjaar_id = {id}
            AND NOT l.opens AND l.booked_on BETWEEN {from} AND {to}
            AND ({kostenplaats}::bigint IS NULL OR l.kostenplaats_id = {kostenplaats})
            AND NOT ({hide_corrected} AND l.corrected)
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
                saldo: row.saldo,
                corrected: row.corrected,
            })
        })
        .collect()
}
