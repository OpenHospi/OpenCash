// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Live checks against the Ponto Connect sandbox, through the client code the app uses. They are
//! ignored by default and run with `scripts/dev/live-checks.sh ponto`; each skips without the
//! sandbox application. They need no linked organisation, so they spend no refresh token.

use std::path::Path;

use app::ponto::{PontoClient, PontoError};
use laravel::container::Inject;
use laravel::testing::prelude::*;

use super::live;

/// The app with the sandbox application, its certificate paths taken from the checkout that holds
/// the keys; without `PONTO_CLIENT_ID` Ponto is off.
fn sandbox_app() -> Application {
    let keys = live::keys();
    let mut app = app::testing::configure().with_env("PONTO_CLIENT_ID", "");
    for (name, value) in &keys.ponto {
        let value = if name.ends_with("_PATH") && !value.is_empty() {
            Path::new(&keys.dir).join(value).to_string_lossy().into_owned()
        } else {
            value.clone()
        };
        app = app.with_env(*name, value.as_str());
    }

    app.create()
}

async fn sandbox() -> laravel::Result<Option<Inject<PontoClient>>> {
    let ponto = laravel::resolve::<PontoClient>().await?;
    if !ponto.enabled() {
        eprintln!("skipped: PONTO_CLIENT_ID is not set, so this live check makes no request");
        return Ok(None);
    }

    Ok(Some(ponto))
}

// NOTE: RFC 6749 section 5.2 and Ponto Connect v2 services, "Token Basics": a refresh token Ponto
// never issued answers `invalid_grant`, which OpenCash reads as a consent to renew.
#[laravel::test(app = sandbox_app)]
#[ignore = "live Ponto sandbox; run with scripts/dev/live-checks.sh ponto"]
async fn ponto_refuses_a_refresh_token_it_never_issued_as_a_refused_grant(_app: Application) -> laravel::Result<()> {
    let Some(ponto) = sandbox().await? else { return Ok(()) };

    match ponto.refresh("SyntheticNeverIssuedRefreshToken").await {
        Err(error) => assert!(error.grant_refused(), "Ponto refused the refresh another way: {error}"),
        Ok(_) => panic!("Ponto refreshed a token it never issued"),
    }

    Ok(())
}

// NOTE: Ponto Connect v2 API reference, "Delete Organization Integration": a client token reaches
// the API, and an organisation without an integration of this application is not found.
#[laravel::test(app = sandbox_app)]
#[ignore = "live Ponto sandbox; run with scripts/dev/live-checks.sh ponto"]
async fn a_client_token_reaches_ponto_and_finds_no_unknown_integration(_app: Application) -> laravel::Result<()> {
    let Some(ponto) = sandbox().await? else { return Ok(()) };

    match ponto.revoke_integration("00000000-0000-4000-8000-0000000c0c01").await {
        Err(PontoError::Refused { status, .. }) => assert_eq!(status, 404),
        Err(other) => panic!("Ponto gave no answer: {other}"),
        Ok(()) => panic!("Ponto ended an integration that does not exist"),
    }

    Ok(())
}

// NOTE: Isabel API Hub webhooks, "Signature", step 2, and API reference "List keys": the sandbox
// lists the RSA keys that sign its webhook calls.
#[laravel::test(app = sandbox_app)]
#[ignore = "live Ponto sandbox; run with scripts/dev/live-checks.sh ponto"]
async fn the_sandbox_lists_the_keys_that_sign_its_webhooks(_app: Application) -> laravel::Result<()> {
    let Some(ponto) = sandbox().await? else { return Ok(()) };

    let keys = ponto.webhook_keys().await.expect("the sandbox's webhook keys");
    let keys = serde_json::to_value(keys)?;

    assert!(
        keys["keys"].as_array().is_some_and(|keys| !keys.is_empty()),
        "the sandbox lists no webhook key"
    );

    Ok(())
}
