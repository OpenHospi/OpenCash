// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticatable, UserProvider};
use laravel::container::singleton;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::mail::{self, Address, Mailable};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::url;

use serde_json::Value;

use crate::encryption::{self, KeyError};
use crate::http::handlers::language::Locale;
use crate::http::handlers::{invitations, vereniging_sign_in};
use crate::models::{PasskeyError, Role, Vereniging, VerenigingId};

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
    /// When the user ended every own session; a session signed in before then is over.
    pub sessions_ended_at: Option<Timestamp>,
    /// The language the user last chose in the interface, encrypted; without one, Dutch.
    pub locale: Option<Vec<u8>>,
}

/// The decrypted person fields of a [`User`].
#[derive(Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub email: String,
}

// NOTE: ASVS 5.0 6.3.6: nobody signs in by e-mail or password, so the session guard holds a user
// without either; sign-in is a passkey (`passkeys.rs`).
impl Authenticatable for User {
    type Id = UserId;

    fn auth_id(&self) -> UserId {
        self.id
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

/// Finds the signed-in user for the session guard.
///
/// Each signed-in request runs in the vereniging its session names (`scope_to_vereniging`), so
/// row-level security finds the user only there; outside it nobody is signed in.
#[singleton]
pub struct Users;

impl UserProvider for Users {
    type User = User;

    async fn find(&self, id: &UserId) -> laravel::Result<Option<User>> {
        User::find(*id).await
    }

    async fn find_for_login(&self, _: &str) -> laravel::Result<Option<User>> {
        Ok(None)
    }

    async fn update_password(&self, _: &User, _: &PasswordHash) -> laravel::Result<()> {
        Err(PasskeyError::NoPassword.into())
    }

    // Sign-out cycles the remember token; OpenCash keeps none, because nobody is remembered past
    // the session.
    async fn update_remember_token(&self, _: &User, _: &str) -> laravel::Result<()> {
        Ok(())
    }
}

impl User {
    /// Creates a user in a vereniging, which must be the current one, with the person fields
    /// encrypted.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped, and a unique violation (or a
    /// `409` while a data key replacement runs) when the e-mail address is taken in the vereniging.
    pub async fn register(vereniging: VerenigingId, name: &str, email: &str) -> laravel::Result<Self> {
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('users_id_seq')")
            .scalar::<UserId>()
            .await?
            .or_abort(500)?;

        // NOTE: while a data key replacement runs, a row not yet reindexed holds the index under the
        // retiring key, which the unique index cannot compare with a new one.
        let lower = email.to_lowercase();
        if let Some(old) = encryption::retiring_blind_index(vereniging, "users.email", lower.as_bytes()).await? {
            let taken = Self::query()
                .filter(Self::vereniging_id.eq(vereniging))
                .filter(Self::email_index.eq(old))
                .exists()
                .await?;
            (!taken).then_some(()).or_abort(409)?;
        }

        create!(User {
            id,
            vereniging_id: vereniging,
            name: encryption::encrypt(vereniging, &format!("users/{id}/name"), name.as_bytes()).await?,
            email: encryption::encrypt(vereniging, &format!("users/{id}/email"), email.as_bytes()).await?,
            email_index: encryption::blind_index(vereniging, "users.email", lower.as_bytes()).await?,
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

    /// Returns the language of the user's e-mail: the last one the user chose, or Dutch.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the language does not decrypt for this user.
    pub async fn language(&self) -> laravel::Result<Locale> {
        let Some(sealed) = &self.locale else {
            return Ok(Locale::default());
        };
        let opened = encryption::decrypt(self.vereniging_id, &format!("users/{}/locale", self.id), sealed).await?;

        Ok(serde_json::from_slice(&opened)?)
    }

    /// Stores the language the user chose, for the user's e-mail.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped, and the database's error.
    pub async fn choose_language(mut self, chosen: Locale) -> laravel::Result<()> {
        let record = format!("users/{}/locale", self.id);
        let locale = Some(encryption::encrypt(self.vereniging_id, &record, &serde_json::to_vec(&chosen)?).await?);

        update!(self { locale }).await.map(drop)
    }

    /// Returns the role the user holds in the vereniging, if any.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn role(&self) -> laravel::Result<Option<Role>> {
        Role::current()
            .filter(Role::vereniging_id.eq(self.vereniging_id))
            .filter(Role::user_id.eq(self.id))
            .first()
            .await
    }
}

impl From<&Person> for Address {
    fn from(person: &Person) -> Self {
        Address::new(&person.email).with_name(&person.name)
    }
}

/// How long an invitation link works.
// NOTE: ASVS 5.0 6.4.1: an activation link expires after a short period or its first use; the
// first passkey uses it up.
const INVITATION_LIFETIME: i64 = 24;

/// The invitation e-mail: the link that enrols a passkey and the vereniging's own sign-in link.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.invitation")]
pub struct InvitationMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    name: String,
    vereniging: String,
    hours: i64,
    enrol: String,
    sign_in: String,
}

impl InvitationMail {
    /// Writes the invitation of `name` to `vereniging` in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, name: &str, vereniging: &str, enrol: String, sign_in: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "invitation")?;
        let why = crate::mail::why(&t, "invitation")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            name: name.to_owned(),
            vereniging: vereniging.to_owned(),
            hours: INVITATION_LIFETIME,
            enrol,
            sign_in,
        })
    }

    /// Returns the link that enrols the passkey.
    pub fn enrol(&self) -> &str {
        &self.enrol
    }
}

/// The e-mail that invites a user to enrol a passkey, with the vereniging's own sign-in link.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct Invitation {
    pub vereniging: VerenigingId,
    pub user: UserId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "user.invitation", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl Invitation {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, message) = vereniging
            .scope(async || {
                let vereniging = Vereniging::find_or_fail(vereniging).await?;
                let person = User::find_or_fail(self.user).await?.person().await?;
                let enrol = url::temporary_signed_route(
                    invitations::show,
                    INVITATION_LIFETIME.hours(),
                    (&vereniging.slug, self.user),
                )?;
                let sign_in = url::route(vereniging_sign_in::show, &vereniging.slug)?;
                let message = InvitationMail::new(Locale::default(), &person.name, &vereniging.name, enrol, sign_in)?;

                Ok((person, message))
            })
            .await?;

        mail::to(&person).send(message).await.map(drop)
    }
}
