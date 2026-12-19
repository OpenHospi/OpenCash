// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::encryption::{self, KeyError};
use crate::models::{Draft, LedgerPolicy, User, UserId, VerenigingId};

super::id! {
    /// Identifies a concept.
    ConceptId
}

/// A booking form its author saved without posting it (docs/ARCHITECTURE.md 4.12). Only the author
/// sees it; it has no number and changes freely until Boeken posts it.
#[model(table = "concepts")]
pub struct Concept {
    pub id: ConceptId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// The form as JSON, encrypted under the vereniging's key as record `concepts/<id>/form`.
    pub form: Vec<u8>,
    #[default]
    pub saved_at: Timestamp,
}

impl Concept {
    /// Saves a form as a new concept of `actor`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a [`KeyError`].
    pub async fn save(actor: &User, draft: &Draft) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('concepts_id_seq')")
            .scalar::<ConceptId>()
            .await?
            .or_abort(500)?;

        create!(Self {
            id,
            vereniging_id: actor.vereniging_id,
            user_id: actor.id,
            form: seal(actor.vereniging_id, id, draft).await?,
        })
        .await
    }

    /// Finds a concept of `actor`; another user's concept does not exist for them.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a `404` for a concept of another user or
    /// vereniging.
    pub async fn of(actor: &User, id: ConceptId) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::user_id.eq(actor.id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Lists the concepts of `actor`, the last saved first.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book.
    pub async fn mine(actor: &User) -> laravel::Result<Vec<Self>> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::user_id.eq(actor.id))
            .order_by(Self::saved_at.desc())
            .order_by(Self::id.desc())
            .get()
            .await
    }

    /// Counts the concepts of `user`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn count_of(user: &User) -> laravel::Result<u64> {
        Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id) & Self::user_id.eq(user.id))
            .count()
            .await
    }

    /// Replaces the saved form.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`].
    pub async fn change(&mut self, draft: &Draft) -> laravel::Result<()> {
        let form = seal(self.vereniging_id, self.id, draft).await?;
        let saved_at = laravel::now().timestamp();
        update!(self { form, saved_at }).await.map(drop)
    }

    /// Deletes the concept.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn remove(self) -> laravel::Result<()> {
        Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::id.eq(self.id))
            .delete()
            .await
            .map(drop)
    }

    /// Decrypts the saved form.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the form does not decrypt for this concept.
    pub async fn draft(&self) -> laravel::Result<Draft> {
        let plaintext = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("concepts", self.id, "form"),
            &self.form,
        )
        .await?;

        serde_json::from_slice(&plaintext).map_err(|_| KeyError::Undecryptable.into())
    }
}

async fn seal(vereniging: VerenigingId, id: ConceptId, draft: &Draft) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(
        vereniging,
        &encryption::record("concepts", id, "form"),
        &serde_json::to_vec(draft)?,
    )
    .await
}
