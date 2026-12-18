// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// OpenCash's own Mollie Connect app, through which each vereniging connects its Mollie account
/// (`docs/ARCHITECTURE.md` 5.1).
#[derive(Clone, Section)]
pub struct Mollie {
    /// The app's client id, from Mollie's Developers, Your apps.
    #[env("MOLLIE_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("MOLLIE_CLIENT_SECRET")]
    pub client_secret: Option<String>,
}

/// The Mollie Connect app, when both its settings are set.
#[derive(Clone, Copy, Debug)]
pub struct App<'a> {
    pub client_id: &'a str,
    pub client_secret: &'a str,
}

impl Mollie {
    /// The Mollie Connect app; `None`, and connecting Mollie is off, unless both settings are set.
    #[must_use]
    pub fn app(&self) -> Option<App<'_>> {
        Some(App {
            client_id: set(&self.client_id)?,
            client_secret: set(&self.client_secret)?,
        })
    }
}

fn set(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}
