// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Authorizable;
use laravel::db;
use laravel::mail::Address;
use laravel::model::{create, model};
use laravel::prelude::*;

use crate::encryption::{self, KeyError};
use crate::models::{Role, VerenigingId};

super::id! {
    /// Identifies a user.
    UserId
}

/// A person's account in one vereniging. Its person fields are encrypted under the vereniging's
/// data key.
#[model]
pub struct User {
    pub id: UserId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub name: Vec<u8>,
    pub email: Vec<u8>,
    /// The blind index of the lower-case e-mail address, for sign-in and uniqueness.
    pub email_index: Vec<u8>,
}

/// The decrypted person fields of a [`User`].
#[derive(Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub email: String,
}

impl Authorizable for User {}

impl User {
    /// Creates a user in a vereniging, which must be the current one, with the person fields
    /// encrypted.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped, and a unique violation when
    /// the e-mail address is taken in the vereniging.
    pub async fn register(vereniging: VerenigingId, name: &str, email: &str) -> laravel::Result<Self> {
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('users_id_seq')")
            .scalar::<UserId>()
            .await?
            .or_abort(500)?;

        create!(User {
            id,
            vereniging_id: vereniging,
            name: encryption::encrypt(vereniging, &format!("users/{id}/name"), name.as_bytes()).await?,
            email: encryption::encrypt(vereniging, &format!("users/{id}/email"), email.as_bytes()).await?,
            email_index: Self::index_of_email(vereniging, email).await?,
        })
        .await
    }

    /// Returns the blind index that `email_index` holds for an e-mail address.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped.
    pub async fn index_of_email(vereniging: VerenigingId, email: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, "users.email", email.to_lowercase().as_bytes()).await
    }

    /// Decrypts the person fields.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when a field does not decrypt for this user.
    pub async fn person(&self) -> laravel::Result<Person> {
        let open = async |column: &str, value: &[u8]| -> laravel::Result<String> {
            let record = format!("users/{}/{column}", self.id);
            let plaintext = encryption::decrypt(self.vereniging_id, &record, value).await?;

            String::from_utf8(plaintext).map_err(|_| KeyError::Undecryptable.into())
        };

        Ok(Person {
            name: open("name", &self.name).await?,
            email: open("email", &self.email).await?,
        })
    }

    /// Returns the role the user holds in the whole vereniging, outside any commissie.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn vereniging_role(&self) -> laravel::Result<Option<Role>> {
        Role::query()
            .filter(Role::vereniging_id.eq(self.vereniging_id))
            .filter(Role::user_id.eq(self.id))
            .filter(Role::commissie_id.is_null())
            .first()
            .await
    }
}

impl From<&Person> for Address {
    fn from(person: &Person) -> Self {
        Address::new(&person.email).with_name(&person.name)
    }
}
