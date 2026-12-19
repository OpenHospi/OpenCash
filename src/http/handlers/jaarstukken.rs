// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The jaarstukken of a boekjaar as one download: the balans and the staat van baten en lasten to
//! sign, and the toelichting: the grondslagen, the figures OpenCash holds and the open items per
//! relatie (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::prelude::*;
use opencash_money::Cents;

use crate::http::handlers::reports::account_name;
use crate::http::handlers::reports::export::{Bundle, Cell, Format, Note, Part, Table};
use crate::http::handlers::reports::{balans, openstaande_posten, staat_van_baten_en_lasten};
use crate::models::Locale;
use crate::models::relatie::open_lines;
use crate::models::{Asset, Boekjaar, BoekjaarId, Boekjaren, LedgerPolicy, User, Vereniging, VerenigingId, equity};

/// Picks the boekjaar and the file.
#[laravel::query]
pub struct JaarstukkenQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Format,
}

/// Sends the jaarstukken of the boekjaar to every role that reads the books. Beyond the
/// grondslagen, OpenCash writes no toelichting or bestuursverslag text; the bestuur adds its own.
// NOTE: BW 2:48 lid 1: the bestuur presents the balans and the staat van baten en lasten with a
// toelichting, signed by the bestuurders; BW 2:378 lid 1 and 2:368 lid 1 name the movements, BW
// 2:384 lid 1 the grondslagen.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<JaarstukkenQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let locale = Locale::of(&request);
    let boekjaar = boekjaren.shown();
    let equity = equity_table(boekjaar, locale).await?;
    let title = equity.text("jaarstukken")?;
    let note = Note {
        title: equity.text("grondslagen")?,
        text: grondslagen(user.vereniging_id, locale).await?,
    };
    let mut parts = vec![
        Part::Table(balans::table(&boekjaren, locale).await?),
        Part::Table(staat_van_baten_en_lasten::table(&boekjaren, locale).await?),
        Part::Note(note),
        Part::Table(equity),
    ];
    let assets = assets_table(boekjaar, locale).await?;
    if !assets.rows.is_empty() {
        parts.push(Part::Table(assets));
    }
    // NOTE: #963 (owner, 2026-12-19): the toelichting lists who owes the vereniging and whom it
    // owes at the balansdatum, so the debiteuren and crediteuren of the balans add up per relatie.
    let open = open_lines(user.vereniging_id, boekjaar.ends_on).await?;
    if !open.is_empty() {
        parts.push(Part::Table(openstaande_posten::table(open, boekjaar.ends_on, locale)?));
    }
    let bundle = Bundle {
        title,
        boekjaar: boekjaar.label(),
        parts,
    };

    Ok(bundle.download(query.formaat)?.into_response())
}

/// The grondslagen of the toelichting: the text the penningmeester wrote, or OpenCash's sentence
/// in `locale`.
///
/// # Errors
///
/// Returns the error of reading the text, and a `500` when the strings lack the sentence.
pub(crate) async fn grondslagen(vereniging: VerenigingId, locale: Locale) -> laravel::Result<String> {
    match Vereniging::own_grondslagen(vereniging).await? {
        Some(text) => Ok(text),
        None => Table::new(locale, "grondslagen", String::new())?.text("grondslagenDefault"),
    }
}

/// Writes the movement of every reserve and of the result in the boekjaar, with the totals of the
/// eigen vermogen.
async fn equity_table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "verloopEigenVermogen", boekjaar.label())?.columns(&[
        "account",
        "beginsaldo",
        "toevoegingen",
        "onttrekkingen",
        "overboekingen",
        "eindsaldo",
    ])?;
    let mut totals = [Cents::ZERO; 5];
    for row in equity(boekjaar).await? {
        let movement = row.movement;
        let mut amounts = [Cents::ZERO; 5];
        for (amount, cents) in amounts.iter_mut().zip([
            movement.begin,
            movement.added,
            movement.withdrawn,
            movement.moved,
            movement.end,
        ]) {
            *amount = Cents::new(cents)?;
        }
        for (total, amount) in totals.iter_mut().zip(amounts) {
            *total = total.checked_add(amount)?;
        }
        let name = if row.number.is_empty() {
            table.text("resultBoekjaar")?
        } else {
            format!("{} {}", row.number, account_name(locale, &row.name, &row.name_en))
        };
        table.rows.push(
            std::iter::once(Cell::Text(name))
                .chain(amounts.map(Cell::Cents))
                .collect(),
        );
    }
    let label = table.text("total")?;
    table.rows.push(
        std::iter::once(Cell::Text(label))
            .chain(totals.map(Cell::Cents))
            .collect(),
    );

    Ok(table)
}

/// Writes the movement of every asset group in the boekjaar.
async fn assets_table(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Table> {
    let mut table = Table::new(locale, "verloopVasteActiva", boekjaar.label())?.columns(&[
        "account",
        "boekwaardeBegin",
        "investeringen",
        "desinvesteringen",
        "afschrijvingen",
        "boekwaardeEind",
        "cumulatief",
    ])?;
    for group in Asset::overview(boekjaar).await? {
        table.rows.push(vec![
            Cell::Text(format!(
                "{} {}",
                group.number,
                account_name(locale, &group.name, &group.name_en)
            )),
            Cell::Cents(Cents::new(group.begin)?),
            Cell::Cents(Cents::new(group.bought)?),
            Cell::Cents(Cents::new(group.disposed)?),
            Cell::Cents(Cents::new(group.depreciated)?),
            Cell::Cents(Cents::new(group.end)?),
            Cell::Cents(Cents::new(group.cumulative)?),
        ]);
    }

    Ok(table)
}
