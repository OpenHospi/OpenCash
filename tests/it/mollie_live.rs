// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Live checks against Mollie in test mode, through the client code the app uses. They are ignored
//! by default and run with `scripts/dev/live-checks.sh mollie`; each skips without its key, and a
//! key that is not a test key is refused before any request.

use app::mollie::{self, Access, MollieError};
use laravel::testing::prelude::*;
use serde_json::json;

use super::live;

fn connect_app() -> Application {
    let keys = live::keys();
    let mut app = app::testing::configure();
    for (name, value) in [
        ("MOLLIE_CLIENT_ID", &keys.mollie_client_id),
        ("MOLLIE_CLIENT_SECRET", &keys.mollie_client_secret),
    ] {
        if let Some(value) = value {
            app = app.with_env(name, value.as_str());
        }
    }

    app.create()
}

/// The test-mode API key, or `None` after a line that says why the check skips.
///
/// # Panics
///
/// Panics, before any request, when the key is not a test key.
fn test_key() -> Option<Access> {
    let key = live::required(&live::keys().mollie_test_api_key, "MOLLIE_TEST_API_KEY")?;
    let access = Access::test_api_key(key.to_owned());
    assert!(
        access.is_some(),
        "MOLLIE_TEST_API_KEY is no test-mode key (test_); no request was made"
    );

    access
}

#[test]
fn only_a_test_mode_key_reaches_mollie() {
    assert!(Access::test_api_key("test_synthetic".to_owned()).is_some());
    for key in ["live_synthetic", "access_synthetic", "", "Test_synthetic"] {
        assert!(
            Access::test_api_key(key.to_owned()).is_none(),
            "{key:?} was taken as a test key"
        );
    }
}

// NOTE: Mollie docs "Generate tokens": the endpoint takes the client credentials by Basic
// authentication and answers 401 when they fail; a code it never issued fails another way.
#[laravel::test(app = connect_app)]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn mollie_accepts_the_client_credentials_of_the_connect_app(app: Application) -> laravel::Result<()> {
    let keys = live::keys();
    if live::required(&keys.mollie_client_id, "MOLLIE_CLIENT_ID").is_none()
        || live::required(&keys.mollie_client_secret, "MOLLIE_CLIENT_SECRET").is_none()
    {
        return Ok(());
    }
    let config = app.config().section::<app::config::mollie::Mollie>().clone();
    let connect = config.app().expect("the Mollie Connect app");

    let refused = mollie::exchange(
        connect,
        "http://localhost:8000/integrations/mollie/callback",
        "auth_NeverIssued",
    )
    .await;

    match refused {
        Err(MollieError::Refused(status)) => assert_ne!(status, 401, "Mollie refused the client id or secret"),
        Err(other) => panic!("Mollie gave no answer: {other}"),
        Ok(_) => panic!("Mollie exchanged a code it never issued"),
    }

    Ok(())
}

// NOTE: Mollie OpenAPI, operations `create-payment` and `get-payment`: a new payment is `open`,
// has no `paidAt`, and names the website profile of the key.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn a_test_payment_reads_back_as_the_coding_reads_it(_app: Application) -> laravel::Result<()> {
    let Some(access) = test_key() else { return Ok(()) };
    let created: serde_json::Value = mollie::json(
        access.api().post("/payments").json(json!({
            "amount": { "currency": "EUR", "value": "12.34" },
            "description": "OpenCash live check",
            "redirectUrl": "https://example.org/opencash-live-check",
        })),
        "created payment",
    )
    .await?;
    let id = created["id"].as_str().expect("the payment id");

    let payment = mollie::payment(&access, id).await?;

    assert_eq!(payment.id, id);
    assert!(payment.profile_id.starts_with("pfl_"), "the payment names its profile");
    assert!(payment.paid_at.is_none(), "an open payment is not paid");
    assert!(!payment.created_at.is_empty());

    Ok(())
}

// NOTE: Mollie OpenAPI, operations `create-payment-link`, `list-payment-links` and
// `get-payment-link-payments`: a link's payments are read from the link.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn a_test_payment_link_and_its_payments_read_as_the_coding_reads_them(_app: Application) -> laravel::Result<()> {
    let Some(access) = test_key() else { return Ok(()) };
    let answer = access
        .api()
        .post("/payment-links")
        .json(json!({
            "amount": { "currency": "EUR", "value": "5.00" },
            "description": "OpenCash live check",
        }))
        .await?;
    let created: serde_json::Value = answer.json()?;
    // Mollie refuses a link while the profile has no payment method on in test mode.
    if answer.status().as_u16() == 422 {
        eprintln!("skipped: Mollie refused the link: {}", created["detail"]);
        return Ok(());
    }
    assert!(answer.successful(), "Mollie refused the link with {}", answer.status());
    let id = created["id"].as_str().expect("the payment link id");

    let links = mollie::payment_links(&access, None).await?.into_items();
    let payments = mollie::link_payments(&access, id, None).await?.into_items();

    assert!(links.iter().any(|link| link.id == id), "the new link is listed");
    assert!(payments.is_empty(), "a new link has no payments");

    Ok(())
}

/// The organisation access token in test mode, or `None` after a line that says why the check
/// skips. The balances, the balance report and the profiles take no API key.
///
/// # Panics
///
/// Panics, before any request, when the token is no organisation access token (`access_`).
fn organisation_token() -> Option<Access> {
    let token = live::required(&live::keys().mollie_test_access_token, "MOLLIE_TEST_ACCESS_TOKEN")?;
    assert!(
        token.starts_with("access_"),
        "MOLLIE_TEST_ACCESS_TOKEN is no organisation access token (access_); no request was made"
    );
    let access = Access::connected(token.to_owned());
    assert!(
        !access.live(),
        "outside production an organisation token asks test mode"
    );

    Some(access)
}

// NOTE: Mollie OpenAPI, operation `list-balance-transactions` (an organisation access token,
// `testmode`): the pull reads the primary balance's movements, the first call of every proposal.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn the_balance_transactions_read_as_the_pull_reads_them(_app: Application) -> laravel::Result<()> {
    let Some(access) = organisation_token() else {
        return Ok(());
    };

    let page = mollie::balance_transactions(&access, None).await?;

    for transaction in page.into_items() {
        transaction.initial_amount.cents()?;
        if let Some(deductions) = &transaction.deductions {
            deductions.cents()?;
        }
    }

    Ok(())
}

// NOTE: Mollie OpenAPI, operation `get-balance-report` (an organisation access token, `testmode`):
// the start of the Mollie-saldo reads the opening of yesterday's report.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn the_balance_report_reads_as_the_start_reads_it(_app: Application) -> laravel::Result<()> {
    let Some(access) = organisation_token() else {
        return Ok(());
    };
    let yesterday = laravel::now()
        .in_tz("Europe/Amsterdam")?
        .date()
        .yesterday()
        .expect("a day before today");

    mollie::balance_report(&access, yesterday).await?.opening_cents()?;

    Ok(())
}

// NOTE: Mollie OpenAPI, operation `list-profiles` (an organisation access token): the
// penningmeester marks the Congressus profile from this list.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn the_profiles_read_as_the_koppelingen_page_reads_them(_app: Application) -> laravel::Result<()> {
    let Some(access) = organisation_token() else {
        return Ok(());
    };

    let profiles = mollie::profiles(&access).await?;

    assert!(profiles.iter().all(|profile| profile.id.starts_with("pfl_")));

    Ok(())
}
