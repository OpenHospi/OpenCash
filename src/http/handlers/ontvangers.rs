// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! One person of the register "Betalingen aan personen": the calendar year month by month against
//! the limits of that year, with their source (docs/ARCHITECTURE.md 6.1).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::betalingen_aan_personen::{limits, overview_of, year_of};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::http::handlers::reports::export::{Cell, Format, Table};
use crate::models::{AdultChoice, LedgerPolicy, Ontvanger, OntvangerId, Register, User};

/// Picks the calendar year and the file to export to.
#[laravel::query]
pub struct PersonQuery {
    jaar: Option<i16>,
    formaat: Option<Format>,
}

/// Shows the year overview of one person, or downloads it.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<OntvangerId>,
    Query(query): Query<PersonQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let ontvanger = Ontvanger::find_in(user.vereniging_id, id).await?;
    let year = year_of(query.jaar)?;
    let register = Register::of(user.vereniging_id, year).await?;
    let person = register
        .people
        .iter()
        .find(|person| person.ontvanger.id == ontvanger.id);
    let name = match person {
        Some(person) => person.name.clone(),
        None => ontvanger.decrypt_name().await?,
    };
    let adult = person.is_some_and(|person| person.adult);
    let overview = match person {
        Some(person) => Some(overview_of(&register, person)?),
        None => None,
    };
    let months = overview.as_ref().map_or([0; 12], |overview| overview.months);
    if let Some(format) = query.formaat {
        let mut table = Table::new(Locale::of(&request), "jaaroverzichtPersoon", year.to_string())?
            .columns(&["month", "counted"])?;
        table.title = format!("{} {name}", table.title);
        for (month, cents) in (1..).zip(months) {
            table.rows.push(vec![
                Cell::Text(table.text(&format!("monthNames.{month}"))?),
                Cell::Cents(cents),
            ]);
        }
        table.rows.push(vec![
            Cell::Text(table.text("total")?),
            Cell::Cents(overview.as_ref().map_or(0, |overview| overview.total)),
        ]);
        return Ok(table.download(format)?.into_response());
    }
    let payments: Vec<_> = register
        .betalingen
        .iter()
        .filter(|betaling| betaling.ontvanger_id == ontvanger.id)
        .map(|betaling| {
            json!({
                "id": betaling.id,
                "date": betaling.paid_on,
                "cents": betaling.cents,
                "firstMonth": betaling.first_month,
                "lastMonth": betaling.last_month,
                "kind": betaling.kind,
                "minutes": betaling.minutes,
            })
        })
        .collect();

    Ok(inertia::render(
        "BetalingenAanPersonen/Show",
        props! {
            shell => home::shell(&user).await?,
            canEdit => user.can(LedgerPolicy::configure, ()).await?,
            person => json!({ "id": ontvanger.id, "name": name, "adult": adult, "member": ontvanger.user_id.is_some() }),
            year,
            limits => limits(year),
            notEligible => register.not_eligible(),
            months,
            total => overview.as_ref().map_or(0, |overview| overview.total),
            warnings => overview.map(|overview| overview.warnings).unwrap_or_default(),
            payments,
        },
    )
    .into_response())
}

/// Records whether the person is 21 or older in a calendar year.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<OntvangerId>,
    Valid(choice): Valid<AdultChoice>,
) -> laravel::Result<Redirect> {
    Ontvanger::set_adult(&user, id, choice).await?;

    Ok(Redirect::back())
}
