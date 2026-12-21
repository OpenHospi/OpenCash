// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Alle declaraties: every declaratie of a boekjaar, for whoever reads them all.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::declaraties::DECLARATIES;
use crate::http::handlers::te_verwerken;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::{BoekjaarId, Boekjaren, Declaratie, DeclaratieId, DeclaratieStatus, User, UserId};

/// Picks the boekjaar, by the date of the expense, the sort and the facets: the statuses and the
/// people who submitted.
#[laravel::query]
pub struct OverviewQuery {
    pub boekjaar: Option<BoekjaarId>,
    #[default]
    pub sort: Sort,
    #[default]
    pub status: Vec<DeclaratieStatus>,
    #[default]
    pub persoon: Vec<UserId>,
}

/// The columns the declaraties sort on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Datum,
    Omschrijving,
    Persoon,
    Bedrag,
    Status,
}

/// A declaratie the list shows.
#[derive(Serialize)]
pub struct Row {
    id: DeclaratieId,
    href: String,
    date: Date,
    person: String,
    description: String,
    cents: i64,
    /// The IBAN in groups of four, or none once it was removed.
    iban: Option<String>,
    status: DeclaratieStatus,
    #[serde(skip)]
    submitted_by: UserId,
}

/// Lists every declaratie of the boekjaar with its submitter, amount, IBAN and status as a data
/// table: searched on description and person, narrowed by status and person, the newest first.
// NOTE: BW 2:48 lid 2: the kascommissie checks the decided declaraties as well as the waiting ones.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(table): Query<TableQuery>,
    Query(query): Query<OverviewQuery>,
) -> laravel::Result<Page> {
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let found = Declaratie::of_boekjaar(&user, boekjaren.shown(), None).await?;
    let mut names = HashMap::new();
    let mut all = Vec::with_capacity(found.len());
    for declaratie in found {
        if let Entry::Vacant(slot) = names.entry(declaratie.submitted_by) {
            let submitter = User::query()
                .filter(User::vereniging_id.eq(user.vereniging_id) & User::id.eq(declaratie.submitted_by))
                .first_or_fail()
                .await?;
            slot.insert(submitter.person().await?.name);
        }
        all.push(Row {
            id: declaratie.id,
            href: format!("{DECLARATIES}/{}", declaratie.id),
            date: declaratie.spent_on,
            person: names.get(&declaratie.submitted_by).cloned().unwrap_or_default(),
            description: declaratie.decrypt_description().await?,
            cents: declaratie.cents.get(),
            iban: declaratie
                .payee()
                .await?
                .map(|payee| te_verwerken::grouped(&payee.iban)),
            status: declaratie.status,
            submitted_by: declaratie.submitted_by,
        });
    }
    let mut people: Vec<(UserId, String)> = names.into_iter().collect();
    people.sort_by_cached_key(|(_, name)| table::natural(name));
    let mut status = Facet::of(query.status);
    let mut persoon = Facet::new(query.persoon, people.iter().map(|(id, _)| *id).collect());
    let wanted = table.search().map(str::to_lowercase);
    let mut rows = Vec::new();
    for row in all {
        if wanted.as_deref().is_some_and(|wanted| {
            !row.description.to_lowercase().contains(wanted) && !row.person.to_lowercase().contains(wanted)
        }) {
            continue;
        }
        let keeps = [status.keeps(&[row.status]), persoon.keeps(&[row.submitted_by])];
        if table::others(&keeps, 0) {
            status.count(&[row.status]);
        }
        if table::others(&keeps, 1) {
            persoon.count(&[row.submitted_by]);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(row);
        }
    }
    let sorted = table.sorted(query.sort, Dir::Desc);
    match sorted.column {
        // The rows come the newest expense first.
        Sort::Datum if sorted.dir == Dir::Asc => rows.reverse(),
        Sort::Datum => {}
        Sort::Omschrijving => sorted.sort_by(&mut rows, |row| table::natural(&row.description)),
        Sort::Persoon => sorted.sort_by(&mut rows, |row| table::natural(&row.person)),
        Sort::Bedrag => sorted.sort_by(&mut rows, |row| row.cents),
        Sort::Status => sorted.sort_by(&mut rows, |row| row.status as u8),
    }
    let facets = serde_json::Map::from_iter([
        ("status".to_owned(), status.json()),
        ("persoon".to_owned(), persoon.json()),
    ]);
    let (rows, state) = table.page(rows, &sorted, facets)?;

    Ok(inertia::render(
        "Declaraties/Alle",
        props! {
            people => people
                .into_iter()
                .map(|(id, name)| json!({ "id": id, "name": name }))
                .collect::<Vec<_>>(),
            rows,
            table => state,
        },
    ))
}
