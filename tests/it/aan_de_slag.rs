// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The "Aan de slag" list of the penningmeester after approval (#585): each item done from its
//! own data, skipping and showing again, and who sees it.

use app::http::middleware::SignedIn;
use app::models::{Grant, JournalEntry, User, VerenigingId};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::register_and_import;
use crate::beginbalans::opening;
use crate::issuer_sign_in::{Idp, connect, discovery};
use crate::journal::SOURCE;
use crate::mollie::{GRANTED, connect as connect_mollie, mollie, tokens, with_mollie};
use crate::verenigingen::{give_role, member, vereniging};
use crate::xaf_import::switched;

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn home(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.get("/home").acting_as(user).with_session(session(vereniging)).await
}

/// The items of the list on the overview, as `[item, done, skipped]`, or `None` without a list.
async fn items(app: &Application, vereniging: VerenigingId, user: &User) -> Option<Vec<(String, bool, bool)>> {
    let response = home(app, vereniging, user).await;
    let page = response.assert_ok().assert_inertia();
    let list = page.prop("aanDeSlag")?.clone();
    if list.is_null() {
        return None;
    }
    Some(
        list["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| {
                (
                    item["item"].as_str().expect("an item").to_owned(),
                    item["done"] == true,
                    item["skipped"] == true,
                )
            })
            .collect(),
    )
}

fn state(items: &[(String, bool, bool)], item: &str) -> (bool, bool) {
    let (_, done, skipped) = items.iter().find(|(name, ..)| name == item).expect("the item");
    (*done, *skipped)
}

#[laravel::test]
async fn a_new_vereniging_shows_every_item_open(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let list = items(&app, a, &pen).await.expect("the list");
    let names: Vec<&str> = list.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(
        names,
        ["overstap", "beginbalans", "congressus", "mollie", "bank", "bestuur"]
    );
    assert!(list.iter().all(|(_, done, skipped)| !done && !skipped));
    home(&app, a, &pen)
        .await
        .assert_inertia()
        .equals("aanDeSlag.canSkip", true);

    Ok(())
}

// NOTE: #585: an item is done from the data it describes, never from a flag the user sets.
#[laravel::test]
async fn a_posted_beginbalans_ticks_its_item(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await)
        .await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "beginbalans"), (true, false));
    assert_eq!(state(&list, "bank"), (false, false));

    Ok(())
}

#[laravel::test]
async fn a_congressus_issuer_ticks_its_item(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let idp = Idp::new();
    let _fake = idp.fake(discovery());
    connect(&app, a, &pen).await;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "congressus"), (true, false));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_mollie_connection_ticks_its_item(app: Application) -> laravel::Result<()> {
    let _http = mollie(tokens(GRANTED));
    let (a, pen) = vereniging(&app, "A").await?;
    connect_mollie(&app, a, &pen).await.assert_redirect();
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "mollie"), (true, false));

    Ok(())
}

#[laravel::test]
async fn a_bank_statement_ticks_its_item(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    register_and_import(&app, a, &pen, 1).await;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "bank"), (true, false));

    Ok(())
}

#[laravel::test]
async fn an_invited_bestuurslid_ticks_its_item(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        let kas = member("Kas").await?;
        give_role(&pen, kas.id, Grant::AspirantPenningmeester).await
    })
    .await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(
        state(&list, "bestuur"),
        (false, false),
        "another role is no bestuurslid"
    );
    a.scope(async || {
        let bestuur = member("Bestuur").await?;
        give_role(&pen, bestuur.id, Grant::Bestuur).await
    })
    .await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "bestuur"), (true, false));

    Ok(())
}

// NOTE: #585: a skip survives a reload, the list goes when every item is done or skipped, and
// Instellingen shows it again.
#[laravel::test]
async fn skipping_holds_and_instellingen_shows_the_list_again(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let skip = |item: &str| {
        app.post("/aan-de-slag/overgeslagen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/home")
            .json(json!({ "item": item }))
    };
    skip("bank").await.assert_redirect_to("/home");
    skip("bank").await.assert_redirect_to("/home");
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "bank"), (false, true));
    skip("stichting").await.assert_invalid(&["item"]);

    for item in ["overstap", "beginbalans", "congressus", "mollie", "bestuur"] {
        skip(item).await.assert_redirect_to("/home");
    }
    assert_eq!(items(&app, a, &pen).await, None, "every item skipped");
    let users = app
        .get("/settings/users")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    users.assert_inertia().equals("startSkipped", true);

    app.delete("/aan-de-slag/overgeslagen")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/settings/users")
        .await
        .assert_redirect_to("/settings/users");
    let list = items(&app, a, &pen).await.expect("the list again");
    assert!(list.iter().all(|(_, _, skipped)| !skipped));
    app.get("/settings/users")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("startSkipped", false);

    Ok(())
}

// NOTE: #585 (owner, 2026-12-18): nothing shows while the vereniging is pending.
#[laravel::test]
async fn a_pending_vereniging_shows_no_list(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        laravel::db::query!("UPDATE verenigingen SET status = 'pending' WHERE id = {a}")
            .statement()
            .await
            .map(drop)
    })
    .await?;
    assert_eq!(items(&app, a, &pen).await, None);

    Ok(())
}

// NOTE: #585: only the penningmeester sees and skips; the aspirant-penningmeester reads; every
// other role sees nothing and skips nothing.
#[laravel::test]
async fn only_the_penningmeester_skips_and_the_aspirant_reads(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (aspirant, bestuur, kascommissie, lid) = a
        .scope(async || {
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let bestuur = member("Bestuur").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
            let kascommissie = member("Kas").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            let lid = member("Lid").await?;
            Ok((aspirant, bestuur, kascommissie, lid))
        })
        .await?;

    assert!(items(&app, a, &aspirant).await.is_some());
    home(&app, a, &aspirant)
        .await
        .assert_inertia()
        .equals("aanDeSlag.canSkip", false);
    for user in [&aspirant, &bestuur, &kascommissie, &lid] {
        if user.id != aspirant.id {
            assert_eq!(items(&app, a, user).await, None, "{}", user.id);
        }
        app.post("/aan-de-slag/overgeslagen")
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "item": "bank" }))
            .await
            .assert_forbidden();
        app.delete("/aan-de-slag/overgeslagen")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "bank"), (false, false));

    Ok(())
}

// NOTE: tenant isolation: a skip changes only the own vereniging.
#[laravel::test]
async fn a_skip_stays_in_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    app.post("/aan-de-slag/overgeslagen")
        .acting_as(&pen_a)
        .with_session(session(a))
        .json(json!({ "item": "bank" }))
        .await
        .assert_redirect();
    let list = items(&app, b, &pen_b).await.expect("the list of B");
    assert_eq!(state(&list, "bank"), (false, false));

    Ok(())
}

async fn can_import_xaf(app: &Application, vereniging: VerenigingId, user: &User) -> Value {
    let response = app
        .get("/beginbalans")
        .acting_as(user)
        .with_session(session(vereniging))
        .await;
    response
        .assert_ok()
        .assert_inertia()
        .prop("canImportXaf")
        .cloned()
        .expect("canImportXaf")
}

// NOTE: owner, 2026-12-20 (#1177): the XAF switch works only before the first booking, so it is
// the first step while it is possible and leaves the list once it is not.
#[laravel::test]
async fn the_switch_is_the_first_step_only_while_nothing_is_booked(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(list[0], ("overstap".to_owned(), false, false));
    assert_eq!(can_import_xaf(&app, a, &pen).await, true);

    b.scope(async || JournalEntry::post(&pen_b, SOURCE, opening("1000", "0500").await?).await)
        .await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(list[0].0, "overstap", "a booking of another vereniging changes nothing");
    assert_eq!(can_import_xaf(&app, a, &pen).await, true);

    a.scope(async || JournalEntry::post(&pen, SOURCE, opening("1000", "0500").await?).await)
        .await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert!(
        list.iter().all(|(name, ..)| name != "overstap"),
        "no switch after a booking"
    );
    assert_eq!(can_import_xaf(&app, a, &pen).await, false);

    Ok(())
}

#[laravel::test]
async fn a_confirmed_switch_ticks_its_item(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, None).await?;
    let list = items(&app, a, &pen).await.expect("the list");
    assert_eq!(state(&list, "overstap"), (true, false));
    assert_eq!(state(&list, "beginbalans"), (true, false));
    assert_eq!(can_import_xaf(&app, a, &pen).await, false);

    Ok(())
}

// NOTE: #1177: only the penningmeester reads in a file, so only the penningmeester is offered it.
#[laravel::test]
async fn only_the_penningmeester_is_offered_the_switch(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (aspirant, bestuur) = a
        .scope(async || {
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let bestuur = member("Bestuur").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
            Ok((aspirant, bestuur))
        })
        .await?;
    for user in [&aspirant, &bestuur] {
        assert_eq!(can_import_xaf(&app, a, user).await, false);
    }

    Ok(())
}
