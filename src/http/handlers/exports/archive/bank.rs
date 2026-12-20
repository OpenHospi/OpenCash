// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bank accounts, statements, lines and the bank's own files.

use std::collections::HashMap;

use laravel::db;
use opencash_money::Cents;

use super::Archive;
use crate::encryption::{self, KeyError};
use crate::models::{BankFile, Boekjaar, ForeignLine, JournalEntry, LineDetails};

#[derive(db::FromRow)]
struct BankAccountRow {
    id: i64,
    account: String,
    iban: Vec<u8>,
}

#[derive(db::FromRow)]
struct StatementRow {
    id: i64,
    bank_account_id: i64,
    opening_on: String,
    opening_cents: Option<Cents>,
    closing_on: String,
    closing_cents: Option<Cents>,
    gap: bool,
    imported_by: Option<i64>,
    imported_at: String,
    source: String,
}

#[derive(db::FromRow)]
struct BankLineRow {
    id: i64,
    bank_account_id: i64,
    bank_statement_id: i64,
    booked_on: String,
    cents: Cents,
    details: Vec<u8>,
    entry: Option<i64>,
}

/// Writes the bank accounts with their IBANs, and the statements and lines of the boekjaar with
/// every line still to process.
pub(super) async fn bank(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let (vereniging, starts_on, ends_on) = (boekjaar.vereniging_id, boekjaar.starts_on, boekjaar.ends_on);
    let accounts = db::query!(
        "SELECT b.id, a.number AS account, b.iban FROM bank_accounts b
           JOIN accounts a ON a.vereniging_id = b.vereniging_id AND a.id = b.account_id
          WHERE b.vereniging_id = {vereniging} ORDER BY b.id"
    )
    .select_as::<BankAccountRow>()
    .await?;
    let mut ibans = HashMap::with_capacity(accounts.len());
    let mut table = Vec::with_capacity(accounts.len());
    for account in accounts {
        let iban = encryption::decrypt_text(
            vereniging,
            &encryption::record("bank_accounts", account.id, "iban"),
            &account.iban,
        )
        .await?;
        table.push(vec![iban.clone(), account.account]);
        ibans.insert(account.id, iban);
    }
    archive.csv("bankrekeningen.csv", &["iban", "rekening"], &table).await?;

    let statements = db::query!(
        "SELECT id, bank_account_id, opening_on::text AS opening_on, opening_cents, closing_on::text AS closing_on,
                closing_cents, gap, imported_by, source,
                to_char(imported_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS imported_at
           FROM bank_statements
          WHERE vereniging_id = {vereniging} AND opening_on <= {ends_on} AND closing_on >= {starts_on}
          ORDER BY id"
    )
    .select_as::<StatementRow>()
    .await?;
    let table: Vec<_> = statements
        .into_iter()
        .map(|row| -> laravel::Result<Vec<String>> {
            Ok(vec![
                row.id.to_string(),
                ibans.get(&row.bank_account_id).cloned().unwrap_or_default(),
                row.opening_on,
                row.opening_cents.map(Cents::decimal).unwrap_or_default(),
                row.closing_on,
                row.closing_cents.map(Cents::decimal).unwrap_or_default(),
                row.gap.to_string(),
                row.imported_by.map(|user| user.to_string()).unwrap_or_default(),
                row.imported_at,
                row.source,
            ])
        })
        .collect::<laravel::Result<_>>()?;
    archive
        .csv(
            "bankafschriften.csv",
            &[
                "afschrift",
                "iban",
                "begindatum",
                "beginsaldo",
                "einddatum",
                "eindsaldo",
                "aansluiting_ontbreekt",
                "geimporteerd_door",
                "geimporteerd_op",
                "bron",
            ],
            &table,
        )
        .await?;

    let lines = db::query!(
        "SELECT b.id, b.bank_account_id, b.bank_statement_id, b.booked_on::text AS booked_on, b.cents, b.details,
                e.number AS entry
           FROM bank_lines b
           LEFT JOIN journal_entries e ON e.vereniging_id = b.vereniging_id AND e.id = b.journal_entry_id
          WHERE b.vereniging_id = {vereniging}
            AND (b.booked_on BETWEEN {starts_on} AND {ends_on} OR b.journal_entry_id IS NULL)
          ORDER BY b.booked_on, b.id"
    )
    .select_as::<BankLineRow>()
    .await?;
    let mut table = Vec::with_capacity(lines.len());
    for line in lines {
        let details: LineDetails = serde_json::from_str(
            &encryption::decrypt_text(
                vereniging,
                &encryption::record("bank_lines", line.id, "details"),
                &line.details,
            )
            .await?,
        )
        .map_err(|_| laravel::Error::from(KeyError::Undecryptable))?;
        table.push(vec![
            line.bank_statement_id.to_string(),
            ibans.get(&line.bank_account_id).cloned().unwrap_or_default(),
            line.booked_on,
            line.cents.decimal(),
            details.counterparty.unwrap_or_default(),
            details.iban.unwrap_or_default(),
            details.description,
            details.code.unwrap_or_default(),
            line.entry.map(|number| number.to_string()).unwrap_or_default(),
        ]);
    }

    archive
        .csv(
            "bankregels.csv",
            &[
                "afschrift",
                "iban",
                "datum",
                "bedrag",
                "tegenpartij",
                "iban_tegenpartij",
                "omschrijving",
                "code",
                "boeking",
            ],
            &table,
        )
        .await?;

    let lines = ForeignLine::query()
        .filter(
            ForeignLine::vereniging_id.eq(vereniging)
                & ((ForeignLine::booked_on.ge(starts_on) & ForeignLine::booked_on.le(ends_on))
                    | ForeignLine::journal_entry_id.is_null()),
        )
        .order_by(ForeignLine::booked_on)
        .order_by(ForeignLine::id)
        .get()
        .await?;
    let mut table = Vec::with_capacity(lines.len());
    for line in lines {
        let details = line.decrypt_details().await?;
        let entry = match line.journal_entry_id {
            Some(id) => JournalEntry::query()
                .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
                .first_or_fail()
                .await?
                .number
                .to_string(),
            None => String::new(),
        };
        table.push(vec![
            ibans.get(&line.bank_account_id.into()).cloned().unwrap_or_default(),
            line.booked_on.to_string(),
            line.currency,
            line.amount,
            details.counterparty.unwrap_or_default(),
            details.account.unwrap_or_default(),
            details.description,
            entry,
        ]);
    }

    archive
        .csv(
            "bankregels-andere-valuta.csv",
            &[
                "iban",
                "datum",
                "valuta",
                "bedrag",
                "tegenpartij",
                "rekening_tegenpartij",
                "omschrijving",
                "boeking",
            ],
            &table,
        )
        .await
}

/// Writes every statement file whose statements reach into the boekjaar, as the bank wrote it, and
/// `bankbestanden.csv`, which names who uploaded each.
// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the bank's own record goes along unchanged.
pub(super) async fn bank_files(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let files = BankFile::query()
        .filter(
            BankFile::vereniging_id.eq(boekjaar.vereniging_id)
                & BankFile::starts_on.le(boekjaar.ends_on)
                & BankFile::ends_on.ge(boekjaar.starts_on),
        )
        .order_by(BankFile::id)
        .get()
        .await?;
    let mut table = Vec::with_capacity(files.len());
    for file in files {
        let bytes = file.original().await?;
        let extension = if bytes.trim_ascii_start().starts_with(b"<") {
            "xml"
        } else if bytes.starts_with(b"PK\x03\x04") {
            "zip"
        } else {
            "txt"
        };
        let path = format!("bankbestanden/B{}.{extension}", file.id);
        archive.add(&path, &bytes, true).await?;
        table.push(vec![
            path,
            file.starts_on.to_string(),
            file.ends_on.to_string(),
            file.uploaded_by.to_string(),
            file.uploaded_at.to_string(),
        ]);
    }

    archive
        .csv(
            "bankbestanden.csv",
            &["bestand", "van", "tot_en_met", "geupload_door", "geupload_op"],
            &table,
        )
        .await
}
