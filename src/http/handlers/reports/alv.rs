// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The ALV-overzicht of a boekjaar as one download: a voorblad, the balans and the staat van
//! baten en lasten to sign, the begroting against the realisatie per kostenplaats, the begroting of
//! the next boekjaar when there is one, the toelichting and a line per bestuurder
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::IntoResponse;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde_json::json;

use super::export::{Bundle, Cell, Note, Part, Table};
use super::{
    ReportQuery, account_name, balans, kostenplaatsen, openstaande_posten, prior_boekjaar, staat_van_baten_en_lasten,
};
use crate::models::Locale;
use crate::models::{
    Asset, Begroting, Boekjaar, BoekjaarState, Boekjaren, LedgerPolicy, User, Vereniging, VerenigingId, VerenigingLogo,
    equity, today,
};

/// The begroting versions the overview shows: the one of the boekjaar, and the next boekjaar's
/// with its version when one was entered.
struct Begrotingen<'a> {
    current: Option<Begroting>,
    next: Option<(&'a Boekjaar, Begroting)>,
}

impl<'a> Begrotingen<'a> {
    /// Picks the adopted version, else the latest, of the boekjaar `boekjaren` shows and of the
    /// boekjaar after it.
    async fn of(boekjaren: &'a Boekjaren) -> laravel::Result<Self> {
        let shown = boekjaren.shown();
        let next = boekjaren
            .all
            .iter()
            .filter(|boekjaar| boekjaar.starts_on > shown.starts_on)
            .min_by_key(|boekjaar| boekjaar.starts_on);
        let next = match next {
            Some(boekjaar) => Begroting::current(boekjaar).await?.map(|version| (boekjaar, version)),
            None => None,
        };

        Ok(Self {
            current: Begroting::current(shown).await?,
            next,
        })
    }
}

/// Shows what the ALV-overzicht of the boekjaar holds to every role that reads the books, and
/// sends it as a PDF or an Excel workbook.
// NOTE: BW 2:48 lid 1: the bestuur presents the balans and the staat van baten en lasten with a
// toelichting to the ALV, signed by the bestuurders. The begroting against the realisatie comes
// from the statuten, not the law (decision on #1377, 2026-12-21).
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let begrotingen = Begrotingen::of(&boekjaren).await?;
    let locale = Locale::of(&request);
    if let Some(format) = query.formaat {
        let bundle = bundle(user.vereniging_id, &boekjaren, &begrotingen, locale).await?;
        return Ok(bundle.download(format)?.into_response());
    }
    let boekjaar = boekjaren.shown();
    let begroting = match &begrotingen.current {
        Some(version) => Some(json!({ "name": version.decrypt_name().await?, "adoptedOn": version.adopted_on })),
        None => None,
    };
    let next = match &begrotingen.next {
        Some((next, version)) => Some(json!({ "label": next.label(), "name": version.decrypt_name().await? })),
        None => None,
    };

    Ok(inertia::render(
        "Rapporten/AlvOverzicht",
        props! {
            state => boekjaar.state,
            vastgesteldOn => boekjaar.vastgesteld_on,
            begroting,
            next,
        },
    )
    .into_response())
}

/// Builds the ALV-overzicht of the boekjaar `boekjaren` shows from the tables of the reports, so
/// every figure equals the report it comes from.
///
/// # Errors
///
/// Returns the database's error, a [`KeyError`](crate::encryption::KeyError) and a `500` when the
/// strings lack a key.
async fn bundle(
    vereniging: VerenigingId,
    boekjaren: &Boekjaren,
    begrotingen: &Begrotingen<'_>,
    locale: Locale,
) -> laravel::Result<Bundle> {
    let boekjaar = boekjaren.shown();
    let mut balans = balans::table(boekjaren, locale).await?;
    let mut staat = staat_van_baten_en_lasten::table(boekjaren, locale).await?;
    balans.signed = false;
    staat.signed = false;
    let mut parts = vec![
        Part::Note(voorblad(vereniging, boekjaar, begrotingen, &balans).await?),
        Part::Table(balans),
        Part::Table(staat),
        Part::Table(
            kostenplaatsen::alv_table(
                boekjaar,
                begrotingen.current.as_ref(),
                prior_boekjaar(boekjaren),
                locale,
            )
            .await?,
        ),
    ];
    if let Some((next, version)) = &begrotingen.next {
        parts.push(Part::Table(
            kostenplaatsen::begroting_table(next, version, locale).await?,
        ));
    }
    let equity = equity_table(boekjaar, locale).await?;
    let note = Note {
        title: equity.text("grondslagen")?,
        text: grondslagen(vereniging, locale).await?,
        logo: None,
    };
    parts.push(Part::Note(note));
    let mut toelichting = vec![equity];
    let assets = assets_table(boekjaar, locale).await?;
    if !assets.rows.is_empty() {
        toelichting.push(assets);
    }
    toelichting.extend(openstaande_posten::alv_table(vereniging, boekjaar.ends_on, locale).await?);
    // NOTE: BW 2:48 lid 1: the bestuurders sign; their page closes the whole document.
    if let Some(last) = toelichting.last_mut() {
        last.signed = true;
    }
    parts.extend(toelichting.into_iter().map(Part::Table));
    let title = Table::new(locale, "alvOverzicht", String::new())?.title;

    Ok(Bundle {
        title,
        boekjaar: boekjaar.label(),
        parts,
    })
}

/// The voorblad: the vereniging, the boekjaar and its dates, where it stands ("Concept" while it
/// is open), the begroting version and the day the overview was made.
async fn voorblad(
    vereniging: VerenigingId,
    boekjaar: &Boekjaar,
    begrotingen: &Begrotingen<'_>,
    strings: &Table,
) -> laravel::Result<Note> {
    let name = Vereniging::query()
        .filter(Vereniging::id.eq(vereniging))
        .first_or_fail()
        .await?
        .name;
    let day = |date: Date| long_date(strings, date);
    let mut lines = vec![
        name,
        format!(
            "{} {}: {} {} {}",
            strings.text("boekjaar")?,
            boekjaar.label(),
            day(boekjaar.starts_on)?,
            strings.text("alv.until")?,
            day(boekjaar.ends_on)?,
        ),
        match (boekjaar.state, boekjaar.vastgesteld_on) {
            (BoekjaarState::Vastgesteld, Some(on)) => format!("{} {}", strings.text("alv.vastgesteld")?, day(on)?),
            (BoekjaarState::Open, _) => strings.text("alv.concept")?,
            _ => strings.text("alv.afgesloten")?,
        },
    ];
    if let Some(version) = &begrotingen.current {
        let status = match version.adopted_on {
            Some(on) => format!("{} {}", strings.text("alv.vastgesteld")?, day(on)?),
            None => strings.text("alv.voorlopig")?,
        };
        lines.push(format!(
            "{}: {}, {status}",
            strings.text("begroting")?,
            version.decrypt_name().await?
        ));
    }
    lines.push(format!("{} {}", strings.text("alv.made")?, day(today()?)?));

    Ok(Note {
        title: format!("{} {}", strings.text("alvOverzicht")?, boekjaar.label()),
        text: lines.join("\n"),
        logo: VerenigingLogo::newest(vereniging).await?.map(|logo| logo.image),
    })
}

/// Writes a date in full in the language of `strings`: "1 september 2026".
fn long_date(strings: &Table, date: Date) -> laravel::Result<String> {
    Ok(format!(
        "{} {} {}",
        date.day(),
        strings.text(&format!("monthNames.{}", date.month()))?,
        date.year()
    ))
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
// NOTE: BW 2:378 lid 1 names the movement of the eigen vermogen, BW 2:384 lid 1 the grondslagen.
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
        let amounts = [
            movement.begin,
            movement.added,
            movement.withdrawn,
            movement.moved,
            movement.end,
        ];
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
// NOTE: BW 2:368 lid 1 names the movement of the vaste activa.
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
            Cell::Cents(group.begin),
            Cell::Cents(group.bought),
            Cell::Cents(group.disposed),
            Cell::Cents(group.depreciated),
            Cell::Cents(group.end),
            Cell::Cents(group.cumulative),
        ]);
    }

    Ok(table)
}
