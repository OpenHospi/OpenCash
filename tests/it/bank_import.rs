// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{Account, AccountId, AuditAction, AuditRecord, BankAccount, BankFile, BankLine, User, VerenigingId};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::task;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use std::time::Duration;
use tokio::sync::Notify;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::bank_duplicates::{TRIODOS, audited, plant_first_version, transactions, with_second_day};
use super::database::with_own_database;
use super::documents::{session, stored as files};
use super::verenigingen::vereniging;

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

pub(crate) async fn register_and_import(app: &Application, a: VerenigingId, pen: &User, account: u64) {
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
        stored.iter().map(|line| line.cents.get()).collect::<Vec<_>>(),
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
pub(crate) async fn kept(vereniging: VerenigingId) -> laravel::Result<Vec<BankFile>> {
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
        stored.iter().map(|line| line.cents.get()).collect::<Vec<_>>(),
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
        stored.iter().map(|line| line.cents.get()).collect::<Vec<_>>(),
        [159_500, -90_200, -5_856]
    );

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

// NOTE: PostgreSQL 18 documentation, 13.3.2 (row-level locks): an upload locks its bank accounts
// until it commits, so the same file uploaded twice at once stores its statement and key upgrade once.
#[laravel::test]
async fn the_same_statement_uploaded_twice_at_once_is_stored_once(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_same_statement_uploaded_twice_at_once", 6, &[], async |own| {
        let _disk = storage::fake("local")?;
        let (a, pen) = with_second_day(own).await?;
        let planted = plant_first_version(a, &transactions(TRIODOS)[0]).await?;
        let locked = Notify::new();
        // The test holds the account until both uploads wait on a lock, so they overlap.
        let holder = a.scope(async || {
            BankAccount::query().lock_for_update().first_or_fail().await?;
            locked.notify_one();
            for _ in 0..300 {
                let waiting = db::query!(
                    "SELECT count(DISTINCT l.pid) FROM pg_locks l JOIN pg_stat_activity a USING (pid)
                      WHERE NOT l.granted AND a.datname = current_database()"
                )
                .scalar::<i64>()
                .await?;
                if waiting == Some(2) {
                    return Ok(true);
                }
                task::sleep(Duration::from_millis(100)).await;
            }
            Ok::<_, laravel::Error>(false)
        });
        let uploads = async {
            locked.notified().await;
            tokio::join!(
                upload(own, a, &pen, TRIODOS.as_bytes().to_vec()),
                upload(own, a, &pen, TRIODOS.as_bytes().to_vec())
            )
        };
        let (overlapped, (first, second)) = tokio::join!(holder, uploads);
        assert!(overlapped?, "both uploads waited on the held account");
        first.assert_redirect();
        second.assert_redirect();

        assert_eq!(lines(a).await?.len(), 3, "each line is stored once");
        assert_eq!(audited(a, AuditAction::BankLineKeyUpgraded, planted).await?, 1);
        a.scope(async || {
            let statements = db::query!("SELECT count(*) FROM bank_statements")
                .scalar::<i64>()
                .await?;
            assert_eq!(statements, Some(2), "the second day and the file, once");
            let imports = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BankStatementImported))
                .count()
                .await?;
            assert_eq!(imports, 2);
            Ok(())
        })
        .await
    })
    .await
}
