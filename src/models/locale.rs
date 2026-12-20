// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};

/// Lists the languages of the interface; Dutch is the default.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    Nl,
    En,
}

impl Locale {
    /// Returns the language the session holds, or Dutch.
    pub fn of(request: &Request) -> Self {
        request
            .session()
            .ok()
            .and_then(|session| session.get("locale"))
            .unwrap_or_default()
    }

    /// Writes cents as money in the language: "€ 1.234,05" or "€1,234.05".
    pub fn money(self, cents: Cents) -> String {
        let (thousands, point, space) = match self {
            Self::Nl => ('.', ',', " "),
            Self::En => (',', '.', ""),
        };
        let amount = cents.grouped(Some(thousands), point);
        match amount.strip_prefix('-') {
            Some(magnitude) => format!("-€{space}{magnitude}"),
            None => format!("€{space}{amount}"),
        }
    }
}
