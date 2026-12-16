// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db;
use laravel::model::model;

super::id! {
    /// Identifies a vereniging.
    VerenigingId
}

super::id! {
    /// Identifies a commissie.
    CommissieId
}

/// A vereniging: the tenant every other row belongs to.
#[model(table = "verenigingen")]
pub struct Vereniging {
    pub id: VerenigingId,
    pub name: String,
}

/// A commissie of a vereniging.
#[model]
pub struct Commissie {
    pub id: CommissieId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub name: String,
    /// Whether this is Algemeen, the commissie of a result line that names none.
    #[default]
    pub standard: bool,
}

impl VerenigingId {
    /// Runs a request or a job inside this vereniging, in one transaction.
    ///
    /// Every query on the default connection joins the transaction, and row-level security shows
    /// it this vereniging only. The setting ends with the transaction, so a pooled connection
    /// never carries it to its next user.
    ///
    /// # Errors
    ///
    /// Returns the error of `work` after rolling back, or the database's error.
    pub async fn scope<T>(self, work: impl AsyncFnOnce() -> laravel::Result<T>) -> laravel::Result<T> {
        db::transaction(async |_| {
            let outer = db::query!("SELECT current_setting('opencash.vereniging_id', true)")
                .scalar::<Option<String>>()
                .await?
                .flatten()
                .unwrap_or_default();
            set_current(&self.to_string()).await?;
            let result = work().await?;
            // A nested scope shares the outer transaction, which must get its own vereniging back.
            set_current(&outer).await?;

            Ok(result)
        })
        .await
    }
}

async fn set_current(id: &str) -> laravel::Result<()> {
    db::query!("SELECT set_config('opencash.vereniging_id', {id}, true)")
        .statement()
        .await
        .map(drop)
}
