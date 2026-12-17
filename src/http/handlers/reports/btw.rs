// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw overview: per rubriek of the aangifte omzetbelasting the omzet and the btw of one
//! tijdvak, from the lines with a btw-code. OpenCash reports the figures and never files them.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::account_name;
use super::export::{Cell, Format, Table};
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::report::{self, BtwFigure};
use crate::models::{Boekjaren, BtwStatus, LedgerPolicy, User, today};
use crate::rules::BtwForm;

/// Picks the tijdvak by its first day, the rubriek whose lines show, and the file to export to.
#[laravel::query]
pub struct BtwQuery {
    tijdvak: Option<Date>,
    rubriek: Option<String>,
    formaat: Option<Format>,
}

/// Shows the btw overview of a tijdvak, by default the one that holds today, else the latest; a
/// figure with lines behind it opens them. Only a vereniging that is or was btw-plichtig has one.
// NOTE: GSP OB aangifte & Suppletie 2025_3: 509406 (5a) sums the btw of rubrieken 1a to 4b, and
// 509408 is 509406 minus 509407 (5b); the layout comes from the generated BtwForm of the tijdvak.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<BtwQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let since = BtwStatus::plichtig_since(user.vereniging_id).await?.or_abort(404)?;
    let boekjaren = Boekjaren::of(user.vereniging_id, None).await?;
    let last = boekjaren
        .all
        .iter()
        .map(|boekjaar| boekjaar.ends_on)
        .max()
        .or_abort(404)?;
    let mut tijdvakken = report::btw_tijdvakken(since, last.max(since)).await?;
    tijdvakken.reverse();
    let today = today()?;
    let (from, to) = query
        .tijdvak
        .and_then(|asked| tijdvakken.iter().find(|(from, _)| *from == asked))
        .or_else(|| tijdvakken.iter().find(|(from, to)| *from <= today && today <= *to))
        .or_else(|| tijdvakken.first())
        .copied()
        .or_abort(404)?;
    let form = BtwForm::on(from).or_abort(404)?;
    let figures = report::btw_figures(user.vereniging_id, from, to).await?;
    let figure = |code: &str| figures.iter().find(|figure| figure.rubriek == code);
    let owed: i64 = figures
        .iter()
        .filter(|figure| !figure.rubriek.starts_with('5'))
        .map(|figure| figure.btw)
        .sum();
    let voorbelasting = figure("5b").map_or(0, |figure| figure.btw);
    let amounts = |code: &str| match code {
        "5a" => (0, owed),
        code => figure(code).map_or((0, 0), |figure: &BtwFigure| (figure.omzet, figure.btw)),
    };
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let mut table =
            Table::new(locale, "btw", format!("{from} – {to}"))?.columns(&["rubriek", "omzet", "btwAmount"])?;
        for rubriek in form.rubrieken() {
            let (omzet, btw) = amounts(rubriek.code);
            table.rows.push(vec![
                Cell::Text(format!("{} {}", rubriek.code, rubriek.label)),
                rubriek.omzet.map_or(Cell::Empty, |_| Cell::Cents(omzet)),
                rubriek.btw.map_or(Cell::Empty, |_| Cell::Cents(btw)),
            ]);
        }
        table.rows.push(vec![
            Cell::Text(table.text("totalBtw")?),
            Cell::Empty,
            Cell::Cents(owed - voorbelasting),
        ]);
        return Ok(table.download(format)?.into_response());
    }
    let href = |code: &str| format!("/rapporten/btw?tijdvak={from}&rubriek={code}");
    let sections: Vec<Value> = form
        .sections
        .iter()
        .map(|section| {
            let rows: Vec<Value> = section
                .rubrieken
                .iter()
                .map(|rubriek| {
                    let (omzet, btw) = amounts(rubriek.code);
                    json!({
                        "rubriek": rubriek.code,
                        "base": rubriek.omzet.map(|_| omzet),
                        "btw": rubriek.btw.map(|_| btw),
                        "href": figure(rubriek.code).is_some().then(|| href(rubriek.code)),
                    })
                })
                .collect();
            json!({ "section": section.number, "rows": rows })
        })
        .collect();
    let drill = match query.rubriek.as_deref().filter(|code| figure(code).is_some()) {
        Some(code) => {
            let lines: Vec<Value> = report::btw_lines(user.vereniging_id, code, from, to)
                .await?
                .into_iter()
                .map(|line| {
                    let number = boekjaren
                        .all
                        .iter()
                        .find(|boekjaar| boekjaar.starts_on <= line.booked_on && line.booked_on <= boekjaar.ends_on)
                        .map_or_else(
                            || line.number.to_string(),
                            |boekjaar| boekjaar.entry_number(line.number),
                        );
                    json!({
                        "id": line.journal_entry_id,
                        "date": line.booked_on,
                        "number": number,
                        "account": format!(
                            "{} {}",
                            line.account_number,
                            account_name(locale, &line.account_name, &line.account_name_en)
                        ),
                        "base": line.omzet,
                        "btw": line.btw,
                    })
                })
                .collect();
            Some(json!({ "rubriek": code, "lines": lines, "back": format!("/rapporten/btw?tijdvak={from}") }))
        }
        None => None,
    };
    let tijdvakken: Vec<Value> = tijdvakken
        .iter()
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();

    Ok(inertia::render(
        "Rapporten/Btw",
        props! {
            shell => home::shell(&user).await?,
            tijdvak => json!({ "from": from, "to": to }),
            tijdvakken,
            sections,
            total => owed - voorbelasting,
            drill,
        },
    )
    .into_response())
}
