// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Switching to OpenCash with the XAF of the package before: the last boekjaar closed elsewhere,
//! the current one up to the switch date, or both (docs/ARCHITECTURE.md 4.12).

use app::encryption::rotation::ReplaceDataKey;
use app::http::middleware::SignedIn;
use app::models::xaf_switch::{XafAccount, XafLine, prior_year};
use app::models::{
    Account, AuditAction, AuditRecord, BtwPlicht, BtwStatus, Grant, JournalEntry, JournalLine, Kostenplaats, NewEntry,
    NewLine, PostingError, User, Vereniging, VerenigingId, XafSwitch,
};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Cents, Side};
use opencash_xaf::{AccountKind, Auditfile, FiscalYear, LedgerAccount, OpeningLine, Transaction, TransactionLine};
use serde_json::{Value, json};

use super::beginbalans::opening;
use super::database::{check_now, with_own_database};
use super::encryption;
use super::exports::files;
use super::journal::{SOURCE, account};
use super::verenigingen::{give_role, member, vereniging};

pub(crate) fn session(vereniging: VerenigingId) -> Value {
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

/// A line with a `cost` code and, through [`with_vat`], a `vat` code.
fn coded(account: &str, cents: i64, cost: Option<&str>, vat: Option<&str>) -> TransactionLine {
    TransactionLine {
        cost: cost.map(str::to_owned),
        project: vat.map(|code| format!("vat:{code}")),
        ..line(account, cents)
    }
}

fn entry(nr: &str, on: Date, description: &str, lines: Vec<TransactionLine>) -> Transaction {
    Transaction {
        nr: nr.to_owned(),
        description: description.to_owned(),
        booked_on: on,
        user: "1".to_owned(),
        doc_ref: nr.to_owned(),
        lines,
    }
}

fn opening_line(account: &str, cents: i64) -> OpeningLine {
    OpeningLine {
        account: account.to_owned(),
        cents: Cents::new(cents).expect("cents"),
    }
}

/// The synthetic audit file of boekjaar 2025-2026 of a vereniging whose first boekjaar in OpenCash
/// starts on 2026-09-01: a kas, a bank, a reserve and a crediteur, contributie, the costs of a
/// commissie and an account without an RGS code. It ends with a profit of € 350.
pub(crate) fn file() -> Auditfile {
    let on = date(2026, 3, 1);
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
            opening_line("1000", 10_000),
            opening_line("1100", 90_000),
            opening_line("0500", -100_000),
        ],
        transactions: vec![
            entry(
                "1",
                on,
                "Contributie",
                vec![line("1100", 50_000), line("8000", -50_000)],
            ),
            entry("2", on, "Acie", vec![line("4210", 12_000), line("1100", -12_000)]),
            entry("3", on, "Diversen", vec![line("4999", 3_000), line("1400", -3_000)]),
        ],
    }
}

/// The synthetic audit file of boekjaar 2026-2027 up to 2027-01-01, the day the vereniging
/// switches: its beginbalans is the closing balance of [`file`] with the result in the reserve, a
/// sale with 21% btw on kostenplaats 210, printing with voorbelasting, and contributie.
pub(crate) fn current() -> Auditfile {
    Auditfile {
        fiscal_year: FiscalYear::new(date(2026, 9, 1), date(2027, 8, 31)).expect("a boekjaar"),
        created_on: date(2027, 1, 2),
        accounts: vec![
            ledger("1000", "Kas", AccountKind::Balance, Some("BLimKasKas")),
            ledger("1100", "Bank", AccountKind::Balance, Some("BLimBanRba")),
            ledger("0500", "Algemene reserve", AccountKind::Balance, Some("BEivOvrAlr")),
            ledger("1400", "Crediteuren", AccountKind::Balance, Some("BSchCreHac")),
            ledger("1600", "Te betalen btw", AccountKind::Balance, Some("BSchBepBtw")),
            ledger("1610", "Te vorderen btw", AccountKind::Balance, Some("BSchBepBoo")),
            ledger("8000", "Contributie", AccountKind::ProfitAndLoss, Some("WOvbSgbBvlBvl")),
            ledger(
                "8100",
                "Deelnemersbijdragen",
                AccountKind::ProfitAndLoss,
                Some("WOvbLpdLpdDnb"),
            ),
            ledger("4300", "Drukwerk", AccountKind::ProfitAndLoss, Some("WBedKanDru")),
        ],
        opening: vec![
            opening_line("1000", 10_000),
            opening_line("1100", 128_000),
            opening_line("0500", -135_000),
            opening_line("1400", -3_000),
        ],
        transactions: vec![
            entry(
                "11",
                date(2026, 10, 3),
                "Advertentie almanak",
                vec![
                    line("1100", 12_100),
                    coded("8100", -10_000, Some("210"), Some("V21")),
                    line("1600", -2_100),
                ],
            ),
            entry(
                "12",
                date(2026, 10, 4),
                "Drukwerk",
                vec![
                    coded("4300", 1_000, None, Some("V5B")),
                    line("1610", 210),
                    line("1100", -1_210),
                ],
            ),
            entry(
                "13",
                date(2026, 12, 15),
                "Contributie",
                vec![line("1100", 20_000), line("8000", -20_000)],
            ),
        ],
        ..file()
    }
}

pub(crate) fn bytes(file: &Auditfile) -> Vec<u8> {
    file.to_xml().expect("a valid audit file").into_bytes()
}

// NOTE: XAF 4.0 (XSD vatCode, trLine/vat): the writer of the export has no btw codes, so the test
// file gets them here, in the place the XSD gives them.
pub(crate) fn with_vat(file: &Auditfile) -> Vec<u8> {
    let mut xml = file.to_xml().expect("a valid audit file").replacen(
        "</generalLedger>",
        "</generalLedger>\n<vatCodes>\
         <vatCode><vatID>V21</vatID><vatDesc>Hoog tarief</vatDesc><vatToPayAccID>1600</vatToPayAccID></vatCode>\
         <vatCode><vatID>V5B</vatID><vatDesc>Voorbelasting</vatDesc><vatToClaimAccID>1610</vatToClaimAccID></vatCode>\
         </vatCodes>",
        1,
    );
    for (code, side) in [("V21", "C"), ("V5B", "D")] {
        xml = xml.replace(
            &format!("<project>vat:{code}</project>"),
            &format!(
                "<vat><vatID>{code}</vatID><vatPerc>21.00</vatPerc><vatAmnt>0.00</vatAmnt><vatAmntTp>{side}</vatAmntTp></vat>"
            ),
        );
    }
    xml.into_bytes()
}

async fn upload(app: &Application, vereniging: VerenigingId, user: &User, file: Vec<u8>) -> TestResponse {
    app.post("/beginbalans/xaf")
        .acting_as(user)
        .with_session(session(vereniging))
        .attach("closed[]", Attachment::from_data(file, "auditfile.xaf"))
        .await
}

pub(crate) async fn switch(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    closed: Option<Vec<u8>>,
    current: Vec<u8>,
    on: &str,
) -> TestResponse {
    let mut request = app
        .post("/beginbalans/xaf")
        .acting_as(user)
        .with_session(session(vereniging))
        .form([("switched_on", on)])
        .attach("current[]", Attachment::from_data(current, "lopend.xaf"));
    if let Some(closed) = closed {
        request = request.attach("closed[]", Attachment::from_data(closed, "afgesloten.xaf"));
    }
    request.await
}

/// The mapping OpenCash proposes for every account and code of the pending switch, with the
/// kostenplaats `commissie` on 4210, RGS WBedAlkOal for a new account, the proposed kostenplaats
/// for each cost code and the btw codes 1a for V21 and 5b for V5B.
pub(crate) async fn proposed(commissie: Option<String>) -> laravel::Result<Value> {
    let switch = XafSwitch::query().first_or_fail().await?;
    let mut rows = Vec::new();
    for mapping in switch.mappings().await? {
        let new = mapping.account.is_none();
        rows.push(json!({
            "id": mapping.id.to_string(),
            "account": mapping.account.map(|id| id.to_string()),
            "rgs_code": if new { Some("WBedAlkOal") } else { None },
            "kostenplaats": if mapping.acc_id == "4210" { commissie.clone() } else { None },
        }));
    }
    let mut codes = Vec::new();
    for proposal in switch.proposals().await? {
        let btw = match proposal.code.as_str() {
            "V21" => Some("1a"),
            "V5B" => Some("5b"),
            _ => None,
        };
        codes.push(json!({
            "id": proposal.id.to_string(),
            "kostenplaats": proposal.kostenplaats.map(|id| id.to_string()),
            "btw_code": btw,
        }));
    }

    Ok(json!({ "rows": rows, "codes": codes }))
}

pub(crate) async fn confirm(app: &Application, vereniging: VerenigingId, user: &User, body: Value) -> TestResponse {
    app.post("/beginbalans/xaf/bevestiging")
        .acting_as(user)
        .with_session(session(vereniging))
        .json(body)
        .await
}

async fn number_of(id: app::models::AccountId) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::id.eq(id))
        .first_or_fail()
        .await?
        .number)
}

pub(crate) async fn get(app: &Application, path: &str, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.get(path).acting_as(user).with_session(session(vereniging)).await
}

pub(crate) fn prop(response: &TestResponse, path: &str) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop(path)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Drops what names a row of one vereniging (ids, links, entry numbers), so the figures of two
/// verenigingen compare.
fn figures(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(key, _)| !matches!(key.as_str(), "id" | "href" | "account" | "accountId" | "number"))
                .map(|(key, value)| (key, figures(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(figures).collect()),
        other => other,
    }
}

async fn post(pen: &User, on: Date, description: &str, lines: Vec<NewLine>) -> laravel::Result<JournalEntry> {
    JournalEntry::post(pen, SOURCE, NewEntry::new(on, description.to_owned(), lines)?).await
}

async fn booking(
    number: &str,
    side: Side,
    cents: i64,
    kostenplaats: Option<app::models::KostenplaatsId>,
    btw: Option<&str>,
) -> laravel::Result<NewLine> {
    let mut line = super::journal::line(account(number).await?, side, cents);
    line.kostenplaats = kostenplaats;
    line.btw_code = btw.map(str::to_owned);
    Ok(line)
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
        .equals("xaf.files.0.fiscalYear", "2025-2026")
        .equals("xaf.files.0.kind", "afgesloten")
        .equals("xaf.switchedOn", "2026-09-01")
        .equals("xaf.result", 35_000)
        .has_count("xaf.rows", 7)
        .has_count("xaf.codes", 0)
        .equals("xaf.noVatCodes", false)
        .equals("xaf.rows.2.opening", 128_000)
        .equals("xaf.rows.4.rgsCode", "WBedAlkOal")
        .equals("xaf.rows.5.account", Value::Null)
        .equals("xaf.rows.5.rgsCode", Value::Null)
        .equals("xaf.rows.5.number", "4999");

    let body = a
        .scope(async || {
            let commissie = Kostenplaats::query().first_or_fail().await?.id.to_string();
            let switch = XafSwitch::query().first_or_fail().await?;
            let mut numbers = Vec::new();
            for mapping in switch.mappings().await? {
                numbers.push((
                    mapping.acc_id,
                    match mapping.account {
                        Some(id) => Some(number_of(id).await?),
                        None => None,
                    },
                ));
            }
            assert_eq!(
                numbers,
                [
                    ("0500".to_owned(), Some("0500".to_owned())),
                    ("1000".to_owned(), Some("1000".to_owned())),
                    ("1100".to_owned(), Some("1100".to_owned())),
                    ("1400".to_owned(), Some("1400".to_owned())),
                    ("4210".to_owned(), Some("4090".to_owned())),
                    ("4999".to_owned(), None),
                    ("8000".to_owned(), Some("8000".to_owned())),
                ]
            );
            proposed(Some(commissie)).await
        })
        .await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        assert!(entry.opening);
        assert_eq!(entry.booked_on, date(2026, 9, 1));
        assert_eq!(entry.decrypt_description().await?, "Beginbalans 2026-2027");
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .get()
            .await?
        {
            lines.push((number_of(line.account_id).await?, line.amount.get()));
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
        let acie = XafAccount::query()
            .filter(XafAccount::acc_id.eq("4210"))
            .first_or_fail()
            .await?;
        assert!(acie.kostenplaats_id.is_some());
        assert_eq!(number_of(acie.account_id.expect("mapped")).await?, "4090");
        // Every line of the closed year is kept, with its kostenplaats, for the prior-year figures.
        let acie_line = XafLine::query()
            .filter(XafLine::xaf_account_id.eq(acie.id))
            .first_or_fail()
            .await?;
        assert_eq!(acie_line.kostenplaats_id, acie.kostenplaats_id);
        assert_eq!(acie_line.decrypt_description().await?, "Acie");
        assert_eq!(XafLine::query().count().await?, 9);
        let switch = XafSwitch::query().first_or_fail().await?;
        assert_eq!(switch.journal_entry_id, Some(entry.id));

        let boekjaar = app::models::beginbalans::first_boekjaar(a).await?;
        let prior = prior_year(&boekjaar).await?.expect("a prior year");
        assert_eq!(prior.label, "2025-2026");
        assert_eq!(
            (
                prior.result.baten.get(),
                prior.result.lasten.get(),
                prior.result.saldo.get()
            ),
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
        .equals("xaf.files.0.fiscalYear", "2025-2026")
        .has_count("saldi", 5);

    Ok(())
}

/// Switches vereniging `a` on 2027-01-01 with [`current`] and maps V21 to 1a and V5B to 5b.
pub(crate) async fn switched(
    app: &Application,
    a: VerenigingId,
    pen: &User,
    closed: Option<Vec<u8>>,
) -> laravel::Result<()> {
    a.scope(async || {
        BtwStatus::set(pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        Kostenplaats::add(pen, 210, "Acie").await.map(drop)
    })
    .await?;
    switch(app, a, pen, closed, with_vat(&current()), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(async || proposed(None).await).await?;
    confirm(app, a, pen, body).await.assert_redirect_to("/beginbalans");
    a.scope(check_now).await
}

/// Books in OpenCash what [`switched`] reads in: the beginbalans and the three transactions.
async fn booked(pen: &User, b: VerenigingId) -> laravel::Result<()> {
    b.scope(async || {
        BtwStatus::set(pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        let acie = Kostenplaats::add(pen, 210, "Acie").await?.id;
        for number in ["1600", "1610"] {
            let mut account = Account::query()
                .filter(Account::number.eq(number))
                .first_or_fail()
                .await?;
            Account::change(
                pen,
                &mut account,
                app::models::AccountChange {
                    enabled: laravel::validation::Sometimes::Present(true),
                    ..app::models::AccountChange::default()
                },
            )
            .await?;
        }
        let (d, c) = (Side::Debit, Side::Credit);
        let lines = vec![
            booking("1000", d, 10_000, None, None).await?,
            booking("1100", d, 128_000, None, None).await?,
            booking("0500", c, 135_000, None, None).await?,
            booking("1400", c, 3_000, None, None).await?,
        ];
        JournalEntry::post(
            pen,
            SOURCE,
            NewEntry::new(date(2026, 9, 1), "Beginbalans".to_owned(), lines)?.opening(),
        )
        .await?;
        post(
            pen,
            date(2026, 10, 3),
            "Advertentie almanak",
            vec![
                booking("1100", d, 12_100, None, None).await?,
                booking("8100", c, 10_000, Some(acie), Some("1a")).await?,
                booking("1600", c, 2_100, None, Some("1a")).await?,
            ],
        )
        .await?;
        post(
            pen,
            date(2026, 10, 4),
            "Drukwerk",
            vec![
                booking("4300", d, 1_000, None, Some("5b")).await?,
                booking("1610", d, 210, None, Some("5b")).await?,
                booking("1100", c, 1_210, None, None).await?,
            ],
        )
        .await?;
        post(
            pen,
            date(2026, 12, 15),
            "Contributie",
            vec![
                booking("1100", d, 20_000, None, None).await?,
                booking("8000", c, 20_000, None, None).await?,
            ],
        )
        .await
        .map(drop)
    })
    .await
}

/// Books the same sale after the switch in each vereniging.
async fn after_the_switch(pen: &User, vereniging: VerenigingId) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let acie = Kostenplaats::query()
                .filter(Kostenplaats::number.eq(210))
                .first_or_fail()
                .await?
                .id;
            let (d, c) = (Side::Debit, Side::Credit);
            post(
                pen,
                date(2027, 1, 10),
                "Advertentie januari",
                vec![
                    booking("1100", d, 1_210, None, None).await?,
                    booking("8100", c, 1_000, Some(acie), Some("1a")).await?,
                    booking("1600", c, 210, None, Some("1a")).await?,
                ],
            )
            .await
            .map(drop)
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): a switch in the middle of the
// boekjaar gives the same jaarrekening and btw overview as booking the whole boekjaar in OpenCash.
#[laravel::test]
async fn a_switch_in_the_middle_of_the_boekjaar_reports_as_if_everything_was_booked_in_opencash(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    switched(&app, a, &pen, None).await?;
    booked(&pen_b, b).await?;
    after_the_switch(&pen, a).await?;
    after_the_switch(&pen_b, b).await?;

    for path in [
        "/rapporten/staat-van-baten-en-lasten",
        "/rapporten/balans",
        "/rapporten/saldibalans",
        "/rapporten/kostenplaatsen",
    ] {
        let (switched, booked) = (get(&app, path, a, &pen).await, get(&app, path, b, &pen_b).await);
        for key in ["baten", "lasten", "totals", "rows", "groups", "sections"] {
            assert_eq!(
                figures(prop(&switched, key)),
                figures(prop(&booked, key)),
                "{path} {key}"
            );
        }
    }
    for tijdvak in ["2026-09-01", "2026-12-01"] {
        let path = format!("/rapporten/btw?tijdvak={tijdvak}");
        let (switched, booked) = (get(&app, &path, a, &pen).await, get(&app, &path, b, &pen_b).await);
        assert_eq!(prop(&switched, "sections"), prop(&booked, "sections"), "{path}");
        assert_eq!(prop(&switched, "total"), prop(&booked, "total"), "{path}");
    }
    let btw = get(&app, "/rapporten/btw?tijdvak=2026-09-01", a, &pen).await;
    assert_eq!(prop(&btw, "total"), json!(1_890));
    let straddling = get(&app, "/rapporten/btw?tijdvak=2026-12-01", a, &pen).await;
    assert_eq!(prop(&straddling, "total"), json!(210));

    // The history shows under its transaction, marked as the XAF's, with its own description.
    let grootboek = a
        .scope(async || Ok(format!("/rapporten/grootboek/{}", account("8100").await?)))
        .await?;
    let lines = prop(&get(&app, &grootboek, a, &pen).await, "lines");
    assert_eq!(lines[0]["number"], "XAF 11");
    assert_eq!(lines[0]["id"], Value::Null);
    assert_eq!(lines[0]["description"], "Advertentie almanak");
    assert_eq!(lines[0]["credit"], 10_000);
    let drill = get(&app, "/rapporten/btw?tijdvak=2026-09-01&rubriek=1a", a, &pen).await;
    assert_eq!(prop(&drill, "drill.lines.0.number"), "XAF 11");
    assert_eq!(prop(&drill, "drill.lines.0.description"), "Advertentie almanak");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): nothing is booked in OpenCash before
// the switch date but the beginbalans, and the history is never changed; Wet OB 1968 art. 14 lid 1:
// a tijdvak filed from the package before takes no new btw line.
#[laravel::test]
async fn nothing_is_booked_before_the_switch_date_and_the_history_is_kept(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, None).await?;

    a.scope(async || {
        let (d, c) = (Side::Debit, Side::Credit);
        let early = vec![
            booking("1000", d, 100, None, None).await?,
            booking("1100", c, 100, None, None).await?,
        ];
        let refused = db::transaction(async |_| post(&pen, date(2026, 12, 31), "Te vroeg", early).await)
            .await
            .expect_err("before the switch date");
        assert_eq!(refused.status(), 422, "{refused}");
        assert!(
            matches!(
                refused.downcast_ref::<PostingError>(),
                Some(PostingError::BeforeSwitch(on)) if *on == date(2026, 12, 31)
            ),
            "{refused}"
        );
        post(
            &pen,
            date(2027, 1, 1),
            "Op de dag zelf",
            vec![
                booking("1000", d, 100, None, None).await?,
                booking("1100", c, 100, None, None).await?,
            ],
        )
        .await?;

        let filed: Vec<Date> =
            db::query!("SELECT starts_on FROM btw_aangiften WHERE vereniging_id = current_vereniging() ORDER BY 1")
                .select_as::<Date>()
                .await?;
        assert_eq!(filed, [date(2026, 9, 1)]);
        Ok(())
    })
    .await?;

    for statement in [
        "DELETE FROM xaf_switches",
        "UPDATE xaf_switches SET switched_on = '2026-12-01'",
        "UPDATE xaf_files SET fiscal_year = '2024'",
        "DELETE FROM xaf_files",
        "UPDATE xaf_accounts SET account_id = NULL",
        "UPDATE xaf_codes SET btw_code = NULL",
        "UPDATE xaf_lines SET amount = 0",
        // Only a new data key rewrites the encrypted columns, as the rekey user.
        "UPDATE xaf_files SET file = file || '\\x00'::bytea",
        "UPDATE xaf_accounts SET name = name || '\\x00'::bytea",
        "UPDATE xaf_codes SET code = code || '\\x00'::bytea",
        "UPDATE xaf_lines SET description = description || '\\x00'::bytea",
        "DELETE FROM xaf_lines",
        "INSERT INTO xaf_lines (xaf_file_id, journal, transaction, booked_on, xaf_account_id, amount, description)
         SELECT xaf_file_id, journal, transaction, booked_on, xaf_account_id, 1, description FROM xaf_lines LIMIT 1",
    ] {
        let refused = a
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await;
        let refused = refused.unwrap_err().to_string();
        assert!(
            refused.contains("kept") || refused.contains("confirmed"),
            "{statement}: {refused}"
        );
    }
    switch(&app, a, &pen, None, with_vat(&current()), "2027-01-01")
        .await
        .assert_invalid_messages(&[("files", "xafStarted")]);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): a tijdvak before the switch is filed
// elsewhere, on the date the penningmeester gives, or on an unknown date and never the confirmation's.
#[laravel::test]
async fn each_tijdvak_before_the_switch_keeps_the_date_it_was_filed_elsewhere(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    for (vereniging, user) in [(a, &pen), (b, &pen_b)] {
        vereniging
            .scope(async || {
                BtwStatus::set(user, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
                Kostenplaats::add(user, 210, "Acie").await.map(drop)
            })
            .await?;
        switch(&app, vereniging, user, None, with_vat(&current()), "2027-01-01")
            .await
            .assert_redirect_to("/beginbalans");
    }
    let page = get(&app, "/beginbalans", a, &pen).await;
    assert_eq!(
        prop(&page, "xaf.filed"),
        json!([{ "startsOn": "2026-09-01", "endsOn": "2026-11-30" }])
    );
    let mut body = a.scope(async || proposed(None).await).await?;

    body["filed"] = json!([{ "starts_on": "2026-08-01", "aangegeven_on": "2026-10-28" }]);
    confirm(&app, a, &pen, body.clone())
        .await
        .assert_invalid(&["filed.0.starts_on"]);
    body["filed"] = json!([{ "starts_on": "2026-09-01", "aangegeven_on": "2099-01-01" }]);
    confirm(&app, a, &pen, body.clone())
        .await
        .assert_invalid(&["filed.0.aangegeven_on"]);
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await?;

    body["filed"] = json!([{ "starts_on": "2026-09-01", "aangegeven_on": "2026-12-15" }]);
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");
    // Without a date the tijdvak is filed elsewhere on an unknown date.
    let body = b.scope(async || proposed(None).await).await?;
    confirm(&app, b, &pen_b, body).await.assert_redirect_to("/beginbalans");

    let marks = async || {
        check_now().await?;
        db::query!(
            "SELECT starts_on, aangegeven_on, elsewhere FROM btw_aangiften WHERE vereniging_id = current_vereniging()"
        )
        .select_as::<(Date, Option<Date>, bool)>()
        .await
    };
    assert_eq!(
        a.scope(marks).await?,
        [(date(2026, 9, 1), Some(date(2026, 12, 15)), true)]
    );
    assert_eq!(b.scope(marks).await?, [(date(2026, 9, 1), None, true)]);
    let refused = a
        .scope(async || {
            db::transaction(async |tx| {
                tx.query(
                    "INSERT INTO btw_aangiften (starts_on, ends_on)
                     SELECT lower(t), upper(t) - 1 FROM btw_tijdvakken('2027-03-01', '2027-03-01') t",
                )
                .unprepared()
                .await
                .map(drop)
            })
            .await
        })
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("btw_aangiften_aangegeven_on_check"), "{refused}");

    for (vereniging, user, on) in [(a, &pen, json!("2026-12-15")), (b, &pen_b, Value::Null)] {
        let settings = get(&app, "/settings/btw", vereniging, user).await;
        let tijdvakken = prop(&settings, "tijdvakken");
        let first = tijdvakken
            .as_array()
            .and_then(|all| all.iter().find(|tijdvak| tijdvak["from"] == json!("2026-09-01")))
            .expect("the tijdvak filed elsewhere");
        assert_eq!(first["aangifte"]["on"], on);
        assert_eq!(first["aangifte"]["elsewhere"], json!(true));
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): the current file is the first boekjaar,
// the switch date lies inside it and after every line, and the closed file comes right before it.
#[laravel::test]
async fn a_switch_that_does_not_fit_the_boekjaar_is_refused_with_the_reason(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut other = current();
    other.fiscal_year = FiscalYear::new(date(2026, 1, 1), date(2026, 12, 31)).expect("a boekjaar");
    switch(&app, a, &pen, None, bytes(&other), "2026-12-20")
        .await
        .assert_invalid_messages(&[("current", "xafCurrentYear|2026-09-01|2027-08-31")]);
    switch(&app, a, &pen, None, with_vat(&current()), "2027-09-01")
        .await
        .assert_invalid_messages(&[("switched_on", "xafSwitchDate|2026-09-01|2027-08-31")]);
    switch(&app, a, &pen, None, with_vat(&current()), "2026-12-01")
        .await
        .assert_invalid_messages(&[("current", "xafAfterSwitch|13")]);
    app.post("/beginbalans/xaf")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("current[]", Attachment::from_data(with_vat(&current()), "lopend.xaf"))
        .await
        .assert_invalid(&["switched_on"]);
    app.post("/beginbalans/xaf")
        .acting_as(&pen)
        .with_session(session(a))
        .form([("switched_on", "2027-01-01")])
        .await
        .assert_invalid_messages(&[("files", "xafNoFile")]);

    let mut unbalanced = current();
    unbalanced.opening[0].cents = Cents::new(10_001).expect("cents");
    switch(&app, a, &pen, None, with_vat(&unbalanced), "2027-01-01")
        .await
        .assert_invalid_messages(&[("current", "xafUnbalanced|31:auditfile/company/openingBalance")]);

    // The beginbalans of the current file follows from the closed one, its result in the reserve.
    let mut not_carried = current();
    not_carried.opening[1].cents = Cents::new(127_000).expect("cents");
    not_carried.opening[0].cents = Cents::new(11_000).expect("cents");
    switch(
        &app,
        a,
        &pen,
        Some(bytes(&file())),
        with_vat(&not_carried),
        "2027-01-01",
    )
    .await
    .assert_invalid_messages(&[("current", "xafCarriedOver|1000")]);

    a.scope(async || {
        assert_eq!(XafSwitch::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): with both files the prior-year figures
// come from the closed one and the beginbalans from the current one.
#[laravel::test]
async fn with_both_files_the_closed_year_is_the_prior_year(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, Some(bytes(&file()))).await?;

    a.scope(async || {
        let boekjaar = app::models::beginbalans::first_boekjaar(a).await?;
        let prior = prior_year(&boekjaar).await?.expect("a prior year");
        assert_eq!(prior.label, "2025-2026");
        assert_eq!(prior.result.saldo.get(), 35_000);
        let entry = JournalEntry::query()
            .filter(JournalEntry::opening.eq(true))
            .first_or_fail()
            .await?;
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .get()
            .await?
        {
            lines.push((number_of(line.account_id).await?, line.amount.get()));
        }
        lines.sort();
        assert_eq!(
            lines,
            [
                ("0500".to_owned(), -135_000),
                ("1000".to_owned(), 10_000),
                ("1100".to_owned(), 128_000),
                ("1400".to_owned(), -3_000),
            ]
        );
        Ok(())
    })
    .await?;
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("xaf.files", 2)
        .equals("xaf.switchedOn", "2027-01-01");

    Ok(())
}

#[laravel::test]
async fn every_role_downloads_the_confirmed_files_as_they_came(app: Application) -> laravel::Result<()> {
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
    let download = |user: &User, vereniging, kind: &str| {
        app.get(format!("/beginbalans/xaf?kind={kind}"))
            .acting_as(user)
            .with_session(session(vereniging))
    };
    // A pending file is no history yet.
    download(&pen, a, "afgesloten").await.assert_status(404);
    let body = a.scope(async || proposed(None).await).await?;
    confirm(&app, a, &pen, body).await.assert_redirect();

    let response = download(&kas, a, "afgesloten").await;
    response.assert_ok();
    assert_eq!(response.bytes().as_ref(), sent.as_slice());
    download(&kas, a, "lopend").await.assert_status(404);
    download(&pen_b, b, "afgesloten").await.assert_status(404);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12 (#598, #599): the full export carries the files as they came and
// lists the history in the boekjaar, each transaction marked as the XAF's.
#[laravel::test]
async fn the_export_of_the_first_boekjaar_carries_the_files_and_the_history(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, Some(bytes(&file()))).await?;

    let first = a
        .scope(async || Ok(app::models::Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let export = app
        .get(format!("/exports/{first}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    let files = files(export.assert_ok());
    assert!(String::from_utf8_lossy(&files["LEESMIJ.txt"]).contains("tot de\n  overstap op 2027-01-01"));
    assert_eq!(files["vorig-pakket/auditfile-2025-2026.xaf"], bytes(&file()));
    assert_eq!(files["vorig-pakket/auditfile-2026-2027.xaf"], with_vat(&current()));
    let regels = String::from_utf8(files["boekingsregels.csv"].clone()).expect("utf-8");
    assert!(
        regels.contains("XAF 11,2026-10-03,Advertentie almanak,8100,210,,0.00,100.00,1a"),
        "{regels}"
    );
    let auditfile = String::from_utf8(files["auditfile.xaf"].clone()).expect("utf-8");
    assert!(auditfile.contains("<nr>XAF 12</nr>"), "{auditfile}");

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_reads_in_confirms_and_drops_a_switch(app: Application) -> laravel::Result<()> {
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
        switch(&app, a, user, None, with_vat(&current()), "2027-01-01")
            .await
            .assert_forbidden();
        confirm(&app, a, user, body.clone()).await.assert_forbidden();
        app.delete("/beginbalans/xaf")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    // Another vereniging has no pending switch, and never reaches this one.
    confirm(&app, b, &pen_b, body).await.assert_status(404);
    app.delete("/beginbalans/xaf")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_status(404);
    a.scope(async || {
        assert_eq!(XafSwitch::query().count().await?, 1);
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(XafLine::query().count().await?, 0);
        Ok(())
    })
    .await?;

    app.delete("/beginbalans/xaf")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect_to("/beginbalans");
    a.scope(async || {
        assert_eq!(XafSwitch::query().count().await?, 0);
        assert_eq!(XafAccount::query().count().await?, 0);
        assert_eq!(XafLine::query().count().await?, 0);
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
            "closed",
            "xafInvalid|6:auditfile/company/generalLedger/ledgerAccount[1]/accTp",
        )]);

    let mut unbalanced = file();
    unbalanced.opening[0].cents = Cents::new(10_001).expect("cents");
    upload(&app, a, &pen, bytes(&unbalanced))
        .await
        .assert_invalid_messages(&[("closed", "xafUnbalanced|28:auditfile/company/openingBalance")]);

    a.scope(async || {
        assert_eq!(XafSwitch::query().count().await?, 0);
        Ok(())
    })
    .await
}

/// The closed boekjaar of [`file`] as an XAF 3.2 file in the shape e-Boekhouden.nl and SnelStart
/// export: RGS codes in the taxonomy, the reserve a mixed account, and the beginbalans as a
/// journal of period 0.
const XAF_3_2: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<auditfile xmlns="http://www.auditfiles.nl/XAF/3.2">
	<header>
		<fiscalYear>2025-2026</fiscalYear>
		<startDate>2025-09-01</startDate>
		<endDate>2026-08-31</endDate>
		<curCode>EUR</curCode>
		<dateCreated>2026-09-10</dateCreated>
		<softwareDesc>Pakket</softwareDesc>
		<softwareVersion>1</softwareVersion>
	</header>
	<company>
		<companyName>Studievereniging Voorbeeld</companyName>
		<taxRegistrationCountry>NL</taxRegistrationCountry>
		<taxRegIdent></taxRegIdent>
		<generalLedger>
			<ledgerAccount>
				<accID>1000</accID>
				<accDesc>Kas</accDesc>
				<accTp>B</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BLimKasKas</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>1100</accID>
				<accDesc>Bank</accDesc>
				<accTp>B</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BLimBanRba</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>0500</accID>
				<accDesc>Algemene reserve</accDesc>
				<accTp>M</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BEivOvrAlr</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>1400</accID>
				<accDesc>Crediteuren</accDesc>
				<accTp>B</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BSchCreHac</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>8000</accID>
				<accDesc>Contributie</accDesc>
				<accTp>P</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>WOvbSgbBvlBvl</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>4210</accID>
				<accDesc>Kosten Acie</accDesc>
				<accTp>P</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>WBedAlkOal</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>4999</accID>
				<accDesc>Diverse kosten</accDesc>
				<accTp>P</accTp>
			</ledgerAccount>
		</generalLedger>
		<transactions>
			<linesCount>9</linesCount>
			<totalDebit>1650.00</totalDebit>
			<totalCredit>1650.00</totalCredit>
			<journal>
				<jrnID>BEG</jrnID>
				<desc>Beginbalans</desc>
				<jrnTp>O</jrnTp>
				<transaction>
					<nr>0</nr>
					<desc>Beginbalans</desc>
					<periodNumber>0</periodNumber>
					<trDt>2025-09-01</trDt>
					<trLine><nr>1</nr><accID>1000</accID><docRef>Beginbalans</docRef><effDate>2025-09-01</effDate><amnt>100.00</amnt><amntTp>D</amntTp></trLine>
						<trLine><nr>2</nr><accID>1100</accID><docRef>Beginbalans</docRef><effDate>2025-09-01</effDate><amnt>900.00</amnt><amntTp>D</amntTp></trLine>
						<trLine><nr>3</nr><accID>0500</accID><docRef>Beginbalans</docRef><effDate>2025-09-01</effDate><amnt>1000.00</amnt><amntTp>C</amntTp></trLine>
				</transaction>
			</journal>
			<journal>
				<jrnID>MEM</jrnID>
				<desc>Memoriaal</desc>
				<jrnTp>M</jrnTp>
				<transaction>
					<nr>1</nr>
					<desc>Contributie</desc>
					<periodNumber>7</periodNumber>
					<trDt>2026-03-01</trDt>
					<trLine><nr>1</nr><accID>1100</accID><docRef>Contributie</docRef><effDate>2026-03-01</effDate><amnt>500.00</amnt><amntTp>D</amntTp></trLine>
						<trLine><nr>2</nr><accID>8000</accID><docRef>Contributie</docRef><effDate>2026-03-01</effDate><amnt>500.00</amnt><amntTp>C</amntTp></trLine>
				</transaction>
				<transaction>
					<nr>2</nr>
					<desc>Acie</desc>
					<periodNumber>7</periodNumber>
					<trDt>2026-03-01</trDt>
					<trLine><nr>1</nr><accID>4210</accID><docRef>Acie</docRef><effDate>2026-03-01</effDate><amnt>120.00</amnt><amntTp>D</amntTp></trLine>
						<trLine><nr>2</nr><accID>1100</accID><docRef>Acie</docRef><effDate>2026-03-01</effDate><amnt>120.00</amnt><amntTp>C</amntTp></trLine>
				</transaction>
				<transaction>
					<nr>3</nr>
					<desc>Diversen</desc>
					<periodNumber>7</periodNumber>
					<trDt>2026-03-01</trDt>
					<trLine><nr>1</nr><accID>4999</accID><docRef>Diversen</docRef><effDate>2026-03-01</effDate><amnt>30.00</amnt><amntTp>D</amntTp></trLine>
						<trLine><nr>2</nr><accID>1400</accID><docRef>Diversen</docRef><effDate>2026-03-01</effDate><amnt>30.00</amnt><amntTp>C</amntTp></trLine>
				</transaction>
			</journal>
		</transactions>
	</company>
</auditfile>
"#;

// NOTE: #1180: e-Boekhouden.nl and SnelStart offer only XAF 3.2 (docs/research/switching-packages.md),
// so a 3.2 file reads in as a 4.0 file of the same year does.
#[laravel::test]
async fn a_3_2_file_reads_in_as_its_4_0_counterpart(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    upload(&app, a, &pen, XAF_3_2.as_bytes().to_vec())
        .await
        .assert_redirect_to("/beginbalans");
    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Beginbalans/Show")
        .equals("xaf.files.0.fiscalYear", "2025-2026")
        .equals("xaf.files.0.kind", "afgesloten")
        .equals("xaf.switchedOn", "2026-09-01")
        .equals("xaf.result", 35_000)
        .has_count("xaf.rows", 7)
        .equals("xaf.rows.2.opening", 128_000)
        .equals("xaf.rows.4.rgsCode", "WBedAlkOal")
        .equals("xaf.rows.5.rgsCode", Value::Null);

    a.scope(async || {
        let switch = XafSwitch::query().first_or_fail().await?;
        let mut numbers = Vec::new();
        for mapping in switch.mappings().await? {
            numbers.push((
                mapping.acc_id,
                match mapping.account {
                    Some(id) => Some(number_of(id).await?),
                    None => None,
                },
            ));
        }
        assert_eq!(
            numbers,
            [
                ("0500".to_owned(), Some("0500".to_owned())),
                ("1000".to_owned(), Some("1000".to_owned())),
                ("1100".to_owned(), Some("1100".to_owned())),
                ("1400".to_owned(), Some("1400".to_owned())),
                ("4210".to_owned(), Some("4090".to_owned())),
                ("4999".to_owned(), None),
                ("8000".to_owned(), Some("8000".to_owned())),
            ]
        );
        Ok(())
    })
    .await
}

/// A synthetic XAF 3.1 file, as SnelStart offers next to 3.2.
const XAF_3_1: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<auditfile xmlns="http://www.auditfiles.nl/XAF/3.1">
	<header>
		<fiscalYear>2026</fiscalYear>
		<startDate>2025-09-01</startDate>
		<endDate>2026-08-31</endDate>
		<curCode>EUR</curCode>
	</header>
</auditfile>
"#;

// NOTE: #1178: SnelStart also offers XAF 3.1 and e-Boekhouden.nl 2.0
// (docs/research/switching-packages.md), so the refusal says which version came and which to send.
#[laravel::test]
async fn an_older_xaf_is_refused_with_its_version(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    upload(&app, a, &pen, XAF_3_1.as_bytes().to_vec())
        .await
        .assert_invalid_messages(&[("closed", "xafVersion|3.1")]);

    a.scope(async || {
        assert_eq!(XafSwitch::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): the closed boekjaar ends the day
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
        .assert_invalid_messages(&[("closed", "xafYear|2026-09-01")]);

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
        .assert_invalid_messages(&[("files", "xafNumberLong|1234567")]);
    let mut letters = file();
    letters.accounts[6].id = "49A".to_owned();
    letters.transactions[2].lines[0].account = "49A".to_owned();
    upload(&app, a, &pen, bytes(&letters))
        .await
        .assert_invalid_messages(&[("files", "xafNumberDigits|49A")]);

    let mut five = file();
    five.accounts[6].id = "49990".to_owned();
    five.transactions[2].lines[0].account = "49990".to_owned();
    upload(&app, a, &pen, bytes(&five)).await.assert_redirect();
    let body = a.scope(async || proposed(None).await).await?;
    confirm(&app, a, &pen, body).await.assert_redirect();

    a.scope(async || {
        check_now().await?;
        assert_eq!(Vereniging::find_or_fail(a).await?.account_number_length, 5);
        for number in ["49990", "10000"] {
            assert!(
                Account::query()
                    .filter(Account::number.eq(number))
                    .first()
                    .await?
                    .is_some(),
                "{number}"
            );
        }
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
        .equals("xaf.rows.5.number", "4901");
    confirm(&app, a, &pen, body).await.assert_redirect();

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
    a.scope(async || Kostenplaats::add(&pen, 210, "Acie").await.map(drop))
        .await?;
    switch(&app, a, &pen, None, with_vat(&current()), "2027-01-01")
        .await
        .assert_redirect();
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

    let mut missing = body.clone();
    missing["rows"].as_array_mut().expect("rows").pop();
    confirm(&app, a, &pen, missing).await.assert_invalid(&["rows"]);
    let mut missing_code = body.clone();
    missing_code["codes"].as_array_mut().expect("codes").pop();
    confirm(&app, a, &pen, missing_code).await.assert_invalid(&["codes"]);
    let mut other_side = body.clone();
    other_side["rows"][0]["account"] = json!(result_account);
    confirm(&app, a, &pen, other_side)
        .await
        .assert_invalid(&["rows.0.account"]);
    let mut balans_kostenplaats = body.clone();
    balans_kostenplaats["rows"][0]["kostenplaats"] = json!(kostenplaats);
    confirm(&app, a, &pen, balans_kostenplaats)
        .await
        .assert_invalid(&["rows.0.kostenplaats"]);
    let mut unknown_btw = body.clone();
    unknown_btw["codes"][1]["btw_code"] = json!("9z");
    confirm(&app, a, &pen, unknown_btw)
        .await
        .assert_invalid(&["codes.1.btw_code"]);

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        let line = XafLine::query().first_or_fail().await?;
        assert_eq!(line.account_id, None);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): a btw-plichtige vereniging whose file
// has no btw codes is warned on the mapping page; people decide, OpenCash reminds.
#[laravel::test]
async fn a_btw_plichtige_vereniging_is_warned_when_the_file_has_no_btw_codes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig)
            .await
            .map(drop)
    })
    .await?;
    switch(&app, a, &pen, None, bytes(&current()), "2027-01-01")
        .await
        .assert_redirect();

    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("xaf.noVatCodes", true);

    Ok(())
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
        .assert_invalid_messages(&[("files", "xafStarted")]);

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

// NOTE: BW 2:10 lid 3 and AVG art. 17 lid 3 onder b: the XAF history stays as it came, so a new data
// key is the only change to a confirmed switch, and it runs as the rekey user.
#[laravel::test]
async fn a_new_data_key_moves_the_confirmed_history_as_it_came(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_new_data_key_moves_the_confirmed_xaf", 4, &[], async |app| {
        let (a, pen) = encryption::vereniging(app, "A", "pen@example.test").await?;
        switched(app, a, &pen, None).await?;
        let read = async || {
            app.scope(async || {
                a.scope(async || {
                    let switch = XafSwitch::of(a).await?.or_abort(404)?;
                    let file = switch.files().await?.into_iter().next().or_abort(404)?.file().await?;
                    let mut lines = Vec::new();
                    for line in XafLine::query().order_by(XafLine::id).get().await? {
                        lines.push(line.decrypt_description().await?);
                    }
                    Ok::<_, laravel::Error>((file, lines))
                })
                .await
            })
            .await
        };
        let before = read().await?;

        let _queue = queue::fake();
        for finish in [false, true] {
            app.job(ReplaceDataKey { vereniging: a, finish })
                .await
                .assert_succeeded();
            app.travel(16.minutes());
        }

        assert_eq!(read().await?, before, "the file and the lines decrypt as they came");

        Ok(())
    })
    .await
}
