// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::{
    Admin, AdminAction, AdminAuditRecord, AdminLogo, AdminQuestion, AdminTakeoverRequest, AdminVereniging,
    SignupContact, VerenigingId, VerenigingStatus,
};

/// How the list of verenigingen sorts and narrows.
#[laravel::query]
pub struct ListQuery {
    #[default]
    pub sort: Sort,
    #[default]
    pub status: Vec<VerenigingStatus>,
}

/// The columns the list of verenigingen sorts on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Naam,
    Gebruikers,
    Boekingen,
    Documenten,
}

/// What the list shows of a vereniging: metadata only.
#[derive(Serialize)]
pub struct Listed {
    pub id: VerenigingId,
    pub name: String,
    pub status: VerenigingStatus,
    pub users: i64,
    pub journal_entries: i64,
    pub documents: i64,
}

/// Searches the verenigingen by name, filters them by status, counts each status, sorts and pages
/// them.
///
/// # Errors
///
/// Returns an error when the page does not fit in a `usize`.
pub fn listed(mut rows: Vec<Listed>, table: &TableQuery, query: ListQuery) -> laravel::Result<(Vec<Listed>, Value)> {
    let mut status = Facet::new(
        query.status,
        vec![
            VerenigingStatus::Active,
            VerenigingStatus::Suspended,
            VerenigingStatus::Rejected,
        ],
    );
    let wanted = table.search().map(str::to_lowercase);
    rows.retain(|row| {
        wanted
            .as_deref()
            .is_none_or(|wanted| row.name.to_lowercase().contains(wanted))
    });
    for row in &rows {
        status.count(&[row.status]);
    }
    rows.retain(|row| status.keeps(&[row.status]));
    let sorted = table.sorted(query.sort, Dir::Asc);
    match sorted.column {
        Sort::Naam => sorted.sort_by(&mut rows, |row| table::natural(&row.name)),
        Sort::Gebruikers => sorted.sort_by(&mut rows, |row| row.users),
        Sort::Boekingen => sorted.sort_by(&mut rows, |row| row.journal_entries),
        Sort::Documenten => sorted.sort_by(&mut rows, |row| row.documents),
    }
    let facets = serde_json::Map::from_iter([("status".to_owned(), status.json())]);
    table.page(rows, &sorted, facets)
}

/// Lists every vereniging past its signup as a data table, with its metadata only; the signups
/// waiting for review are on the Aanmeldingen page.
pub async fn index(
    session: Session,
    dashboard: Section<AdminDashboard>,
    Query(table): Query<TableQuery>,
    Query(query): Query<ListQuery>,
) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let verenigingen = AdminVereniging::query()
        .filter(AdminVereniging::status.ne(VerenigingStatus::Pending))
        .get()
        .await?
        .into_iter()
        .map(|vereniging| Listed {
            id: vereniging.id,
            name: vereniging.name,
            status: vereniging.status,
            users: vereniging.users,
            journal_entries: vereniging.journal_entries,
            documents: vereniging.documents,
        })
        .collect();
    let (rows, state) = listed(verenigingen, &table, query)?;

    Ok(inertia::render(
        "Admin/Verenigingen",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            rows,
            table => state,
        },
    ))
}

/// Shows the metadata of one vereniging with its signup and who applied, and records that the admin
/// opened it.
pub async fn show(
    session: Session,
    dashboard: Section<AdminDashboard>,
    vereniging: AdminVereniging,
) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    AdminAuditRecord::record(&admin, AdminAction::VerenigingViewed, Some(vereniging.id)).await?;
    let takeover = AdminTakeoverRequest::last(vereniging.id).await?;
    let questions = AdminQuestion::query()
        .filter(AdminQuestion::vereniging_id.eq(vereniging.id))
        .order_by(AdminQuestion::record_id.asc())
        .get()
        .await?;
    let contact = match &vereniging.contact {
        Some(sealed) => {
            let SignupContact {
                name,
                email,
                role_address,
                ..
            } = SignupContact::open(vereniging.id, sealed).await?;
            Some(serde_json::json!({ "name": name, "email": email, "role_address": role_address }))
        }
        None => None,
    };

    Ok(inertia::render(
        "Admin/Vereniging",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            vereniging => vereniging,
            takeover => takeover,
            questions => questions,
            contact => contact,
        },
    ))
}
