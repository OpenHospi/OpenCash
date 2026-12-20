// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mollie payments through the website profile Congressus uses (#770): with a Congressus API key
//! they settle the Congressus invoice on Debiteuren and never book on revenue; without a key the
//! profile changes nothing. Over synthetic profiles and movements, Mollie and Congressus faked.

use app::models::{Account, AccountId, AuditAction, AuditRecord, MollieConnection, User, VerenigingId};
use laravel::http::client;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::database::check_now;
use crate::mollie::{GRANTED, mollie, tokens, with_mollie};
use crate::mollie_day::{TE_VERWERKEN, account, booked, confirm, line, mollie_prop, movement, started};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const PROFILE: &str = "pfl_Synthetic01";
const PAGE: &str = "/settings/koppelingen/mollie";

/// Fakes Mollie with two website profiles and Congressus with the key check.
fn profiles() -> client::HttpFake {
    mollie(tokens(GRANTED))
        .with(
            "api.mollie.com/v2/profiles*",
            json!({
                "count": 2,
                "_embedded": { "profiles": [
                    { "resource": "profile", "id": PROFILE, "name": "Synthetische webshop" },
                    { "resource": "profile", "id": "pfl_Synthetic02", "name": "Synthetische ledenadministratie" },
                ] },
                "_links": { "next": null },
            }),
        )
        .with(
            "api.congressus.nl/v30/vat-categories*",
            json!({ "data": [], "has_next": false, "has_prev": false, "next_num": null, "prev_num": null, "page": 1, "pages": 0, "total": 0 }),
        )
}

async fn save_key(app: &Application, vereniging: VerenigingId, pen: &User) {
    let _queue = queue::fake();
    as_user(
        app.post("/integrations/congressus")
            .json(json!({ "key": "SyntheticCongressusKey01" })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");
}

async fn mark(app: &Application, vereniging: VerenigingId, actor: &User, profile: &str) -> TestResponse {
    as_user(
        app.post("/integrations/mollie/congressus")
            .json(json!({ "profile": profile })),
        vereniging,
        actor,
    )
    .await
}

async fn marked(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
    vereniging
        .scope(async || {
            Ok(MollieConnection::of(vereniging)
                .await?
                .and_then(|connection| connection.congressus_profile))
        })
        .await
}

fn setup(page: &TestResponse) -> Value {
    page.assert_inertia()
        .prop("details")
        .map(|details| details["setup"].clone())
        .unwrap_or_default()
}

// NOTE: owner decision of 2026-12-18 on #61: the penningmeester marks the Congressus profile when
// connecting; Mollie OpenAPI `list-profiles` is the check that the profile exists.
#[laravel::test(app = with_mollie)]
async fn the_penningmeester_marks_a_listed_profile_and_clears_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let _http = profiles();

    let page = setup(&as_user(app.get(PAGE), a, &pen).await);
    assert_eq!(
        page.get("profiles"),
        None,
        "without a Congressus key no profile is asked"
    );

    save_key(&app, a, &pen).await;
    let page = setup(&as_user(app.get(PAGE), a, &pen).await);
    assert_eq!(page["profiles"][0]["id"], json!(PROFILE));
    assert_eq!(page["profiles"][1]["name"], json!("Synthetische ledenadministratie"));

    mark(&app, a, &pen, "pfl_Unknown")
        .await
        .assert_invalid_messages(&[("profile", "mollieProfile")]);
    assert_eq!(marked(a).await?, None);

    mark(&app, a, &pen, PROFILE).await.assert_redirect_to(PAGE);
    assert_eq!(marked(a).await?.as_deref(), Some(PROFILE));
    mark(&app, a, &pen, "").await.assert_redirect_to(PAGE);
    assert_eq!(marked(a).await?, None);
    let chosen = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::MollieCongressusProfileChosen))
                .count()
                .await
        })
        .await?;
    assert_eq!(chosen, 2);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_of_the_own_vereniging_marks_the_profile(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    started(&app, cast.id, &cast.pen).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let _http = profiles();

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        mark(&app, cast.id, actor, PROFILE).await.assert_forbidden();
    }
    // B has no Mollie connection; A's connection is out of its reach.
    mark(&app, b, &pen_b, PROFILE).await.assert_not_found();
    assert_eq!(marked(cast.id).await?, None);

    Ok(())
}

// NOTE: owner decision of 2026-12-18 on #61: with a Congressus key a payment Congressus created
// books Mollie-saldo aan Debiteuren; its revenue comes from the Congressus invoice (#58).
#[laravel::test(app = with_mollie)]
async fn a_congressus_payment_books_on_debiteuren_and_never_on_revenue(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let _http = profiles();
    save_key(&app, a, &pen).await;
    mark(&app, a, &pen, PROFILE).await.assert_redirect_to(PAGE);
    let debiteuren = account(a, "1200").await?;
    let leden = account(a, "1210").await?;
    let contributie = account(a, "8000").await?;
    let first = movement(a, "payment", "tr_Synthetic01", 1_500, date(2026, 9, 15), None).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["coding"]["account"], json!(debiteuren));
    assert_eq!(page[0]["rows"][0]["origin"], json!("congressus"));
    assert_eq!(page[0]["rows"][0]["fixed"], json!(true));

    // NOTE: owner decision of 2026-12-20 on #1171: Debiteuren leden is no choice for it either.
    for row in [
        json!({ "transaction": first, "account": contributie }),
        json!({ "transaction": first, "account": leden }),
        json!({ "transaction": first, "account": debiteuren, "btw": "hoog" }),
    ] {
        confirm(&app, a, &pen, "2026-09-15", json!([row]))
            .await
            .assert_invalid_messages(&[("rows.0.account", "mollieCongressusDebiteuren")]);
    }
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": first, "account": debiteuren }]),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, first).await?,
        [line("1200", -1_500, None), line("2010", 1_500, None)]
    );

    let second = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 16), None).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-16",
        json!([{ "transaction": second, "account": debiteuren }]),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, second).await?,
        [line("1200", -2_000, None), line("2010", 2_000, None)]
    );

    // A refund follows the payment it reverses onto Debiteuren.
    movement(a, "refund", "tr_Synthetic02", -500, date(2026, 9, 17), None).await?;
    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["coding"]["account"], json!(debiteuren));
    assert_eq!(page[0]["rows"][0]["fixed"], json!(true));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn without_a_congressus_key_the_profile_changes_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let _http = profiles();
    save_key(&app, a, &pen).await;
    mark(&app, a, &pen, PROFILE).await.assert_redirect_to(PAGE);
    as_user(app.delete("/integrations/congressus"), a, &pen)
        .await
        .assert_redirect_to("/settings/koppelingen/congressus");
    let contributie = account(a, "8000").await?;
    let id = movement(a, "payment", "tr_Synthetic01", 1_500, date(2026, 9, 15), None).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["coding"], Value::Null);
    assert_eq!(page[0]["rows"][0]["origin"], Value::Null);
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": id, "account": contributie }]),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, id).await?,
        [line("2010", 1_500, None), line("8000", -1_500, None)]
    );

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_payment_through_another_profile_books_as_before(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let _http = profiles();
    save_key(&app, a, &pen).await;
    mark(&app, a, &pen, "pfl_Synthetic02").await.assert_redirect_to(PAGE);
    let contributie = account(a, "8000").await?;
    let id = movement(a, "payment", "tr_Synthetic01", 1_500, date(2026, 9, 15), None).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["origin"], Value::Null);
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": id, "account": contributie }]),
    )
    .await
    .assert_redirect();

    Ok(())
}

/// Turns `account` of `vereniging` on or off on the chart of accounts.
async fn switch(
    app: &Application,
    vereniging: VerenigingId,
    pen: &User,
    account: AccountId,
    enabled: bool,
) -> TestResponse {
    as_user(
        app.patch(format!("/accounts/{account}"))
            .json(json!({ "enabled": enabled })),
        vereniging,
        pen,
    )
    .await
}

async fn enabled(vereniging: VerenigingId, account: AccountId) -> laravel::Result<bool> {
    vereniging
        .scope(async || {
            Ok(Account::query()
                .filter(Account::id.eq(account))
                .first_or_fail()
                .await?
                .enabled)
        })
        .await
}

// NOTE: owner decision of 2026-12-20 on #1171: a payment through the marked Congressus profile
// books on Debiteuren only, so Debiteuren stays on while the profile is marked (#1221).
#[laravel::test(app = with_mollie)]
async fn debiteuren_stays_on_while_the_congressus_profile_is_marked(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    started(&app, a, &pen).await?;
    started(&app, b, &pen_b).await?;
    let _http = profiles();
    mark(&app, a, &pen, PROFILE).await.assert_redirect_to(PAGE);
    let (debiteuren_a, debiteuren_b) = (account(a, "1200").await?, account(b, "1200").await?);

    switch(&app, a, &pen, debiteuren_a, false)
        .await
        .assert_invalid_messages(&[("enabled", "accountCongressusDebiteuren")]);
    assert!(enabled(a, debiteuren_a).await?);

    // B has no profile marked, so its Debiteuren turns off; marking one turns it back on.
    switch(&app, b, &pen_b, debiteuren_b, false).await.assert_redirect();
    assert!(!enabled(b, debiteuren_b).await?);
    assert!(enabled(a, debiteuren_a).await?, "A's Debiteuren is out of B's reach");
    mark(&app, b, &pen_b, PROFILE).await.assert_redirect_to(PAGE);
    assert!(enabled(b, debiteuren_b).await?);
    let audited = b
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AccountChanged))
                .count()
                .await
        })
        .await?;
    assert_eq!(audited, 2, "turning it off and turning it back on");

    // Clearing the profile lets Debiteuren go off again.
    mark(&app, a, &pen, "").await.assert_redirect_to(PAGE);
    switch(&app, a, &pen, debiteuren_a, false).await.assert_redirect();
    assert!(!enabled(a, debiteuren_a).await?);

    Ok(())
}
