// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Shared pieces of the opt-in live checks against the providers' test environments, which
//! `scripts/dev/live-checks.sh <provider>` runs. Each check is ignored by default, and skips with a
//! line on stderr when its provider's keys are missing.

use std::sync::LazyLock;

/// The provider keys the live checks read, from the process or from the environment file in
/// `OPENCASH_LIVE_ENV_DIR`, the checkout that holds the development and test keys. Only these
/// keys reach a check's application; its database and OpenBao stay the throwaway ones.
#[derive(Clone)]
pub struct Keys {
    pub mollie_client_id: Option<String>,
    pub mollie_client_secret: Option<String>,
    pub mollie_test_api_key: Option<String>,
    pub mollie_test_access_token: Option<String>,
    pub congressus_test_api_key: Option<String>,
}

static KEYS: LazyLock<Keys> = LazyLock::new(|| {
    let dir = std::env::var("OPENCASH_LIVE_ENV_DIR").unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    laravel::Application::configure()
        .for_testing(dir)
        .with_config(|config, env| {
            config.set(Keys {
                mollie_client_id: env.get("MOLLIE_CLIENT_ID"),
                mollie_client_secret: env.get("MOLLIE_CLIENT_SECRET"),
                mollie_test_api_key: env.get("MOLLIE_TEST_API_KEY"),
                mollie_test_access_token: env.get("MOLLIE_TEST_ACCESS_TOKEN"),
                congressus_test_api_key: env.get("CONGRESSUS_TEST_API_KEY"),
            });
        })
        .create()
        .config()
        .section::<Keys>()
        .clone()
});

/// Returns the provider keys of the live checks.
pub fn keys() -> &'static Keys {
    &KEYS
}

/// Returns a key that is set and not blank, or says on stderr that the check skips without it.
pub fn required<'a>(key: &'a Option<String>, name: &str) -> Option<&'a str> {
    let key = key.as_deref().filter(|key| !key.trim().is_empty());
    if key.is_none() {
        eprintln!("skipped: {name} is not set, so this live check makes no request");
    }

    key
}
