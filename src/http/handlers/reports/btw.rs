// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw overview: per rubriek of the aangifte omzetbelasting the omzet and the btw of one
//! tijdvak, from the lines with a btw-code. OpenCash reports the figures and never files them.

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde_json::{Value, json};

use super::account_name;
use super::export::{Cell, Format, Table};
use crate::models::Locale;
use crate::models::report::{self, BtwFigure, Descriptions};
use crate::models::{
    BoekjaarPolicy, Boekjaren, BtwAangifte, BtwStatus, LedgerPolicy, User, Vereniging, VerenigingId, today,
};
use crate::rules::BtwForm;

/// Picks the tijdvak by its first day, the rubriek whose lines show, and the file to export to.
#[laravel::query]
pub struct BtwQuery {
    tijdvak: Option<Date>,
    rubriek: Option<String>,
    formaat: Option<Format>,
}

/// Shows the btw overview of a tijdvak, by default the one that holds today, else the latest, with
/// the btw-id and the tijdvak's aangegeven mark; a figure with lines behind it opens them. Only a
/// vereniging that is or was btw-plichtig has one.
// NOTE: the layout comes from the generated BtwForm of the tijdvak.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<BtwQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, None).await?;
    let (tijdvakken, (from, to)) = tijdvakken(user.vereniging_id, &boekjaren, query.tijdvak).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        return Ok(table(user.vereniging_id, (from, to), locale)
            .await?
            .download(format)?
            .into_response());
    }
    let form = BtwForm::on(from).or_abort(404)?;
    let overview = Overview::of(user.vereniging_id, from, to).await?;
    let figure = |code: &str| overview.figure(code);
    let href = |code: &str| format!("/rapporten/btw?tijdvak={from}&rubriek={code}");
    let sections: Vec<Value> = form
        .sections
        .iter()
        .map(|section| {
            let rows: Vec<Value> = section
                .rubrieken
                .iter()
                .map(|rubriek| {
                    let (omzet, btw) = overview.amounts(rubriek.code);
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
            let lines = report::btw_lines(user.vereniging_id, code, from, to).await?;
            let descriptions = Descriptions::of(user.vereniging_id, lines.iter().map(|line| &line.source)).await?;
            let lines = lines
                .into_iter()
                .map(|line| {
                    let boekjaar = boekjaren
                        .all
                        .iter()
                        .find(|boekjaar| boekjaar.starts_on <= line.booked_on && line.booked_on <= boekjaar.ends_on);
                    Ok(json!({
                        "id": line.source.entry(),
                        "date": line.booked_on,
                        "number": line.source.label(boekjaar),
                        "description": descriptions.get(&line.source)?,
                        "account": format!(
                            "{} {}",
                            line.account_number,
                            account_name(locale, &line.account_name, &line.account_name_en)
                        ),
                        "base": line.omzet,
                        "btw": line.btw,
                    }))
                })
                .collect::<laravel::Result<Vec<Value>>>()?;
            Some(json!({ "rubriek": code, "lines": lines, "back": format!("/rapporten/btw?tijdvak={from}") }))
        }
        None => None,
    };
    // The aangifte tijdvak over these dates and its mark; it starts later than the overview when
    // the btw-plicht began inside it, and is none when the vereniging was not btw-plichtig then.
    let aangifte = BtwAangifte::tijdvakken(user.vereniging_id, today()?)
        .await?
        .into_iter()
        .find(|tijdvak| tijdvak.starts_on <= to && from <= tijdvak.ends_on)
        .map(|tijdvak| {
            json!({
                "from": tijdvak.starts_on,
                "mark": tijdvak.aangifte.map(|id| {
                    json!({ "id": id, "on": tijdvak.aangegeven_on, "elsewhere": tijdvak.elsewhere })
                }),
            })
        });
    let tijdvakken: Vec<Value> = tijdvakken
        .iter()
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();

    Ok(inertia::render(
        "Rapporten/Btw",
        props! {
            tijdvak => json!({ "from": from, "to": to }),
            tijdvakken,
            sections,
            total => overview.total()?,
            drill,
            btwId => Vereniging::find_or_fail(user.vereniging_id).await?.decrypt_btw_id().await?,
            aangifte,
            canMark => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    )
    .into_response())
}

/// The figures of one tijdvak per rubriek, with the btw owed (5a) and the voorbelasting (5b).
// NOTE: GSP OB aangifte & Suppletie 2025_3: 509406 (5a) sums the btw of rubrieken 1a to 4b, and
// 509408 is 509406 minus 509407 (5b).
struct Overview {
    figures: Vec<BtwFigure>,
    owed: Cents,
    voorbelasting: Cents,
}

impl Overview {
    async fn of(vereniging: VerenigingId, from: Date, to: Date) -> laravel::Result<Self> {
        let figures = report::btw_figures(vereniging, from, to).await?;
        let owed = figures
            .iter()
            .filter(|figure| !figure.rubriek.starts_with('5'))
            .try_fold(Cents::ZERO, |sum, figure| sum.checked_add(figure.btw))?;
        let voorbelasting = figures
            .iter()
            .find(|figure| figure.rubriek == "5b")
            .map_or(Cents::ZERO, |figure| figure.btw);

        Ok(Self {
            figures,
            owed,
            voorbelasting,
        })
    }

    fn figure(&self, code: &str) -> Option<&BtwFigure> {
        self.figures.iter().find(|figure| figure.rubriek == code)
    }

    /// The omzet and the btw of a rubriek; 5a sums the btw of the rubrieken above it.
    fn amounts(&self, code: &str) -> (Cents, Cents) {
        match code {
            "5a" => (Cents::ZERO, self.owed),
            code => self
                .figure(code)
                .map_or(Default::default(), |figure| (figure.omzet, figure.btw)),
        }
    }

    /// The btw to pay, negative to get back.
    ///
    /// # Errors
    ///
    /// Returns an overflow when the difference does not fit.
    fn total(&self) -> laravel::Result<Cents> {
        Ok(self.owed.checked_sub(self.voorbelasting)?)
    }
}

/// Lists the btw tijdvakken of `vereniging`, the newest first, from the one it became btw-plichtig
/// in to the end of the last of its `boekjaren`, and picks `asked` by its first day, else the one that holds
/// today, else the latest.
///
/// # Errors
///
/// Returns a `404` for a vereniging that never was btw-plichtig, and the database's error.
pub(crate) async fn tijdvakken(
    vereniging: VerenigingId,
    boekjaren: &Boekjaren,
    asked: Option<Date>,
) -> laravel::Result<(Vec<(Date, Date)>, (Date, Date))> {
    let since = BtwStatus::plichtig_since(vereniging).await?.or_abort(404)?;
    let last = boekjaren
        .all
        .iter()
        .map(|boekjaar| boekjaar.ends_on)
        .max()
        .or_abort(404)?;
    let mut tijdvakken = report::btw_tijdvakken(since, last.max(since)).await?;
    tijdvakken.reverse();
    let today = today()?;
    let picked = asked
        .and_then(|asked| tijdvakken.iter().find(|(from, _)| *from == asked))
        .or_else(|| tijdvakken.iter().find(|(from, to)| *from <= today && today <= *to))
        .or_else(|| tijdvakken.first())
        .copied()
        .or_abort(404)?;

    Ok((tijdvakken, picked))
}

/// Writes the btw overview of the tijdvak from `from` to `to` as a table to export, the btw-id on
/// its first row.
///
/// # Errors
///
/// Returns a `404` when no form of the aangifte covers the tijdvak, the database's error and a
/// `500` when the strings lack a key.
pub(crate) async fn table(
    vereniging: VerenigingId,
    (from, to): (Date, Date),
    locale: Locale,
) -> laravel::Result<Table> {
    let form = BtwForm::on(from).or_abort(404)?;
    let overview = Overview::of(vereniging, from, to).await?;
    let mut table = Table::new(locale, "btw", format!("{from} – {to}"))?.columns(&["rubriek", "omzet", "btwAmount"])?;
    if let Some(btw_id) = Vereniging::find_or_fail(vereniging).await?.decrypt_btw_id().await? {
        table.rows.push(vec![
            Cell::Text(format!("{} {btw_id}", table.text("btwId")?)),
            Cell::Empty,
            Cell::Empty,
        ]);
    }
    for rubriek in form.rubrieken() {
        let (omzet, btw) = overview.amounts(rubriek.code);
        table.rows.push(vec![
            Cell::Text(format!("{} {}", rubriek.code, rubriek.label)),
            rubriek.omzet.map_or(Cell::Empty, |_| Cell::Cents(omzet)),
            rubriek.btw.map_or(Cell::Empty, |_| Cell::Cents(btw)),
        ]);
    }
    table.rows.push(vec![
        Cell::Text(table.text("totalBtw")?),
        Cell::Empty,
        Cell::Cents(overview.total()?),
    ]);

    Ok(table)
}
