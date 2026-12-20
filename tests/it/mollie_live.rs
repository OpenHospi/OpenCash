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
/// skips. The balances, the organisation and the profiles take no API key.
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

/// Asserts that Mollie refuses the request in test mode as it did on 2026-12-19, so a check fails
/// the day Mollie opens the endpoint to test mode.
async fn assert_live_mode_only(request: laravel::http::client::PendingRequest, path: &str) -> laravel::Result<()> {
    let answer = request.get(path).await?;
    let body: serde_json::Value = answer.json()?;

    assert_eq!(answer.status().as_u16(), 400, "{path}: {}", body["detail"]);
    assert_eq!(
        body["detail"], "This API endpoint is only available in live mode and cannot be accessed in test mode.",
        "{path}"
    );

    Ok(())
}

// NOTE: Mollie answered on 2026-12-19, with and without `testmode`: "This API endpoint is only
// available in live mode and cannot be accessed in test mode." The Mollie OpenAPI lists
// `oauth-testmode` on list-balance-transactions and get-balance-report, so only the fakes cover
// the pull and the start of the Mollie-saldo.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn mollie_refuses_the_balance_in_test_mode(_app: Application) -> laravel::Result<()> {
    let Some(access) = organisation_token() else {
        return Ok(());
    };

    assert_live_mode_only(access.api_with_testmode(), "/balances/primary/transactions").await?;
    assert_live_mode_only(access.api_with_testmode(), "/balances/primary/report").await?;

    Ok(())
}

// NOTE: Mollie answered on 2026-12-19 for an organisation access token, with and without
// `testmode`, that get-current-organization is live mode only. The Connect callback reads it; this
// check records whether that holds.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn mollie_answers_the_current_organisation_only_in_live_mode(_app: Application) -> laravel::Result<()> {
    let Some(access) = organisation_token() else {
        return Ok(());
    };

    assert_live_mode_only(access.api(), "/organizations/me").await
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

// NOTE: Mollie OpenAPI, schema `entity-payment-response` (`paidAt` only once paid) and the test-mode
// checkout, which sets a payment's final status; the coding reads `paidAt` of each payment it books.
#[laravel::test]
#[ignore = "live Mollie test mode; run with scripts/dev/live-checks.sh mollie"]
async fn a_test_payment_reads_back_in_each_final_status(_app: Application) -> laravel::Result<()> {
    let Some(access) = test_key() else { return Ok(()) };
    // The Mollie live workflow installs no npm packages, so there the checkout cannot be driven.
    if !std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/node_modules/playwright")).exists() {
        eprintln!("skipped: Playwright is not installed (npm ci), so no browser drives the checkout");
        return Ok(());
    }
    let redirect = "https://example.test/opencash-live-check";
    for status in ["paid", "failed", "canceled", "expired"] {
        let created: serde_json::Value = mollie::json(
            access.api().post("/payments").json(json!({
                "amount": { "currency": "EUR", "value": "7.50" },
                "description": "OpenCash live check",
                "redirectUrl": redirect,
                "method": "ideal",
            })),
            "created payment",
        )
        .await?;
        let id = created["id"].as_str().expect("the payment id");
        let checkout = created["_links"]["checkout"]["href"]
            .as_str()
            .expect("the checkout link");
        let driver = std::process::Command::new("node")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/dev/mollie-checkout.mjs"))
            .env("MOLLIE_CHECKOUT_URL", checkout)
            .env("MOLLIE_CHECKOUT_STATUS", status)
            .env("MOLLIE_CHECKOUT_REDIRECT", redirect)
            .status()?;
        assert!(driver.success(), "the checkout did not finish with {status}");

        let raw: serde_json::Value = mollie::json(
            access.api().get("/payments/{id}").url_parameters([("id", id)]),
            "payment",
        )
        .await?;
        let payment = mollie::payment(&access, id).await?;

        assert_eq!(raw["status"], status, "the checkout set the status");
        assert_eq!(
            payment.paid_at.is_some(),
            status == "paid",
            "paidAt of a {status} payment"
        );
    }

    Ok(())
}
