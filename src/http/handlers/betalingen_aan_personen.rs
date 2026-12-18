// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register "Betalingen aan personen" of a calendar year: the payments, the year overview per
//! person against the limits of the vrijwilligersregeling, and the overview of uitbetalingen aan
//! derden (docs/ARCHITECTURE.md 6.1).

use std::collections::HashSet;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::http::handlers::reports::export::{Cell, Format, Table};
use crate::models::{
    Betaling, BetalingId, BetalingKind, Jaaroverzicht, LedgerPolicy, NewBetaling, Ontvanger, PersonYear, Register,
    User, Warning, today,
};
use crate::rules::{Uurnorm, VrijwilligersGrenzen};

/// The overview a download holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Overzicht {
    Register,
    Jaar,
    Ubd,
}

/// Picks the calendar year, and the overview and file to export to.
#[laravel::query]
pub struct RegisterQuery {
    jaar: Option<i16>,
    formaat: Option<Format>,
    overzicht: Option<Overzicht>,
}

/// Shows the register of the year, or downloads one of its overviews.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<RegisterQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let year = year_of(query.jaar)?;
    let register = Register::of(user.vereniging_id, year).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let table = match query.overzicht.unwrap_or(Overzicht::Register) {
            Overzicht::Register => register_table(&register, locale)?,
            Overzicht::Jaar => year_table(&register, locale)?,
            Overzicht::Ubd => ubd_table(&register, locale).await?,
        };
        return Ok(table.download(format)?.into_response());
    }

    let mut people = Vec::with_capacity(register.people.len());
    let mut counting = HashSet::new();
    for person in &register.people {
        let overview = overview_of(&register, person)?;
        if person.lines.iter().any(|line| line.kind.is_allowance()) {
            counting.insert(person.ontvanger.id);
        }
        people.push(json!({
            "id": person.ontvanger.id,
            "name": person.name,
            "adult": person.adult,
            "total": overview.total,
            "percent": overview.grenzen.map(|grenzen| percent(overview.total, grenzen.year_cents)),
            "status": status(&overview),
            "warnings": overview.warnings,
        }));
    }
    let names: std::collections::HashMap<_, _> = register
        .people
        .iter()
        .map(|person| (person.ontvanger.id, person.name.as_str()))
        .collect();
    let payments: Vec<Value> = register
        .betalingen
        .iter()
        .map(|betaling| {
            json!({
                "id": betaling.id,
                "recipient": names.get(&betaling.ontvanger_id),
                "ontvanger": betaling.ontvanger_id,
                "date": betaling.paid_on,
                "cents": betaling.cents,
                "firstMonth": betaling.first_month,
                "lastMonth": betaling.last_month,
                "kind": betaling.kind,
                "minutes": betaling.minutes,
                "counted": betaling.kind.is_allowance()
                    || (betaling.kind == BetalingKind::Kostenvergoeding && counting.contains(&betaling.ontvanger_id)),
            })
        })
        .collect();
    let mut ubd = None;
    if let Some(rows) = register.ubd()? {
        let mut shown = Vec::with_capacity(rows.len());
        for (person, cents) in rows {
            let (address, birth_date) = person.ontvanger.ubd_details().await?;
            shown.push(json!({
                "id": person.ontvanger.id,
                "name": person.name,
                "cents": cents,
                "address": address,
                "birthDate": birth_date,
            }));
        }
        ubd = Some(shown);
    }
    let can_edit = user.can(LedgerPolicy::configure, ()).await?;
    let (members, known) = if can_edit {
        choices(&user).await?
    } else {
        (Vec::new(), Vec::new())
    };
    let regeling = register.regeling.as_ref();

    Ok(inertia::render(
        "BetalingenAanPersonen/Index",
        props! {
            shell => home::shell(&user).await?,
            canEdit => can_edit,
            year,
            years => years(year)?,
            limits => limits(year),
            regeling => json!({
                "grond": regeling.and_then(|regeling| regeling.grond),
                "inhoudingsplichtig": regeling.is_some_and(|regeling| regeling.inhoudingsplichtig),
            }),
            notEligible => register.not_eligible(),
            people,
            payments,
            ubd,
            members,
            ontvangers => known,
        },
    )
    .into_response())
}

/// Records a payment to a person.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewBetaling>,
) -> laravel::Result<Redirect> {
    let year = form.date.year();
    Betaling::record(&user, form).await?;

    Ok(Redirect::to(format!("/betalingen-aan-personen?jaar={year}")))
}

/// Removes a payment recorded in error.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BetalingId>,
) -> laravel::Result<Redirect> {
    Betaling::remove(&user, id).await?;

    Ok(Redirect::back())
}

/// Returns the year asked for, or the current one.
///
/// # Errors
///
/// Returns a `404` for a year outside 2000 to 2100.
pub fn year_of(asked: Option<i16>) -> laravel::Result<i16> {
    let year = match asked {
        Some(year) => year,
        None => today()?.year(),
    };
    if (2000..=2100).contains(&year) {
        Ok(year)
    } else {
        Err(laravel::abort(404))
    }
}

/// Works out the year overview of a person in the register's year.
///
/// # Errors
///
/// Returns a `500` when a sum leaves the range of cents.
pub fn overview_of(register: &Register, person: &PersonYear) -> laravel::Result<Jaaroverzicht> {
    Jaaroverzicht::of(register.year, person.adult, &person.lines)
        .ok()
        .or_abort(500)
}

/// Returns the limits and hourly norms of `year` with their sources, or null for each that is not
/// published.
pub fn limits(year: i16) -> Value {
    json!({
        "grenzen": VrijwilligersGrenzen::of(year).map(|grenzen| json!({
            "month": grenzen.month_cents,
            "year": grenzen.year_cents,
            "source": grenzen.source,
        })),
        "uurnorm": Uurnorm::of(year).map(|norm| json!({
            "adult": norm.adult_cents,
            "young": norm.young_cents,
            "source": norm.source,
        })),
    })
}

/// The years the year switch offers: from 2024, the first the rules cover, to next year.
fn years(shown: i16) -> laravel::Result<Vec<i16>> {
    let next = today()?.year() + 1;
    Ok((shown.min(2024)..=next.max(shown)).rev().collect())
}

/// The worst warning of a year, as the list shows it.
fn status(overview: &Jaaroverzicht) -> &'static str {
    let has = |wanted: fn(&Warning) -> bool| overview.warnings.iter().any(wanted);
    if has(|w| matches!(w, Warning::Unknown)) {
        "unknown"
    } else if has(|w| matches!(w, Warning::OverYear)) {
        "overYear"
    } else if has(|w| matches!(w, Warning::OverMonth { .. })) {
        "overMonth"
    } else if has(|w| matches!(w, Warning::Near)) {
        "near"
    } else if has(|w| matches!(w, Warning::Hourly { .. })) {
        "hourly"
    } else {
        "within"
    }
}

/// The share of the year limit, in whole percents rounded down.
fn percent(total: i64, limit: i64) -> i64 {
    total.saturating_mul(100) / limit.max(1)
}

/// The members to link a payment to, and the people outside OpenCash already in the register.
async fn choices(user: &User) -> laravel::Result<(Vec<Value>, Vec<Value>)> {
    let mut members = Vec::new();
    for member in User::query()
        .filter(User::vereniging_id.eq(user.vereniging_id))
        .get()
        .await?
    {
        members.push(json!({ "value": member.id.to_string(), "label": member.person().await?.name }));
    }
    let mut known = Vec::new();
    for ontvanger in Ontvanger::query()
        .filter(Ontvanger::vereniging_id.eq(user.vereniging_id) & Ontvanger::user_id.is_null())
        .get()
        .await?
    {
        known.push(json!({ "value": ontvanger.id.to_string(), "label": ontvanger.decrypt_name().await? }));
    }
    let by_label = |a: &Value, b: &Value| a["label"].as_str().cmp(&b["label"].as_str());
    members.sort_by(by_label);
    known.sort_by(by_label);

    Ok((members, known))
}

fn register_table(register: &Register, locale: Locale) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "betalingenAanPersonen", register.year.to_string())?.columns(&[
        "recipient",
        "date",
        "kind",
        "months",
        "hours",
        "amount",
    ])?;
    for betaling in &register.betalingen {
        let name = register
            .people
            .iter()
            .find(|person| person.ontvanger.id == betaling.ontvanger_id)
            .map(|person| person.name.clone())
            .unwrap_or_default();
        table.rows.push(vec![
            Cell::Text(name),
            Cell::Text(betaling.paid_on.to_string()),
            Cell::Text(table.text(&format!("betalingKinds.{}", kind_key(betaling.kind)?))?),
            Cell::Text(months(betaling.first_month, betaling.last_month)),
            match betaling.minutes {
                Some(minutes) => Cell::Text(hours(minutes)),
                None => Cell::Empty,
            },
            Cell::Cents(betaling.cents),
        ]);
    }
    Ok(table)
}

fn year_table(register: &Register, locale: Locale) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "jaaroverzichtPersonen", register.year.to_string())?.columns(&[
        "recipient",
        "adult",
        "status",
        "total",
    ])?;
    for person in &register.people {
        let overview = overview_of(register, person)?;
        table.rows.push(vec![
            Cell::Text(person.name.clone()),
            Cell::Text(table.text(if person.adult { "yes" } else { "no" })?),
            Cell::Text(table.text(&format!("statuses.{}", status(&overview)))?),
            Cell::Cents(overview.total),
        ]);
    }
    Ok(table)
}

async fn ubd_table(register: &Register, locale: Locale) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "ubd", register.year.to_string())?.columns(&[
        "recipient",
        "address",
        "birthDate",
        "total",
    ])?;
    for (person, cents) in register.ubd()?.unwrap_or_default() {
        let (address, birth_date) = person.ontvanger.ubd_details().await?;
        let text = |value: Option<String>| value.map_or(Cell::Empty, Cell::Text);
        table.rows.push(vec![
            Cell::Text(person.name.clone()),
            text(address),
            text(birth_date),
            Cell::Cents(cents),
        ]);
    }
    Ok(table)
}

/// The key of a kind in the strings: its name on the wire.
fn kind_key(kind: BetalingKind) -> laravel::Result<String> {
    serde_json::to_value(kind)?.as_str().map(str::to_owned).or_abort(500)
}

fn months(first: laravel::time::civil::Date, last: laravel::time::civil::Date) -> String {
    let month = |date: laravel::time::civil::Date| format!("{:04}-{:02}", date.year(), date.month());
    if first == last {
        month(first)
    } else {
        format!("{} – {}", month(first), month(last))
    }
}

/// Writes minutes as hours with two decimals and a point: "12.50".
fn hours(minutes: i32) -> String {
    let hundredths = i64::from(minutes) * 100 / 60;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}
