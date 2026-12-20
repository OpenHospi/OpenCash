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
    pub congressus_test_oidc_client_id: Option<String>,
    pub congressus_test_oidc_client_secret: Option<String>,
    pub congressus_test_issuer: Option<String>,
    pub congressus_test_member_username: Option<String>,
    pub congressus_test_member_password: Option<String>,
    /// The JWT API key of a Recommand playground team.
    pub recommand_test_jwt: Option<String>,
    /// The Ponto Connect sandbox application, as `PONTO_*` in `.env.example` names it.
    pub ponto: Vec<(&'static str, String)>,
    /// The checkout the relative Ponto certificate paths start from.
    pub dir: String,
}

/// The settings of the Ponto Connect application, by their environment names.
const PONTO: [&str; 9] = [
    "PONTO_CLIENT_ID",
    "PONTO_CLIENT_SECRET",
    "PONTO_APPLICATION_ID",
    "PONTO_CERTIFICATE_PATH",
    "PONTO_PRIVATE_KEY_PATH",
    "PONTO_PRIVATE_KEY_PASSPHRASE",
    "PONTO_CA_CHAIN_PATH",
    "PONTO_API_URL",
    "PONTO_AUTHORIZATION_URL",
];

static KEYS: LazyLock<Keys> = LazyLock::new(|| {
    let dir = std::env::var("OPENCASH_LIVE_ENV_DIR").unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    laravel::Application::configure()
        .for_testing(dir.clone())
        .with_config(move |config, env| {
            config.set(Keys {
                mollie_client_id: env.get("MOLLIE_CLIENT_ID"),
                mollie_client_secret: env.get("MOLLIE_CLIENT_SECRET"),
                mollie_test_api_key: env.get("MOLLIE_TEST_API_KEY"),
                mollie_test_access_token: env.get("MOLLIE_TEST_ACCESS_TOKEN"),
                congressus_test_api_key: env.get("CONGRESSUS_TEST_API_KEY"),
                congressus_test_oidc_client_id: env.get("CONGRESSUS_TEST_OIDC_CLIENT_ID"),
                congressus_test_oidc_client_secret: env.get("CONGRESSUS_TEST_OIDC_CLIENT_SECRET"),
                congressus_test_issuer: env.get("CONGRESSUS_TEST_ISSUER"),
                congressus_test_member_username: env.get("CONGRESSUS_TEST_MEMBER_USERNAME"),
                congressus_test_member_password: env.get("CONGRESSUS_TEST_MEMBER_PASSWORD"),
                recommand_test_jwt: env.get("RECOMMAND_TEST_JWT"),
                ponto: PONTO
                    .into_iter()
                    .filter_map(|name| env.get(name).map(|value| (name, value)))
                    .collect(),
                dir: dir.clone(),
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
