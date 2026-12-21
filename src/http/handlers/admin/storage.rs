// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::admin::AdminDashboard;
use crate::http::table::{self, Dir, TableQuery};
use crate::models::{Admin, AdminDocumentStorage, AdminLogo, AdminVereniging};

/// The columns the storage list sorts on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    Naam,
    Boekjaar,
    Documenten,
    #[default]
    Opslag,
}

/// How the storage list sorts.
#[laravel::query]
pub struct StorageQuery {
    #[default]
    pub sort: Sort,
}

/// Searches the storage rows by the vereniging's name, marks a row far above the median, sorts
/// and pages them; returns the rows, the table state and the median over every row.
///
/// # Errors
///
/// Returns an error when the page does not fit in a `usize`.
pub fn listed(
    mut rows: Vec<AdminDocumentStorage>,
    table: &TableQuery,
    query: StorageQuery,
) -> laravel::Result<(Vec<Value>, Value, Option<i64>)> {
    let median = AdminDocumentStorage::median(&rows);
    let outlier = |bytes: i64| {
        median.is_some_and(|median| bytes > median.saturating_mul(AdminDocumentStorage::OUTLIER_TIMES_MEDIAN))
    };
    let wanted = table.search().map(str::to_lowercase);
    rows.retain(|row| {
        wanted
            .as_deref()
            .is_none_or(|wanted| row.name.to_lowercase().contains(wanted))
    });
    let sorted = table.sorted(query.sort, Dir::Desc);
    match sorted.column {
        Sort::Naam => sorted.sort_by(&mut rows, |row| table::natural(&row.name)),
        Sort::Boekjaar => sorted.sort_by(&mut rows, |row| row.starts_on),
        Sort::Documenten => sorted.sort_by(&mut rows, |row| row.documents),
        Sort::Opslag => sorted.sort_by(&mut rows, |row| row.stored_bytes),
    }
    let (rows, state) = table.page(rows, &sorted, serde_json::Map::new())?;
    let rows = rows
        .iter()
        .map(|row| {
            json!({
                "verenigingId": row.vereniging_id,
                "name": row.name,
                "boekjaarId": row.boekjaar_id,
                "startsOn": row.starts_on,
                "endsOn": row.ends_on,
                "documents": row.documents,
                "storedBytes": row.stored_bytes,
                "outlier": outlier(row.stored_bytes),
            })
        })
        .collect();
    Ok((rows, state, median))
}

/// Lists the storage the documents of each vereniging take per boekjaar as a data table, with the
/// median over every row and a mark on a row far above it (`docs/ARCHITECTURE.md` 4.1).
pub async fn index(
    session: Session,
    dashboard: Section<AdminDashboard>,
    Query(table): Query<TableQuery>,
    Query(query): Query<StorageQuery>,
) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let (rows, state, median) = listed(AdminDocumentStorage::all().await?, &table, query)?;

    Ok(inertia::render(
        "Admin/Opslag",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            median => median,
            outlierTimes => AdminDocumentStorage::OUTLIER_TIMES_MEDIAN,
            rows,
            table => state,
        },
    ))
}
