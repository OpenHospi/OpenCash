// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The full export of a boekjaar as a ZIP (docs/ARCHITECTURE.md 4.11): what it holds, who may take
//! it, and that it holds nothing of another vereniging.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use app::models::report;
use app::models::{
    Account, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BtwPlicht, BtwStatus, Document, Grant, JournalEntry,
    Kostenplaats, Length, NewEntry, NewLine, Subkostenplaats, User, Vereniging, VerenigingId,
};
use aws_lc_rs::digest::{SHA256, digest};
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use zip::ZipArchive;

use super::bank_import::{LINES, by_iban, camt, iban, imported, upload_as, zipped};
use super::documents::{pdf, session};
use super::verenigingen::{give_role, member, vereniging};

async fn line(number: &str, side: Side, cents: i64) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
    })
}

async fn post(
    pen: &User,
    on: Date,
    description: &str,
    debit: &str,
    credit: &str,
    cents: i64,
) -> laravel::Result<JournalEntry> {
    let lines = vec![
        line(debit, Side::Debit, cents).await?,
        line(credit, Side::Credit, cents).await?,
    ];
    JournalEntry::post(pen, "exports-test", NewEntry::new(on, description.to_owned(), lines)?).await
}

/// Posts four entries over two boekjaren and returns both: 2026-2027 holds the beginvermogen, a
/// contributie and a borrel; 2027-2028 a second contributie.
async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<(BoekjaarId, BoekjaarId, JournalEntry)> {
    vereniging
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            let second = Boekjaar::open_next(pen, Length::TwelveMonths).await?.id;
            post(pen, date(2026, 9, 5), "Beginvermogen", "1100", "0500", 100_000).await?;
            post(pen, date(2026, 10, 1), "Contributie oktober", "1100", "8000", 50_000).await?;
            let borrel = post(pen, date(2026, 10, 10), "=Borrel", "4010", "1100", 12_000).await?;
            post(pen, date(2027, 9, 10), "Contributie september", "1100", "8000", 20_000).await?;
            Ok((first, second, borrel))
        })
        .await
}

async fn export(app: &Application, vereniging: VerenigingId, user: &User, boekjaar: BoekjaarId) -> TestResponse {
    app.get(format!("/exports/{boekjaar}"))
        .acting_as(user)
        .with_session(session(vereniging))
        .await
}

/// Every file of the ZIP by its path.
pub(crate) fn files(response: &TestResponse) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(response.bytes().to_vec())).expect("the export is a ZIP");
    let mut files = BTreeMap::new();
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).expect("a file of the ZIP");
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).expect("the file reads");
        files.insert(file.name().expect("a UTF-8 name").into_owned(), bytes);
    }
    files
}

/// The rows of a CSV file of the export, each a map from column to field.
fn table(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Vec<BTreeMap<String, String>> {
    let mut reader = csv::Reader::from_reader(files.get(name).map(Vec::as_slice).unwrap_or_default());
    let header = reader.headers().expect("a header").clone();
    reader
        .records()
        .map(|record| {
            let record = record.expect("a row");
            header
                .iter()
                .zip(record.iter())
                .map(|(column, field)| (column.to_owned(), field.to_owned()))
                .collect()
        })
        .collect()
}

/// Reads a decimal euro amount with a point back into cents.
fn cents(field: &str) -> i64 {
    let (euros, cents) = field.split_once('.').expect("an amount with two decimals");
    let sign = if euros.starts_with('-') { -1 } else { 1 };
    sign * (euros.trim_start_matches('-').parse::<i64>().expect("euros") * 100 + cents.parse::<i64>().expect("cents"))
}

/// The saldo per account that beginbalans.csv and the lines outside the opening entry add up to.
fn trial_balance(files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, i64> {
    let mut saldi: BTreeMap<String, i64> = BTreeMap::new();
    for row in table(files, "beginbalans.csv") {
        *saldi.entry(row["rekening"].clone()).or_default() += cents(&row["debet"]) - cents(&row["credit"]);
    }
    for row in table(files, "boekingsregels.csv")
        .into_iter()
        .filter(|row| row["beginbalans"] == "false")
    {
        *saldi.entry(row["rekening"].clone()).or_default() += cents(&row["debet"]) - cents(&row["credit"]);
    }
    saldi.retain(|_, cents| *cents != 0);
    saldi
}

#[laravel::test]
async fn the_csv_tables_read_back_give_the_saldibalans_of_each_boekjaar(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, second, _) = books(&pen, a).await?;

    for boekjaar in [first, second] {
        let response = export(&app, a, &pen, boekjaar).await;
        response.assert_ok();
        let files = files(&response);
        let expected: BTreeMap<String, i64> = a
            .scope(async || {
                let boekjaar = Boekjaar::query()
                    .filter(Boekjaar::id.eq(boekjaar))
                    .first_or_fail()
                    .await?;
                report::saldi(&boekjaar, &boekjaar).await
            })
            .await?
            .into_iter()
            .filter(|saldo| saldo.cents != 0)
            .map(|saldo| (saldo.number, saldo.cents))
            .collect();
        assert_eq!(trial_balance(&files), expected);
    }

    // NOTE: settled on #272: the result of 2026-2027 (38000 credit) carries on 0590 into 2027-2028.
    let files = files(&export(&app, a, &pen, second).await);
    let opening: BTreeMap<String, i64> = table(&files, "beginbalans.csv")
        .into_iter()
        .map(|row| (row["rekening"].clone(), cents(&row["debet"]) - cents(&row["credit"])))
        .collect();
    assert_eq!(
        opening,
        BTreeMap::from([
            ("0500".to_owned(), -100_000),
            ("0590".to_owned(), -38_000),
            ("1100".to_owned(), 138_000)
        ])
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 (owner, 2026-12-15): the export is complete, with the documents
// decrypted, the reports as PDF, index.csv and MANIFEST.sha256; BW 2:10 lid 4 keeps the paper balans.
#[laravel::test]
async fn the_export_holds_the_tables_documents_reports_and_a_manifest(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, _, borrel) = books(&pen, a).await?;
    let original = pdf();
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(original.clone(), "bon-borrel.pdf"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    a.scope(async || Document::link(&pen, document.id, borrel.id).await)
        .await?;

    let response = export(&app, a, &pen, first).await;
    // Streamed file by file, so the response has no length up front.
    response
        .assert_ok()
        .assert_header("content-type", "application/zip")
        .assert_header("content-disposition", "attachment; filename=\"OpenCash 2026-2027.zip\"")
        .assert_header_missing("content-length");
    let files = files(&response);

    for name in [
        "LEESMIJ.txt",
        "boekjaar.csv",
        "perioden.csv",
        "rekeningen.csv",
        "rgs-koppeling.csv",
        "beginbalans.csv",
        "boekingsregels.csv",
        "totalen.csv",
        "btw-codes.csv",
        "kostenplaatsen.csv",
        "kostenplaatsgroepen.csv",
        "subkostenplaatsen.csv",
        "begrotingen.csv",
        "begrotingsregels.csv",
        "bankrekeningen.csv",
        "bankafschriften.csv",
        "bankregels.csv",
        "bankbestanden.csv",
        "gebruikers.csv",
        "rollen.csv",
        "auditlog.csv",
        "index.csv",
        "auditfile.xaf",
        "MANIFEST.sha256",
    ] {
        assert!(files.contains_key(name), "the export holds {name}");
    }
    let readme = String::from_utf8(files["LEESMIJ.txt"].clone()).expect("LEESMIJ is text");
    assert!(readme.contains("BW 2:10 lid 4, AWR art. 52 lid 5"));
    assert!(readme.contains("Dutch Civil Code 2:10(4), AWR art. 52(5)"));
    assert_eq!(
        files.keys().filter(|name| name.starts_with("rapporten/")).count(),
        5,
        "the balans, staat van baten en lasten, grootboek, saldibalans and kostenplaatsen"
    );

    let doc_ref = format!("D{}", document.id);
    assert_eq!(
        files[&format!("documenten/{doc_ref}.pdf")],
        original,
        "the document as uploaded"
    );
    let index = table(&files, "index.csv");
    assert_eq!(
        (
            index[0]["docref"].as_str(),
            index[0]["naam"].as_str(),
            index[0]["boeking"].as_str()
        ),
        (doc_ref.as_str(), "bon-borrel.pdf", borrel.number.to_string().as_str())
    );
    let lines = table(&files, "boekingsregels.csv");
    let borrel_lines: Vec<_> = lines.iter().filter(|row| row["docref"] == doc_ref).collect();
    assert_eq!(borrel_lines.len(), 2);
    // NOTE: ASVS 5.0 1.2.10: text a spreadsheet would run as a formula gets a quote first.
    assert_eq!(borrel_lines[0]["omschrijving"], "'=Borrel");
    let users = table(&files, "gebruikers.csv");
    assert_eq!(
        (users[0]["naam"].as_str(), users[0]["e-mailadres"].as_str()),
        ("Pen", "pen@example.test")
    );

    let manifest = String::from_utf8(files["MANIFEST.sha256"].clone()).expect("the manifest is text");
    assert_eq!(manifest.lines().count(), files.len() - 1, "every other file has a line");
    for entry in manifest.lines() {
        let (hash, name) = entry.split_once("  ").expect("hash and path");
        let expected: String = digest(&SHA256, &files[name])
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(hash, expected, "{name}");
    }

    let audit = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BoekjaarExported))
                .get()
                .await
        })
        .await?;
    assert_eq!(
        audit
            .iter()
            .map(|record| (record.actor_id, record.subject_id))
            .collect::<Vec<_>>(),
        vec![(Some(pen.id), i64::from(first))]
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 and the ODB package XML Auditfile Financieel 4.0.3 (#107): the
// export holds the boekjaar as XAF 4.0, valid against the vendored XSD, with an RGScode per
// ledgerAccount, the RGSVersion, the kostenplaats in trLine/cost and the subkostenplaats in
// trLine/project, and the beginbalans only in openingBalance.
#[laravel::test]
async fn the_export_holds_the_boekjaar_as_an_xaf_file_valid_against_the_xsd(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, second, _) = books(&pen, a).await?;
    a.scope(async || {
        let feest = Kostenplaats::add(&pen, 200, "Feest").await?.id;
        let gala = Subkostenplaats::add(&pen, feest, "Gala").await?.id;
        let lines = vec![
            NewLine {
                kostenplaats: Some(feest),
                subkostenplaats: Some(gala),
                ..line("4010", Side::Debit, 2_550).await?
            },
            line("1100", Side::Credit, 2_550).await?,
        ];
        JournalEntry::post(
            &pen,
            "exports-test",
            NewEntry::new(date(2026, 11, 2), "Gala".to_owned(), lines)?,
        )
        .await
    })
    .await?;
    let rgs_version = a
        .scope(async || {
            Ok(Boekjaar::query()
                .filter(Boekjaar::id.eq(first))
                .first_or_fail()
                .await?
                .rgs_version)
        })
        .await?;

    a.scope(async || {
        Vereniging::set_btw_id(&pen, Some("NL123456789B01")).await?;
        // The KvK number of a signup; synthetic.
        let vereniging = Vereniging::query().filter(Vereniging::id.eq(a));
        update!(vereniging {
            kvk_number: Some("90000001".to_owned())
        })
        .await
        .map(drop)
    })
    .await?;

    let first_files = files(&export(&app, a, &pen, first).await);
    let xaf = String::from_utf8(first_files["auditfile.xaf"].clone()).expect("the audit file is UTF-8");
    assert!(xaf.contains("<Commercenr>90000001</Commercenr>"));
    assert!(xaf.contains("<taxRegIdent>NL123456789B01</taxRegIdent>"));
    let imported = opencash_xaf::read(xaf.as_bytes()).expect("the audit file validates against the XSD");

    assert_eq!(imported.fiscal_year, "2026-2027");
    assert_eq!(imported.rgs_version, Some(rgs_version));
    let koppeling = table(&first_files, "rgs-koppeling.csv");
    assert_eq!(imported.accounts.len(), koppeling.len());
    for (account, row) in imported.accounts.iter().zip(&koppeling) {
        assert_eq!(
            (account.id.as_str(), account.rgs_code.as_deref()),
            (row["rekening"].as_str(), Some(row["rgs_code"].as_str()))
        );
    }
    assert!(xaf.contains("<amnt>25.50</amnt><amntTp>D</amntTp><cost>200</cost><project>200.01</project></trLine>"));
    let lines = table(&first_files, "boekingsregels.csv").len();
    assert!(xaf.contains(&format!("<transactions><linesCount>{lines}</linesCount>")));
    assert!(imported.opening.is_empty(), "the first boekjaar has no opening entry");

    // The second boekjaar opens with the saldi carried from the first.
    let files = files(&export(&app, a, &pen, second).await);
    let imported = opencash_xaf::read(&files["auditfile.xaf"]).expect("the audit file validates against the XSD");
    let opening: BTreeMap<String, i64> = imported
        .opening
        .into_iter()
        .map(|line| (line.account, line.cents.get()))
        .collect();
    let csv: BTreeMap<String, i64> = table(&files, "beginbalans.csv")
        .into_iter()
        .map(|row| (row["rekening"].clone(), cents(&row["debet"]) - cents(&row["credit"])))
        .filter(|(_, cents)| *cents != 0)
        .collect();
    assert_eq!(opening, csv);
    let readme = String::from_utf8(files["LEESMIJ.txt"].clone()).expect("LEESMIJ is text");
    assert!(readme.contains("- auditfile.xaf: het boekjaar als XML Auditfile Financieel 4.0"));

    Ok(())
}

// NOTE: XMLAuditfileFinancieel_4.0_FunHie, header/fiscalYear: EEJJ or EEJJ-EEJJ only, so a
// transition boekjaar across three calendar years has no audit file, and LEESMIJ says so.
#[laravel::test]
async fn a_boekjaar_across_three_calendar_years_has_no_xaf_file_and_the_export_says_so(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let long = a
        .scope(async || {
            Boekjaar::open_next(
                &pen,
                Length::Until {
                    ends_on: date(2029, 1, 31),
                    statuten_on: date(2027, 6, 1),
                },
            )
            .await
        })
        .await?;

    let response = export(&app, a, &pen, long.id).await;
    response.assert_ok();
    let files = files(&response);

    assert!(!files.contains_key("auditfile.xaf"));
    let readme = String::from_utf8(files["LEESMIJ.txt"].clone()).expect("LEESMIJ is text");
    assert!(readme.contains("Geen auditfile.xaf: dit boekjaar loopt over drie kalenderjaren"));
    assert!(readme.contains("There is no auditfile.xaf: this boekjaar reaches into three calendar years"));

    Ok(())
}

// NOTE: decision on #104 (2026-12-18): the aspirant-penningmeester reads what the penningmeester
// reads, so it exports too; the kascommissie and a member without a role do not.
#[laravel::test]
async fn the_penningmeester_the_bestuur_and_the_aspirant_export(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, _, _) = books(&pen, a).await?;
    let (bestuur, kascommissie, aspirant, plain) = a
        .scope(async || {
            let bestuur = member("Bestuurslid").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
            let kascommissie = member("Kascommissielid").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let plain = member("Lid").await?;
            Ok((bestuur, kascommissie, aspirant, plain))
        })
        .await?;

    for user in [&bestuur, &aspirant] {
        let response = export(&app, a, user, first).await;
        response.assert_ok();
        assert!(files(&response).contains_key("MANIFEST.sha256"), "a whole ZIP");
    }
    for user in [&kascommissie, &plain] {
        export(&app, a, user, first).await.assert_forbidden();
    }
    let page = app
        .get("/settings/export")
        .acting_as(&aspirant)
        .with_session(session(a))
        .await;
    page.assert_ok().assert_inertia().component("Settings/Export");
    assert_eq!(page.assert_inertia().prop("canExport"), Some(&serde_json::json!(true)));
    app.get("/settings/export")
        .acting_as(&kascommissie)
        .with_session(session(a))
        .await
        .assert_forbidden();

    Ok(())
}

// NOTE: AWR art. 52 lid 1 and 4: the btw overview of every tijdvak of the boekjaar goes along; a
// boekjaar from 1 September has boekjaarkwartalen (Uitvoeringsregeling AWR 1994 art. 25 lid 2).
#[laravel::test]
async fn the_export_of_a_btw_plichtige_vereniging_holds_the_btw_overview_of_each_tijdvak(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, _, _) = books(&pen, a).await?;
    a.scope(async || BtwStatus::set(&pen, date(2027, 3, 1), BtwPlicht::BtwPlichtig).await)
        .await?;

    let zip = files(&export(&app, a, &pen, first).await);
    let btw: Vec<&String> = zip
        .keys()
        .filter(|name| name.starts_with("rapporten/Btw-overzicht"))
        .collect();
    assert_eq!(
        btw,
        vec![
            "rapporten/Btw-overzicht 2027-03-01 – 2027-05-31.pdf",
            "rapporten/Btw-overzicht 2027-06-01 – 2027-08-31.pdf",
        ],
        "only the tijdvakken since the vereniging became btw-plichtig"
    );
    assert!(zip[btw[0].as_str()].starts_with(b"%PDF"));

    Ok(())
}

#[laravel::test]
async fn the_export_holds_nothing_of_another_vereniging(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (first_a, _, _) = books(&pen_a, a).await?;
    let first_b = b
        .scope(async || {
            post(&pen_b, date(2026, 10, 3), "Geheim van B", "1100", "8000", 77_700).await?;
            Ok(Boekjaar::query().first_or_fail().await?.id)
        })
        .await?;

    export(&app, a, &pen_a, first_b).await.assert_not_found();
    let files = files(&export(&app, a, &pen_a, first_a).await);
    for (name, bytes) in &files {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("Geheim van B"), "{name} holds nothing of B");
        assert!(!text.contains("777.00"), "{name} holds no amount of B");
    }
    let users = table(&files, "gebruikers.csv");
    assert_eq!(users.len(), 1, "only the users of A");

    Ok(())
}

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the statement goes along as the bank wrote it, next to
// what OpenCash read from it, IBANs included (docs/ARCHITECTURE.md 4.11).
#[laravel::test]
async fn the_export_holds_the_bank_files_and_lines_with_their_ibans(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    let files = files(&export(&app, a, &pen, first).await);
    let kept: Vec<_> = files.keys().filter(|name| name.starts_with("bankbestanden/")).collect();
    assert_eq!(kept.len(), 1);
    let statement = String::from_utf8(files[kept[0]].clone()).expect("a camt.053 file is text");
    assert!(statement.contains(&iban(1)), "the file as the bank wrote it");
    assert_eq!(table(&files, "bankbestanden.csv").len(), 1);
    assert_eq!(table(&files, "bankrekeningen.csv")[0]["iban"], iban(1));
    let lines = table(&files, "bankregels.csv");
    assert_eq!(
        lines
            .iter()
            .map(|row| (row["bedrag"].as_str(), row["tegenpartij"].as_str()))
            .collect::<Vec<_>>(),
        vec![("125.00", "Synthetisch Lid"), ("-40.50", "Synthetische Drukkerij")]
    );

    Ok(())
}

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: a ZIP file the bank delivered goes along as a ZIP file.
#[laravel::test]
async fn the_export_names_a_kept_zip_file_by_its_kind(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");
    let archive = zipped(&[("1.xml", &statement)]);
    upload_as(&app, a, &pen, archive.clone(), "afschriften.zip")
        .await
        .assert_redirect();
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    let files = files(&export(&app, a, &pen, first).await);
    let kept: Vec<_> = files.keys().filter(|name| name.starts_with("bankbestanden/")).collect();
    assert_eq!(kept.len(), 2);
    let zip: Vec<_> = kept.iter().filter(|name| name.ends_with(".zip")).collect();
    assert_eq!(zip.len(), 1, "{kept:?}");
    assert_eq!(files[*zip[0]], archive);

    Ok(())
}
