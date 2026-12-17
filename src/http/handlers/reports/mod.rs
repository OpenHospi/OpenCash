// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports under Rapporten. Every role reads them; the server computes every figure.

pub mod export;
pub mod grootboek;
pub mod kostenplaatsen;
pub mod saldibalans;
pub mod staat_van_baten_en_lasten;

use laravel::prelude::*;

use crate::http::handlers::language::Locale;
use crate::models::{AccountKind, BoekjaarId};

/// Picks the boekjaar a report shows, without one the boekjaar that holds today, and the file to
/// export it to.
#[laravel::query]
pub struct ReportQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Option<export::Format>,
}

/// Picks the Dutch or the English name of an account for the request's language.
fn account_name<'a>(locale: Locale, name: &'a str, name_en: &'a str) -> &'a str {
    match locale {
        Locale::Nl => name,
        Locale::En => name_en,
    }
}

impl export::Table {
    /// Returns the plain word of an account kind, such as "Eigen vermogen".
    ///
    /// # Errors
    ///
    /// Returns a `500` when the strings lack the kind.
    fn kind(&self, kind: AccountKind) -> laravel::Result<String> {
        let key = serde_json::to_value(kind)?;
        self.text(&format!("kinds.{}", key.as_str().or_abort(500)?))
    }
}
