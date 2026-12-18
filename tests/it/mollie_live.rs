// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Live tests against Mollie in test mode, through the client code the app uses. They are ignored by
//! default and run with the credentials in the process environment:
//! `cargo test -- --ignored mollie_live`. CI runs them when the repository holds the secrets.

use app::config::mollie::Mollie;
use app::mollie::{self, MollieError};
use laravel::testing::prelude::*;

/// Reads a variable the live tests need, failing loudly without it.
fn required(name: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| panic!("{name} is not set: the live Mollie tests read it from the process environment"))
}

fn live() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_CLIENT_ID", &required("MOLLIE_CLIENT_ID"))
        .with_env("MOLLIE_CLIENT_SECRET", &required("MOLLIE_CLIENT_SECRET"))
        .create()
}

// NOTE: Mollie docs "Generate tokens": the endpoint takes the client credentials by Basic
// authentication and answers 401 when they fail; a code it never issued fails another way.
#[laravel::test(app = live)]
#[ignore = "live Mollie test mode; run with MOLLIE_CLIENT_ID and MOLLIE_CLIENT_SECRET set and `--ignored mollie_live`"]
async fn mollie_accepts_the_client_credentials_of_the_connect_app(app: Application) -> laravel::Result<()> {
    let config = app.config().section::<Mollie>().clone();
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
