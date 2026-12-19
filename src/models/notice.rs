// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The notices of the stichting's bestuur to the verenigingen: a data breach, a new sub-processor,
//! a new version of the verwerkersovereenkomst, the end of OpenCash, the yearly security summary.
//! The admin writes one; the app sends it inside each vereniging's own scope to every holder of
//! the penningmeester and bestuur roles and to the role address, so the admin never sees an
//! address (docs/ARCHITECTURE.md 4.1 and 4.13).

use laravel::db;
use laravel::model::model;

use crate::mail::NoticeMailingJob;
use crate::models::VerenigingId;

/// Marks that a notice was handed to the queue for a vereniging, so the next run hands it on once.
#[model(table = "notice_mailings")]
struct NoticeMailing {
    id: i64,
    notice_id: i64,
    #[default]
    vereniging_id: VerenigingId,
}

/// Hands every notice that is still due to the queue, one job per vereniging. A job queued twice
/// sends nothing twice, because each recipient is a row of its own.
///
/// # Errors
///
/// Returns the database's or the queue's error; the next run hands on what failed.
pub async fn send_due() -> laravel::Result<()> {
    let due = db::query!("SELECT notice_id, vereniging_id FROM admin_notices_due()")
        .select_as::<(i64, VerenigingId)>()
        .await?;
    for (notice, vereniging) in due {
        NoticeMailingJob { notice, vereniging }.dispatch().await?;
        vereniging
            .scope(async || {
                db::query!("INSERT INTO notice_mailings (notice_id) VALUES ({notice}) ON CONFLICT DO NOTHING")
                    .statement()
                    .await
                    .map(drop)
            })
            .await?;
    }

    Ok(())
}
