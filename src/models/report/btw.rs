// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw figures and lines of a tijdvak.

use laravel::db;
use laravel::time::civil::Date;

use super::{Source, source};
use crate::models::account::decrypt_names;
use crate::models::{AccountId, JournalEntryId, VerenigingId, XafLineId};
use opencash_money::Cents;

/// The omzet and the btw of one rubriek of the aangifte in a tijdvak, in cents.
#[derive(Debug, db::FromRow)]
pub struct BtwFigure {
    pub rubriek: String,
    pub omzet: Cents,
    pub btw: Cents,
}

/// Sums the lines with a btw-code dated from `from` to `to` per rubriek. A line on the account of
/// the btw owed (RGS `BSchBepBtw`) or of the voorbelasting (`BSchBepBoo`) counts as btw, any other
/// line as omzet. Sales (rubriek 1 and 3) and the btw owed count credit positive; purchases
/// (rubriek 2 and 4) and the voorbelasting (5b) debit positive.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: GSP OB aangifte & Suppletie 2025_3: rubrieken 1a to 4b hold the omzet and the btw owed on
// it, 5b the voorbelasting; Wet OB 1968 art. 12 lid 2 makes the btw of rubriek 2a and 4 owed by
// the buyer, who deducts it again under art. 15 lid 1.
pub async fn btw_figures(vereniging: VerenigingId, from: Date, to: Date) -> laravel::Result<Vec<BtwFigure>> {
    db::query!(
        "SELECT c.rubriek,
                coalesce(sum(CASE WHEN left(c.rubriek, 1) IN ('2', '4') THEN l.amount ELSE -l.amount END)
                         FILTER (WHERE k.rgs_code NOT IN ('BSchBepBtw', 'BSchBepBoo')), 0)::bigint AS omzet,
                coalesce(sum(CASE WHEN c.rubriek = '5b' THEN l.amount ELSE -l.amount END)
                         FILTER (WHERE k.rgs_code IN ('BSchBepBtw', 'BSchBepBoo')), 0)::bigint AS btw
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN btw_codes c ON c.code = l.btw_code
          WHERE l.vereniging_id = {vereniging} AND l.booked_on BETWEEN {from} AND {to}
          GROUP BY c.rubriek"
    )
    .select_as::<BtwFigure>()
    .await
}

/// A line behind a btw figure: its entry, the account and its omzet or btw as [`btw_figures`]
/// counts it.
#[derive(Debug)]
pub struct BtwLine {
    pub source: Source,
    pub booked_on: Date,
    pub account_number: String,
    pub account_name: String,
    pub account_name_en: String,
    pub omzet: Cents,
    pub btw: Cents,
}

#[derive(db::FromRow)]
struct BtwLineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    account_id: AccountId,
    account_number: String,
    account_name: Vec<u8>,
    account_name_en: Vec<u8>,
    omzet: Cents,
    btw: Cents,
}

/// Lists the lines of one rubriek dated from `from` to `to`, by date and entry number.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does
/// not decrypt.
pub async fn btw_lines(vereniging: VerenigingId, rubriek: &str, from: Date, to: Date) -> laravel::Result<Vec<BtwLine>> {
    let rows = db::query!(
        "SELECT l.journal_entry_id, l.number, l.xaf_line_id, l.transaction, l.booked_on, a.id AS account_id,
                a.number AS account_number, a.name AS account_name, a.name_en AS account_name_en,
                CASE WHEN k.rgs_code IN ('BSchBepBtw', 'BSchBepBoo') THEN 0
                     WHEN left(c.rubriek, 1) IN ('2', '4') THEN l.amount ELSE -l.amount END::bigint AS omzet,
                CASE WHEN k.rgs_code NOT IN ('BSchBepBtw', 'BSchBepBoo') THEN 0
                     WHEN c.rubriek = '5b' THEN l.amount ELSE -l.amount END::bigint AS btw
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN btw_codes c ON c.code = l.btw_code
          WHERE l.vereniging_id = {vereniging} AND c.rubriek = {rubriek}
            AND l.booked_on BETWEEN {from} AND {to}
          ORDER BY l.booked_on, l.number NULLS FIRST, l.id"
    )
    .select_as::<BtwLineRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (account_name, account_name_en) =
            decrypt_names(vereniging, row.account_id, &row.account_name, &row.account_name_en).await?;
        shown.push(BtwLine {
            source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
            booked_on: row.booked_on,
            account_number: row.account_number,
            account_name,
            account_name_en,
            omzet: row.omzet,
            btw: row.btw,
        });
    }

    Ok(shown)
}

/// The btw tijdvakken of the vereniging from `from` to `to`, each as its first and its last day.
///
/// # Errors
///
/// Returns the database's error.
pub async fn btw_tijdvakken(from: Date, to: Date) -> laravel::Result<Vec<(Date, Date)>> {
    #[derive(db::FromRow)]
    struct Tijdvak {
        starts_on: Date,
        ends_on: Date,
    }
    let rows = db::query!(
        "SELECT lower(t)::date AS starts_on, (upper(t) - 1)::date AS ends_on
           FROM btw_tijdvakken({from}, {to}) t"
    )
    .select_as::<Tijdvak>()
    .await?;

    Ok(rows.into_iter().map(|row| (row.starts_on, row.ends_on)).collect())
}
