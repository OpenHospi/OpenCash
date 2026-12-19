// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The catalogue of Koppelingen and the page of each integration in it.

use std::path::Path;

use app::integrations::Integration;
use app::models::ReadOutcome;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::iban;
use crate::ponto::{ACCOUNT, ORGANIZATION, account, connect, connection, ponto, tokens, with_ponto};
use crate::roles::{Cast, as_user};

const CATALOGUE: &str = "/settings/koppelingen";

fn page(integration: Integration) -> String {
    format!("{CATALOGUE}/{}", integration.slug())
}

fn cards(response: &laravel::testing::TestResponse) -> Vec<Value> {
    response
        .assert_inertia()
        .prop("integrations")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn status_of(cards: &[Value], slug: &str) -> Value {
    cards
        .iter()
        .find(|card| card["slug"] == slug)
        .map(|card| card["status"].clone())
        .unwrap_or_default()
}

#[test]
fn every_integration_has_a_page() {
    for integration in Integration::ALL {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources/js/pages")
            .join(format!("{}.tsx", integration.component()));
        assert!(file.is_file(), "{integration:?} has no page at {}", file.display());
    }
}

#[laravel::test(app = with_ponto)]
async fn the_catalogue_lists_every_integration_and_each_card_opens_its_page(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    let catalogue = as_user(app.get(CATALOGUE), cast.id, &cast.pen).await;
    catalogue.assert_ok().assert_inertia().component("Settings/Koppelingen");
    let cards = cards(&catalogue);
    assert_eq!(
        cards.iter().map(|card| card["slug"].clone()).collect::<Vec<_>>(),
        Integration::ALL.map(|integration| json!(integration.slug())),
    );
    for (card, integration) in cards.iter().zip(Integration::ALL) {
        assert_eq!(card["status"], "notConnected");
        assert!(
            card["href"]
                .as_str()
                .is_some_and(|href| href.ends_with(&page(integration)))
        );
        let shown = as_user(app.get(page(integration)), cast.id, &cast.pen).await;
        shown.assert_ok().assert_inertia().component(integration.component());
        assert_eq!(shown.assert_inertia().prop("details"), Some(&Value::Null));
    }
    assert_eq!(cards[0]["connect"], "redirect");
    assert_eq!(cards[2]["connect"], "apiKey");
    assert!(
        cards[2]["action"]
            .as_str()
            .is_some_and(|action| action.ends_with("/integrations/congressus"))
    );
    assert_eq!(catalogue.assert_inertia().prop("canEdit"), Some(&json!(true)));
    Ok(())
}

#[laravel::test]
async fn an_unknown_integration_has_no_page(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    as_user(app.get(format!("{CATALOGUE}/exact")), cast.id, &cast.pen)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_kascommissie_and_a_member_reach_neither_the_catalogue_nor_a_page(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;

    for reader in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(CATALOGUE), cast.id, reader).await.assert_forbidden();
        for integration in Integration::ALL {
            as_user(app.get(page(integration)), cast.id, reader)
                .await
                .assert_forbidden();
        }
    }
    for viewer in [&cast.bestuurslid, &cast.aspirant] {
        let catalogue = as_user(app.get(CATALOGUE), cast.id, viewer).await;
        assert_eq!(catalogue.assert_inertia().prop("canEdit"), Some(&json!(false)));
    }
    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn a_bank_consent_to_renew_needs_attention_for_its_own_vereniging_only(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let _http = ponto(
        tokens("ai name offline_access"),
        ORGANIZATION,
        vec![account(ACCOUNT, &iban(1))],
    );
    connect(&app, a.id, &a.pen)
        .await
        .assert_redirect_to(page(Integration::Ponto));

    let shown = cards(&as_user(app.get(CATALOGUE), a.id, &a.pen).await);
    assert_eq!(status_of(&shown, "ponto"), "connected");
    let other = cards(&as_user(app.get(CATALOGUE), b.id, &b.pen).await);
    assert_eq!(status_of(&other, "ponto"), "notConnected");

    let mut linked = connection(a.id).await?.expect("a connection");
    a.id.scope(async || {
        update!(linked {
            read_outcome: Some(ReadOutcome::RefusedToken)
        })
        .await
    })
    .await?;
    let shown = cards(&as_user(app.get(CATALOGUE), a.id, &a.pen).await);
    assert_eq!(status_of(&shown, "ponto"), "attention");
    let page = as_user(app.get(page(Integration::Ponto)), a.id, &a.pen).await;
    assert_eq!(
        page.assert_inertia().prop("integration").map(|it| &it["status"]),
        Some(&json!("attention"))
    );
    Ok(())
}
