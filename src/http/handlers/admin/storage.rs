// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::models::{Admin, AdminDocumentStorage, AdminLogo, AdminVereniging};

/// Lists the storage the documents of each vereniging take per boekjaar, with the median over every
/// row and a mark on a row far above it (`docs/ARCHITECTURE.md` 4.1).
pub async fn index(session: Session, dashboard: Section<AdminDashboard>) -> laravel::Result<Page> {
    let admin = Admin::of(&session)?;
    let rows = AdminDocumentStorage::all().await?;
    let median = AdminDocumentStorage::median(&rows);
    let outlier = |bytes: i64| {
        median.is_some_and(|median| bytes > median.saturating_mul(AdminDocumentStorage::OUTLIER_TIMES_MEDIAN))
    };
    let rows: Vec<_> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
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

    Ok(inertia::render(
        "Admin/Opslag",
        props! {
            base => dashboard.base(),
            admin => admin.shown(),
            pendingCount => AdminVereniging::pending_count().await?,
            logoCount => AdminLogo::query().count().await?,
            median => median,
            outlierTimes => AdminDocumentStorage::OUTLIER_TIMES_MEDIAN,
            rows => rows,
        },
    ))
}
