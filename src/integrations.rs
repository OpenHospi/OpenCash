// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The integrations a vereniging connects under Instellingen, Koppelingen. This one list drives the
//! catalogue and the page of each integration; a new integration is one variant here plus its page.

use serde::{Deserialize, Serialize};

/// One integration of the catalogue; its lowercase name is the last segment of its page's address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Integration {
    Mollie,
    Ponto,
    Congressus,
    Recommand,
    Mcp,
}

/// The group a card stands in on the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Betalingen,
    Bank,
    Leden,
    Facturen,
    Assistenten,
}

/// How the Koppelen button connects: a redirect to the provider's consent, a dialog that takes
/// an API key, or the switch on its page that lets clients connect to OpenCash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connect {
    Redirect,
    ApiKey,
    Switch,
}

impl Integration {
    /// Every integration, in the order of the catalogue.
    pub const ALL: [Self; 5] = [Self::Mollie, Self::Ponto, Self::Congressus, Self::Recommand, Self::Mcp];

    /// Returns the lowercase name, as in the address of its page.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Mollie => "mollie",
            Self::Ponto => "ponto",
            Self::Congressus => "congressus",
            Self::Recommand => "recommand",
            Self::Mcp => "mcp",
        }
    }

    /// Returns the group its card stands in.
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Mollie => Kind::Betalingen,
            Self::Ponto => Kind::Bank,
            Self::Congressus => Kind::Leden,
            Self::Recommand => Kind::Facturen,
            Self::Mcp => Kind::Assistenten,
        }
    }

    /// Returns how the Koppelen button connects it.
    #[must_use]
    pub const fn connect(self) -> Connect {
        match self {
            Self::Mollie | Self::Ponto | Self::Recommand => Connect::Redirect,
            Self::Congressus => Connect::ApiKey,
            Self::Mcp => Connect::Switch,
        }
    }

    /// Returns the Inertia component of its page, under `resources/js/pages/`.
    #[must_use]
    pub const fn component(self) -> &'static str {
        match self {
            Self::Mollie => "Settings/Koppelingen/Mollie",
            Self::Ponto => "Settings/Koppelingen/Ponto",
            Self::Congressus => "Settings/Koppelingen/Congressus",
            Self::Recommand => "Settings/Koppelingen/Recommand",
            Self::Mcp => "Settings/Koppelingen/Mcp",
        }
    }
}
