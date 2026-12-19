// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// OpenCash's Ponto Connect application on the Isabel API Hub, through which a vereniging links
/// its bank accounts (`docs/ARCHITECTURE.md` 5.2). Ponto is on when `PONTO_CLIENT_ID` is set; then
/// every other setting but the passphrase and the CA chain must be set too.
#[derive(Clone, Section)]
pub struct Ponto {
    #[env("PONTO_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("PONTO_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    /// The application's id, the `aud` of every webhook signature.
    #[env("PONTO_APPLICATION_ID")]
    pub application_id: Option<String>,
    /// The application's TLS client certificate, PEM.
    #[env("PONTO_CERTIFICATE_PATH")]
    pub certificate_path: Option<String>,
    /// The certificate's private key, PKCS#8 PEM, encrypted with the passphrase when one is set.
    #[env("PONTO_PRIVATE_KEY_PATH")]
    pub private_key_path: Option<String>,
    #[env("PONTO_PRIVATE_KEY_PASSPHRASE")]
    pub private_key_passphrase: Option<String>,
    /// Extra roots for the API host, PEM, when Isabel's chain is not in the system's trust store.
    #[env("PONTO_CA_CHAIN_PATH")]
    pub ca_chain_path: Option<String>,
    /// The API Hub, `https://api.ibanity.com`.
    #[env("PONTO_API_URL")]
    pub api_url: Option<String>,
    /// Ponto's authorization endpoint, sandbox or live.
    #[env("PONTO_AUTHORIZATION_URL")]
    pub authorization_url: Option<String>,
}

/// The settings of an enabled Ponto, each one set.
#[derive(Clone, Copy, Debug)]
pub struct Settings<'a> {
    pub client_id: &'a str,
    pub client_secret: &'a str,
    pub application_id: &'a str,
    pub certificate_path: &'a str,
    pub private_key_path: &'a str,
    pub private_key_passphrase: Option<&'a str>,
    pub ca_chain_path: Option<&'a str>,
    pub api_url: &'a str,
    pub authorization_url: &'a str,
}

impl Ponto {
    /// Returns the settings, `Ok(None)` when Ponto is off.
    ///
    /// # Errors
    ///
    /// Returns the names of the required settings that are missing while `PONTO_CLIENT_ID` is set.
    pub fn settings(&self) -> Result<Option<Settings<'_>>, Vec<&'static str>> {
        let Some(client_id) = set(&self.client_id) else {
            return Ok(None);
        };
        let required = [
            ("PONTO_CLIENT_SECRET", set(&self.client_secret)),
            ("PONTO_APPLICATION_ID", set(&self.application_id)),
            ("PONTO_CERTIFICATE_PATH", set(&self.certificate_path)),
            ("PONTO_PRIVATE_KEY_PATH", set(&self.private_key_path)),
            ("PONTO_API_URL", set(&self.api_url)),
            ("PONTO_AUTHORIZATION_URL", set(&self.authorization_url)),
        ];
        let missing: Vec<&'static str> = required
            .iter()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| *name)
            .collect();
        let [
            (_, Some(client_secret)),
            (_, Some(application_id)),
            (_, Some(certificate_path)),
            (_, Some(private_key_path)),
            (_, Some(api_url)),
            (_, Some(authorization_url)),
        ] = required
        else {
            return Err(missing);
        };

        Ok(Some(Settings {
            client_id,
            client_secret,
            application_id,
            certificate_path,
            private_key_path,
            private_key_passphrase: set(&self.private_key_passphrase),
            ca_chain_path: set(&self.ca_chain_path),
            api_url: api_url.trim_end_matches('/'),
            authorization_url,
        }))
    }

    /// Says whether Ponto is on.
    #[must_use]
    pub fn enabled(&self) -> bool {
        set(&self.client_id).is_some()
    }
}

fn set(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}
