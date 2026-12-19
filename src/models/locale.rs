// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// Lists the languages of the interface; Dutch is the default.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, Enum)]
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
    pub fn money(self, cents: i64) -> String {
        let (thousands, point, space) = match self {
            Self::Nl => ('.', ',', " "),
            Self::En => (',', '.', ""),
        };
        let amount = opencash_money::grouped(cents, Some(thousands), point);
        match amount.strip_prefix('-') {
            Some(magnitude) => format!("-€{space}{magnitude}"),
            None => format!("€{space}{amount}"),
        }
    }
}
