// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Openstaande posten: who owes the vereniging and whom it owes on a date, per relatie (#963).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;

use super::export::{Cell, Format, Table};
use crate::models::relatie::open_lines;
use crate::models::{LedgerPolicy, Locale, Open, OpenLine, Relatie, RelatieId, RelatieKind, User, VerenigingId, today};

/// Picks the date, without one today, and the file to export to.
#[laravel::query]
pub struct OpenstaandePostenQuery {
    datum: Option<Date>,
    formaat: Option<Format>,
}

/// Shows the open items per relatie on the date to every role that reads the books.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<OpenstaandePostenQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let datum = match query.datum {
        Some(datum) => datum,
        None => today()?,
    };
    let lines = open_lines(user.vereniging_id, datum).await?;
    if let Some(format) = query.formaat {
        return Ok(table(lines, datum, Locale::of(&request))?
            .download(format)?
            .into_response());
    }
    let total = total(&lines);

    Ok(inertia::render(
        "Rapporten/OpenstaandePosten",
        props! {
            datum,
            lines,
            total,
        },
    )
    .into_response())
}

/// Writes the open items `lines` holds on `on` with their totals as a table to export or to add to
/// the toelichting.
///
/// # Errors
///
/// Returns a `500` when the strings lack a key, and an error for an amount out of range.
pub(crate) fn table(lines: Vec<OpenLine>, on: Date, locale: Locale) -> laravel::Result<Table> {
    let mut table =
        Table::new(locale, "openstaandePosten", String::new())?.columns(&["relatie", "teOntvangen", "teBetalen"])?;
    table.boekjaar = format!("{} {}", table.text("per")?, table.long_date(on)?);
    let total = total(&lines);
    for line in lines {
        let name = match line.name {
            Some(name) => name,
            None => table.text("overig")?,
        };
        table.rows.push(vec![
            Cell::Text(name),
            Cell::Cents(Cents::new(line.open.receivable)?),
            Cell::Cents(Cents::new(line.open.payable)?),
        ]);
    }
    table.rows.push(vec![
        Cell::Text(table.text("total")?),
        Cell::Cents(Cents::new(total.receivable)?),
        Cell::Cents(Cents::new(total.payable)?),
    ]);

    Ok(table)
}

/// Writes the open items on `on` for the ALV-overzicht: the leden as one line with their number,
/// the leveranciers and sponsors by name, the other relaties and the lines without one as Overig,
/// and the total; none when nothing is open.
///
/// # Errors
///
/// Returns the database's error, a [`KeyError`](crate::encryption::KeyError), a `500` when the
/// strings lack a key and an error for an amount out of range.
// NOTE: owner decision on #1377 (2026-12-21): the ALV-overzicht goes to every member, so the leden
// stand as one total without names; declaraties still to pay belong to that total. The list by
// name stays under Rapporten › Openstaande posten.
pub(crate) async fn alv_table(vereniging: VerenigingId, on: Date, locale: Locale) -> laravel::Result<Option<Table>> {
    let lines = open_lines(vereniging, on).await?;
    if lines.is_empty() {
        return Ok(None);
    }
    let ids: Vec<RelatieId> = lines.iter().filter_map(|line| line.relatie).collect();
    let kinds: HashMap<RelatieId, RelatieKind> = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging) & Relatie::id.is_in(&ids))
        .get()
        .await?
        .into_iter()
        .map(|relatie| (relatie.id, relatie.kind))
        .collect();
    let mut table =
        Table::new(locale, "openstaandePosten", String::new())?.columns(&["relatie", "teOntvangen", "teBetalen"])?;
    table.boekjaar = format!("{} {}", table.text("per")?, table.long_date(on)?);
    let row = |name: String, open: Open| -> laravel::Result<Vec<Cell>> {
        Ok(vec![
            Cell::Text(name),
            Cell::Cents(Cents::new(open.receivable)?),
            Cell::Cents(Cents::new(open.payable)?),
        ])
    };
    let sum = total(&lines);
    let (mut leden, mut overig) = (Vec::new(), Vec::new());
    let mut named = Vec::new();
    for line in lines {
        match line.relatie.and_then(|id| kinds.get(&id)) {
            Some(RelatieKind::Lid) => leden.push(line),
            Some(RelatieKind::Leverancier | RelatieKind::Sponsor) => named.push(line),
            _ => overig.push(line),
        }
    }
    if !leden.is_empty() {
        let name = format!("{} ({})", table.text("leden")?, leden.len());
        table.rows.push(row(name, total(&leden))?);
    }
    for line in named {
        table.rows.push(row(line.name.unwrap_or_default(), line.open)?);
    }
    if !overig.is_empty() {
        table.rows.push(row(table.text("overig")?, total(&overig))?);
    }
    table.rows.push(row(table.text("total")?, sum)?);

    Ok(Some(table))
}

/// Sums what is open over the lines.
fn total(lines: &[OpenLine]) -> Open {
    Open {
        receivable: lines.iter().map(|line| line.open.receivable).sum(),
        payable: lines.iter().map(|line| line.open.payable).sum(),
    }
}
