// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes everything OpenCash holds of a vereniging for one boekjaar into one ZIP that reads
//! without OpenCash (docs/ARCHITECTURE.md 4.11, "De export per boekjaar"). After leaving it is the
//! vereniging's only copy, so it holds the addresses and IBANs too.
//!
//! The encrypted fields and documents are opened with the vereniging's own data key, in the
//! request of a bestuurslid of that vereniging.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use aws_lc_rs::digest::{SHA256, digest};
use laravel::http::Sender;
use opencash_xaf::FiscalYear;
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, StreamWriter, ZipWriter};

use super::super::reports::export::neutralised;
use super::super::reports::{balans, btw, grootboek, kostenplaatsen, saldibalans, staat_van_baten_en_lasten};
use crate::encryption::{self, KeyError};
use crate::http::handlers::language::Locale;
use crate::models::report;
use crate::models::xaf_switch::FileKind;
use crate::models::{Boekjaar, Boekjaren, BtwStatus, VerenigingId, XafFile, XafSwitch};
use crate::rules::BtwForm;
use crate::rules::btw_tarieven::TARIEVEN;
use opencash_money::decimal;

mod bank;
mod budgets;
mod declaraties;
mod documents;
mod ledger;
mod people;
mod register;

use bank::{bank, bank_files};
use budgets::kostenplaatsen_and_budgets;
use declaraties::declaraties;
use documents::documents;
use ledger::{accounts, auditfile, lines, totals};
use people::{audit_log, people};
use register::register;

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
    declaraties(&mut archive, boekjaar).await?;
    register(&mut archive, boekjaar).await?;
    people(&mut archive, vereniging).await?;
    audit_log(&mut archive, vereniging).await?;
    // The balans and the staat show the prior boekjaar beside this one.
    let boekjaren = Boekjaren::of(vereniging, Some(boekjaar.id)).await?;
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
