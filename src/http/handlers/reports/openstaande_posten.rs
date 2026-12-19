// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Openstaande posten: who owes the vereniging and whom it owes on a date, per relatie (#963).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;

use super::export::{Cell, Format, Table};
use crate::models::relatie::open_lines;
use crate::models::{LedgerPolicy, Locale, Open, OpenLine, User, today};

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
        Table::new(locale, "openstaandePosten", on.to_string())?.columns(&["relatie", "teOntvangen", "teBetalen"])?;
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

/// Sums what is open over the lines.
fn total(lines: &[OpenLine]) -> Open {
    Open {
        receivable: lines.iter().map(|line| line.open.receivable).sum(),
        payable: lines.iter().map(|line| line.open.payable).sum(),
    }
}
