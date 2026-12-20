// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The dormancy of a vereniging where no role holder signs in: after 24 months one notice goes,
//! its Mollie connection ends and the Congressus sync stops, and everything else keeps working
//! (docs/ARCHITECTURE.md 4.11, "Inactief"). The retention schedule runs on; dormancy deletes
//! nothing.

use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::mail::DormancyMailing;
use crate::models::{MollieConnection, PontoConnection, RecommandConnection, Vereniging, VerenigingId, today};

/// The months without a role holder's sign-in after which the vereniging is dormant.
const DORMANT: i32 = 24;

/// The notice sent about a vereniging where no role holder signs in, so it goes once per last
/// sign-in.
#[model(table = "dormancy_notices")]
struct DormancyNotice {
    id: i64,
    #[default]
    vereniging_id: VerenigingId,
    since: Date,
}

impl Vereniging {
    /// Tells whether the vereniging is dormant: no role holder signed in for 24 months.
    ///
    /// # Errors
    ///
    /// Returns an error when the time zone database lacks Europe/Amsterdam.
    pub fn is_dormant(&self) -> laravel::Result<bool> {
        Ok(self.role_signed_in_on.checked_add(DORMANT.months())? <= today()?)
    }
}

/// Sends the notice to every vereniging that fell dormant and ends its Mollie connection.
///
/// # Errors
///
/// Returns the database's error, a [`crate::encryption::KeyError`], and the errors of ending a
/// Mollie connection; a later run finishes what failed.
pub async fn run() -> laravel::Result<()> {
    let signed_in_before = today()?.checked_sub(DORMANT.months())?;
    let due = db::query!("SELECT verenigingen_with_dormancy_due({signed_in_before})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        vereniging.scope(async || fall_asleep(vereniging).await).await?;
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"; #759 decision 5): one notice at 24 months, the
// Mollie token revoked; the Congressus sync checks the dormancy itself.
async fn fall_asleep(vereniging: VerenigingId) -> laravel::Result<()> {
    let since = Vereniging::find_or_fail(vereniging).await?.role_signed_in_on;
    MollieConnection::end_unattended(vereniging, "dormancy").await?;
    PontoConnection::end_unattended(vereniging, "dormancy").await?;
    RecommandConnection::end_unattended(vereniging, "dormancy").await?;
    let sent = DormancyNotice::query()
        .filter(DormancyNotice::vereniging_id.eq(vereniging))
        .filter(DormancyNotice::since.eq(since))
        .exists()
        .await?;
    if sent {
        return Ok(());
    }
    create!(DormancyNotice { since }).await?;

    DormancyMailing { vereniging, since }.dispatch().await.map(drop)
}
