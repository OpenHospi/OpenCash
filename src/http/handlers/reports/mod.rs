// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports under Rapporten. Every role reads them; the server computes every figure.

pub mod balans;
pub mod btw;
pub mod export;
pub mod grootboek;
pub mod kostenplaatsen;
pub mod saldibalans;
pub mod staat_van_baten_en_lasten;

use laravel::prelude::*;

use crate::http::handlers::language::Locale;
use crate::models::report::AccountSaldo;
use crate::models::{AccountId, AccountKind, BoekjaarId, Role, RoleKind, User, UserId, VerenigingId};

/// Picks the boekjaar a report shows, without one the boekjaar that holds today, and the file to
/// export it to.
#[laravel::query]
pub struct ReportQuery {
    boekjaar: Option<BoekjaarId>,
    formaat: Option<export::Format>,
}

/// Picks the Dutch or the English name of an account for the request's language.
fn account_name<'a>(locale: Locale, name: &'a str, name_en: &'a str) -> &'a str {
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

/// One account line of the balans or the staat, its amount on the side the report shows it.
#[derive(Debug, serde::Serialize)]
struct Line {
    /// The account; none for a line no account holds yet.
    id: Option<AccountId>,
    number: String,
    name: String,
    cents: i64,
}

/// The accounts of one RGS category under its heading.
#[derive(Debug, serde::Serialize)]
struct Group {
    #[serde(skip)]
    place: Option<usize>,
    heading: String,
    lines: Vec<Line>,
}

/// Groups the saldi of `kinds` as they show, after the omslagcode, under the categories of
/// `categories` in their order; a code without a category comes last under its own code. Each
/// amount is on the side of its kind.
fn groups(
    saldi: &[AccountSaldo],
    categories: &[(&str, &str, &str)],
    locale: Locale,
    kinds: &[AccountKind],
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for saldo in saldi {
        let (code, kind) = saldo.shown();
        if !kinds.contains(&kind) || saldo.cents == 0 {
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
        let line = Line {
            id: Some(saldo.account_id),
            number: saldo.number.clone(),
            name: account_name(locale, &saldo.name, &saldo.name_en).to_owned(),
            cents: if kind.debit_side() { saldo.cents } else { -saldo.cents },
        };
        match groups.iter_mut().find(|group| group.heading == heading) {
            Some(group) => group.lines.push(line),
            None => groups.push(Group {
                place,
                heading,
                lines: vec![line],
            }),
        }
    }
    groups.sort_by_key(|group| group.place.unwrap_or(usize::MAX));
    groups
}

/// Sums the lines of the groups.
fn total(groups: &[Group]) -> i64 {
    groups
        .iter()
        .flat_map(|group| &group.lines)
        .map(|line| line.cents)
        .sum()
}

/// Lists the names of the bestuurders in force, who sign the balans and the staat, by name.
///
/// # Errors
///
/// Returns the database's error, and a key error when a name does not decrypt.
// NOTE: BW 2:48 lid 1: the balans and the staat van baten en lasten "worden ondertekend door de
// bestuurders en commissarissen".
async fn bestuurders(vereniging: VerenigingId) -> laravel::Result<Vec<String>> {
    let ids: Vec<UserId> = Role::current()
        .filter(Role::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .filter(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur))
        .map(|role| role.user_id)
        .collect();
    let users = User::query().filter(User::vereniging_id.eq(vereniging)).get().await?;
    let mut names = Vec::with_capacity(ids.len());
    for user in users.iter().filter(|user| ids.contains(&user.id)) {
        names.push(user.person().await?.name);
    }
    names.sort();

    Ok(names)
}
