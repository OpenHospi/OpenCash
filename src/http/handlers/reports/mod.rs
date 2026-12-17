// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports under Rapporten. Every role reads them; the server computes every figure.

pub mod export;
pub mod grootboek;
pub mod kostenplaatsen;
pub mod saldibalans;
pub mod staat_van_baten_en_lasten;

use std::collections::HashMap;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::language::Locale;
use crate::models::{AccountKind, Boekjaar, BoekjaarId, Kostenplaats, KostenplaatsId, VerenigingId};

/// Picks the boekjaar a report shows, without one the boekjaar that holds today, and the file to
/// export it to.
#[laravel::query]
pub struct ReportQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Option<export::Format>,
}

/// The boekjaren of a vereniging, the newest first, and the one a report shows.
pub(crate) struct Boekjaren {
    all: Vec<Boekjaar>,
    shown: usize,
}

impl Boekjaren {
    /// Loads the boekjaren of `vereniging` and picks `asked`, else the one that holds today in
    /// Amsterdam, else the newest.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a boekjaar of another vereniging or a vereniging without boekjaren.
    pub(crate) async fn of(vereniging: VerenigingId, asked: Option<BoekjaarId>) -> laravel::Result<Self> {
        let all = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging))
            .order_by(Boekjaar::starts_on.desc())
            .get()
            .await?;
        let today = laravel::now().in_tz("Europe/Amsterdam")?.date();
        let shown = match asked {
            Some(id) => all.iter().position(|boekjaar| boekjaar.id == id),
            None => all
                .iter()
                .position(|boekjaar| boekjaar.starts_on <= today && today <= boekjaar.ends_on)
                .or((!all.is_empty()).then_some(0)),
        }
        .or_abort(404)?;

        Ok(Self { all, shown })
    }

    pub(crate) fn shown(&self) -> &Boekjaar {
        &self.all[self.shown]
    }

    /// The props of the boekjaar select: every boekjaar by id and label, and the one shown.
    fn props(&self) -> Value {
        json!({
            "list": self.all.iter().map(|boekjaar| json!({ "id": boekjaar.id, "label": boekjaar.label() })).collect::<Vec<_>>(),
            "shown": self.shown().id,
        })
    }
}

/// Names every kostenplaats of the vereniging as a line shows it: "210 Borrel".
pub(crate) async fn kostenplaats_names(vereniging: VerenigingId) -> laravel::Result<HashMap<KostenplaatsId, String>> {
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut names = HashMap::with_capacity(places.len());
    for place in places {
        names.insert(place.id, format!("{:03} {}", place.number, place.decrypt_name().await?));
    }

    Ok(names)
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
