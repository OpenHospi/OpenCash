// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reading in the XAF of the last boekjaar a vereniging closed elsewhere (docs/ARCHITECTURE.md 4.12).

use app::http::middleware::SignedIn;
use app::models::xaf_import::prior_year;
use app::models::{
    Account, AuditAction, AuditRecord, Grant, JournalEntry, JournalLine, Kostenplaats, User, Vereniging, VerenigingId,
    XafImport, XafImportAccount,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Cents;
use opencash_xaf::{AccountKind, Auditfile, FiscalYear, LedgerAccount, OpeningLine, Transaction, TransactionLine};
use serde_json::{Value, json};

use super::beginbalans::opening;
use super::database::check_now;
use super::exports::files;
use super::journal::SOURCE;
use super::verenigingen::{give_role, member, vereniging};

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

fn ledger(id: &str, name: &str, kind: AccountKind, rgs: Option<&str>) -> LedgerAccount {
    LedgerAccount {
        id: id.to_owned(),
        description: name.to_owned(),
        kind,
        rgs_code: rgs.map(str::to_owned),
    }
}

fn line(account: &str, cents: i64) -> TransactionLine {
    TransactionLine {
        account: account.to_owned(),
        cents: Cents::new(cents).expect("cents in range"),
        cost: None,
        project: None,
    }
}

fn entry(nr: &str, lines: Vec<TransactionLine>) -> Transaction {
    Transaction {
        nr: nr.to_owned(),
        description: "Boeking".to_owned(),
        booked_on: date(2026, 3, 1),
        user: "1".to_owned(),
        doc_ref: nr.to_owned(),
        lines,
    }
}

/// The synthetic audit file of boekjaar 2025-2026 of a vereniging whose first boekjaar in OpenCash
/// starts on 2026-09-01: a kas, a bank, a reserve and a crediteur, contributie, the costs of a
/// commissie and an account without an RGS code. It ends with a profit of € 350.
fn file() -> Auditfile {
    Auditfile {
        fiscal_year: FiscalYear::new(date(2025, 9, 1), date(2026, 8, 31)).expect("a boekjaar"),
        created_on: date(2026, 9, 10),
        software_version: "1".to_owned(),
        rgs_version: "3.9".to_owned(),
        company_name: "Studievereniging Voorbeeld".to_owned(),
        commerce_nr: None,
        tax_reg_ident: String::new(),
        accounts: vec![
            ledger("1000", "Kas", AccountKind::Balance, Some("BLimKasKas")),
            ledger("1100", "Bank", AccountKind::Balance, Some("BLimBanRba")),
            ledger("0500", "Algemene reserve", AccountKind::Balance, Some("BEivOvrAlr")),
            ledger("1400", "Crediteuren", AccountKind::Balance, Some("BSchCreHac")),
            ledger("8000", "Contributie", AccountKind::ProfitAndLoss, Some("WOvbSgbBvlBvl")),
            ledger("4210", "Kosten Acie", AccountKind::ProfitAndLoss, Some("WBedAlkOal")),
            ledger("4999", "Diverse kosten", AccountKind::ProfitAndLoss, None),
        ],
        opening: vec![
            OpeningLine {
                account: "1000".to_owned(),
                cents: Cents::new(10_000).expect("cents"),
            },
            OpeningLine {
                account: "1100".to_owned(),
                cents: Cents::new(90_000).expect("cents"),
            },
            OpeningLine {
                account: "0500".to_owned(),
                cents: Cents::new(-100_000).expect("cents"),
            },
        ],
        transactions: vec![
            entry("1", vec![line("1100", 50_000), line("8000", -50_000)]),
            entry("2", vec![line("4210", 12_000), line("1100", -12_000)]),
            entry("3", vec![line("4999", 3_000), line("1400", -3_000)]),
        ],
    }
}

fn bytes(file: &Auditfile) -> Vec<u8> {
    file.to_xml().expect("a valid audit file").into_bytes()
}

async fn upload(app: &Application, vereniging: VerenigingId, user: &User, file: Vec<u8>) -> TestResponse {
    app.post("/beginbalans/xaf")
        .acting_as(user)
        .with_session(session(vereniging))
        .attach("file", Attachment::from_data(file, "auditfile.xaf"))
        .await
}

/// The mapping OpenCash proposes for every account of the pending import, with the kostenplaats
/// `commissie` on 4210 and RGS WBedAlkOal for the new account 4999.
async fn proposed(commissie: Option<String>) -> laravel::Result<Value> {
    let import = XafImport::query().first_or_fail().await?;
    let mut rows = Vec::new();
    for mapping in import.mappings().await? {
        let new = mapping.account.is_none();
        rows.push(json!({
            "id": mapping.id.to_string(),
            "account": mapping.account.map(|id| id.to_string()),
            "rgs_code": if new { Some("WBedAlkOal") } else { None },
            "kostenplaats": if mapping.acc_id == "4210" { commissie.clone() } else { None },
        }));
    }

    Ok(json!({ "rows": rows }))
}

async fn number_of(id: app::models::AccountId) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::id.eq(id))
        .first_or_fail()
        .await?
        .number)
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): the closing saldi of the last boekjaar
// closed elsewhere open the first boekjaar, the result on RGS BEivOreRvh (BW 2:48 lid 3).
#[laravel::test]
async fn the_penningmeester_reads_in_the_last_closed_year_and_its_closing_saldi_open_the_first_boekjaar(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    upload(&app, a, &pen, bytes(&file()))
        .await
        .assert_redirect_to("/beginbalans");
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Beginbalans/Show")
        .equals("xaf.fiscalYear", "2025-2026")
        .equals("xaf.result", 35_000)
        .has_count("xaf.rows", 7)
        .equals("xaf.rows.1.closing", 128_000)
        .equals("xaf.rows.5.rgsCode", "WBedAlkOal")
        .equals("xaf.rows.6.account", Value::Null)
        .equals("xaf.rows.6.rgsCode", Value::Null)
        .equals("xaf.rows.6.number", "4999");

    let body = a
        .scope(async || {
            let commissie = Kostenplaats::query().first_or_fail().await?.id.to_string();
            let import = XafImport::query().first_or_fail().await?;
            let mappings = import.mappings().await?;
            let numbers: Vec<Option<String>> = {
                let mut numbers = Vec::new();
                for mapping in &mappings {
                    numbers.push(match mapping.account {
                        Some(id) => Some(number_of(id).await?),
                        None => None,
                    });
                }
                numbers
            };
            assert_eq!(
                numbers,
                [
                    Some("1000".to_owned()),
                    Some("1100".to_owned()),
                    Some("0500".to_owned()),
                    Some("1400".to_owned()),
                    Some("8000".to_owned()),
                    Some("4090".to_owned()),
                    None,
                ]
            );
            proposed(Some(commissie)).await
        })
        .await?;
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect_to("/beginbalans");

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        assert!(entry.opening);
        assert_eq!(entry.booked_on, date(2026, 9, 1));
        assert_eq!(entry.decrypt_description().await?, "Beginbalans 2026-2027");
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            lines.push((number_of(line.account_id).await?, line.amount));
        }
        lines.sort();
        assert_eq!(
            lines,
            [
                ("0500".to_owned(), -100_000),
                ("0590".to_owned(), -35_000),
                ("1000".to_owned(), 10_000),
                ("1100".to_owned(), 128_000),
                ("1400".to_owned(), -3_000),
            ]
        );
        let new = Account::query()
            .filter(Account::number.eq("4999"))
            .first_or_fail()
            .await?;
        assert_eq!(new.rgs_code, "WBedAlkOal");
        assert_eq!(new.names().await?.0, "Diverse kosten");
        let acie = XafImportAccount::query()
            .filter(XafImportAccount::acc_id.eq("4210"))
            .first_or_fail()
            .await?;
        assert!(acie.kostenplaats_id.is_some());
        assert_eq!(number_of(acie.account_id.expect("mapped")).await?, "4090");
        let import = XafImport::query().first_or_fail().await?;
        assert_eq!(import.journal_entry_id, Some(entry.id));

        let boekjaar = app::models::beginbalans::first_boekjaar(a).await?;
        let prior = prior_year(&boekjaar).await?.expect("a prior year");
        assert_eq!(prior.label, "2025-2026");
        assert_eq!(
            (prior.result.baten, prior.result.lasten, prior.result.saldo),
            (50_000, 15_000, 35_000)
        );
        let actions: Vec<_> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert!(actions.contains(&AuditAction::XafImportRead));
        assert!(actions.contains(&AuditAction::XafImportConfirmed));
        assert!(actions.contains(&AuditAction::AccountAdded));
        Ok(())
    })
    .await?;

    app.get("/rapporten/staat-van-baten-en-lasten")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("prior.label", "2025-2026")
        .equals("totals.previous.result", 35_000);
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("xaf.fiscalYear", "2025-2026")
        .has_count("saldi", 5);

    Ok(())
}

#[laravel::test]
async fn every_role_downloads_the_confirmed_file_as_it_came(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let kas = a
        .scope(async || {
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok(kas)
        })
        .await?;
    let sent = bytes(&file());
    upload(&app, a, &pen, sent.clone()).await.assert_redirect();
    let download = |user: &User, vereniging| {
        app.get("/beginbalans/xaf")
            .acting_as(user)
            .with_session(session(vereniging))
    };
    // A pending file is no history yet.
    download(&pen, a).await.assert_status(404);
    let body = a.scope(async || proposed(None).await).await?;
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect();

    let response = download(&kas, a).await;
    response.assert_ok();
    assert_eq!(response.bytes().as_ref(), sent.as_slice());
    download(&pen_b, b).await.assert_status(404);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_reads_in_confirms_and_drops_a_file(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let users = a
        .scope(async || {
            let mut users = Vec::new();
            for (name, grant) in [
                ("bestuur", Some(Grant::Bestuur)),
                (
                    "kas",
                    Some(Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    }),
                ),
                ("aspirant", Some(Grant::AspirantPenningmeester)),
                ("nobody", None),
            ] {
                let user = member(name).await?;
                if let Some(grant) = grant {
                    give_role(&pen, user.id, grant).await?;
                }
                users.push(user);
            }
            Ok(users)
        })
        .await?;
    upload(&app, a, &pen, bytes(&file())).await.assert_redirect();
    let body = a.scope(async || proposed(None).await).await?;

    for user in &users {
        upload(&app, a, user, bytes(&file())).await.assert_forbidden();
        app.post("/beginbalans/xaf/bevestiging")
            .acting_as(user)
            .with_session(session(a))
            .json(body.clone())
            .await
            .assert_forbidden();
        app.delete("/beginbalans/xaf")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    // Another vereniging has no pending file, and never reaches this one.
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(body)
        .await
        .assert_status(404);
    app.delete("/beginbalans/xaf")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_status(404);
    a.scope(async || {
        assert_eq!(XafImport::query().count().await?, 1);
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await?;

    app.delete("/beginbalans/xaf")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect_to("/beginbalans");
    a.scope(async || {
        assert_eq!(XafImport::query().count().await?, 0);
        assert_eq!(XafImportAccount::query().count().await?, 0);
        let actions: Vec<_> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert!(actions.contains(&AuditAction::XafImportDiscarded));
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_file_the_reader_refuses_is_refused_with_the_element_that_failed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let xml = file()
        .to_xml()
        .expect("valid")
        .replacen("<accTp>B</accTp>", "<accTp>X</accTp>", 1);

    upload(&app, a, &pen, xml.into_bytes())
        .await
        .assert_invalid_messages(&[(
            "file",
            "xafInvalid|6:auditfile/company/generalLedger/ledgerAccount[1]/accTp",
        )]);

    let mut unbalanced = file();
    unbalanced.opening[0].cents = Cents::new(10_001).expect("cents");
    upload(&app, a, &pen, bytes(&unbalanced))
        .await
        .assert_invalid_messages(&[("file", "xafUnbalanced|28:auditfile/company/openingBalance")]);

    a.scope(async || {
        assert_eq!(XafImport::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): the imported boekjaar ends the day
// before the first boekjaar in OpenCash starts.
#[laravel::test]
async fn a_file_of_another_boekjaar_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut earlier = file();
    earlier.fiscal_year = FiscalYear::new(date(2024, 9, 1), date(2025, 8, 31)).expect("a boekjaar");
    earlier
        .transactions
        .iter_mut()
        .for_each(|entry| entry.booked_on = date(2025, 3, 1));

    upload(&app, a, &pen, bytes(&earlier))
        .await
        .assert_invalid_messages(&[("file", "xafYear|2026-09-01")]);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-16): numbers of 4 to 6 digits, padded with zeros on
// the right; a longer number is refused with the account named.
#[laravel::test]
async fn the_longest_number_of_the_file_sets_the_account_number_length(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut long = file();
    long.accounts[6].id = "1234567".to_owned();
    long.transactions[2].lines[0].account = "1234567".to_owned();
    upload(&app, a, &pen, bytes(&long))
        .await
        .assert_invalid_messages(&[("file", "xafNumberLong|1234567")]);
    let mut letters = file();
    letters.accounts[6].id = "49A".to_owned();
    letters.transactions[2].lines[0].account = "49A".to_owned();
    upload(&app, a, &pen, bytes(&letters))
        .await
        .assert_invalid_messages(&[("file", "xafNumberDigits|49A")]);

    let mut five = file();
    five.accounts[6].id = "49990".to_owned();
    five.transactions[2].lines[0].account = "49990".to_owned();
    upload(&app, a, &pen, bytes(&five)).await.assert_redirect();
    let body = a.scope(async || proposed(None).await).await?;
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect();

    a.scope(async || {
        check_now().await?;
        assert_eq!(Vereniging::find_or_fail(a).await?.account_number_length, 5);
        assert!(
            Account::query()
                .filter(Account::number.eq("49990"))
                .first()
                .await?
                .is_some()
        );
        assert!(
            Account::query()
                .filter(Account::number.eq("10000"))
                .first()
                .await?
                .is_some()
        );
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_taken_number_gets_the_next_free_one(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut taken = file();
    // 4900 is Algemene kosten of the default chart, and 4901 the next free number.
    taken.accounts[6].id = "4900".to_owned();
    taken.transactions[2].lines[0].account = "4900".to_owned();
    upload(&app, a, &pen, bytes(&taken)).await.assert_redirect();

    let body = a.scope(async || proposed(None).await).await?;
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("xaf.rows.6.number", "4901");
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect();

    a.scope(async || {
        let new = Account::query()
            .filter(Account::number.eq("4901"))
            .first_or_fail()
            .await?;
        assert_eq!(new.names().await?.0, "Diverse kosten");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_mapping_that_breaks_a_rule_is_refused_and_nothing_is_booked(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    upload(&app, a, &pen, bytes(&file())).await.assert_redirect();
    let (body, result_account, kostenplaats) = a
        .scope(async || {
            let result_account = Account::query()
                .filter(Account::number.eq("8000"))
                .first_or_fail()
                .await?;
            let kostenplaats = Kostenplaats::query().first_or_fail().await?;
            Ok((
                proposed(None).await?,
                result_account.id.to_string(),
                kostenplaats.id.to_string(),
            ))
        })
        .await?;
    let post = |body: Value| {
        app.post("/beginbalans/xaf/bevestiging")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    let mut missing = body.clone();
    missing["rows"].as_array_mut().expect("rows").pop();
    post(missing).await.assert_invalid(&["rows"]);
    let mut other_side = body.clone();
    other_side["rows"][0]["account"] = json!(result_account);
    post(other_side).await.assert_invalid(&["rows.0.account"]);
    let mut balans_kostenplaats = body.clone();
    balans_kostenplaats["rows"][0]["kostenplaats"] = json!(kostenplaats);
    post(balans_kostenplaats).await.assert_invalid(&["rows.0.kostenplaats"]);
    let mut no_code = body.clone();
    no_code["rows"][6]["rgs_code"] = Value::Null;
    post(no_code).await.assert_invalid(&["rows.6.rgs_code"]);
    let mut balans_code = body;
    balans_code["rows"][6]["rgs_code"] = json!("BLimKasKas");
    post(balans_code).await.assert_invalid(&["rows.6.rgs_code"]);

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        assert!(
            Account::query()
                .filter(Account::number.eq("4999"))
                .first()
                .await?
                .is_none()
        );
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): only before the first entry in the
// first boekjaar.
#[laravel::test]
async fn a_first_boekjaar_with_an_entry_takes_no_file(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?)
            .await
            .map(drop)
    })
    .await?;

    upload(&app, a, &pen, bytes(&file()))
        .await
        .assert_invalid_messages(&[("file", "xafStarted")]);

    Ok(())
}

#[laravel::test]
async fn a_confirmed_import_is_kept_as_it_is(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    upload(&app, a, &pen, bytes(&file())).await.assert_redirect();
    let body = a.scope(async || proposed(None).await).await?;
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect();

    for statement in [
        "DELETE FROM xaf_imports",
        "UPDATE xaf_imports SET fiscal_year = '2024'",
        "UPDATE xaf_import_accounts SET closing = 0",
        "DELETE FROM xaf_import_accounts",
    ] {
        let refused = a
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("is kept"), "{statement}: {refused}");
    }
    upload(&app, a, &pen, bytes(&file()))
        .await
        .assert_invalid_messages(&[("file", "xafStarted")]);

    Ok(())
}

// NOTE: owner, 2026-12-18 (#598): the read-in XAF is the vereniging's own record and the source of
// its beginbalans, so the export of the first boekjaar carries it as it came.
#[laravel::test]
async fn the_export_of_the_first_boekjaar_carries_the_read_in_file_as_it_came(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let first = a
        .scope(async || Ok(app::models::Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let export = || {
        app.get(format!("/exports/{first}"))
            .acting_as(&pen)
            .with_session(session(a))
    };
    let sent = bytes(&file());
    upload(&app, a, &pen, sent.clone()).await.assert_redirect();

    // A pending file is no record of the vereniging yet.
    let pending = files(export().await.assert_ok());
    assert!(
        !pending.keys().any(|path| path.starts_with("vorig-pakket/")),
        "{:?}",
        pending.keys()
    );
    assert!(!String::from_utf8_lossy(&pending["LEESMIJ.txt"]).contains("vorig-pakket"));

    let body = a.scope(async || proposed(None).await).await?;
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect();
    let confirmed = files(export().await.assert_ok());
    assert_eq!(confirmed["vorig-pakket/auditfile-2025-2026.xaf"], sent);
    assert!(String::from_utf8_lossy(&confirmed["LEESMIJ.txt"]).contains("vorig-pakket/auditfile-2025-2026.xaf"));
    assert!(
        String::from_utf8_lossy(&confirmed["MANIFEST.sha256"]).contains("  vorig-pakket/auditfile-2025-2026.xaf\n")
    );

    Ok(())
}
