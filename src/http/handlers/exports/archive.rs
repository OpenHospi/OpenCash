// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes everything OpenCash holds of a vereniging for one boekjaar into one ZIP that reads
//! without OpenCash (docs/ARCHITECTURE.md 4.11, "De export per boekjaar"). After leaving it is the
//! vereniging's only copy, so it holds the addresses and IBANs too.
//!
//! The encrypted fields and documents are opened with the vereniging's own data key, in the
//! request of a bestuurslid of that vereniging.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use aws_lc_rs::digest::{SHA256, digest};
use laravel::db;
use laravel::http::Sender;
use laravel::prelude::*;
use opencash_money::Cents;
use opencash_xaf::{AccountKind, Auditfile, FiscalYear, LedgerAccount, OpeningLine, Transaction, TransactionLine};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, StreamWriter, ZipWriter};

use super::super::reports::export::{decimal, neutralised};
use super::super::reports::{balans, btw, grootboek, kostenplaatsen, saldibalans, staat_van_baten_en_lasten};
use crate::encryption::{self, KeyError};
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::xaf_switch::{self, FileKind};
use crate::models::{
    BankFile, Boekjaar, Boekjaren, BtwStatus, Document, DocumentId, LineDetails, User, Vereniging, VerenigingId,
    XafFile, XafSwitch, today,
};
use crate::rules::BtwForm;
use crate::rules::btw_tarieven::TARIEVEN;

/// The bytes the ZIP wrote that have not gone to the client yet.
#[derive(Clone, Default)]
struct Pending(Arc<Mutex<Vec<u8>>>);

impl Pending {
    /// Takes the bytes written so far.
    fn take(&self) -> io::Result<Vec<u8>> {
        let mut bytes = self
            .0
            .lock()
            .map_err(|_| io::Error::other("the ZIP buffer is poisoned"))?;

        Ok(std::mem::take(&mut *bytes))
    }
}

impl Write for Pending {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("the ZIP buffer is poisoned"))?
            .extend_from_slice(buf);

        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The ZIP being sent, with the SHA-256 of every file in it for `MANIFEST.sha256`. Each file goes
/// to the client once it is written, so the server holds one file at a time, never the whole ZIP.
// NOTE: APPNOTE.TXT 6.3.10 section 4.3.9: without seeking, each entry carries its sizes and CRC in
// a data descriptor after its data, which the zip crate's stream writer writes.
struct Archive {
    zip: ZipWriter<StreamWriter<Pending>>,
    pending: Pending,
    sender: Sender,
    manifest: Vec<(String, String)>,
}

impl Archive {
    fn new(sender: Sender) -> Self {
        let pending = Pending::default();
        Self {
            zip: ZipWriter::new_stream(pending.clone()),
            pending,
            sender,
            manifest: Vec::new(),
        }
    }

    /// Adds a file and sends what the ZIP wrote; a PDF or photo is stored as it is, since deflating
    /// it again gains nothing.
    async fn add(&mut self, path: &str, bytes: &[u8], deflate: bool) -> laravel::Result<()> {
        let method = if deflate {
            CompressionMethod::Deflated
        } else {
            CompressionMethod::Stored
        };
        self.zip
            .start_file(path, SimpleFileOptions::default().compression_method(method))?;
        self.zip.write_all(bytes)?;
        self.manifest
            .push((hex(digest(&SHA256, bytes).as_ref()), path.to_owned()));

        self.send().await
    }

    /// Sends the bytes the ZIP wrote since the last time.
    async fn send(&self) -> laravel::Result<()> {
        let bytes = self.pending.take()?;
        if bytes.is_empty() {
            return Ok(());
        }

        self.sender.send(bytes).await
    }

    /// Adds a CSV table under `header`.
    // NOTE: RFC 4180 section 2, written by the csv crate; text is neutralised against formulas as
    // every export of OpenCash does (ASVS 5.0 1.2.10), which LEESMIJ explains; a plain number is none.
    async fn csv(&mut self, path: &str, header: &[&str], rows: &[Vec<String>]) -> laravel::Result<()> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(header)?;
        for row in rows {
            for field in row {
                if is_number(field) {
                    writer.write_field(field)?;
                } else {
                    writer.write_field(neutralised(field).as_bytes())?;
                }
            }
            writer.write_record(None::<&[u8]>)?;
        }
        let bytes = writer
            .into_inner()
            .map_err(|error| laravel::Error::from(error.into_error()))?;

        self.add(path, &bytes, true).await
    }

    /// Writes `MANIFEST.sha256` in the format of `sha256sum --check`, closes the ZIP and sends the
    /// rest.
    async fn finish(mut self) -> laravel::Result<()> {
        let manifest: String = self
            .manifest
            .iter()
            .map(|(hash, path)| format!("{hash}  {path}\n"))
            .collect();
        self.zip.start_file("MANIFEST.sha256", SimpleFileOptions::default())?;
        self.zip.write_all(manifest.as_bytes())?;
        self.zip.finish()?;
        let rest = self.pending.take()?;

        self.sender.send(rest).await
    }
}

/// Writes the export of `boekjaar` to `sender`, its reports in the language of `locale`.
///
/// # Errors
///
/// Returns a [`KeyError`] when a field or document does not decrypt, the error of the file
/// storage, and the database's error.
pub async fn write(boekjaar: &Boekjaar, locale: Locale, sender: Sender) -> laravel::Result<()> {
    let vereniging = boekjaar.vereniging_id;
    let mut archive = Archive::new(sender);
    // The XAF files the vereniging switched with are its own record and the source of the
    // beginbalans and history of its first boekjaar, so they go along as they came.
    let switch = XafSwitch::of(vereniging)
        .await?
        .filter(|switch| switch.boekjaar_id == boekjaar.id && switch.journal_entry_id.is_some());
    let imported = match &switch {
        Some(switch) => switch.files().await?,
        None => Vec::new(),
    };
    archive
        .add(
            "LEESMIJ.txt",
            readme(boekjaar, switch.as_ref(), &imported).as_bytes(),
            true,
        )
        .await?;
    for file in &imported {
        archive
            .add(
                &format!("vorig-pakket/auditfile-{}.xaf", file.fiscal_year),
                &file.file().await?,
                true,
            )
            .await?;
    }
    archive
        .csv(
            "boekjaar.csv",
            &["begin", "einde", "status", "vastgesteld_op", "rgs_versie"],
            &[vec![
                boekjaar.starts_on.to_string(),
                boekjaar.ends_on.to_string(),
                serde_json::to_value(boekjaar.state)?
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                boekjaar.vastgesteld_on.map(|on| on.to_string()).unwrap_or_default(),
                boekjaar.rgs_version.clone(),
            ]],
        )
        .await?;
    archive
        .csv("perioden.csv", &["periode", "van", "tot_en_met"], &periods(boekjaar))
        .await?;
    let chart = accounts(&mut archive, boekjaar).await?;
    let opening = report::opening_saldi(boekjaar).await?;
    archive
        .csv(
            "beginbalans.csv",
            &["rekening", "debet", "credit"],
            &opening
                .iter()
                .map(|saldo| {
                    vec![
                        saldo.number.clone(),
                        decimal(saldo.cents.max(0)),
                        decimal((-saldo.cents).max(0)),
                    ]
                })
                .collect::<Vec<_>>(),
        )
        .await?;
    let doc_refs = documents(&mut archive, boekjaar).await?;
    let transactions = lines(&mut archive, boekjaar, &doc_refs).await?;
    auditfile(&mut archive, boekjaar, chart, opening, transactions).await?;
    totals(&mut archive, boekjaar).await?;
    archive
        .csv(
            "btw-codes.csv",
            &["code", "procent", "geldig_van", "geldig_tot", "bron"],
            &TARIEVEN
                .iter()
                .map(|tarief| {
                    vec![
                        serde_json::to_value(tarief.kind)
                            .ok()
                            .and_then(|kind| kind.as_str().map(str::to_owned))
                            .unwrap_or_default(),
                        tarief.percent.to_string(),
                        tarief.valid_from.to_string(),
                        tarief.valid_until.map(|on| on.to_string()).unwrap_or_default(),
                        tarief.source.to_owned(),
                    ]
                })
                .collect::<Vec<_>>(),
        )
        .await?;
    kostenplaatsen_and_budgets(&mut archive, boekjaar).await?;
    bank(&mut archive, boekjaar).await?;
    bank_files(&mut archive, boekjaar).await?;
    people(&mut archive, vereniging).await?;
    audit_log(&mut archive, vereniging).await?;
    // The balans and the staat show the prior boekjaar beside this one.
    let boekjaren = Boekjaren::exportable(vereniging, Some(boekjaar.id)).await?;
    for table in [
        balans::table(&boekjaren, locale).await?,
        staat_van_baten_en_lasten::table(&boekjaren, locale).await?,
        grootboek::table(boekjaar, locale).await?,
        saldibalans::table(boekjaar, locale).await?,
        kostenplaatsen::table(boekjaar, locale).await?,
    ] {
        archive
            .add(&format!("rapporten/{}.pdf", table.heading()), &table.pdf_file()?, true)
            .await?;
    }
    // NOTE: AWR art. 52 lid 1 and 4: the vereniging keeps what its aangiften rest on, so the btw
    // overview of every tijdvak that reaches into the boekjaar goes along, as the page shows it: a
    // tijdvak whose form the rules do not hold yet has none there either.
    if let Some(since) = BtwStatus::plichtig_since(vereniging).await?
        && since <= boekjaar.ends_on
    {
        let tijdvakken = report::btw_tijdvakken(since.max(boekjaar.starts_on), boekjaar.ends_on).await?;
        for tijdvak in tijdvakken.into_iter().filter(|(from, _)| BtwForm::on(*from).is_some()) {
            let table = btw::table(vereniging, tijdvak, locale).await?;
            archive
                .add(&format!("rapporten/{}.pdf", table.heading()), &table.pdf_file()?, true)
                .await?;
        }
    }

    archive.finish().await
}

/// The text that opens the export, in Dutch and in English.
fn readme(boekjaar: &Boekjaar, switch: Option<&XafSwitch>, imported: &[XafFile]) -> String {
    let label = boekjaar.label();
    let (xaf, xaf_en) = match FiscalYear::new(boekjaar.starts_on, boekjaar.ends_on) {
        Ok(_) => (
            "- auditfile.xaf: het boekjaar als XML Auditfile Financieel 4.0 (XAF) van de Belastingdienst,\n  \
             met de kostenplaats in <cost> en de subkostenplaats in <project>.",
            "auditfile.xaf holds the boekjaar as the Belastingdienst's XML Auditfile Financieel 4.0 (XAF),\n\
             with the kostenplaats in <cost> and the subkostenplaats in <project>.",
        ),
        Err(_) => (
            "- Geen auditfile.xaf: dit boekjaar loopt over drie kalenderjaren en XAF 4.0 kent alleen een\n  \
             boekjaar van een of twee kalenderjaren.",
            "There is no auditfile.xaf: this boekjaar reaches into three calendar years, and XAF 4.0 only\n\
             names a boekjaar of one or two calendar years.",
        ),
    };
    let (mut vorig, mut vorig_en) = (String::new(), String::new());
    for file in imported {
        let year = &file.fiscal_year;
        match file.kind {
            FileKind::Afgesloten => {
                vorig.push_str(&format!(
                    "- vorig-pakket/auditfile-{year}.xaf: de XAF van boekjaar {year} uit het vorige pakket, zoals die\n  \
                     is ingelezen; de eindsaldi ervan vormen de beginbalans of de cijfers van het vorige jaar.\n"
                ));
                vorig_en.push_str(&format!(
                    "vorig-pakket/auditfile-{year}.xaf is the XAF of boekjaar {year} from the package before, as it\n\
                     was read in; its closing saldi open this boekjaar or give the prior-year figures.\n"
                ));
            }
            FileKind::Lopend => {
                let on = switch.map(|switch| switch.switched_on.to_string()).unwrap_or_default();
                vorig.push_str(&format!(
                    "- vorig-pakket/auditfile-{year}.xaf: de XAF van dit boekjaar uit het vorige pakket, tot de\n  \
                     overstap op {on}; de beginbalans komt eruit, en de boekingen ervoor staan in\n  \
                     boekingsregels.csv en auditfile.xaf met XAF voor hun nummer.\n"
                ));
                vorig_en.push_str(&format!(
                    "vorig-pakket/auditfile-{year}.xaf is the XAF of this boekjaar from the package before, up to\n\
                     the switch on {on}; the beginbalans comes from it, and its entries before that date are in\n\
                     boekingsregels.csv and auditfile.xaf with XAF before their number.\n"
                ));
            }
        }
    }
    format!(
        include_str!("leesmij.txt"),
        boekjaar = label,
        vorig = vorig,
        vorig_en = vorig_en,
        begin = boekjaar.starts_on,
        einde = boekjaar.ends_on,
        xaf = xaf,
        xaf_en = xaf_en,
    )
}

/// The months of the boekjaar, each with its first and last day in the boekjaar.
fn periods(boekjaar: &Boekjaar) -> Vec<Vec<String>> {
    let mut periods = Vec::new();
    let mut from = boekjaar.starts_on;
    while from <= boekjaar.ends_on {
        let to = from.last_of_month().min(boekjaar.ends_on);
        periods.push(vec![
            format!("{:04}-{:02}", from.year(), from.month()),
            from.to_string(),
            to.to_string(),
        ]);
        match to.tomorrow() {
            Ok(next) => from = next,
            Err(_) => break,
        }
    }

    periods
}

/// Opens a field that the models encrypted as record `<table>/<id>/<column>`.
async fn open(vereniging: VerenigingId, record: String, sealed: &[u8]) -> laravel::Result<String> {
    let plaintext = encryption::decrypt(vereniging, &record, sealed).await?;

    String::from_utf8(plaintext).map_err(|_| KeyError::Undecryptable.into())
}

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
async fn accounts(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<Vec<LedgerAccount>> {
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
        let name = open(vereniging, format!("accounts/{}/name", row.id), &row.name).await?;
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
            open(vereniging, format!("accounts/{}/name_en", row.id), &row.name_en).await?,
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
async fn lines(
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
            decimal(line.amount.max(0)),
            decimal((-line.amount).max(0)),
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
            let description = open(
                vereniging,
                format!("journal_entries/{}/description", row.entry_id),
                &row.description,
            )
            .await?;
            let reason = match &row.reason {
                Some(reason) => open(vereniging, format!("journal_entries/{}/reason", row.entry_id), reason).await?,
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
            decimal(row.amount.max(0)),
            decimal((-row.amount).max(0)),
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
async fn auditfile(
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
async fn totals(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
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
        .map(|row| {
            vec![
                row.account,
                row.kostenplaats
                    .map(|number| format!("{number:03}"))
                    .unwrap_or_default(),
                decimal(row.debit),
                decimal(row.credit),
                decimal(row.debit - row.credit),
            ]
        })
        .collect();

    archive
        .csv(
            "totalen.csv",
            &["rekening", "kostenplaats", "debet", "credit", "saldo"],
            &table,
        )
        .await
}

#[derive(db::FromRow)]
struct DocumentRow {
    id: DocumentId,
    entry_id: Option<i64>,
    entry: Option<i64>,
    entry_on: Option<String>,
    uploaded_by: i64,
    uploaded_at: String,
}

/// Writes the documents of the entries of the boekjaar and every document still to link, each
/// under its docRef, and `index.csv`, which links each to its entry. Returns the docRefs per entry.
async fn documents(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<HashMap<i64, Vec<String>>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT d.id, e.id AS entry_id, e.number AS entry, e.booked_on::text AS entry_on, d.uploaded_by,
                to_char(d.uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS uploaded_at
           FROM documents d
           LEFT JOIN journal_entries e ON e.vereniging_id = d.vereniging_id AND e.id = d.journal_entry_id
          WHERE d.vereniging_id = {vereniging} AND (e.boekjaar_id = {id} OR d.journal_entry_id IS NULL)
          ORDER BY d.id"
    )
    .select_as::<DocumentRow>()
    .await?;
    let mut refs: HashMap<i64, Vec<String>> = HashMap::new();
    let mut index = Vec::with_capacity(rows.len());
    for row in rows {
        let document = Document::query()
            .filter(Document::vereniging_id.eq(vereniging) & Document::id.eq(row.id))
            .first_or_fail()
            .await?;
        let (bytes, media_type) = document.original().await?;
        // NOTE: XAF 4.0 (XmlAuditfileFinancieel4.0.xsd, trLine/docRef, a string of at most 255):
        // the file carries the reference the audit file of #107 names.
        let doc_ref = format!("D{}", row.id);
        let extension = if media_type == "application/pdf" { "pdf" } else { "jpg" };
        let file = format!("documenten/{doc_ref}.{extension}");
        archive.add(&file, &bytes, false).await?;
        if let Some(entry) = row.entry_id {
            refs.entry(entry).or_default().push(doc_ref.clone());
        }
        index.push(vec![
            doc_ref,
            file,
            row.entry.map(|number| number.to_string()).unwrap_or_default(),
            row.entry_on.unwrap_or_default(),
            document.decrypt_name().await?,
            row.uploaded_by.to_string(),
            row.uploaded_at,
            document.cents.map(decimal).unwrap_or_default(),
            document.dated_on.map(|on| on.to_string()).unwrap_or_default(),
            document.decrypt_counterparty().await?.unwrap_or_default(),
        ]);
    }
    archive
        .csv(
            "index.csv",
            &[
                "docref",
                "bestand",
                "boeking",
                "boekingsdatum",
                "naam",
                "geupload_door",
                "geupload_op",
                "bedrag",
                "datum",
                "tegenpartij",
            ],
            &index,
        )
        .await?;

    Ok(refs)
}

#[derive(db::FromRow)]
struct NamedRow {
    id: i64,
    number: i32,
    name: Vec<u8>,
    is_commissie: bool,
    active: bool,
}

#[derive(db::FromRow)]
struct SubRow {
    id: i64,
    kostenplaats: i32,
    number: i16,
    name: Vec<u8>,
    active: bool,
}

#[derive(db::FromRow)]
struct GroupRow {
    id: i64,
    start: i16,
    name: Vec<u8>,
}

#[derive(db::FromRow)]
struct BegrotingRow {
    id: i64,
    version: i16,
    name: Vec<u8>,
    adopted_on: Option<String>,
    onvoorzien: i64,
}

#[derive(db::FromRow)]
struct BudgetRow {
    version: i16,
    kostenplaats: i32,
    baten: i64,
    lasten: i64,
}

/// Writes the kostenplaatsen, their groups and subkostenplaatsen, and every version of the
/// begroting of the boekjaar with its budget per kostenplaats.
async fn kostenplaatsen_and_budgets(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let places = db::query!(
        "SELECT id, number, name, is_commissie, active FROM kostenplaatsen
          WHERE vereniging_id = {vereniging} ORDER BY number"
    )
    .select_as::<NamedRow>()
    .await?;
    let mut table = Vec::with_capacity(places.len());
    for place in places {
        table.push(vec![
            format!("{:03}", place.number),
            open(vereniging, format!("kostenplaatsen/{}/name", place.id), &place.name).await?,
            place.is_commissie.to_string(),
            place.active.to_string(),
        ]);
    }
    archive
        .csv("kostenplaatsen.csv", &["nummer", "naam", "commissie", "actief"], &table)
        .await?;

    let groups =
        db::query!("SELECT id, start, name FROM kostenplaatsgroepen WHERE vereniging_id = {vereniging} ORDER BY start")
            .select_as::<GroupRow>()
            .await?;
    let mut table = Vec::with_capacity(groups.len());
    for group in groups {
        table.push(vec![
            group.start.to_string(),
            open(
                vereniging,
                format!("kostenplaatsgroepen/{}/name", group.id),
                &group.name,
            )
            .await?,
        ]);
    }
    archive
        .csv("kostenplaatsgroepen.csv", &["vanaf", "naam"], &table)
        .await?;

    let subs = db::query!(
        "SELECT s.id, k.number AS kostenplaats, s.number, s.name, s.active
           FROM subkostenplaatsen s
           JOIN kostenplaatsen k ON k.vereniging_id = s.vereniging_id AND k.id = s.kostenplaats_id
          WHERE s.vereniging_id = {vereniging}
          ORDER BY k.number, s.number"
    )
    .select_as::<SubRow>()
    .await?;
    let mut table = Vec::with_capacity(subs.len());
    for sub in subs {
        table.push(vec![
            format!("{:03}.{:02}", sub.kostenplaats, sub.number),
            open(vereniging, format!("subkostenplaatsen/{}/name", sub.id), &sub.name).await?,
            sub.active.to_string(),
        ]);
    }
    archive
        .csv("subkostenplaatsen.csv", &["nummer", "naam", "actief"], &table)
        .await?;

    let versions = db::query!(
        "SELECT id, version, name, adopted_on::text AS adopted_on, onvoorzien FROM begrotingen
          WHERE vereniging_id = {vereniging} AND boekjaar_id = {id} ORDER BY version"
    )
    .select_as::<BegrotingRow>()
    .await?;
    let mut table = Vec::with_capacity(versions.len());
    for version in versions {
        table.push(vec![
            version.version.to_string(),
            open(vereniging, format!("begrotingen/{}/name", version.id), &version.name).await?,
            version.adopted_on.unwrap_or_default(),
            decimal(version.onvoorzien),
        ]);
    }
    archive
        .csv(
            "begrotingen.csv",
            &["versie", "naam", "vastgesteld_op", "onvoorzien_lasten"],
            &table,
        )
        .await?;
    let budgets = db::query!(
        "SELECT b.version, k.number AS kostenplaats, r.baten, r.lasten
           FROM begroting_regels r
           JOIN begrotingen b ON b.vereniging_id = r.vereniging_id AND b.id = r.begroting_id
           JOIN kostenplaatsen k ON k.vereniging_id = r.vereniging_id AND k.id = r.kostenplaats_id
          WHERE r.vereniging_id = {vereniging} AND b.boekjaar_id = {id}
          ORDER BY b.version, k.number"
    )
    .select_as::<BudgetRow>()
    .await?;
    let table: Vec<_> = budgets
        .into_iter()
        .map(|row| {
            vec![
                row.version.to_string(),
                format!("{:03}", row.kostenplaats),
                decimal(row.baten),
                decimal(row.lasten),
            ]
        })
        .collect();

    archive
        .csv(
            "begrotingsregels.csv",
            &["versie", "kostenplaats", "baten", "lasten"],
            &table,
        )
        .await
}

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
    opening_cents: i64,
    closing_on: String,
    closing_cents: i64,
    gap: bool,
    imported_by: i64,
    imported_at: String,
}

#[derive(db::FromRow)]
struct BankLineRow {
    id: i64,
    bank_account_id: i64,
    bank_statement_id: i64,
    booked_on: String,
    cents: i64,
    details: Vec<u8>,
    entry: Option<i64>,
}

/// Writes the bank accounts with their IBANs, and the statements and lines of the boekjaar with
/// every line still to process.
async fn bank(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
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
        let iban = open(vereniging, format!("bank_accounts/{}/iban", account.id), &account.iban).await?;
        table.push(vec![iban.clone(), account.account]);
        ibans.insert(account.id, iban);
    }
    archive.csv("bankrekeningen.csv", &["iban", "rekening"], &table).await?;

    let statements = db::query!(
        "SELECT id, bank_account_id, opening_on::text AS opening_on, opening_cents, closing_on::text AS closing_on,
                closing_cents, gap, imported_by,
                to_char(imported_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS imported_at
           FROM bank_statements
          WHERE vereniging_id = {vereniging} AND opening_on <= {ends_on} AND closing_on >= {starts_on}
          ORDER BY id"
    )
    .select_as::<StatementRow>()
    .await?;
    let table: Vec<_> = statements
        .into_iter()
        .map(|row| {
            vec![
                row.id.to_string(),
                ibans.get(&row.bank_account_id).cloned().unwrap_or_default(),
                row.opening_on,
                decimal(row.opening_cents),
                row.closing_on,
                decimal(row.closing_cents),
                row.gap.to_string(),
                row.imported_by.to_string(),
                row.imported_at,
            ]
        })
        .collect();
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
        let details: LineDetails =
            serde_json::from_str(&open(vereniging, format!("bank_lines/{}/details", line.id), &line.details).await?)
                .map_err(|_| laravel::Error::from(KeyError::Undecryptable))?;
        table.push(vec![
            line.bank_statement_id.to_string(),
            ibans.get(&line.bank_account_id).cloned().unwrap_or_default(),
            line.booked_on,
            decimal(line.cents),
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
        .await
}

/// Writes every statement file whose statements reach into the boekjaar, as the bank wrote it, and
/// `bankbestanden.csv`, which names who uploaded each.
// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the bank's own record goes along unchanged.
async fn bank_files(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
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

#[derive(db::FromRow)]
struct RoleRow {
    user_id: i64,
    kind: String,
    appointed_on: Option<String>,
    ended_at: Option<String>,
}

/// Writes every user of the vereniging with name and e-mail address, and every role, the ended ones
/// too, so the ids in the other tables and the audit log name a person.
async fn people(archive: &mut Archive, vereniging: VerenigingId) -> laravel::Result<()> {
    let users = User::query()
        .filter(User::vereniging_id.eq(vereniging))
        .order_by(User::id)
        .get()
        .await?;
    let mut table = Vec::with_capacity(users.len());
    for user in users {
        let person = user.person().await?;
        table.push(vec![user.id.to_string(), person.name, person.email]);
    }
    archive
        .csv("gebruikers.csv", &["id", "naam", "e-mailadres"], &table)
        .await?;

    let roles = db::query!(
        "SELECT user_id, kind::text AS kind, appointed_on::text AS appointed_on,
                to_char(ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS ended_at
           FROM roles WHERE vereniging_id = {vereniging} ORDER BY id"
    )
    .select_as::<RoleRow>()
    .await?;
    let table: Vec<_> = roles
        .into_iter()
        .map(|row| {
            vec![
                row.user_id.to_string(),
                row.kind,
                row.appointed_on.unwrap_or_default(),
                row.ended_at.unwrap_or_default(),
            ]
        })
        .collect();

    archive
        .csv(
            "rollen.csv",
            &["gebruiker", "rol", "benoemd_op", "beeindigd_op"],
            &table,
        )
        .await
}

#[derive(db::FromRow)]
struct AuditRow {
    seq: i64,
    at: String,
    actor_id: Option<i64>,
    action: String,
    subject_id: i64,
    source: Option<String>,
    hash: String,
}

/// Writes the whole audit chain of the vereniging, so every link can be checked again.
async fn audit_log(archive: &mut Archive, vereniging: VerenigingId) -> laravel::Result<()> {
    let rows = db::query!(
        "SELECT seq, to_char(at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at, actor_id, action,
                subject_id, source, encode(hash, 'hex') AS hash
           FROM audit_records WHERE vereniging_id = {vereniging} ORDER BY seq"
    )
    .select_as::<AuditRow>()
    .await?;
    let table: Vec<_> = rows
        .into_iter()
        .map(|row| {
            vec![
                row.seq.to_string(),
                row.at,
                row.actor_id.map(|id| id.to_string()).unwrap_or_default(),
                row.action,
                row.subject_id.to_string(),
                row.source.unwrap_or_default(),
                row.hash,
            ]
        })
        .collect();

    archive
        .csv(
            "auditlog.csv",
            &[
                "volgnummer",
                "tijdstip",
                "gebruiker",
                "actie",
                "onderwerp",
                "bron",
                "hash",
            ],
            &table,
        )
        .await
}

/// Says whether a field is a plain number such as `-40.50`, which a spreadsheet never runs as a
/// formula.
fn is_number(field: &str) -> bool {
    let digits = field.strip_prefix('-').unwrap_or(field);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));

    !whole.is_empty()
        && !fraction.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
