// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::encryption;
use app::encryption::rotation::ReplaceDataKey;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, BankAccount, BankFile, BankLine, Boekjaar, BoekjaarState, BtwPlicht,
    BtwStatus, Grant, JournalEntry, JournalLine, Kostenplaats, KostenplaatsId, Role, User, VerenigingId,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::database::{check_now, with_own_database};
use super::documents::{session, stored as files};
use super::verenigingen::{give_role, member, vereniging};

/// A synthetic Dutch IBAN with the non-existent bank code TEST and valid check digits.
pub(crate) fn iban(number: u64) -> String {
    let bban = format!("TEST{number:010}");
    // ISO 13616: the BBAN, then the country and 00, letters as numbers (A = 10), modulo 97.
    let digits: String = format!("{bban}NL00")
        .chars()
        .map(|c| c.to_digit(36).expect("alphanumeric").to_string())
        .collect();
    let remainder = digits.chars().fold(0_u32, |rest, digit| {
        (rest * 10 + digit.to_digit(10).expect("digit")) % 97
    });
    format!("NL{:02}{bban}", 98 - remainder)
}

/// A booked line of a synthetic statement: cents (credit positive), the bank's reference, the
/// counterparty's name and IBAN number, and the remittance text.
#[derive(Clone, Copy)]
pub(crate) struct Line<'a>(pub i64, pub &'a str, pub &'a str, pub u64, pub &'a str);

fn euros(cents: i64) -> String {
    format!("{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

fn side(cents: i64) -> &'static str {
    if cents < 0 { "DBIT" } else { "CRDT" }
}

/// A synthetic camt.053.001.02 file with one statement of `account`, from `opening` cents on
/// `opened` to the closing balance on `closed`, in `currency`.
pub(crate) fn camt(
    account: &str,
    opening: i64,
    opened: &str,
    closed: &str,
    lines: &[Line<'_>],
    currency: &str,
) -> Vec<u8> {
    let closing = opening + lines.iter().map(|line| line.0).sum::<i64>();
    let balance = |code: &str, cents: i64, date: &str| {
        format!(
            "<Bal><Tp><CdOrPrtry><Cd>{code}</Cd></CdOrPrtry></Tp><Amt Ccy=\"EUR\">{}</Amt>\
             <CdtDbtInd>{}</CdtDbtInd><Dt><Dt>{date}</Dt></Dt></Bal>",
            euros(cents),
            side(cents)
        )
    };
    let entries: String = lines
        .iter()
        .map(|Line(cents, reference, name, number, text)| {
            let party = if *cents < 0 { "Cdtr" } else { "Dbtr" };
            format!(
                "<Ntry><Amt Ccy=\"{currency}\">{}</Amt><CdtDbtInd>{}</CdtDbtInd><Sts>BOOK</Sts>\
                 <BookgDt><Dt>{closed}</Dt></BookgDt><ValDt><Dt>{closed}</Dt></ValDt>\
                 <AcctSvcrRef>{reference}</AcctSvcrRef>\
                 <BkTxCd><Domn><Cd>PMNT</Cd><Fmly><Cd>RCDT</Cd><SubFmlyCd>ESCT</SubFmlyCd></Fmly></Domn></BkTxCd>\
                 <NtryDtls><TxDtls><RltdPties><{party}><Nm>{name}</Nm></{party}>\
                 <{party}Acct><Id><IBAN>{}</IBAN></Id></{party}Acct></RltdPties>\
                 <RmtInf><Ustrd>{text}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>",
                euros(*cents),
                side(*cents),
                iban(*number)
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.02\"><BkToCstmrStmt>\
         <GrpHdr><MsgId>MSG-{closed}</MsgId><CreDtTm>{closed}T06:00:00</CreDtTm></GrpHdr>\
         <Stmt><Id>STMT-{closed}</Id><CreDtTm>{closed}T06:00:00</CreDtTm>\
         <Acct><Id>{account}</Id><Ccy>EUR</Ccy></Acct>{}{}{entries}</Stmt></BkToCstmrStmt></Document>",
        balance("OPBD", opening, opened),
        balance("CLBD", closing, closed),
    )
    .into_bytes()
}

pub(crate) fn by_iban(account: &str) -> String {
    format!("<IBAN>{account}</IBAN>")
}

pub(crate) const LINES: [Line<'static>; 2] = [
    Line(12_500, "REF-0001", "Synthetisch Lid", 2, "Contributie 2026"),
    Line(-4_050, "REF-0002", "Synthetische Drukkerij", 3, "Factuur 2026-017"),
];

pub(crate) async fn number(vereniging: VerenigingId, number: &str) -> laravel::Result<AccountId> {
    vereniging
        .scope(async || {
            Ok(Account::query()
                .filter(Account::number.eq(number))
                .first_or_fail()
                .await?
                .id)
        })
        .await
}

pub(crate) async fn register(app: &Application, vereniging: VerenigingId, pen: &User, account: u64) -> TestResponse {
    let bank = number(vereniging, "1100").await.expect("the default chart has 1100");
    app.post("/settings/bankrekeningen")
        .acting_as(pen)
        .with_session(session(vereniging))
        .json(json!({ "account": bank, "iban": iban(account), "own": true }))
        .await
}

pub(crate) async fn upload(app: &Application, vereniging: VerenigingId, user: &User, file: Vec<u8>) -> TestResponse {
    upload_as(app, vereniging, user, file, "afschrift.xml").await
}

pub(crate) async fn upload_as(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    file: Vec<u8>,
    name: &str,
) -> TestResponse {
    app.post("/te-verwerken")
        .acting_as(user)
        .with_session(session(vereniging))
        .attach("file", Attachment::from_data(file, name))
        .await
}

/// A ZIP file of `(name, bytes)` entries, deflated.
pub(crate) fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in entries {
        writer.start_file(*name, options).expect("a new entry");
        writer.write_all(bytes).expect("the entry's bytes");
    }
    writer.finish().expect("a finished ZIP file").into_inner()
}

pub(crate) async fn lines(vereniging: VerenigingId) -> laravel::Result<Vec<BankLine>> {
    vereniging
        .scope(async || BankLine::query().order_by(BankLine::id).get().await)
        .await
}

/// A vereniging with its bank account registered and one statement of two lines imported.
pub(crate) async fn imported(app: &Application, name: &str, account: u64) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = vereniging(app, name).await?;
    register_and_import(app, a, &pen, account).await;
    Ok((a, pen))
}

async fn register_and_import(app: &Application, a: VerenigingId, pen: &User, account: u64) {
    register(app, a, pen, account).await.assert_redirect();
    upload(
        app,
        a,
        pen,
        camt(
            &by_iban(&iban(account)),
            100_000,
            "2026-09-30",
            "2026-10-01",
            &LINES,
            "EUR",
        ),
    )
    .await
    .assert_redirect();
}

// NOTE: docs/ARCHITECTURE.md 5 (#21): a line is stored once per account under its key, so the same
// statement again adds nothing and an overlapping one adds only its new lines.
#[laravel::test]
async fn a_statement_imported_twice_or_overlapping_stores_each_line_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let account = by_iban(&iban(1));
    assert_eq!(lines(a).await?.len(), 2);

    upload(
        &app,
        a,
        &pen,
        camt(&account, 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
    )
    .await
    .assert_redirect();
    assert_eq!(lines(a).await?.len(), 2, "the same statement adds no line");

    let mut longer = LINES.to_vec();
    longer.push(Line(-1_875, "REF-0003", "Synthetische Catering", 4, "Borrel"));
    upload(
        &app,
        a,
        &pen,
        camt(&account, 100_000, "2026-09-30", "2026-10-01", &longer, "EUR"),
    )
    .await
    .assert_redirect();
    let stored = lines(a).await?;
    assert_eq!(stored.len(), 3, "an overlapping statement adds only its new line");
    assert_eq!(
        stored.iter().map(|line| line.cents).collect::<Vec<_>>(),
        [12_500, -4_050, -1_875]
    );
    assert!(
        stored.iter().all(|line| line.journal_entry_id.is_none()),
        "nothing is booked at import"
    );

    a.scope(async || {
        let imports = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::BankStatementImported))
            .count()
            .await?;
        assert_eq!(imports, 2, "the first and the overlapping statement are audited");
        Ok(())
    })
    .await?;
    // The refused insert ends the test's transaction, so it comes last.
    let duplicate = a
        .scope(async || {
            let line = BankLine::query().first_or_fail().await?;
            db::query!(
                "INSERT INTO bank_lines (bank_account_id, bank_statement_id, line_key, line_key_version, booked_on,
                                         cents, details)
                 VALUES ({line.bank_account_id}, {line.bank_statement_id}, {line.line_key}, 2, {line.booked_on}, 1,
                         {line.details})"
            )
            .insert()
            .await
        })
        .await;
    assert!(
        duplicate.is_err_and(|error| error.to_string().contains("line_key_unique")),
        "the unique key refuses a second line under one key"
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.1 and 5: the IBANs, counterparties and texts are encrypted, and the
// line key is kept as a blind index only.
#[laravel::test]
async fn ibans_counterparties_and_line_keys_are_stored_encrypted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, _) = imported(&app, "A", 1).await?;
    let rows = a
        .scope(async || {
            db::query!(
                "SELECT encode(b.iban, 'escape') || encode(b.iban_index, 'escape') || encode(l.details, 'escape')
                        || encode(l.line_key, 'escape') || coalesce(encode(l.counterparty_index, 'escape'), '')
                   FROM bank_lines l JOIN bank_accounts b ON b.id = l.bank_account_id"
            )
            .select_as::<String>()
            .await
        })
        .await?;
    assert_eq!(rows.len(), 2);
    for row in rows {
        let plaintexts = [
            iban(1),
            iban(2),
            "Synthetisch Lid".to_owned(),
            "Contributie".to_owned(),
            "REF-0001".to_owned(),
        ];
        // The message names the value by its place only, so no IBAN reaches the test's output.
        for (place, plaintext) in plaintexts.iter().enumerate() {
            assert!(
                !row.contains(plaintext.as_str()),
                "value {place} is stored encrypted or as an index"
            );
        }
        assert!(!row.contains("svcr:"), "the line key is stored as an index");
    }
    let details = lines(a).await?[0].decrypt_details().await?;
    assert_eq!(details.counterparty.as_deref(), Some("Synthetisch Lid"));
    assert_eq!(details.iban, Some(iban(2)));
    assert_eq!(details.description, "Contributie 2026");
    assert_eq!(details.code.as_deref(), Some("RCDT"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12: a gap between uploads, found by the opening balance against the
// last closing balance, is a warning.
#[laravel::test]
async fn a_gap_between_statements_is_a_warning(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let account = by_iban(&iban(1));
    let next = [Line(1_000, "REF-0010", "Synthetisch Lid", 2, "Lustrum")];
    // The first statement closed at 1084.50; this one opens at 1100.00.
    upload(
        &app,
        a,
        &pen,
        camt(&account, 110_000, "2026-10-01", "2026-10-02", &next, "EUR"),
    )
    .await
    .assert_redirect();
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .component("TeVerwerken/Index")
        .equals("accounts.0.figures.gap", true)
        .equals("accounts.0.figures.bank", 111_000);

    let after = [Line(500, "REF-0011", "Synthetisch Lid", 2, "Lustrum")];
    upload(
        &app,
        a,
        &pen,
        camt(&account, 111_000, "2026-10-02", "2026-10-03", &after, "EUR"),
    )
    .await
    .assert_redirect();
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("accounts.0.figures.gap", false)
        .equals("accounts.0.open", 4);

    Ok(())
}

/// The kept statement files of `vereniging`, the first uploaded first.
async fn kept(vereniging: VerenigingId) -> laravel::Result<Vec<BankFile>> {
    vereniging
        .scope(async || BankFile::query().order_by(BankFile::id).get().await)
        .await
}

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5, docs/ARCHITECTURE.md 4.10 and 4.11: every accepted
// upload is kept as it came, encrypted under the vereniging's key, also when it adds no line.
#[laravel::test]
async fn an_accepted_upload_is_kept_byte_for_byte_and_only_encrypted(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    let statement = camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR");
    for _ in 0..2 {
        upload(&app, a, &pen, statement.clone()).await.assert_redirect();
    }
    assert_eq!(lines(a).await?.len(), 2, "the second upload adds no line");

    let kept = kept(a).await?;
    assert_eq!(kept.len(), 2, "the second upload is kept too");
    for file in &kept {
        assert_eq!(file.uploaded_by, pen.id);
        assert_eq!(file.starts_on, laravel::time::civil::date(2026, 9, 30));
        assert_eq!(file.ends_on, laravel::time::civil::date(2026, 10, 1));
        let original = a.scope(async || file.original().await).await?;
        assert_eq!(original, statement, "the file is kept byte for byte");
    }
    let stored = files(&disk).await?;
    assert_eq!(stored.len(), 2);
    for sealed in &stored {
        assert_eq!(sealed.first(), Some(&1), "every stored file is a ciphertext");
        for plaintext in [iban(1).as_bytes(), b"Synthetisch Lid", b"camt.053", b"<?xml"] {
            assert!(
                !sealed.windows(plaintext.len()).any(|part| part == plaintext),
                "the storage never sees the file's plaintext"
            );
        }
    }
    a.scope(async || {
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::BankFileKept))
            .count()
            .await?;
        assert_eq!(audited, 2, "each kept file is audited");
        Ok(())
    })
    .await?;
    // The refused change ends the test's transaction, so it comes last.
    let removed = a
        .scope(async || db::query!("DELETE FROM bank_files").statement().await)
        .await;
    assert!(
        removed.is_err_and(|error| error.to_string().contains("is kept")),
        "a kept file's row is never deleted"
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 5 (owner, 2026-12-15): the account is checked per statement, an
// account without an IBAN is refused, and the message shows the last four characters only.
#[laravel::test]
async fn a_statement_of_another_account_is_refused_whole(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let stranger = iban(9);
    upload(
        &app,
        a,
        &pen,
        camt(&by_iban(&stranger), 0, "2026-09-30", "2026-10-01", &LINES, "EUR"),
    )
    .await
    .assert_invalid_messages(&[(
        "file",
        &format!("bankUnknownAccount|…{}", &stranger[stranger.len() - 4..]),
    )]);
    let other = "<Othr><Id>0123456789</Id><SchmeNm><Cd>BBAN</Cd></SchmeNm></Othr>";
    upload(&app, a, &pen, camt(other, 0, "2026-09-30", "2026-10-01", &LINES, "EUR"))
        .await
        .assert_invalid_messages(&[("file", "bankNoIban")]);
    upload(&app, a, &pen, b"<html>no statement</html>".to_vec())
        .await
        .assert_invalid_messages(&[("file", "bankUnreadable")]);
    assert_eq!(lines(a).await?.len(), 2, "a refused file stores nothing");
    assert_eq!(kept(a).await?.len(), 1, "a refused file is not kept");
    assert_eq!(files(&disk).await?.len(), 1, "nor does it reach the storage");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 5 (owner, 2026-12-15) and the SNS camt.053 description 8.4735.00, item
// 2.1: a de Volksbank file holds one statement per account, and each is checked against the
// vereniging's bank accounts.
#[laravel::test]
async fn each_statement_of_a_de_volksbank_file_is_checked_against_the_accounts(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let sns = include_bytes!("../../crates/opencash-bank/tests/fixtures/profiles/volksbank/sns-multi-account.xml");
    let (a, pen) = vereniging(&app, "A").await?;
    let register = |ledger: &'static str, iban: &'static str| {
        let (app, pen) = (&app, &pen);
        async move {
            let account = number(a, ledger).await.expect("the default chart has the account");
            app.post("/settings/bankrekeningen")
                .acting_as(pen)
                .with_session(session(a))
                .json(json!({ "account": account, "iban": iban, "own": true }))
                .await
                .assert_redirect();
        }
    };
    register("1100", "NL68SNSB0000000001").await;
    upload(&app, a, &pen, sns.to_vec())
        .await
        .assert_invalid_messages(&[("file", "bankUnknownAccount|…0002")]);
    assert!(lines(a).await?.is_empty(), "one unknown account refuses the whole file");

    register("1110", "NL41SNSB0000000002").await;
    upload(&app, a, &pen, sns.to_vec()).await.assert_redirect();
    upload(&app, a, &pen, sns.to_vec()).await.assert_redirect();
    let stored = lines(a).await?;
    assert_eq!(
        stored.iter().map(|line| line.cents).collect::<Vec<_>>(),
        [30_000, -275],
        "each account gets its own line, once"
    );
    assert_ne!(stored[0].bank_account_id, stored[1].bank_account_id);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 5 (#21) and the Triodos camt.053 description: without NtryRef or
// AcctSvcrRef every line has the derived key, so the same file uploaded twice adds no line twice.
#[laravel::test]
async fn a_triodos_file_uploaded_twice_adds_each_line_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let triodos = include_bytes!("../../crates/opencash-bank/tests/fixtures/profiles/triodos/daily.xml");
    let (a, pen) = vereniging(&app, "A").await?;
    let bank = number(a, "1100").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": bank, "iban": "NL29TRIO0000000001", "own": true }))
        .await
        .assert_redirect();
    for _ in 0..2 {
        upload(&app, a, &pen, triodos.to_vec()).await.assert_redirect();
    }
    let stored = lines(a).await?;
    assert_eq!(
        stored.iter().map(|line| line.cents).collect::<Vec<_>>(),
        [159_500, -90_200, -5_856]
    );

    Ok(())
}

// NOTE: #564: a line stored under key version 1, which left AddtlTxInf out, is matched on that key
// when its file comes again, so it is not added a second time.
#[laravel::test]
async fn a_line_stored_under_the_first_key_version_is_not_added_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let triodos = include_str!("../../crates/opencash-bank/tests/fixtures/profiles/triodos/daily.xml");
    let (a, pen) = vereniging(&app, "A").await?;
    let bank = number(a, "1100").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": bank, "iban": "NL29TRIO0000000001", "own": true }))
        .await
        .assert_redirect();
    // The second booking day alone, so its statement holds the planted line of the first day.
    let first_day = triodos.find("<Stmt>").expect("a statement")..triodos.find("</Stmt>").expect("its end") + 7;
    let mut second_day = triodos.to_owned();
    second_day.replace_range(first_day, "");
    upload(&app, a, &pen, second_day.into_bytes()).await.assert_redirect();
    let sponsor = &opencash_bank::read_camt053(triodos.as_bytes())
        .expect("the fixture reads")
        .statements[0]
        .transactions[0];
    let first_version_key = sponsor.first_version_key.as_ref().expect("a derived key").to_stored();
    assert_ne!(first_version_key, sponsor.key.to_stored());
    a.scope(async || {
        let index = encryption::blind_index(a, "bank_lines.line_key", first_version_key.as_bytes()).await?;
        let day = BankLine::query().first_or_fail().await?;
        db::query!(
            "INSERT INTO bank_lines (bank_account_id, bank_statement_id, line_key, line_key_version, booked_on, cents,
                                     details)
             VALUES ({day.bank_account_id}, {day.bank_statement_id}, {index}, 1, '2026-10-01', 159500, {day.details})"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    upload(&app, a, &pen, triodos.as_bytes().to_vec())
        .await
        .assert_redirect();

    let stored = lines(a).await?;
    assert_eq!(
        stored
            .iter()
            .map(|line| (line.cents, line.line_key_version))
            .collect::<Vec<_>>(),
        [(-90_200, 2), (-5_856, 2), (159_500, 1)],
        "the planted line stays the only sponsoring line"
    );

    Ok(())
}

// NOTE: BVN IG camt.053 v2.0 section 7, Rabobank CAMT.053 v1.5.4 section 1.1 and ASN Bank's web
// download: a bank may deliver its statement files in one ZIP file; each is read, and the ZIP file
// is kept as it came.
#[laravel::test]
async fn a_zip_file_of_statements_reads_each_and_is_kept_whole(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let account = by_iban(&iban(1));
    let next = [Line(2_000, "REF-0003", "Synthetisch Lid", 2, "Borrel")];
    let archive = zipped(&[
        (
            "afschriften/1.xml",
            &camt(&account, 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
        ),
        (
            "afschriften/2.xml",
            &camt(&account, 108_450, "2026-10-01", "2026-10-02", &next, "EUR"),
        ),
    ]);
    upload_as(&app, a, &pen, archive.clone(), "Afschriften.ZIP")
        .await
        .assert_redirect();
    assert_eq!(
        lines(a).await?.iter().map(|line| line.cents).collect::<Vec<_>>(),
        [12_500, -4_050, 2_000],
        "the statement read before adds nothing, the new one its line"
    );
    let kept = kept(a).await?;
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1].original().await?, archive, "the ZIP file is kept byte for byte");
    assert_eq!(
        (kept[1].starts_on.to_string(), kept[1].ends_on.to_string()),
        ("2026-09-30".into(), "2026-10-02".into())
    );
    assert_eq!(files(&disk).await?.len(), 2);

    Ok(())
}

// NOTE: ASN Bank's camt.053 web download is a ZIP file ("Pak het zip-bestand uit", asnbank.nl,
// read 2026-12-15); its statement reads as the ASN description states it (#38).
#[laravel::test]
async fn the_asn_web_download_zip_reads(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let asn = include_bytes!("../../crates/opencash-bank/tests/fixtures/profiles/volksbank/asn-daily.xml");
    let (a, pen) = vereniging(&app, "A").await?;
    let bank = number(a, "1100").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": bank, "iban": "NL16ASNB0000000001", "own": true }))
        .await
        .assert_redirect();
    upload_as(&app, a, &pen, zipped(&[("camt053.xml", asn)]), "camt053.zip")
        .await
        .assert_redirect();
    assert_eq!(
        lines(a).await?.iter().map(|line| line.cents).collect::<Vec<_>>(),
        [12_500, -4_050, -3_800]
    );

    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.2, 5.2.3, 5.2.5 and 5.3.3: an archive is refused whole, naming the entry
// at fault, and nothing of it is stored or kept.
#[laravel::test]
async fn a_zip_file_with_a_refused_entry_is_refused_whole_by_name(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");
    let mut encrypted = zipped(&[("1.xml", &statement)]);
    // NOTE: APPNOTE.TXT 4.4.4: bit 0 of the general purpose flag marks an encrypted entry.
    for (signature, offset) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let at = encrypted
            .windows(4)
            .position(|window| window == signature)
            .expect("a header");
        encrypted[at + offset] |= 1;
    }
    let names = (0..=1_000).map(|n| format!("{n}.xml")).collect::<Vec<_>>();
    let crowded = names.iter().map(|name| (name.as_str(), &b""[..])).collect::<Vec<_>>();
    let cases = [
        (
            zipped(&[("1.xml", &statement), ("leesmij.txt", b"tekst")]),
            "bankZipNotStatement|leesmij.txt",
        ),
        (
            zipped(&[("1.xml", &zipped(&[("2.xml", &statement)]))]),
            "bankZipNested|1.xml",
        ),
        (zipped(&[("binnen.zip", b"PK")]), "bankZipNested|binnen.zip"),
        (encrypted, "bankZipEncrypted|1.xml"),
        (zipped(&[("../1.xml", &statement)]), "bankZipPath|../1.xml"),
        (zipped(&crowded), "bankZipEntries"),
        (zipped(&[("1.xml", &vec![b' '; 65 * 1024 * 1024])]), "bankZipSize"),
        (zipped(&[]), "bankZipEmpty"),
        (b"PK\x03\x04 kapot".to_vec(), "bankZipDamaged"),
        (
            zipped(&[("1.xml", &statement), ("2.xml", b"<html/>")]),
            "bankEntryUnreadable|2.xml",
        ),
    ];
    for (archive, message) in cases {
        upload_as(&app, a, &pen, archive, "afschriften.zip")
            .await
            .assert_invalid_messages(&[("file", message)]);
    }
    assert_eq!(lines(a).await?.len(), 2, "a refused ZIP file stores nothing");
    assert_eq!(kept(a).await?.len(), 1, "nor is it kept");
    assert_eq!(files(&disk).await?.len(), 1);

    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.2: the extension matches the contents, so a ZIP file goes in only under a
// .zip name and a statement only under an .xml name.
#[laravel::test]
async fn a_zip_file_goes_in_only_under_its_own_extension(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");
    upload_as(&app, a, &pen, zipped(&[("1.xml", &statement)]), "afschrift.xml")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);
    upload_as(&app, a, &pen, statement, "afschriften.zip")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);
    upload_as(&app, a, &pen, b"tekst".to_vec(), "afschrift.txt")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);

    Ok(())
}

// NOTE: .claude/rules/reliability.md, "Currency is EUR": a foreign-currency entry is refused.
#[laravel::test]
async fn a_non_euro_entry_is_refused_by_name(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    upload(
        &app,
        a,
        &pen,
        camt(&by_iban(&iban(1)), 100_000, "2026-10-01", "2026-10-02", &LINES, "USD"),
    )
    .await
    .assert_invalid_messages(&[("file", "bankNotEuro")]);
    assert_eq!(lines(a).await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn registering_needs_the_statement_a_valid_iban_and_a_bank_account(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let bank = number(a, "1100").await?;
    let food = number(a, "4010").await?;
    let post = |body: Value| {
        app.post("/settings/bankrekeningen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };
    post(json!({ "account": bank, "iban": iban(1), "own": false }))
        .await
        .assert_invalid(&["own"]);
    post(json!({ "account": bank, "iban": "NL00TEST0000000001", "own": true }))
        .await
        .assert_invalid(&["iban"]);
    post(json!({ "account": food, "iban": iban(1), "own": true }))
        .await
        .assert_invalid(&["account"]);
    post(json!({ "account": bank, "iban": iban(1).to_lowercase(), "own": true }))
        .await
        .assert_redirect();
    let savings = number(a, "1110").await?;
    post(json!({ "account": savings, "iban": iban(1), "own": true }))
        .await
        .assert_invalid(&["iban"]);
    a.scope(async || {
        let bank = BankAccount::query().first_or_fail().await?;
        assert_eq!(bank.decrypt_iban().await?, iban(1));
        assert_eq!(bank.declared_by, pen.id);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 6: the penningmeester confirms or changes the booking, which posts one
// balanced entry on the line's date; the line then leaves Te verwerken and is booked once.
#[laravel::test]
async fn processing_a_line_posts_one_balanced_entry_and_proposes_it_next_time(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let contributie = number(a, "8000").await?;
    let bank = number(a, "1100").await?;
    let line = lines(a).await?[0].id;
    let book = |body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(json!({ "account": contributie, "description": "Contributie lid" }))
        .await
        .assert_redirect();
    a.scope(async || {
        check_now().await?;
        let stored = BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await?;
        let entry = stored.journal_entry_id.expect("the line has its entry");
        let posted = JournalEntry::find_or_fail(entry).await?;
        assert_eq!(posted.booked_on.to_string(), "2026-10-01");
        let booked: Vec<(AccountId, i64)> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| (line.account_id, line.amount))
            .collect();
        assert_eq!(booked, [(contributie, -12_500), (bank, 12_500)]);
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::BankLineProcessed))
            .filter(AuditRecord::subject_id.eq(i64::from(line)))
            .count()
            .await?;
        assert_eq!(audited, 1);
        Ok(())
    })
    .await?;
    book(json!({ "account": contributie, "description": "Nog eens" }))
        .await
        .assert_invalid_messages(&[("account", "bankLineProcessed")]);
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1, "a line is booked once");
        Ok(())
    })
    .await?;

    // The next line from the same counterparty gets the same booking as a proposal.
    let next = [Line(2_500, "REF-0020", "Synthetisch Lid", 2, "Contributie 2027")];
    upload(
        &app,
        a,
        &pen,
        camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &next, "EUR"),
    )
    .await
    .assert_redirect();
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 2)
        .equals("lines.0.proposal", Value::Null)
        .equals("lines.1.proposal.account", json!(contributie))
        .equals("accounts.0.figures.bank", 110_950)
        .equals("accounts.0.figures.ledger", 12_500)
        .equals("accounts.0.figures.difference", 98_450);
    // The refused delete ends the test's transaction, so it comes last.
    let deleted = a
        .scope(async || db::query!("DELETE FROM bank_lines").update().await)
        .await;
    assert!(
        deleted.is_err_and(|error| error.to_string().contains("a bank line is kept")),
        "a bank line is kept"
    );

    Ok(())
}

#[laravel::test]
async fn a_line_books_only_on_an_open_account_and_a_kostenplaats_of_a_result(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let savings = number(a, "1110").await?;
    let algemeen = a
        .scope(async || Ok(app::models::Kostenplaats::query().first_or_fail().await?.id))
        .await?;
    let line = lines(a).await?[1].id;
    app.post(format!("/te-verwerken/{line}/boeking"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": savings, "kostenplaats": algemeen, "description": "Sparen" }))
        .await
        .assert_invalid(&["lines.0.kostenplaats"]);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));

    Ok(())
}

/// The lines of the entry a bank line got, as (account number, signed cents, btw code).
async fn booked_lines(
    vereniging: VerenigingId,
    line: app::models::BankLineId,
) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    vereniging
        .scope(async || {
            check_now().await?;
            let stored = BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await?;
            let entry = stored.journal_entry_id.expect("the line has its entry");
            let mut booked = Vec::new();
            for line in JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry))
                .order_by(JournalLine::id)
                .get()
                .await?
            {
                let account = Account::query()
                    .filter(Account::id.eq(line.account_id))
                    .first_or_fail()
                    .await?;
                booked.push((account.number, line.amount, line.btw_code));
            }
            Ok(booked)
        })
        .await
}

fn of(number: &str, cents: i64, code: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, code.map(str::to_owned))
}

/// A btw-plichtige vereniging, from 1 September 2026, with the two lines of [`LINES`] waiting.
async fn btw_plichtig(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = imported(app, "A", 1).await?;
    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    Ok((a, pen))
}

// NOTE: Wet OB 1968 art. 9 and 15, Uitvoeringsbesluit OB 1968 art. 5a: as in Geld uit and Geld in,
// the line's amount includes the btw of its tariff, booked rounded to cents on Te vorderen btw
// (rubriek 5b) for money out and on Te betalen btw (1a, 1b) for money in.
#[laravel::test]
async fn a_bank_line_books_its_btw_by_tariff(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("lines.0.tarieven.hoog", 21)
        .equals("lines.0.tarieven.laag", 9);
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(
        waiting[1].id,
        json!({ "account": food, "description": "Drukwerk", "btw": "hoog" }),
    )
    .await
    .assert_redirect();
    book(
        waiting[0].id,
        json!({ "account": contributie, "description": "Kaartverkoop", "btw": "laag" }),
    )
    .await
    .assert_redirect();

    // 40.50 incl. 21%: 4050 × 21 / 121 = 702.89, so 7.03 btw.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("4010", 3_347, Some("5b")),
            of("1610", 703, Some("5b")),
            of("1100", -4_050, None)
        ]
    );
    // 125.00 incl. 9%: 12500 × 9 / 109 = 1032.11, so 10.32 btw.
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("8000", -11_468, Some("1b")),
            of("1600", -1_032, Some("1b")),
            of("1100", 12_500, None)
        ]
    );

    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is the tax the invoice charges, so a
// typed amount is booked as typed; one more than a cent from the tariff needs a reason (owner,
// 2026-12-15: people decide, OpenCash reminds).
#[laravel::test]
async fn a_typed_btw_amount_on_a_bank_line_is_booked_and_a_wide_one_needs_a_reason(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    // The tariff gives 7.03; 7.01 is two cents off.
    let wide = json!({ "account": food, "description": "Drukwerk", "btw": "hoog", "btw_cents": 701 });
    book(waiting[1].id, wide.clone())
        .await
        .assert_invalid_messages(&[("reason", "btwReason")]);
    let mut reasoned = wide;
    reasoned["reason"] = json!("Zo op de factuur");
    book(waiting[1].id, reasoned).await.assert_redirect();
    // The tariff gives 10.32; 10.33 is one cent off and needs no reason.
    book(
        waiting[0].id,
        json!({ "account": contributie, "description": "Kaartverkoop", "btw": "laag", "btw_cents": 1033 }),
    )
    .await
    .assert_redirect();

    // Both entries are posted before the deferred balance check runs.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("4010", 3_349, Some("5b")),
            of("1610", 701, Some("5b")),
            of("1100", -4_050, None)
        ]
    );
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("8000", -11_467, Some("1b")),
            of("1600", -1_033, Some("1b")),
            of("1100", 12_500, None)
        ]
    );
    a.scope(async || {
        let line = BankLine::query()
            .filter(BankLine::id.eq(waiting[1].id))
            .first_or_fail()
            .await?;
        let entry = JournalEntry::find_or_fail(line.journal_entry_id.expect("booked")).await?;
        assert_eq!(entry.decrypt_reason().await?.as_deref(), Some("Zo op de factuur"));
        Ok(())
    })
    .await?;

    Ok(())
}

// NOTE: Wet OB 1968 art. 34f makes a credit note an invoice, so under art. 15 lid 1 onder a it
// lowers the voorbelasting of the period it comes in (Belastingdienst, Stichting en Vereniging
// Loket, "Aftrek voorbelasting": "wanneer zij het factuurbedrag (voor een deel) heeft
// teruggekregen"); art. 29 lid 1 and 4 lower the btw owed by a refund in the period it is fixed.
#[laravel::test]
async fn money_in_on_a_cost_or_out_on_an_income_lowers_its_btw(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(
        waiting[0].id,
        json!({ "account": food, "description": "Creditnota drukwerk", "btw": "hoog" }),
    )
    .await
    .assert_redirect();
    book(
        waiting[1].id,
        json!({ "account": contributie, "description": "Terugbetaling kaartje", "btw": "laag", "btw_cents": 334 }),
    )
    .await
    .assert_redirect();

    // 125.00 back incl. 21%: 12500 × 21 / 121 = 2169.42, so 21.69 less voorbelasting.
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("4010", -10_331, Some("5b")),
            of("1610", -2_169, Some("5b")),
            of("1100", 12_500, None)
        ]
    );
    // 40.50 refunded incl. 9%: 4050 × 9 / 109 = 334.40, so 3.34 less btw owed.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("8000", 3_716, Some("1b")),
            of("1600", 334, Some("1b")),
            of("1100", -4_050, None)
        ]
    );
    let mut figures = a
        .scope(async || {
            app::models::report::btw_figures(
                a,
                laravel::time::civil::date(2026, 10, 1),
                laravel::time::civil::date(2026, 12, 31),
            )
            .await
        })
        .await?
        .into_iter()
        .map(|figure| (figure.rubriek, figure.btw))
        .collect::<Vec<_>>();
    figures.sort();
    assert_eq!(
        figures,
        [("1b".to_owned(), -334), ("5b".to_owned(), -2_169)],
        "the aangifte shows both as a lower btw"
    );

    Ok(())
}

// NOTE: Wet OB 1968 art. 9 and 15: btw is on a cost or an income; a line on a balans account books
// without it, and btw applies only while the vereniging is btw-plichtig on the line's date.
#[laravel::test]
async fn a_bank_line_takes_btw_only_on_a_result_while_btw_plichtig(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let food = number(a, "4010").await?;
    let declaraties = number(a, "1410").await?;
    let waiting = lines(a).await?;
    let book = |body: Value| {
        app.post(format!("/te-verwerken/{}/boeking", waiting[1].id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };
    // Btw-plichtig from the day after the lines.
    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 10, 2), BtwPlicht::BtwPlichtig).await)
        .await?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("lines.1.tarieven", Value::Null);
    book(json!({ "account": food, "description": "Drukwerk", "btw": "hoog" }))
        .await
        .assert_invalid_messages(&[("lines.0.btw", "btw")]);
    book(json!({ "account": food, "description": "Drukwerk", "btw_cents": 703 }))
        .await
        .assert_invalid_messages(&[("lines.0.btw", "btw")]);

    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    book(json!({ "account": declaraties, "description": "Declaratie", "btw": "hoog" }))
        .await
        .assert_invalid_messages(&[("lines.0.account", "category")]);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    book(json!({ "account": declaraties, "description": "Declaratie" }))
        .await
        .assert_redirect();
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [of("1410", 4_050, None), of("1100", -4_050, None)]
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 6: a boekjaar closes only when Te verwerken is empty.
#[laravel::test]
async fn a_boekjaar_does_not_close_while_a_line_waits(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let refused = a.scope(async || Boekjaar::close(&pen, first).await).await;
    assert_eq!(refused.unwrap_err().status().as_u16(), 422);

    let suspense = number(a, "2100").await?;
    for line in lines(a).await? {
        app.post(format!("/te-verwerken/{}/boeking", line.id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "account": suspense, "description": "Nog uitzoeken" }))
            .await
            .assert_redirect();
    }
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 0)
        .equals("parked", -8_450);
    a.scope(async || Boekjaar::close(&pen, first).await).await
}

// NOTE: docs/ARCHITECTURE.md 6: the section Boekjaren names why a boekjaar does not close.
#[laravel::test]
async fn closing_a_boekjaar_with_a_waiting_line_names_the_lines(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    app.post(format!("/settings/boekjaren/{first}/afsluiting"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/settings/boekjaren")
        .await
        .assert_invalid_messages(&[("boekjaar", "boekjaarLinesWaiting")]);
    let open = a.scope(async || Boekjaar::find_or_fail(first).await).await?;
    assert_eq!(open.state, BoekjaarState::Open);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester imports and processes; every role reads
// Te verwerken, and a member without a role reaches none of it.
#[laravel::test]
async fn only_the_penningmeester_imports_registers_and_books(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let contributie = number(a, "8000").await?;
    let line = lines(a).await?[0].id;
    let (readers, outsider) = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, bestuurslid.id, true).await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok((vec![bestuurslid, kas, aspirant], member("lid").await?))
        })
        .await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");

    for user in readers.iter().chain([&outsider]) {
        upload(&app, a, user, statement.clone()).await.assert_forbidden();
        register(&app, a, user, 5).await.assert_forbidden();
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "account": contributie, "description": "Contributie" }))
            .await
            .assert_forbidden();
    }
    for reader in &readers {
        app.get("/te-verwerken")
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .has_count("lines", 2)
            .equals("canBook", false);
    }
    app.get("/te-verwerken")
        .acting_as(&outsider)
        .with_session(session(a))
        .await
        .assert_forbidden();
    assert_eq!(lines(a).await?.len(), 2);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    assert_eq!(kept(a).await?.len(), 1, "a refused upload is not kept");
    for reader in &readers {
        let listed = a.scope(async || BankFile::of(reader).await).await?;
        assert_eq!(listed.len(), 1, "every role lists the kept files");
    }
    let refused = a.scope(async || BankFile::of(&outsider).await).await;
    assert_eq!(refused.unwrap_err().status(), 403, "a member without a role lists none");

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_bank_account_or_line(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, _) = imported(&app, "A", 1).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, b, &pen_b, 7).await.assert_redirect();
    let line = lines(a).await?[0].id;
    let contributie = number(b, "8000").await?;

    upload(
        &app,
        b,
        &pen_b,
        camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
    )
    .await
    .assert_invalid(&["file"]);
    app.post(format!("/te-verwerken/{line}/boeking"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(json!({ "account": contributie, "description": "Contributie" }))
        .await
        .assert_not_found();
    app.get("/te-verwerken")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("lines", 0)
        .has_count("accounts", 1);
    assert_eq!(lines(b).await?.len(), 0);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    let listed = b.scope(async || BankFile::of(&pen_b).await).await?;
    assert!(listed.is_empty(), "another vereniging lists no kept file of A");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.1 (#150): a new data key re-encrypts every field and rebuilds every
// blind index, so a statement imported before stays stored once afterwards.
#[laravel::test]
async fn a_new_data_key_keeps_each_line_once_and_readable(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "a_new_data_key_keeps_each_line_once_and_", 4, &[], async |app| {
        let disk = storage::fake("local")?;
        let (a, pen) = super::encryption::vereniging(app, "A", "pen@example.test").await?;
        register_and_import(app, a, &pen, 1).await;
        let before = lines(a).await?;
        let sealed_before = files(&disk).await?;
        // A run queues the finishing run, which the test runs itself.
        let _queue = queue::fake();
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: false,
        })
        .await
        .assert_succeeded();
        app.travel(16.minutes());
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: true,
        })
        .await
        .assert_succeeded();

        let after = lines(a).await?;
        for (old, new) in before.iter().zip(&after) {
            assert_ne!(old.details, new.details, "the details are re-encrypted");
            assert_ne!(old.line_key, new.line_key, "the line key index is rebuilt");
        }
        let sealed_after = files(&disk).await?;
        assert_eq!(sealed_after.len(), 1);
        assert!(
            !sealed_before.contains(&sealed_after[0]),
            "the kept file is re-encrypted"
        );
        let file = kept(a).await?.remove(0);
        let original = app
            .scope(async || a.scope(async || file.original().await).await)
            .await?;
        assert_eq!(
            original,
            camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
            "the kept file opens under the new key"
        );
        upload(
            app,
            a,
            &pen,
            camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
        )
        .await
        .assert_redirect();
        assert_eq!(lines(a).await?.len(), 2, "the statement adds no line under the new key");
        // The user as stored now, with its fields under the new key.
        let pen = a
            .scope(async || User::query().filter(User::id.eq(pen.id)).first_or_fail().await)
            .await?;
        app.get("/te-verwerken")
            .acting_as(&pen)
            .with_session(session(a))
            .await
            .assert_inertia()
            .equals("lines.0.counterparty", "Synthetisch Lid")
            .equals("accounts.0.iban", grouped(&iban(1)));

        Ok(())
    })
    .await
}

/// An IBAN in groups of four, as the page shows it.
fn grouped(iban: &str) -> String {
    let chars: Vec<char> = iban.chars().collect();
    chars
        .chunks(4)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

async fn bank_owner(vereniging: VerenigingId) -> laravel::Result<Option<KostenplaatsId>> {
    let bank = number(vereniging, "1100").await?;
    vereniging
        .scope(async || Ok(Account::find_or_fail(bank).await?.kostenplaats_id))
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): a kostenplaats may have its own bank
// account; the penningmeester changes the link from Bankrekeningen as from Kostenplaatsen.
#[laravel::test]
async fn the_penningmeester_moves_a_bank_account_to_another_kostenplaats(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    let (bank, almanak, reis, kas) = a
        .scope(async || {
            let almanak = Kostenplaats::add(&pen, 310, "Almanakcommissie").await?;
            let kas = Account::query()
                .filter(Account::number.eq("1000"))
                .first_or_fail()
                .await?
                .id;
            almanak.own_accounts(&pen, &[kas]).await?;
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                almanak.id,
                Kostenplaats::add(&pen, 320, "Reiscommissie").await?.id,
                kas,
            ))
        })
        .await?;
    let put = |kostenplaats: Option<KostenplaatsId>| {
        app.put(format!("/settings/bankrekeningen/{bank}"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "kostenplaats": kostenplaats }))
    };
    let changed = || async {
        let account = number(a, "1100").await?;
        a.scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AccountChanged))
                .filter(AuditRecord::subject_id.eq(i64::from(account)))
                .count()
                .await
        })
        .await
    };

    put(Some(almanak)).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, Some(almanak));
    app.get("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("accounts.0.kostenplaats.value", almanak.to_string())
        .equals("accounts.0.kostenplaats.number", "310")
        .equals("accounts.0.kostenplaats.name", "Almanakcommissie");
    put(Some(reis)).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, Some(reis), "moved, not refused");
    put(Some(reis)).await.assert_redirect();
    assert_eq!(changed().await?, 3, "a move is two changes; the same kostenplaats none");
    put(None).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, None);
    let kas_owner = a
        .scope(async || Ok(Account::find_or_fail(kas).await?.kostenplaats_id))
        .await?;
    assert_eq!(kas_owner, Some(almanak), "the kostenplaats keeps its other accounts");
    app.get("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("accounts.0.kostenplaats", Value::Null);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 and 4.8: only the penningmeester links a kostenplaats to its own
// accounts, and only within the own vereniging.
#[laravel::test]
async fn only_the_penningmeester_changes_a_bank_accounts_kostenplaats(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    register(&app, b, &pen_b, 2).await.assert_redirect();
    let (bank, almanak, bestuurslid, booker, nobody) = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            let booker = member("booker").await?;
            give_role(&pen, booker.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                Kostenplaats::add(&pen, 310, "Almanakcommissie").await?.id,
                bestuurslid,
                booker,
                member("nobody").await?,
            ))
        })
        .await?;
    let (bank_b, feest_b) = b
        .scope(async || {
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                Kostenplaats::add(&pen_b, 210, "Feest").await?.id,
            ))
        })
        .await?;
    let put = |user: &User, bank, kostenplaats: KostenplaatsId| {
        app.put(format!("/settings/bankrekeningen/{bank}"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "kostenplaats": kostenplaats }))
    };

    for user in [&bestuurslid, &booker, &nobody] {
        put(user, bank, almanak).await.assert_forbidden();
    }
    assert_eq!(bank_owner(a).await?, None);
    put(&pen, bank, feest_b).await.assert_invalid(&["kostenplaats"]);
    put(&pen, bank_b, almanak).await.assert_not_found();
    assert_eq!((bank_owner(a).await?, bank_owner(b).await?), (None, None));

    Ok(())
}
