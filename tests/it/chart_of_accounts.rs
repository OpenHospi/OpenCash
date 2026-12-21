// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{Account, AccountId, Grant, JournalEntry, Role, User, Vereniging, VerenigingId};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::documents::session;
use super::journal::{ON, SOURCE, zaalhuur};
use super::verenigingen::{give_role, member, vereniging};

const PAGE: &str = "/settings/rekeningschema";

async fn account(number: &str) -> laravel::Result<Account> {
    Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await
}

async fn add(app: &Application, vereniging: VerenigingId, user: &User, body: Value) -> TestResponse {
    app.post("/accounts")
        .acting_as(user)
        .with_session(session(vereniging))
        .json(body)
        .await
}

async fn change(app: &Application, vereniging: VerenigingId, user: &User, id: AccountId, body: Value) -> TestResponse {
    app.patch(format!("/accounts/{id}"))
        .acting_as(user)
        .with_session(session(vereniging))
        .json(body)
        .await
}

async fn lengthen(app: &Application, vereniging: VerenigingId, user: &User, length: i16) -> TestResponse {
    app.put("/settings/rekeningschema/nummerlengte")
        .acting_as(user)
        .with_session(session(vereniging))
        .json(json!({ "length": length }))
        .await
}

#[laravel::test]
async fn the_chart_lists_disabled_accounts_and_loads_the_rgs_codes_on_request(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    let page = app
        .get(PAGE)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia();
    page.component("Settings/Rekeningschema")
        .equals("numberLength", 4)
        .equals("canEdit", true)
        .missing("rgsCodes");
    let page = page.satisfies("accounts", |accounts: Vec<Value>| {
        accounts
            .iter()
            .any(|row| row["number"] == "1120" && row["enabled"] == false && row["fitsSide"] == true)
    });
    page.satisfies("accounts", |accounts: Vec<Value>| {
        accounts
            .iter()
            .any(|row| row["rgs"] == "WBedHuiBeh" && row["rgsDescription"] == "Betaalde huur")
    });
    // Each bookable code once, with its description, under its parent.
    page.reload_only(&["rgsCodes"])
        .await
        .satisfies("rgsCodes", |groups: Vec<Value>| {
            let codes: usize = groups
                .iter()
                .map(|group| group["codes"].as_array().map_or(0, Vec::len))
                .sum();
            let huisvesting = groups.iter().find(|group| group["code"] == "WBedHui");
            codes == 4792
                && huisvesting.is_some_and(|group| {
                    group["description"] == "Huisvestingskosten"
                        && group["codes"].as_array().is_some_and(|codes| {
                            codes.contains(&json!({ "code": "WBedHuiBeh", "description": "Betaalde huur" }))
                        })
                })
        });

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.8: the penningmeester adds an account under an RGS code, and a first
// digit off the side of the code warns, never refuses.
#[laravel::test]
async fn the_penningmeester_adds_an_account_and_each_refusal_lands_on_its_field(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let new = |number: &str, code: &str| json!({ "number": number, "name": "Eigen rekening", "rgs_code": code });

    add(&app, a, &pen, new("4060", "WBedHuiOhvOhv")).await.assert_redirect();
    let added = a.scope(async || account("4060").await).await?;
    let names = a.scope(async || added.names().await).await?;
    assert_eq!(names, ("Eigen rekening".to_owned(), "Eigen rekening".to_owned()));
    assert!(added.enabled);

    for (body, field) in [
        (new("8000", "WBedHuiOhvOhv"), "number"),
        (new("40a0", "WBedHuiOhvOhv"), "number"),
        (new("40600", "WBedHuiOhvOhv"), "number"),
        (new("4070", "WBedHuiOhv"), "rgs_code"),
        (new("1990", "WBedAlkOal"), "number"),
    ] {
        add(&app, a, &pen, body).await.assert_invalid(&[field]);
    }
    let mut confirmed = new("1990", "WBedAlkOal");
    confirmed["confirm_side"] = json!(true);
    add(&app, a, &pen, confirmed).await.assert_redirect();
    assert_eq!(a.scope(async || Account::query().count().await).await?, 88);

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_renames_translates_renumbers_and_enables(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let deposito = a.scope(async || account("1120").await).await?.id;

    change(
        &app,
        a,
        &pen,
        deposito,
        json!({ "number": "1130", "name": "Spaarrekening", "name_en": "Savings account", "enabled": true }),
    )
    .await
    .assert_redirect();
    let stored = a.scope(async || Account::find_or_fail(deposito).await).await?;
    let names = a.scope(async || stored.names().await).await?;
    assert_eq!(stored.number, "1130");
    assert!(stored.enabled);
    assert_eq!(names, ("Spaarrekening".to_owned(), "Savings account".to_owned()));

    change(&app, a, &pen, deposito, json!({ "number": "1000" }))
        .await
        .assert_invalid(&["number"]);
    change(&app, a, &pen, deposito, json!({ "rgs_code": "WBedAlkOal" }))
        .await
        .assert_invalid(&["number"]);
    change(&app, a, &pen, deposito, json!({ "name": "" }))
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: an account with postings keeps its side and is
// disabled only without a balance in an open boekjaar; the database refuses, the field shows it.
#[laravel::test]
async fn the_refusals_of_an_account_with_postings_show_on_their_field(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;
    let zaalhuur = a.scope(async || account("4000").await).await?.id;

    change(&app, a, &pen, zaalhuur, json!({ "enabled": false }))
        .await
        .assert_invalid(&["enabled"]);
    change(
        &app,
        a,
        &pen,
        zaalhuur,
        json!({ "rgs_code": "BLimKasKas", "confirm_side": true }),
    )
    .await
    .assert_invalid(&["rgs_code"]);
    let kept = a.scope(async || Account::find_or_fail(zaalhuur).await).await?;
    assert!(kept.enabled);
    assert!(kept.rgs_code.starts_with('W'));

    Ok(())
}

#[laravel::test]
async fn a_longer_number_length_renumbers_and_a_shorter_one_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    lengthen(&app, a, &pen, 5).await.assert_redirect();
    for length in [4, 3, 7] {
        lengthen(&app, a, &pen, length).await.assert_invalid(&["length"]);
    }
    assert_eq!(a.scope(async || account("10000").await).await?.number, "10000");
    let length = a
        .scope(async || Vereniging::find_or_fail(a).await)
        .await?
        .account_number_length;
    assert_eq!(length, 5);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_edits_the_chart_and_the_readers_see_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (readers, others) = a
        .scope(async || {
            let booking = member("booking").await?;
            give_role(&pen, booking.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, booking.id, true).await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            Ok((vec![booking, aspirant], vec![kas, member("lid").await?]))
        })
        .await?;
    let kas = a.scope(async || account("1000").await).await?.id;

    for reader in &readers {
        app.get(PAGE)
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .equals("canEdit", false);
    }
    for user in &others {
        app.get(PAGE)
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    for user in readers.iter().chain(&others) {
        add(
            &app,
            a,
            user,
            json!({ "number": "1010", "name": "Barkas", "rgs_code": "BLimKasKas" }),
        )
        .await
        .assert_forbidden();
        change(&app, a, user, kas, json!({ "name": "Changed" }))
            .await
            .assert_forbidden();
        lengthen(&app, a, user, 5).await.assert_forbidden();
    }
    let stored = a.scope(async || Account::find_or_fail(kas).await).await?;
    assert_eq!(a.scope(async || stored.names().await).await?.0, "Kas");
    assert_eq!(a.scope(async || Account::query().count().await).await?, 86);

    Ok(())
}

#[laravel::test]
async fn a_vereniging_changes_nothing_of_another_chart(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let kas_a = a.scope(async || account("1000").await).await?.id;

    change(&app, b, &pen_b, kas_a, json!({ "name": "Changed", "enabled": false }))
        .await
        .assert_not_found();
    add(
        &app,
        b,
        &pen_b,
        json!({ "number": "4060", "name": "Eigen rekening", "rgs_code": "WBedHuiOhvOhv" }),
    )
    .await
    .assert_redirect();
    lengthen(&app, b, &pen_b, 6).await.assert_redirect();

    let kas = a.scope(async || Account::find_or_fail(kas_a).await).await?;
    assert_eq!(a.scope(async || kas.names().await).await?.0, "Kas");
    assert!(kas.enabled);
    assert_eq!(kas.number, "1000");
    let theirs = a
        .scope(async || Account::query().filter(Account::number.eq("4060")).exists().await)
        .await?;
    assert!(!theirs, "B's new account is not A's");
    let page = app
        .get(PAGE)
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia();
    page.equals("numberLength", 6);
    page.satisfies("accounts", |accounts: Vec<Value>| {
        accounts.iter().all(|row| row["id"].as_i64() != Some(i64::from(kas_a)))
    });

    Ok(())
}
