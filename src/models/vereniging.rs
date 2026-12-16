// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db;
use laravel::model::model;

super::id! {
    /// Identifies a vereniging.
    VerenigingId
}

super::id! {
    /// Identifies a kostenplaats.
    KostenplaatsId
}

/// A vereniging: the tenant every other row belongs to.
#[model(table = "verenigingen")]
pub struct Vereniging {
    pub id: VerenigingId,
    pub name: String,
    /// The name in the vereniging's own sign-in link, `/v/<slug>`.
    pub slug: String,
}

impl Vereniging {
    /// Finds the vereniging of a sign-in link, before anyone is signed in.
    ///
    /// # Errors
    ///
    /// Returns a `404` when no vereniging has the slug, and the database's error.
    pub async fn by_slug(slug: &str) -> laravel::Result<Self> {
        // The policy `sign_in` shows the row whose slug the transaction names, and no other.
        db::transaction(async |_| {
            db::query!("SELECT set_config('opencash.slug', {slug}, true)")
                .statement()
                .await?;
            Self::query().filter(Self::slug.eq(slug)).first_or_fail().await
        })
        .await
    }
}

/// A kostenplaats (cost centre) of a vereniging.
#[model(table = "kostenplaatsen")]
pub struct Kostenplaats {
    pub id: KostenplaatsId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Three digits, unique in the vereniging; the penningmeester may renumber.
    pub number: i32,
    pub name: String,
    /// Whether the booking selects offer it; reports show it either way. Algemeen stays active.
    #[default]
    pub active: bool,
    /// Whether this is Algemeen, the kostenplaats of a result line that names none.
    #[default]
    pub standard: bool,
    /// Whether the overview shows it as a commissie; it grants no role, access or right.
    #[default]
    pub is_commissie: bool,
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
