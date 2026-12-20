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
}

/// The group a card stands in on the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Betalingen,
    Bank,
    Leden,
    Facturen,
}

/// How the Koppelen button connects: a redirect to the provider's consent, or a dialog that takes
/// an API key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connect {
    Redirect,
    ApiKey,
}

impl Integration {
    /// Every integration, in the order of the catalogue.
    pub const ALL: [Self; 4] = [Self::Mollie, Self::Ponto, Self::Congressus, Self::Recommand];

    /// Returns the lowercase name, as in the address of its page.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Mollie => "mollie",
            Self::Ponto => "ponto",
            Self::Congressus => "congressus",
            Self::Recommand => "recommand",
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
        }
    }

    /// Returns how the Koppelen button connects it.
    #[must_use]
    pub const fn connect(self) -> Connect {
        match self {
            Self::Mollie | Self::Ponto | Self::Recommand => Connect::Redirect,
            Self::Congressus => Connect::ApiKey,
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
        }
    }
}
