// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The baten, lasten and saldo of each kostenplaats on the result accounts.

use laravel::db;
use laravel::time::civil::Date;

use super::{Source, source};
use crate::models::account::decrypt_names;
use crate::models::{AccountId, Boekjaar, JournalEntryId, KostenplaatsId, SubkostenplaatsId, XafLineId};
use opencash_money::Cents;

/// What the lines of one kostenplaats on result accounts add up to in a boekjaar.
#[derive(Debug, db::FromRow)]
pub struct KostenplaatsSaldo {
    pub kostenplaats_id: KostenplaatsId,
    pub baten: Cents,
    pub lasten: Cents,
    pub saldo: Cents,
}

/// A line of a kostenplaats on a result account, as its effect on the saldo: baten positive.
#[derive(Debug)]
pub struct KostenplaatsLine {
    pub source: Source,
    pub booked_on: Date,
    pub account_number: String,
    pub account_name: String,
    pub account_name_en: String,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub cents: Cents,
}

#[derive(db::FromRow)]
struct LineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    account_id: AccountId,
    account_number: String,
    account_name: Vec<u8>,
    account_name_en: Vec<u8>,
    subkostenplaats_id: Option<SubkostenplaatsId>,
    cents: Cents,
}

/// Which lines of a kostenplaats to list.
#[derive(Clone, Copy, Debug)]
pub enum Lines {
    All,
    Without,
    Of(SubkostenplaatsId),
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
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
            AND k.rgs_code LIKE 'W%' AND l.kostenplaats_id IS NOT NULL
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
    let rows = db::query!(
        "SELECT l.journal_entry_id, l.number, l.xaf_line_id, l.transaction, l.booked_on, a.id AS account_id,
                a.number AS account_number, a.name AS account_name, a.name_en AS account_name_en,
                l.subkostenplaats_id, (-l.amount)::bigint AS cents
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
            AND l.kostenplaats_id = {kostenplaats} AND coalesce(s.rgs_code, a.rgs_code) LIKE 'W%'
            AND ({all} OR l.subkostenplaats_id IS NOT DISTINCT FROM {sub})
          ORDER BY l.booked_on DESC, l.number DESC NULLS LAST, l.id DESC"
    )
    .select_as::<LineRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (account_name, account_name_en) =
            decrypt_names(vereniging, row.account_id, &row.account_name, &row.account_name_en).await?;
        shown.push(KostenplaatsLine {
            source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
            booked_on: row.booked_on,
            account_number: row.account_number,
            account_name,
            account_name_en,
            subkostenplaats_id: row.subkostenplaats_id,
            cents: row.cents,
        });
    }

    Ok(shown)
}
