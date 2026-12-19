// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The chart of accounts, the journal lines, the XAF auditfile and the totals.

use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use opencash_money::Cents;
use opencash_xaf::{AccountKind, Auditfile, FiscalYear, LedgerAccount, OpeningLine, Transaction, TransactionLine};

use super::Archive;
use crate::encryption;
use crate::models::report;
use crate::models::xaf_switch;
use crate::models::{Boekjaar, Vereniging, today};

#[derive(db::FromRow)]
struct AccountRow {
    id: i64,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    enabled: bool,
    kostenplaats: Option<i32>,
    rgs_version: String,
    rgs_code: String,
    debit_credit: Option<String>,
}

/// Writes the chart of accounts and its RGS koppeling as the boekjaar holds it: a closed boekjaar
/// keeps the code each account had when it closed. Returns the chart for the audit file.
pub(super) async fn accounts(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<Vec<LedgerAccount>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT a.id, a.number, a.name, a.name_en, a.enabled, k.number AS kostenplaats,
                coalesce(b.rgs_version, a.rgs_version) AS rgs_version, coalesce(b.rgs_code, a.rgs_code) AS rgs_code,
                r.debit_credit::text AS debit_credit
           FROM accounts a
           LEFT JOIN boekjaar_accounts b ON b.vereniging_id = a.vereniging_id AND b.boekjaar_id = {id} AND b.account_id = a.id
           LEFT JOIN kostenplaatsen k ON k.vereniging_id = a.vereniging_id AND k.id = a.kostenplaats_id
           LEFT JOIN rgs_codes r ON r.version = coalesce(b.rgs_version, a.rgs_version)
                                AND r.code = coalesce(b.rgs_code, a.rgs_code)
          WHERE a.vereniging_id = {vereniging}
          ORDER BY a.number"
    )
    .select_as::<AccountRow>()
    .await?;
    let mut chart = Vec::with_capacity(rows.len());
    let mut koppeling = Vec::with_capacity(rows.len());
    let mut ledger = Vec::with_capacity(rows.len());
    for row in rows {
        let name =
            encryption::decrypt_text(vereniging, &encryption::record("accounts", row.id, "name"), &row.name).await?;
        // NOTE: XMLAuditfileFinancieel_4.0_FunHie, ledgerAccount/accTp: B for the balans, P for
        // the result, which is the first letter of the account's RGS code.
        ledger.push(LedgerAccount {
            id: row.number.clone(),
            description: name.clone(),
            kind: if row.rgs_code.starts_with('B') {
                AccountKind::Balance
            } else {
                AccountKind::ProfitAndLoss
            },
            rgs_code: Some(row.rgs_code.clone()),
        });
        chart.push(vec![
            row.number.clone(),
            name,
            encryption::decrypt_text(
                vereniging,
                &encryption::record("accounts", row.id, "name_en"),
                &row.name_en,
            )
            .await?,
            row.enabled.to_string(),
            row.kostenplaats
                .map(|number| format!("{number:03}"))
                .unwrap_or_default(),
        ]);
        koppeling.push(vec![
            row.number,
            row.rgs_version,
            row.rgs_code,
            row.debit_credit.unwrap_or_default(),
        ]);
    }
    archive
        .csv(
            "rekeningen.csv",
            &["nummer", "naam", "naam_en", "actief", "kostenplaats"],
            &chart,
        )
        .await?;
    archive
        .csv(
            "rgs-koppeling.csv",
            &["rekening", "rgs_versie", "rgs_code", "debet_credit"],
            &koppeling,
        )
        .await?;

    Ok(ledger)
}

#[derive(db::FromRow)]
struct LineRow {
    entry_id: i64,
    number: i64,
    booked_on: String,
    description: Vec<u8>,
    reason: Option<Vec<u8>>,
    opening: bool,
    posted_by: i64,
    posted_at: String,
    reverses: Option<i64>,
    corrects: Option<i64>,
    account: String,
    kostenplaats: Option<i32>,
    subkostenplaats: Option<i16>,
    amount: i64,
    btw_code: Option<String>,
    rgs_mutatie: Option<String>,
}

/// Writes every history line and every line of every entry of the boekjaar, the opening entry
/// marked, with the docRefs of the entry's documents. Returns the transactions but the opening
/// entry for the audit file.
pub(super) async fn lines(
    archive: &mut Archive,
    boekjaar: &Boekjaar,
    doc_refs: &HashMap<i64, Vec<String>>,
) -> laravel::Result<Vec<Transaction>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT e.id AS entry_id, e.number, e.booked_on::text AS booked_on, e.description, e.reason, e.opening,
                e.posted_by, to_char(e.posted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS posted_at,
                r.number AS reverses, c.number AS corrects, a.number AS account, k.number AS kostenplaats,
                s.number AS subkostenplaats, l.amount, l.btw_code, l.rgs_mutatie
           FROM journal_lines l
           JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN kostenplaatsen k ON k.vereniging_id = l.vereniging_id AND k.id = l.kostenplaats_id
           LEFT JOIN subkostenplaatsen s ON s.vereniging_id = l.vereniging_id AND s.id = l.subkostenplaats_id
           LEFT JOIN journal_entries r ON r.vereniging_id = e.vereniging_id AND r.id = e.reverses
           LEFT JOIN journal_entries c ON c.vereniging_id = e.vereniging_id AND c.id = e.corrects
          WHERE l.vereniging_id = {vereniging} AND e.boekjaar_id = {id}
          ORDER BY e.number, l.id"
    )
    .select_as::<LineRow>()
    .await?;
    let history = xaf_switch::history(boekjaar).await?;
    let mut texts: Option<(i64, String, String)> = None;
    let mut table = Vec::with_capacity(history.len() + rows.len());
    let mut transactions: Vec<Transaction> = Vec::new();
    // NOTE: docs/ARCHITECTURE.md 4.12 (#599): the lines of the switch before OpenCash count in the
    // boekjaar, so they come first, each transaction marked as the XAF's.
    for line in history {
        let number = format!("XAF {}", line.transaction);
        let kostenplaats = line.kostenplaats.map(|number| format!("{number:03}"));
        let subkostenplaats = line
            .kostenplaats
            .zip(line.subkostenplaats)
            .map(|(kostenplaats, number)| format!("{kostenplaats:03}.{number:02}"));
        if transactions.last().is_none_or(|last| last.nr != number) {
            transactions.push(Transaction {
                doc_ref: number.clone(),
                nr: number.clone(),
                description: line.description.clone(),
                booked_on: line.booked_on,
                user: line.uploaded_by.to_string(),
                lines: Vec::new(),
            });
        }
        transactions.last_mut().or_abort(500)?.lines.push(TransactionLine {
            account: line.account.clone(),
            cents: Cents::new(line.amount)?,
            cost: kostenplaats.clone(),
            project: subkostenplaats.clone(),
        });
        table.push(vec![
            number,
            line.booked_on.to_string(),
            line.description,
            line.account,
            kostenplaats.unwrap_or_default(),
            subkostenplaats.unwrap_or_default(),
            Cents::new(line.amount)?.max(Cents::ZERO).decimal(),
            Cents::new(line.amount)?.negated().max(Cents::ZERO).decimal(),
            line.btw_code.unwrap_or_default(),
            String::new(),
            false.to_string(),
            String::new(),
            String::new(),
            String::new(),
            line.uploaded_by.to_string(),
            String::new(),
            String::new(),
        ]);
    }
    for row in rows {
        // The rows come entry by entry, so each entry's texts open once.
        if texts.as_ref().is_none_or(|(entry, _, _)| *entry != row.entry_id) {
            let description = encryption::decrypt_text(
                vereniging,
                &encryption::record("journal_entries", row.entry_id, "description"),
                &row.description,
            )
            .await?;
            let reason = match &row.reason {
                Some(reason) => {
                    encryption::decrypt_text(
                        vereniging,
                        &encryption::record("journal_entries", row.entry_id, "reason"),
                        reason,
                    )
                    .await?
                }
                None => String::new(),
            };
            texts = Some((row.entry_id, description, reason));
        }
        let (_, description, reason) = texts.as_ref().or_abort(500)?;
        let kostenplaats = row
            .kostenplaats
            .map(|number| format!("{number:03}"))
            .unwrap_or_default();
        let subkostenplaats = row
            .kostenplaats
            .zip(row.subkostenplaats)
            .map(|(kostenplaats, number)| format!("{kostenplaats:03}.{number:02}"))
            .unwrap_or_default();
        let refs = doc_refs
            .get(&row.entry_id)
            .map(|refs| refs.join(" "))
            .unwrap_or_default();
        // NOTE: XMLAuditfileFinancieel_4.0_FunHie, openingBalance: the beginbalans goes only there,
        // never under transactions. The kostenplaats goes in trLine/cost and the subkostenplaats in
        // trLine/project, the element the XSD has for it (docs/ARCHITECTURE.md 4.5).
        if !row.opening {
            let number = boekjaar.entry_number(row.number);
            if transactions.last().is_none_or(|last| last.nr != number) {
                transactions.push(Transaction {
                    doc_ref: if refs.is_empty() { number.clone() } else { refs.clone() },
                    nr: number,
                    description: description.clone(),
                    booked_on: row.booked_on.parse()?,
                    user: row.posted_by.to_string(),
                    lines: Vec::new(),
                });
            }
            transactions.last_mut().or_abort(500)?.lines.push(TransactionLine {
                account: row.account.clone(),
                cents: Cents::new(row.amount)?,
                cost: (!kostenplaats.is_empty()).then(|| kostenplaats.clone()),
                project: (!subkostenplaats.is_empty()).then(|| subkostenplaats.clone()),
            });
        }
        table.push(vec![
            row.number.to_string(),
            row.booked_on,
            description.clone(),
            row.account,
            kostenplaats,
            subkostenplaats,
            Cents::new(row.amount)?.max(Cents::ZERO).decimal(),
            Cents::new(row.amount)?.negated().max(Cents::ZERO).decimal(),
            row.btw_code.unwrap_or_default(),
            row.rgs_mutatie.unwrap_or_default(),
            row.opening.to_string(),
            row.reverses.map(|number| number.to_string()).unwrap_or_default(),
            row.corrects.map(|number| number.to_string()).unwrap_or_default(),
            reason.clone(),
            row.posted_by.to_string(),
            row.posted_at,
            refs,
        ]);
    }

    archive
        .csv(
            "boekingsregels.csv",
            &[
                "boeking",
                "datum",
                "omschrijving",
                "rekening",
                "kostenplaats",
                "subkostenplaats",
                "debet",
                "credit",
                "btw_code",
                "rgs_mutatie",
                "beginbalans",
                "keert_terug",
                "corrigeert",
                "reden",
                "geboekt_door",
                "geboekt_op",
                "docref",
            ],
            &table,
        )
        .await?;

    Ok(transactions)
}

/// Writes the boekjaar as an XML Auditfile Financieel 4.0, unless it reaches into three calendar
/// years, which XAF cannot name; LEESMIJ then says so.
// NOTE: docs/ARCHITECTURE.md 4.11 and the ODB package XML Auditfile Financieel 4.0.3: one RGScode
// per ledgerAccount and the boekjaar's RGS version in the header. FunHie company/taxRegIdent is the
// btw-id, empty without one, and Commercenr the KvK number of the signup, left out without one.
pub(super) async fn auditfile(
    archive: &mut Archive,
    boekjaar: &Boekjaar,
    accounts: Vec<LedgerAccount>,
    opening: Vec<report::OpeningSaldo>,
    transactions: Vec<Transaction>,
) -> laravel::Result<()> {
    let Ok(fiscal_year) = FiscalYear::new(boekjaar.starts_on, boekjaar.ends_on) else {
        return Ok(());
    };
    let vereniging = Vereniging::find_or_fail(boekjaar.vereniging_id).await?;
    let file = Auditfile {
        fiscal_year,
        created_on: today()?,
        software_version: env!("CARGO_PKG_VERSION").to_owned(),
        rgs_version: boekjaar.rgs_version.clone(),
        tax_reg_ident: vereniging.decrypt_btw_id().await?.unwrap_or_default(),
        company_name: vereniging.name,
        commerce_nr: vereniging.kvk_number,
        accounts,
        opening: opening
            .into_iter()
            .map(|saldo| {
                Ok(OpeningLine {
                    account: saldo.number,
                    cents: Cents::new(saldo.cents)?,
                })
            })
            .collect::<laravel::Result<_>>()?,
        transactions,
    };

    archive.add("auditfile.xaf", file.to_xml()?.as_bytes(), true).await
}

#[derive(db::FromRow)]
struct TotalRow {
    account: String,
    kostenplaats: Option<i32>,
    debit: i64,
    credit: i64,
}

/// Writes the debit and credit totals of the boekjaar per account and kostenplaats, to compare
/// with after OpenCash deleted the books (docs/ARCHITECTURE.md 4.11).
pub(super) async fn totals(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT a.number AS account, k.number AS kostenplaats,
                coalesce(sum(l.amount) FILTER (WHERE l.amount > 0), 0)::bigint AS debit,
                coalesce(-sum(l.amount) FILTER (WHERE l.amount < 0), 0)::bigint AS credit
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN kostenplaatsen k ON k.vereniging_id = l.vereniging_id AND k.id = l.kostenplaats_id
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
          GROUP BY a.number, k.number
          ORDER BY a.number, k.number NULLS FIRST"
    )
    .select_as::<TotalRow>()
    .await?;
    let table: Vec<_> = rows
        .into_iter()
        .map(|row| -> laravel::Result<Vec<String>> {
            Ok(vec![
                row.account,
                row.kostenplaats
                    .map(|number| format!("{number:03}"))
                    .unwrap_or_default(),
                Cents::new(row.debit)?.decimal(),
                Cents::new(row.credit)?.decimal(),
                Cents::new(row.debit)?.checked_sub(Cents::new(row.credit)?)?.decimal(),
            ])
        })
        .collect::<laravel::Result<_>>()?;

    archive
        .csv(
            "totalen.csv",
            &["rekening", "kostenplaats", "debet", "credit", "saldo"],
            &table,
        )
        .await
}
