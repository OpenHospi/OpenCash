// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register "Betalingen aan personen": the people the vereniging pays and what it paid them.

use super::Archive;
use crate::http::handlers::reports::export::decimal;
use crate::models::{Betaling, Boekjaar, Ontvanger, OntvangerJaar, RegelingJaar};

/// Writes every person of the register, the payments of the boekjaar, and what the vereniging
/// recorded for each calendar year the boekjaar reaches into.
// NOTE: Uitvoeringsbesluit IB 2001 art. 22a lid 3 and UAVG art. 46: the register holds the name,
// and address and date of birth only for uitbetalingen aan derden; never a BSN.
pub(super) async fn register(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let vereniging = boekjaar.vereniging_id;
    let years = (boekjaar.starts_on.year(), boekjaar.ends_on.year());
    let ontvangers = Ontvanger::query()
        .filter(Ontvanger::vereniging_id.eq(vereniging))
        .order_by(Ontvanger::id)
        .get()
        .await?;
    let mut table = Vec::with_capacity(ontvangers.len());
    for ontvanger in ontvangers {
        let (address, birth_date) = ontvanger.ubd_details().await?;
        table.push(vec![
            ontvanger.id.to_string(),
            ontvanger.user_id.map(|id| id.to_string()).unwrap_or_default(),
            ontvanger.decrypt_name().await?,
            address.unwrap_or_default(),
            birth_date.unwrap_or_default(),
        ]);
    }
    archive
        .csv(
            "ontvangers.csv",
            &["id", "gebruiker", "naam", "adres", "geboortedatum"],
            &table,
        )
        .await?;

    let adults = OntvangerJaar::query()
        .filter(
            OntvangerJaar::vereniging_id.eq(vereniging)
                & OntvangerJaar::year.ge(years.0)
                & OntvangerJaar::year.le(years.1),
        )
        .order_by(OntvangerJaar::year)
        .order_by(OntvangerJaar::ontvanger_id)
        .get()
        .await?;
    let table: Vec<_> = adults
        .into_iter()
        .map(|row| {
            vec![
                row.ontvanger_id.to_string(),
                row.year.to_string(),
                row.adult.to_string(),
            ]
        })
        .collect();
    archive
        .csv("ontvanger-jaren.csv", &["ontvanger", "jaar", "21_of_ouder"], &table)
        .await?;

    let betalingen = Betaling::query()
        .filter(
            Betaling::vereniging_id.eq(vereniging)
                & Betaling::paid_on.ge(boekjaar.starts_on)
                & Betaling::paid_on.le(boekjaar.ends_on),
        )
        .order_by(Betaling::paid_on)
        .order_by(Betaling::id)
        .get()
        .await?;
    let month = |on: laravel::time::civil::Date| format!("{:04}-{:02}", on.year(), on.month());
    let mut table = Vec::with_capacity(betalingen.len());
    for betaling in betalingen {
        table.push(vec![
            betaling.id.to_string(),
            betaling.ontvanger_id.to_string(),
            betaling.paid_on.to_string(),
            decimal(betaling.cents),
            month(betaling.first_month),
            month(betaling.last_month),
            wire(betaling.kind)?,
            betaling.minutes.map(|minutes| minutes.to_string()).unwrap_or_default(),
            betaling.recorded_by.to_string(),
        ]);
    }
    archive
        .csv(
            "betalingen-aan-personen.csv",
            &[
                "id",
                "ontvanger",
                "datum",
                "bedrag",
                "eerste_maand",
                "laatste_maand",
                "soort",
                "minuten",
                "vastgelegd_door",
            ],
            &table,
        )
        .await?;

    let regeling = RegelingJaar::query()
        .filter(
            RegelingJaar::vereniging_id.eq(vereniging)
                & RegelingJaar::year.ge(years.0)
                & RegelingJaar::year.le(years.1),
        )
        .order_by(RegelingJaar::year)
        .get()
        .await?;
    let mut table = Vec::with_capacity(regeling.len());
    for year in regeling {
        table.push(vec![
            year.year.to_string(),
            year.grond.map(wire).transpose()?.unwrap_or_default(),
            year.inhoudingsplichtig.to_string(),
        ]);
    }

    archive
        .csv(
            "vrijwilligersregeling.csv",
            &["jaar", "grond", "inhoudingsplichtig"],
            &table,
        )
        .await
}

/// The name of a value on the wire, as the database holds it.
fn wire(value: impl serde::Serialize) -> laravel::Result<String> {
    Ok(serde_json::to_value(value)?.as_str().unwrap_or_default().to_owned())
}
