// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports under Rapporten. Every role reads them; the server computes every figure.

pub mod balans;
pub mod btw;
pub mod export;
pub mod grootboek;
pub mod herziening;
pub mod kostenplaatsen;
pub mod openstaande_posten;
pub mod reserves;
pub mod saldibalans;
pub mod staat_van_baten_en_lasten;

use std::collections::HashMap;

use laravel::prelude::*;

use crate::models::Locale;
use crate::models::report::{self, AccountSaldo};
use crate::models::{AccountId, AccountKind, Boekjaar, BoekjaarId, Boekjaren, Role, RoleKind, VerenigingId};
use opencash_money::Cents;

/// Picks the boekjaar a report shows, without one the boekjaar that holds today, and the file to
/// export it to.
#[laravel::query]
pub struct ReportQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Option<export::Format>,
}

/// Picks the Dutch or the English name of an account for the request's language.
pub(crate) fn account_name<'a>(locale: Locale, name: &'a str, name_en: &'a str) -> &'a str {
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

/// One account line of the balans or the staat, its amount on the side the report shows it, and
/// the amount of the prior year when the report has one.
#[derive(Debug, serde::Serialize)]
struct Line {
    /// The account; none for a line no account holds yet.
    id: Option<AccountId>,
    number: String,
    name: String,
    cents: Cents,
    previous: Option<Cents>,
}

/// The accounts of one RGS category under its heading.
#[derive(Debug, serde::Serialize)]
struct Group {
    #[serde(skip)]
    place: Option<usize>,
    heading: String,
    lines: Vec<Line>,
}

/// What the column of the prior year holds: the boekjaar before, or for a first boekjaar its
/// beginbalans or the boekjaar of its read-in XAF; none when OpenCash has neither.
#[derive(Clone, Copy, Debug)]
enum Prior<'a> {
    Boekjaar(&'a Boekjaar),
    Beginbalans,
    /// The `fiscalYear` of the XAF the beginbalans was read from.
    Imported(&'a str),
}

impl Prior<'_> {
    /// Describes the column for the page: `{ "label": "2025-2026" }`, `{ "beginbalans": true }`.
    fn props(prior: Option<&Self>) -> serde_json::Value {
        match prior {
            Some(Self::Boekjaar(boekjaar)) => serde_json::json!({ "label": boekjaar.label() }),
            Some(Self::Beginbalans) => serde_json::json!({ "beginbalans": true }),
            Some(Self::Imported(label)) => serde_json::json!({ "label": label }),
            None => serde_json::Value::Null,
        }
    }
}

/// Returns the boekjaar right before the one `boekjaren` shows, if OpenCash holds it.
// NOTE: BW 2:363 lid 5: "Zoveel mogelijk wordt bij iedere post van de jaarrekening het bedrag van
// het voorafgaande boekjaar vermeld"; for a vereniging under BW 2:48 lid 1 it is good practice.
fn prior_boekjaar(boekjaren: &Boekjaren) -> Option<&Boekjaar> {
    let shown = boekjaren.shown();
    boekjaren
        .all
        .iter()
        .filter(|boekjaar| boekjaar.starts_on < shown.starts_on)
        .max_by_key(|boekjaar| boekjaar.starts_on)
}

/// The saldo of each account at the end of the boekjaar before the one `boekjaren` shows, debit
/// positive, with the column that names that boekjaar; none when no boekjaar before holds a saldo.
async fn previous_saldi(boekjaren: &Boekjaren) -> laravel::Result<(serde_json::Value, HashMap<AccountId, Cents>)> {
    let Some(prior) = prior_boekjaar(boekjaren) else {
        return Ok((serde_json::Value::Null, HashMap::new()));
    };
    let saldi = report::saldi(prior, boekjaren.shown()).await?;
    if saldi.is_empty() {
        return Ok((serde_json::Value::Null, HashMap::new()));
    }

    Ok((
        Prior::props(Some(&Prior::Boekjaar(prior))),
        saldi.iter().map(|saldo| (saldo.account_id, saldo.cents)).collect(),
    ))
}

/// Groups the saldi of `kinds` as they show, after the omslagcode, under the categories of
/// `categories` in their order; a code without a category comes last under its own code. Each
/// amount is on the side of its kind. The saldi of the prior year, when given, join each account
/// by its id: an account compares under its RGS code of today, on the side its saldo had in that
/// year.
fn groups(
    saldi: &[AccountSaldo],
    previous: Option<&[AccountSaldo]>,
    categories: &[(&str, &str, &str)],
    locale: Locale,
    kinds: &[AccountKind],
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let years = saldi
        .iter()
        .map(|saldo| (saldo, false))
        .chain(previous.into_iter().flatten().map(|saldo| (saldo, true)));
    for (saldo, prior) in years {
        let (code, kind) = saldo.shown();
        if !kinds.contains(&kind) || saldo.cents == Cents::ZERO {
            continue;
        }
        let place = crate::models::report::category(categories, code);
        let heading = place.map_or_else(
            || code.get(..4).unwrap_or(code).to_owned(),
            |place| {
                let (_, nl, en) = categories[place];
                account_name(locale, nl, en).to_owned()
            },
        );
        let cents = if kind.debit_side() {
            saldo.cents
        } else {
            saldo.cents.negated()
        };
        let at = match groups.iter().position(|group| group.heading == heading) {
            Some(at) => at,
            None => {
                groups.push(Group {
                    place,
                    heading,
                    lines: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[at];
        match group.lines.iter_mut().find(|line| line.id == Some(saldo.account_id)) {
            Some(line) if prior => line.previous = Some(cents),
            Some(line) => line.cents = cents,
            None => group.lines.push(Line {
                id: Some(saldo.account_id),
                number: saldo.number.clone(),
                name: account_name(locale, &saldo.name, &saldo.name_en).to_owned(),
                cents: if prior { Cents::ZERO } else { cents },
                previous: prior.then_some(cents),
            }),
        }
    }
    for group in &mut groups {
        if previous.is_some() {
            for line in &mut group.lines {
                line.previous.get_or_insert(Cents::ZERO);
            }
        }
        group.lines.sort_by(|a, b| a.number.cmp(&b.number));
    }
    groups.sort_by_key(|group| group.place.unwrap_or(usize::MAX));
    groups
}

/// Sums the lines of the groups, this year and the prior year when the groups have one.
///
/// # Errors
///
/// Returns an overflow when the lines do not add up.
fn total(groups: &[Group]) -> laravel::Result<(Cents, Option<Cents>)> {
    let lines = || groups.iter().flat_map(|group| &group.lines);
    let current = lines().try_fold(Cents::ZERO, |sum, line| sum.checked_add(line.cents))?;
    let previous = if lines().any(|line| line.previous.is_some()) {
        Some(
            lines()
                .filter_map(|line| line.previous)
                .try_fold(Cents::ZERO, Cents::checked_add)?,
        )
    } else {
        None
    };

    Ok((current, previous))
}

/// Lists the names of the bestuurders in force, who sign the balans and the staat, by name.
///
/// # Errors
///
/// Returns the database's error, and a key error when a name does not decrypt.
// NOTE: BW 2:48 lid 1: the balans and the staat van baten en lasten "worden ondertekend door de
// bestuurders en commissarissen".
async fn bestuurders(vereniging: VerenigingId) -> laravel::Result<Vec<String>> {
    let users = Role::holders(vereniging, &RoleKind::BESTUUR).await?;
    let mut names = Vec::with_capacity(users.len());
    for user in &users {
        names.push(user.person().await?.name);
    }
    names.sort();

    Ok(names)
}
