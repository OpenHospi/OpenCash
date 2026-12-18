// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The figures of the boekjaar a vereniging closed elsewhere, from the lines of its file.

use laravel::db;
use laravel::time::civil::Date;

use super::{FileKind, XafLineId};
use crate::encryption::{self, KeyError};
use crate::models::report::{self, AccountSaldo, Resultaat, SaldoRow};
use crate::models::{Boekjaar, UserId};

/// The result accounts of the closed boekjaar before a first boekjaar, each mapped account with
/// what that boekjaar moved on it, and its result: the prior year of the first boekjaar.
pub struct PriorYear {
    /// The `fiscalYear` of the file.
    pub label: String,
    pub saldi: Vec<AccountSaldo>,
    pub result: Resultaat,
}

/// Returns the result accounts of the closed file of the switch confirmed into `boekjaar`, under
/// the RGS codes `boekjaar` holds, or none when no closed file came before it.
///
/// # Errors
///
/// Returns the database's error and a [`crate::encryption::KeyError`] when a name does not
/// decrypt.
pub async fn prior_year(boekjaar: &Boekjaar) -> laravel::Result<Option<PriorYear>> {
    let (vereniging, id, afgesloten) = (boekjaar.vereniging_id, boekjaar.id, FileKind::Afgesloten);
    let Some(label) = db::query!(
        "SELECT f.fiscal_year FROM xaf_files f
           JOIN xaf_switches s ON s.vereniging_id = f.vereniging_id AND s.id = f.xaf_switch_id
          WHERE f.vereniging_id = {vereniging} AND s.boekjaar_id = {id} AND s.journal_entry_id IS NOT NULL
            AND f.kind = {afgesloten}"
    )
    .scalar::<String>()
    .await?
    else {
        return Ok(None);
    };
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, k.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, r.omslagcode,
                o.debit_credit AS omslag_debit_credit, orubriek.debit_credit AS omslag_rubriek_debit_credit,
                sum(x.amount)::bigint AS cents
           FROM xaf_lines x
           JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id AND f.kind = {afgesloten}
           JOIN xaf_switches w ON w.vereniging_id = f.vereniging_id AND w.id = f.xaf_switch_id AND w.boekjaar_id = {id}
           JOIN accounts a ON a.vereniging_id = x.vereniging_id AND a.id = x.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                        AND s.account_id = a.id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
           LEFT JOIN rgs_codes o ON o.version = r.version AND o.code = r.omslagcode
           LEFT JOIN rgs_codes orubriek ON orubriek.version = r.version AND orubriek.code = left(r.omslagcode, 4)
          WHERE x.vereniging_id = {vereniging} AND NOT x.opening AND k.rgs_code LIKE 'W%'
          GROUP BY a.id, k.rgs_code, r.debit_credit, rubriek.debit_credit, r.omslagcode, o.debit_credit, orubriek.debit_credit
          ORDER BY a.number"
    )
    .select_as::<SaldoRow>()
    .await?;
    let saldi = report::decrypted(vereniging, rows).await?;
    // NOTE: RGS 3.9 (the D/C column of the workbook), as report::result sums a boekjaar.
    let sum = |credit: Option<bool>| -> i64 {
        saldi
            .iter()
            .filter(|saldo| credit.is_none_or(|credit| (saldo.debit_credit.as_deref() == Some("C")) == credit))
            .map(|saldo| saldo.cents)
            .sum()
    };
    let result = Resultaat {
        baten: -sum(Some(true)),
        lasten: sum(Some(false)),
        saldo: -sum(None),
    };

    Ok(Some(PriorYear { label, saldi, result }))
}

/// A line of the current file of the switch confirmed into a boekjaar, as the export lists it.
#[derive(Debug)]
pub struct HistoryRow {
    /// The `nr` of its transaction in the file.
    pub transaction: String,
    pub booked_on: Date,
    pub description: String,
    pub account: String,
    pub kostenplaats: Option<i32>,
    pub subkostenplaats: Option<i16>,
    /// Cents, debit positive.
    pub amount: i64,
    pub btw_code: Option<String>,
    /// The penningmeester who read the file in.
    pub uploaded_by: UserId,
}

#[derive(db::FromRow)]
struct Row {
    id: XafLineId,
    transaction: String,
    booked_on: Date,
    description: Vec<u8>,
    account: String,
    kostenplaats: Option<i32>,
    subkostenplaats: Option<i16>,
    amount: i64,
    btw_code: Option<String>,
    uploaded_by: UserId,
}

/// Lists the history lines in `boekjaar`, in the order of their file.
///
/// # Errors
///
/// Returns the database's error and a [`crate::encryption::KeyError`] when a description does not
/// decrypt.
pub async fn history(boekjaar: &Boekjaar) -> laravel::Result<Vec<HistoryRow>> {
    let (vereniging, id, lopend) = (boekjaar.vereniging_id, boekjaar.id, FileKind::Lopend);
    let rows = db::query!(
        "SELECT x.id, x.transaction, x.booked_on, x.description, a.number AS account, k.number AS kostenplaats,
                s.number AS subkostenplaats, x.amount, x.btw_code, w.uploaded_by
           FROM xaf_lines x
           JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id AND f.kind = {lopend}
           JOIN xaf_switches w ON w.vereniging_id = f.vereniging_id AND w.id = f.xaf_switch_id
                              AND w.boekjaar_id = {id} AND w.journal_entry_id IS NOT NULL
           JOIN accounts a ON a.vereniging_id = x.vereniging_id AND a.id = x.account_id
           LEFT JOIN kostenplaatsen k ON k.vereniging_id = x.vereniging_id AND k.id = x.kostenplaats_id
           LEFT JOIN subkostenplaatsen s ON s.vereniging_id = x.vereniging_id AND s.id = x.subkostenplaats_id
          WHERE x.vereniging_id = {vereniging} AND NOT x.opening
          ORDER BY x.id"
    )
    .select_as::<Row>()
    .await?;
    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let plaintext = encryption::decrypt(
            vereniging,
            &format!("xaf_lines/{}/description", row.id),
            &row.description,
        )
        .await?;
        shown.push(HistoryRow {
            transaction: row.transaction,
            booked_on: row.booked_on,
            description: String::from_utf8(plaintext).map_err(|_| KeyError::Undecryptable)?,
            account: row.account,
            kostenplaats: row.kostenplaats,
            subkostenplaats: row.subkostenplaats,
            amount: row.amount,
            btw_code: row.btw_code,
            uploaded_by: row.uploaded_by,
        });
    }

    Ok(shown)
}
