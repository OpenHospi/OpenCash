// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reading booked lines of linked bank accounts through Ponto Connect, against a Ponto the HTTP fake
//! plays with synthetic answers shaped as the v2 API reference's examples: one book per
//! transaction, the first day, the Amsterdam bank day, the single-use refresh token, the
//! synchronization a penningmeester asks for, the start date and the upload that leaves Ponto's
//! days alone.

use app::models::{
    AccountId, AuditAction, BankStatement, Boekjaar, ForeignLine, JournalEntry, JournalLine, Length,
    PONTO as SOURCE_PONTO, PontoConnection, PontoRead, ReadOutcome, User, VerenigingId,
};
use app::ponto::{PontoError, PontoLine, Transaction};
use laravel::db;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::{Line, camt, iban, lines, number, register, upload};
use crate::database::{check_now, unique_id, with_own_database};
use crate::ponto::{
    ACCOUNT, API, ORGANIZATION, OTHER_ORGANIZATION, PONTO, REFRESH, SETTINGS, SYNCHRONIZATION, account, accounts,
    actions, connect, connection, idempotency_key, ponto, ponto_after, tokens, with_ponto,
};
use crate::roles::{Cast, as_user};
use crate::verenigingen::{accepted, vereniging};
use crate::year_end::close_ticked;

const SCOPES: &str = "ai name offline_access";

/// A booked transaction, shaped as "List Transactions" of the v2 API reference; `amount` is the
/// JSON number as Ponto writes it.
fn transaction(id: &str, amount: &str, executed: &str) -> Value {
    let amount: Value = serde_json::from_str(amount).expect("a JSON number");
    json!({
        "type": "transaction",
        "id": id,
        "attributes": {
            "amount": amount,
            "currency": "EUR",
            "executionDate": executed,
            "valueDate": executed,
            "description": "Synthetische overboeking",
            "counterpartName": "Synthetisch Lid",
            "counterpartReference": iban(2),
            "remittanceInformation": "Contributie 2026",
            "remittanceInformationType": "unstructured",
            "bankTransactionCode": "PMNT-RCDT-ESCT",
            "internalReference": "SYNTH-REF",
        },
    })
}

/// Ponto with the account `ACCOUNT` on IBAN 1 holding `transactions`; the transactions route
/// comes before the base routes, as the fake matches in order.
fn reading(transactions: Vec<Value>) -> client::HttpFake {
    let page = json!({ "data": transactions, "links": {}, "meta": { "paging": { "limit": 100 } } });
    let fake = client::fake().with(&format!("{API}/accounts/*/transactions*"), page);
    ponto_after(fake, tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))])
}

/// A vereniging whose bank account on IBAN 1 is linked to Ponto from the boekjaar's first day.
pub(crate) async fn linked(app: &Application, name: &str) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = vereniging(app, name).await?;
    register(app, a, &pen, 1).await.assert_redirect();
    let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
    connect(app, a, &pen).await;
    Ok((a, pen))
}

async fn statements(vereniging: VerenigingId, source: &str) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            BankStatement::query()
                .filter(BankStatement::source.eq(source))
                .count()
                .await
        })
        .await
}

async fn change_start(app: &Application, a: VerenigingId, user: &User, account: i64, day: &str) -> TestResponse {
    as_user(
        app.put(format!("{PONTO}/accounts/{account}/start"))
            .json(json!({ "starts_on": day })),
        a,
        user,
    )
    .await
}

// NOTE: Ponto Connect v2 API reference, "List Transactions"; reliability.md: an import processed
// twice books once, by the unique line key per vereniging.
#[laravel::test(app = with_ponto)]
async fn a_read_stores_each_booked_line_once_from_the_first_day(app: Application) -> laravel::Result<()> {
    let (a, _pen) = linked(&app, "A").await?;
    assert_eq!(
        accounts(a).await?[0].starts_on.map(|day| day.to_string()).as_deref(),
        Some("2026-09-01")
    );
    // Linking read once already; count only the reads below.
    let linked_reads = actions(a, AuditAction::PontoRead).await?;
    let http = reading(vec![
        transaction(
            "00000000-0000-4000-8000-0000000071a1",
            "125",
            "2026-10-05T08:35:24.000Z",
        ),
        transaction(
            "00000000-0000-4000-8000-0000000071a2",
            "-40.5",
            "2026-10-31T23:30:00.000Z",
        ),
        transaction(
            "00000000-0000-4000-8000-0000000071a3",
            "10.00",
            "2026-08-31T10:00:00.000Z",
        ),
    ]);

    PontoConnection::read(a, None).await?;
    PontoConnection::read(a, None).await?;

    let stored = lines(a).await?;
    let found: Vec<(String, i64)> = stored
        .iter()
        .map(|line| (line.booked_on.to_string(), line.cents.get()))
        .collect();
    // 23:30 UTC on 31 October is 00:30 on 1 November in Amsterdam; the line before the first day
    // stays out.
    assert_eq!(
        found,
        [("2026-10-05".to_owned(), 12_500), ("2026-11-01".to_owned(), -4_050)]
    );
    assert_eq!(statements(a, SOURCE_PONTO).await?, 1);
    assert_eq!(actions(a, AuditAction::PontoRead).await?, linked_reads + 2);
    assert!(connection(a).await?.expect("a connection").read_at.is_some());
    http.assert_sent(|request: &Request| {
        request.url() == format!("https://{API}/oauth2/token") && request.data()["grant_type"] == "refresh_token"
    });
    http.assert_not_sent(|request: &Request| request.url().contains("synchronizations"));

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn an_amount_ponto_writes_inexactly_stores_nothing_of_the_account(app: Application) -> laravel::Result<()> {
    let (a, _pen) = linked(&app, "A").await?;
    // Linking read once already; count only the read below.
    let linked_reads = actions(a, AuditAction::PontoRead).await?;
    let _http = reading(vec![
        transaction(
            "00000000-0000-4000-8000-0000000071a1",
            "125",
            "2026-10-05T08:35:24.000Z",
        ),
        transaction(
            "00000000-0000-4000-8000-0000000071a2",
            "1.005",
            "2026-10-06T08:35:24.000Z",
        ),
    ]);

    assert!(PontoConnection::read(a, None).await.is_err());

    assert!(lines(a).await?.is_empty());
    assert_eq!(actions(a, AuditAction::PontoRead).await?, linked_reads);

    Ok(())
}

// NOTE: Ponto Connect v2 services, "Token Basics", and RFC 6749 section 5.2: a refused refresh token
// ends reading until the penningmeester renews the consent.
#[laravel::test(app = with_ponto)]
async fn a_refused_refresh_token_asks_for_a_renewed_consent(app: Application) -> laravel::Result<()> {
    let (a, pen) = linked(&app, "A").await?;
    {
        let _http = ponto(
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
            ORGANIZATION,
            vec![],
        );
        assert!(PontoConnection::read(a, None).await.is_err());
    }
    assert!(connection(a).await?.expect("a connection").reauthorize());
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert_eq!(
        page.assert_inertia().prop("details").expect("the connection")["reauthorize"],
        true
    );

    let http = reading(vec![]);
    PontoConnection::read(a, None).await?;
    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/token"));

    // Linking the same organisation again renews the consent and keeps its accounts.
    connect(&app, a, &pen).await;
    let renewed = connection(a).await?.expect("a connection");
    assert!(!renewed.reauthorize());
    assert_eq!(a.scope(async || renewed.decrypt_refresh_token().await).await?, REFRESH);
    assert!(accounts(a).await?[0].bank_account_id.is_some());

    Ok(())
}

// NOTE: Ponto Connect v2 services, "Synchronizations": a synchronization OpenCash asks for carries the
// genuine IP address of the customer using it.
#[laravel::test(app = with_ponto)]
async fn a_read_the_penningmeester_asks_for_synchronizes_first(app: Application) -> laravel::Result<()> {
    let (a, _pen) = linked(&app, "A").await?;
    let http = reading(vec![]);

    PontoConnection::read(a, Some("192.0.2.10")).await?;

    for subtype in ["accountDetails", "accountTransactions"] {
        http.assert_sent(|request: &Request| {
            let attributes = &request.data()["data"]["attributes"];
            request.method() == Method::POST
                && request.url() == format!("https://{API}/synchronizations")
                && request.has_header("content-type", "application/vnd.api+json")
                && attributes["resourceId"] == ACCOUNT
                && attributes["subtype"] == subtype
                && attributes["customerIpAddress"] == "192.0.2.10"
                && idempotency_key(request).is_some()
        });
    }
    // Each POST carries a key of its own, so the API Hub keeps two requests apart.
    let posts: Vec<Request> = http
        .sent()
        .into_iter()
        .filter(|request| request.method() == Method::POST && request.url().contains(API))
        .collect();
    let keys: std::collections::HashSet<String> = posts
        .iter()
        .map(|request| idempotency_key(request).expect("an idempotency key"))
        .collect();
    assert_eq!(keys.len(), posts.len());
    http.assert_sent(|request: &Request| request.url() == format!("https://{API}/synchronizations/{SYNCHRONIZATION}"));

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn only_the_penningmeester_asks_for_a_read_now(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    register(&app, cast.id, &cast.pen, 1).await.assert_redirect();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, cast.id, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    let queue = queue::fake();

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(format!("{PONTO}/read")), cast.id, actor)
            .await
            .assert_forbidden();
    }
    as_user(app.post(format!("{PONTO}/read")), b, &pen_b)
        .await
        .assert_not_found();
    assert!(queue.pushed::<PontoRead>().is_empty());

    let back = as_user(app.post(format!("{PONTO}/read")), cast.id, &cast.pen).await;
    back.assert_redirect_to(SETTINGS);
    let pushed = queue.pushed::<PontoRead>();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].job().vereniging, cast.id);
    assert!(pushed[0].job().customer_ip.is_some());
    let page = as_user(app.get(SETTINGS).with_cookies_from(&back), cast.id, &cast.pen).await;
    let page = page.assert_inertia();
    assert_eq!(page.page().flash["ponto"], "reading");
    assert_eq!(page.prop("details").expect("details")["reading"], true);
    let theirs = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(theirs.assert_inertia().prop("details").cloned(), Some(Value::Null));

    // The page stops waiting once the read ends.
    {
        let _http = reading(vec![]);
        app.job(PontoRead {
            vereniging: cast.id,
            customer_ip: None,
        })
        .await
        .assert_succeeded();
    }
    let page = as_user(app.get(SETTINGS), cast.id, &cast.pen).await;
    assert_eq!(
        page.assert_inertia().prop("details").expect("details")["reading"],
        false
    );

    Ok(())
}

// NOTE: decision of 2026-12-19 on #181: the first link reads the accounts at once, with the
// penningmeester's address for Ponto's synchronization.
#[laravel::test(app = with_ponto)]
async fn linking_ponto_starts_the_first_read(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, a, &pen).await.assert_redirect();
    }
    let pushed = queue.pushed::<PontoRead>();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].job().vereniging, a);
    assert!(pushed[0].job().customer_ip.is_some());

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn the_penningmeester_moves_the_first_day_never_into_a_closed_boekjaar(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    register(&app, cast.id, &cast.pen, 1).await.assert_redirect();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, cast.id, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, b, &pen_b, 1).await.assert_redirect();
    {
        let other = account("00000000-0000-4000-8000-0000000acc0b", &iban(1));
        let _http = ponto(tokens(SCOPES), OTHER_ORGANIZATION, vec![other]);
        connect(&app, b, &pen_b).await;
    }
    let id = accounts(cast.id).await?[0].id;
    let starts_on = async || -> laravel::Result<String> {
        Ok(accounts(cast.id).await?[0]
            .starts_on
            .map(|day| day.to_string())
            .unwrap_or_default())
    };

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        change_start(&app, cast.id, actor, id, "2026-10-01")
            .await
            .assert_forbidden();
    }
    change_start(&app, b, &pen_b, id, "2026-10-01").await.assert_not_found();
    let other = accounts(b).await?[0].id;
    change_start(&app, cast.id, &cast.pen, other, "2026-10-01")
        .await
        .assert_not_found();
    change_start(&app, cast.id, &cast.pen, id, "2026-08-31")
        .await
        .assert_invalid(&["starts_on"]);
    change_start(&app, cast.id, &cast.pen, id, "2099-01-01")
        .await
        .assert_invalid(&["starts_on"]);
    assert_eq!(starts_on().await?, "2026-09-01");
    assert_eq!(actions(cast.id, AuditAction::PontoStartChanged).await?, 0);

    change_start(&app, cast.id, &cast.pen, id, "2026-10-01")
        .await
        .assert_redirect_to(SETTINGS);
    assert_eq!(starts_on().await?, "2026-10-01");
    assert_eq!(actions(cast.id, AuditAction::PontoStartChanged).await?, 1);

    let pen = &cast.pen;
    cast.id
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::open_next(pen, Length::TwelveMonths).await?;
            close_ticked(pen, first).await
        })
        .await?;
    change_start(&app, cast.id, pen, id, "2026-11-01")
        .await
        .assert_invalid(&["starts_on"]);

    Ok(())
}

// NOTE: decision of 2026-12-19 on #181: one source per account and day; an upload leaves out the
// days Ponto reads and says so.
#[laravel::test(app = with_ponto)]
async fn an_upload_leaves_the_days_ponto_reads_alone(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("local")?;
    let (a, pen) = linked(&app, "A").await?;
    let file = camt(
        &format!("<IBAN>{}</IBAN>", iban(1)),
        0,
        "2026-10-01",
        "2026-10-02",
        &[Line(12_500, "REF-0001", "Synthetisch Lid", 2, "Contributie 2026")],
        "EUR",
    );

    let back = upload(&app, a, &pen, file).await;
    back.assert_redirect_to("/te-verwerken");
    assert!(lines(a).await?.is_empty());
    let page = as_user(app.get("/te-verwerken").with_cookies_from(&back), a, &pen).await;
    assert_eq!(
        page.assert_inertia().page().flash["pontoSkipped"],
        json!({ "lines": 1, "from": "2026-09-01" })
    );

    Ok(())
}

async fn bank_states(app: &Application, a: VerenigingId, user: &User) -> Vec<Value> {
    let page = as_user(app.get("/settings/bankrekeningen"), a, user)
        .await
        .assert_inertia();
    let accounts = page.prop("accounts").expect("accounts").as_array().expect("a list");
    accounts.iter().map(|account| account["ponto"].clone()).collect()
}

// NOTE: Ponto Connect v2 API reference, "Account", `deprecated`: Bankrekeningen shows which bank
// account Ponto reads, and one Ponto marks deprecated or stops listing after it read lines.
#[laravel::test(app = with_ponto)]
async fn bankrekeningen_shows_an_account_ponto_no_longer_reads(app: Application) -> laravel::Result<()> {
    let (a, pen) = linked(&app, "A").await?;
    let savings = number(a, "1110").await?;
    as_user(
        app.post("/settings/bankrekeningen")
            .json(json!({ "account": savings, "iban": iban(3), "own": true })),
        a,
        &pen,
    )
    .await
    .assert_redirect();
    {
        let _http = reading(vec![transaction(
            "00000000-0000-4000-8000-0000000071b1",
            "125",
            "2026-10-05T08:35:24.000Z",
        )]);
        PontoConnection::read(a, None).await?;
    }
    assert_eq!(bank_states(&app, a, &pen).await, [json!("linked"), Value::Null]);

    let mut deprecated = account(ACCOUNT, &iban(1));
    deprecated["attributes"]["deprecated"] = json!(true);
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![deprecated]);
        PontoConnection::read(a, None).await?;
    }
    assert_eq!(bank_states(&app, a, &pen).await, [json!("gone"), Value::Null]);

    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![]);
        PontoConnection::read(a, None).await?;
    }
    assert_eq!(bank_states(&app, a, &pen).await, [json!("gone"), Value::Null]);

    Ok(())
}

const CORRECTED: &str = "00000000-0000-4000-8000-0000000071c1";

/// The transaction `CORRECTED` as the bank first gave it, and as it corrected it: another day,
/// amount, counterparty and text.
pub(crate) fn corrected(first: bool) -> Value {
    if first {
        return transaction(CORRECTED, "125", "2026-10-05T08:35:24.000Z");
    }
    let mut changed = transaction(CORRECTED, "126.5", "2026-10-06T08:35:24.000Z");
    changed["attributes"]["counterpartName"] = json!("Synthetisch Lid Twee");
    changed["attributes"]["remittanceInformation"] = json!("Contributie 2026 gecorrigeerd");
    changed
}

pub(crate) async fn read_with(vereniging: VerenigingId, transactions: Vec<Value>) -> laravel::Result<()> {
    let _http = reading(transactions);
    PontoConnection::read(vereniging, None).await
}

// NOTE: Ponto Connect v2 API reference, "List Transactions": a transaction keeps its id and shows
// its values as last synchronized (`updatedAt`); a waiting line takes the bank's correction.
#[laravel::test(app = with_ponto)]
async fn a_waiting_line_takes_the_banks_correction_once(app: Application) -> laravel::Result<()> {
    let (a, _pen) = linked(&app, "A").await?;
    read_with(a, vec![corrected(true)]).await?;

    read_with(a, vec![corrected(false)]).await?;
    read_with(a, vec![corrected(false)]).await?;

    let stored = lines(a).await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].booked_on.to_string(), "2026-10-06");
    assert_eq!(stored[0].cents.get(), 12_650);
    let details = a.scope(async || stored[0].decrypt_details().await).await?;
    assert_eq!(details.counterparty.as_deref(), Some("Synthetisch Lid Twee"));
    assert!(details.description.contains("gecorrigeerd"));
    assert!(stored[0].bank_changes.is_none());
    assert_eq!(actions(a, AuditAction::BankLineCorrectedByBank).await?, 1);

    Ok(())
}

// NOTE: BW 2:10 lid 1: a booked line stays as it was booked; decision on #181: the bank's change
// shows on Te verwerken with the old and the new values until the penningmeester saw it.
#[laravel::test(app = with_ponto)]
async fn a_booked_line_keeps_its_values_and_shows_what_the_bank_changed(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    register(&app, a, &cast.pen, 1).await.assert_redirect();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, a, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    read_with(a, vec![corrected(true)]).await?;
    let line = lines(a).await?[0].id;
    let contributie = number(a, "8000").await?;
    as_user(
        app.post(format!("/te-verwerken/{line}/boeking"))
            .json(json!({ "account": contributie, "description": "Contributie lid" })),
        a,
        &cast.pen,
    )
    .await
    .assert_redirect();

    read_with(a, vec![corrected(false)]).await?;
    read_with(a, vec![corrected(false)]).await?;

    let stored = lines(a).await?;
    assert_eq!(
        (stored[0].booked_on.to_string(), stored[0].cents.get()),
        ("2026-10-05".to_owned(), 12_500)
    );
    let sealed = stored[0].bank_changes.as_deref().expect("the bank's values");
    assert!(
        !sealed.windows(b"Twee".len()).any(|window| window == b"Twee"),
        "the bank's values are stored encrypted"
    );
    let bank = a
        .scope(async || stored[0].bank_values().await)
        .await?
        .expect("the bank's values");
    assert_eq!(
        (bank.booked_on.to_string(), bank.cents.get()),
        ("2026-10-06".to_owned(), 12_650)
    );
    assert_eq!(actions(a, AuditAction::BankLineChangedByBank).await?, 1);
    assert_eq!(actions(a, AuditAction::BankLineCorrectedByBank).await?, 0);

    let page = as_user(app.get("/te-verwerken"), a, &cast.pen).await;
    let inertia = page.assert_inertia();
    let changed = inertia.prop("changedByBank").expect("the changed lines");
    assert_eq!(changed[0]["id"], json!(line));
    let changes = &changed[0]["changes"];
    assert_eq!(
        changes
            .as_array()
            .expect("the changes")
            .iter()
            .map(|change| change["part"].clone())
            .collect::<Vec<_>>(),
        [
            json!("date"),
            json!("amount"),
            json!("counterparty"),
            json!("description")
        ]
    );
    assert_eq!(
        (&changes[0]["old"], &changes[0]["new"]),
        (&json!("2026-10-05"), &json!("2026-10-06"))
    );
    assert_eq!(
        (&changes[1]["old"], &changes[1]["new"]),
        (&json!(12_500), &json!(12_650))
    );
    assert_eq!(changes[2]["old"], json!(format!("Synthetisch Lid · {}", iban(2))));
    assert_eq!(changes[2]["new"], json!(format!("Synthetisch Lid Twee · {}", iban(2))));
    assert!(
        changes[3]["new"]
            .as_str()
            .is_some_and(|text| text.contains("gecorrigeerd"))
    );
    assert_eq!(changed[0]["entry"], json!(stored[0].journal_entry_id));
    // The roles that read the bank lines see the values; a member and another vereniging do not.
    for reader in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        let page = as_user(app.get("/te-verwerken"), a, reader).await;
        assert_eq!(page.assert_inertia().prop("changedByBank"), Some(changed));
    }
    as_user(app.get("/te-verwerken"), a, &cast.lid).await.assert_forbidden();
    let other = as_user(app.get("/te-verwerken"), b, &pen_b).await;
    assert_eq!(other.assert_inertia().prop("changedByBank"), Some(&json!([])));

    let seen = format!("/te-verwerken/{line}/bankwijziging");
    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(&seen), a, actor).await.assert_forbidden();
    }
    as_user(app.post(&seen), b, &pen_b).await.assert_not_found();
    as_user(app.post(&seen), a, &cast.pen).await.assert_redirect();
    as_user(app.post(&seen), a, &cast.pen).await.assert_not_found();
    assert_eq!(actions(a, AuditAction::BankLineBankChangesSeen).await?, 1);

    // Seen stays seen while the bank keeps the same values, and keeps them.
    read_with(a, vec![corrected(false)]).await?;
    let page = as_user(app.get("/te-verwerken"), a, &cast.pen).await;
    assert_eq!(page.assert_inertia().prop("changedByBank"), Some(&json!([])));
    let kept = lines(a).await?;
    assert!(a.scope(async || kept[0].bank_values().await).await?.is_some());

    // Another change by the bank replaces the values and shows again.
    let mut again = corrected(false);
    again["attributes"]["amount"] = json!(127);
    read_with(a, vec![again]).await?;
    let page = as_user(app.get("/te-verwerken"), a, &cast.pen).await;
    let inertia = page.assert_inertia();
    let changed = inertia.prop("changedByBank").expect("the changed lines");
    assert_eq!(changed[0]["changes"][1]["new"], json!(12_700));
    assert_eq!(actions(a, AuditAction::BankLineChangedByBank).await?, 2);

    Ok(())
}

// NOTE: reliability.md, "Observability", and Ponto Connect v2 API reference, "Request ID": a
// refused call reaches the log with Ponto's request id, the status and the code only, and Sentry
// with the failure's type and status.
#[laravel::test(app = with_ponto)]
async fn a_refused_ponto_call_reaches_the_log_and_sentry_without_ledger_or_personal_data(
    app: Application,
) -> laravel::Result<()> {
    let (a, _pen) = linked(&app, "A").await?;
    let refused = client::response()
        .status(403)
        .header("ibanity-request-id", "00000000-0000-4000-8000-0000000e4401")
        .json(json!({ "errors": [{
            "code": "accountAccessForbidden",
            "detail": format!("Account {ACCOUNT} with IBAN {} is not accessible", iban(1)),
            "meta": { "resourceId": ACCOUNT },
        }] }));
    let _http = ponto_after(
        client::fake().with(&format!("{API}/accounts*"), refused),
        tokens(SCOPES),
        ORGANIZATION,
        vec![],
    );

    let (log, read) = crate::log::capture(PontoConnection::read(a, None)).await;
    let error = read.expect_err("Ponto refused the read");
    let events = sentry::test::with_captured_events(|| laravel::report(error));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].exception[0].value.as_deref(), Some("502 Bad Gateway"));
    let event = serde_json::to_string(&events[0]).expect("an event serialises");
    // The messages name each value by its place only, so a failure never prints the IBAN.
    let iban = iban(1);
    let kept_out = [
        ACCOUNT,
        &iban,
        REFRESH,
        "SyntheticPontoAccessToken01",
        "is not accessible",
        "resourceId",
    ];
    for (at, value) in kept_out.iter().enumerate() {
        assert!(!event.contains(value), "the event holds kept-out value {at}");
        assert!(!log.contains(value), "the log holds kept-out value {at}");
    }
    for kept in ["00000000-0000-4000-8000-0000000e4401", "403", "accountAccessForbidden"] {
        assert!(log.contains(kept), "the log lacks {kept}: {log}");
    }

    Ok(())
}

// NOTE: Ponto Connect v2 API reference, "Transaction" and "Account": an amount is read exactly from
// the JSON text, Te verwerken sets the books against Ponto's `currentBalance` with its date, and
// services, "Remark about pending transactions": pending transactions are never read.
#[laravel::test(app = with_ponto)]
async fn a_read_takes_amounts_exactly_and_shows_pontos_balance(app: Application) -> laravel::Result<()> {
    let (a, pen) = linked(&app, "A").await?;
    let mut synchronized = account(ACCOUNT, &iban(1));
    synchronized["meta"]["synchronizedAt"] = json!("2026-10-06T09:00:00.000Z");
    let page = json!({ "data": [transaction(
        "00000000-0000-4000-8000-0000000071c1",
        "-465.33",
        "2026-10-05T08:35:24.000Z",
    )], "links": {}, "meta": { "paging": { "limit": 100 } } });
    let http = ponto_after(
        client::fake().with(&format!("{API}/accounts/*/transactions*"), page),
        tokens(SCOPES),
        ORGANIZATION,
        vec![synchronized],
    );
    PontoConnection::read(a, None).await?;

    let stored: Vec<i64> = lines(a).await?.iter().map(|line| line.cents.get()).collect();
    assert_eq!(stored, [-46_533]);
    http.assert_not_sent(|request: &Request| request.url().contains("pending"));
    let page = as_user(app.get("/te-verwerken"), a, &pen).await;
    let inertia = page.assert_inertia();
    let figures = &inertia.prop("accounts").expect("accounts")[0]["figures"];
    assert_eq!(figures["bank"], -46_533);
    assert_eq!(figures["ponto"], true);
    assert_eq!(figures["statement"], "2026-10-06");

    Ok(())
}

/// A transaction of `amount` dollars with the counterparty Synthetic Vendor.
pub(crate) fn dollars(id: &str, amount: &str) -> Value {
    let mut line = transaction(id, amount, "2026-10-05T08:35:24.000Z");
    line["attributes"]["currency"] = json!("USD");
    line["attributes"]["counterpartName"] = json!("Synthetic Vendor");
    line["attributes"]["counterpartReference"] = json!("SYNTH-4421");
    line["attributes"]["remittanceInformation"] = json!("Invoice 77");
    line
}

/// The waiting lines in another currency on Te verwerken, as `user` sees them.
async fn foreign_lines(app: &Application, vereniging: VerenigingId, user: &User) -> Vec<Value> {
    let page = as_user(app.get("/te-verwerken"), vereniging, user)
        .await
        .assert_inertia();
    page.prop("foreignLines")
        .and_then(Value::as_array)
        .cloned()
        .expect("foreignLines")
}

// NOTE: reliability.md, "Currency is EUR" and decision of 2026-12-20 on #1124: a line in another
// currency is never turned into euros; it waits apart, and the read of its account goes on.
#[laravel::test(app = with_ponto)]
async fn a_line_in_another_currency_waits_and_the_read_goes_on(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    register(&app, a, &cast.pen, 1).await.assert_redirect();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, a, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    let _http = reading(vec![
        transaction("00000000-0000-4000-8000-0000000071d2", "10", "2026-10-04T08:35:24.000Z"),
        dollars("00000000-0000-4000-8000-0000000071d1", "-12.50"),
        dollars("00000000-0000-4000-8000-0000000071d3", "0.00"),
        transaction("00000000-0000-4000-8000-0000000071d4", "20", "2026-10-06T08:35:24.000Z"),
    ]);

    PontoConnection::read(a, None).await?;
    PontoConnection::read(a, None).await?;

    let euro: Vec<i64> = lines(a).await?.iter().map(|line| line.cents.get()).collect();
    assert_eq!(
        euro,
        [1_000, 2_000],
        "every euro line is read, the dollars are not among them"
    );
    let outcome = connection(a).await?.expect("a connection").read_outcome;
    assert_eq!(outcome, Some(ReadOutcome::Read));
    assert_eq!(
        actions(a, AuditAction::BankForeignLineRead).await?,
        1,
        "read twice, stored once"
    );
    let stored = a
        .scope(async || {
            db::query!("SELECT details, currency, amount FROM bank_foreign_lines")
                .select_as::<(Vec<u8>, String, String)>()
                .await
        })
        .await?;
    assert_eq!(stored.len(), 1, "a zero amount moves no money");
    assert_eq!((stored[0].1.as_str(), stored[0].2.as_str()), ("USD", "-12.5"));
    let plaintext = String::from_utf8_lossy(&stored[0].0);
    assert!(!plaintext.contains("Synthetic Vendor") && !plaintext.contains("Invoice 77"));

    for user in [&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        let waiting = foreign_lines(&app, a, user).await;
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0]["date"], "2026-10-05");
        assert_eq!(waiting[0]["currency"], "USD");
        assert_eq!(waiting[0]["amount"], "-12.5");
        assert_eq!(waiting[0]["counterparty"], "Synthetic Vendor");
        assert_eq!(waiting[0]["iban"], "SYNTH-4421");
        assert!(
            waiting[0]["description"]
                .as_str()
                .is_some_and(|text| text.contains("Invoice 77"))
        );
    }
    as_user(app.get("/te-verwerken"), a, &cast.lid).await.assert_forbidden();
    assert!(
        foreign_lines(&app, b, &pen_b).await.is_empty(),
        "another vereniging sees nothing"
    );

    // Nothing stopped, so no page shows a stop and Koppelingen asks for nothing.
    for path in ["/te-verwerken", "/settings/bankrekeningen"] {
        let page = as_user(app.get(path), a, &cast.pen).await.assert_inertia();
        let banner = page.prop("pontoConsent").cloned().unwrap_or(Value::Null);
        assert!(banner.is_null() || banner["stopped"].is_null(), "{path}");
    }
    let page = as_user(app.get(SETTINGS), a, &cast.pen).await.assert_inertia();
    assert!(page.prop("details").expect("details")["consent"]["stopped"].is_null());
    assert_ne!(page.prop("integration").expect("integration")["status"], "attention");

    Ok(())
}

// NOTE: RFC 8259 section 6 and ISO 4217: an amount in another currency is kept exactly as Ponto
// wrote it, never rounded; an exponent, too many decimals or a currency code that is not ISO is
// refused.
#[test]
fn an_amount_in_another_currency_is_read_exactly_or_refused() {
    // The amount goes in as JSON text, as Ponto writes it; a `Value` would rewrite `1e3`.
    let read = |amount: &str, currency: &str| {
        let mut line = dollars("00000000-0000-4000-8000-0000000071f1", "0");
        line["attributes"]["amount"] = json!("AMOUNT");
        line["attributes"]["currency"] = json!(currency);
        let text = line.to_string().replace("\"AMOUNT\"", amount);
        serde_json::from_str::<Transaction>(&text)
            .expect("a transaction")
            .to_line()
    };
    let amount = |amount: &str| match read(amount, "USD") {
        Ok(Some(PontoLine::Foreign(line))) => Some(line.amount),
        _ => None,
    };
    assert_eq!(amount("-465.33").as_deref(), Some("-465.33"));
    assert_eq!(amount("1500").as_deref(), Some("1500"));
    assert_eq!(amount("0.123456789").as_deref(), Some("0.123456789"));
    assert!(matches!(read("0", "USD"), Ok(None)));
    for refused in ["1e3", "0.1234567891", "1234567890123456789"] {
        assert!(
            matches!(read(refused, "USD"), Err(PontoError::Unreadable("amount"))),
            "{refused}"
        );
    }
    assert!(matches!(read("12.5", "usd"), Err(PontoError::Unreadable("currency"))));
}

// NOTE: decision of 2026-12-20 on #1124: the penningmeester books a line in another currency as a
// memoriaal at the euro amount they enter; the line is booked once and only in its vereniging.
#[laravel::test(app = with_ponto)]
async fn a_line_in_another_currency_is_booked_at_the_euro_amount_entered(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    register(&app, a, &cast.pen, 1).await.assert_redirect();
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, a, &cast.pen).await;
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    {
        let _http = reading(vec![dollars("00000000-0000-4000-8000-0000000071e1", "-12.50")]);
        PontoConnection::read(a, None).await?;
    }
    let line = foreign_lines(&app, a, &cast.pen).await[0]["id"]
        .as_i64()
        .expect("an id");
    let costs = number(a, "4300").await?;
    let bank = number(a, "1100").await?;
    let book = || {
        app.post(format!("/te-verwerken/valuta/{line}/boeking")).json(json!({
            "account": costs,
            "description": "Invoice 77",
            "cents": 1_137,
        }))
    };

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(book(), a, user).await.assert_forbidden();
    }
    as_user(book(), b, &pen_b).await.assert_not_found();
    as_user(
        app.post(format!("/te-verwerken/valuta/{line}/boeking"))
            .json(json!({ "account": costs, "description": "Invoice 77", "cents": 0 })),
        a,
        &cast.pen,
    )
    .await
    .assert_invalid(&["cents"]);
    assert_eq!(foreign_lines(&app, a, &cast.pen).await.len(), 1);

    as_user(book(), a, &cast.pen).await.assert_redirect();
    a.scope(async || {
        check_now().await?;
        let entry = ForeignLine::query()
            .first_or_fail()
            .await?
            .journal_entry_id
            .expect("the line has its entry");
        let posted = JournalEntry::find_or_fail(entry).await?;
        assert_eq!(posted.booked_on.to_string(), "2026-10-05");
        let booked: Vec<(AccountId, i64)> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(posted.id))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| (line.account_id, line.amount.get()))
            .collect();
        // Money out is a credit on the bank's ledger account.
        assert_eq!(booked, [(costs, 1_137), (bank, -1_137)]);
        Ok(())
    })
    .await?;
    assert_eq!(actions(a, AuditAction::BankForeignLineProcessed).await?, 1);
    assert!(foreign_lines(&app, a, &cast.pen).await.is_empty());
    as_user(book(), a, &cast.pen)
        .await
        .assert_invalid_messages(&[("account", "bankLineProcessed")]);

    Ok(())
}

// NOTE: Ponto Connect v2 services, "Token Basics": a refresh token works once. Two reads of one
// vereniging at once take the row lock in turn, so the second refreshes with the token the first
// received, and a second queued read of the same vereniging is dropped.
#[laravel::test(app = with_ponto)]
async fn two_reads_at_once_never_spend_one_refresh_token_twice(app: Application) -> laravel::Result<()> {
    {
        let queue = queue::fake();
        let (a, _pen) = linked(&app, "A").await?;
        for _ in 0..2 {
            PontoRead {
                vereniging: a,
                customer_ip: None,
            }
            .dispatch()
            .await?;
        }
        assert_eq!(queue.pushed::<PontoRead>().len(), 1);
    }

    let settings = crate::ponto::ponto_settings();
    let envs: Vec<(&str, &str)> = settings.iter().map(|(name, value)| (*name, value.as_str())).collect();
    with_own_database(&app, "two_ponto_reads_at_once", 4, &envs, async |own| {
        // An id no other test uses, as the vereniging gets its own key in the shared OpenBao.
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        own.command_args(["vereniging:create", "Twee", "Pen", "twee@example.test", "2026-09-01"])
            .await
            .assert_successful();
        let a = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a vereniging");
        let pen = a
            .scope(async || {
                let pen = User::query().first_or_fail().await?;
                accepted(pen.id).await?;
                Ok::<_, laravel::Error>(pen)
            })
            .await?;
        let granted: app::ponto::Tokens = serde_json::from_value(tokens(SCOPES))?;
        let organization: app::ponto::UserInfo = serde_json::from_value(
            json!({ "sub": ORGANIZATION, "name": "Synthetische Studievereniging", "onboardingComplete": true }),
        )?;
        let ponto = laravel::resolve::<app::ponto::PontoClient>().await?;
        a.scope(async || PontoConnection::connect(&pen, &ponto, &granted, &organization, &[], "test").await)
            .await?;
        let issued = |n: u32| {
            let mut answer = tokens(SCOPES);
            answer["refresh_token"] = json!(format!("SyntheticPontoRefreshToken0{n}.signature"));
            answer
        };
        let http = ponto_after(
            client::fake(),
            client::sequence().push(issued(2)).push(issued(3)),
            ORGANIZATION,
            vec![],
        );

        let (first, second) = tokio::join!(PontoConnection::read(a, None), PontoConnection::read(a, None));
        first?;
        second?;

        let spent: Vec<String> = http
            .sent()
            .iter()
            .filter(|request| request.url().ends_with("/oauth2/token"))
            .map(|request| request.data()["refresh_token"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(
            spent,
            [REFRESH.to_owned(), "SyntheticPontoRefreshToken02.signature".to_owned()]
        );

        Ok(())
    })
    .await
}
