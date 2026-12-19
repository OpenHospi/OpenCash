// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::{Authenticatable, UserProvider};
use laravel::container::singleton;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{AuditAction, AuditRecord, Locale, PasskeyError, Role, VerenigingId};

/// The field of the blind index of a Congressus member id, for a user and a relatie alike.
pub const CONGRESSUS_MEMBER_INDEX: &str = "users.congressus_member";

super::id! {
    /// Identifies a user.
    UserId
}

/// How long a signed-in session lasts at most.
// NOTE: ASVS 5.0 7.3.2; the cheat sheet gives 4 to 8 hours for a working day. Decided on #66.
pub const SESSION_LIFETIME: SignedDuration = SignedDuration::from_hours(8);

/// The context key, and the session key, that name the user whose sign-in proved one factor only.
pub const ONE_FACTOR: &str = "one_factor_user";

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
    /// The issuer and `sub` the user signs in as, encrypted as record `users/<id>/issuer_subject`.
    pub issuer_subject: Option<Vec<u8>>,
    /// The blind index of `issuer_subject`, for sign-in and uniqueness.
    pub issuer_subject_index: Option<Vec<u8>>,
    /// The IBAN the issuer gave at the last sign-in, encrypted as record `users/<id>/issuer_iban`,
    /// while the vereniging prefills it.
    pub issuer_iban: Option<Vec<u8>>,
    /// The blind index of `issuer_iban`, the one a declaratie's IBAN has.
    pub issuer_iban_index: Option<Vec<u8>>,
    /// The platform-wide blind index of the lower-case e-mail address, which finds the account on
    /// the sign-in screen ([`encryption::sign_in_index`]).
    pub sign_in_index: Option<Vec<u8>>,
    /// The Congressus member id, encrypted as record `users/<id>/congressus_member`.
    pub congressus_member: Option<Vec<u8>>,
    /// The blind index of `congressus_member`, which matches a group membership to the user.
    pub congressus_member_index: Option<Vec<u8>>,
}

/// The decrypted person fields of a [`User`].
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and a unique violation (or a
    /// `409` while a data key replacement runs) when the e-mail address is taken in the vereniging.
    pub async fn register(vereniging: VerenigingId, name: &str, email: &str) -> laravel::Result<Self> {
        Self::register_as(Self::next_id().await?, vereniging, name, email).await
    }

    /// Takes the id of a new user, which comes first because it is bound into the ciphertext.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn next_id() -> laravel::Result<UserId> {
        db::query!("SELECT nextval('users_id_seq')")
            .scalar::<UserId>()
            .await?
            .or_abort(500)
    }

    /// Creates user `id`, which [`User::next_id`] took, as [`User::register`] does.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`User::register`].
    pub async fn register_as(id: UserId, vereniging: VerenigingId, name: &str, email: &str) -> laravel::Result<Self> {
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
            name: encryption::encrypt(vereniging, &encryption::record("users", id, "name"), name.as_bytes()).await?,
            email: encryption::encrypt(vereniging, &encryption::record("users", id, "email"), email.as_bytes()).await?,
            email_index: encryption::blind_index(vereniging, "users.email", lower.as_bytes()).await?,
            sign_in_index: Some(encryption::sign_in_index(&lower).await?),
        })
        .await
    }

    /// Returns the accounts of an e-mail address, at most one per vereniging, through the
    /// platform-wide index; none when OpenCash does not know the address.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when OpenBao fails, and the database's error.
    pub async fn signing_in(email: &str) -> laravel::Result<Vec<Self>> {
        let index = encryption::sign_in_index(email).await?;
        let named = STANDARD.encode(&index);
        // The policy `sign_in` shows the rows whose index the transaction names, and no other.
        db::transaction(async |_| {
            db::query!("SELECT set_config('opencash.sign_in_index', {named}, true)")
                .statement()
                .await?;
            Self::query()
                .filter(Self::sign_in_index.eq(&index))
                .order_by(Self::vereniging_id.asc())
                .get()
                .await
        })
        .await
    }

    /// Returns the blind index that `email_index` holds for an e-mail address.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped.
    pub async fn index_of_email(vereniging: VerenigingId, email: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, "users.email", email.to_lowercase().as_bytes()).await
    }

    /// Returns the blind index that `congressus_member_index` holds for a Congressus member id.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped.
    pub async fn index_of_congressus_member(vereniging: VerenigingId, member: i64) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, CONGRESSUS_MEMBER_INDEX, member.to_string().as_bytes()).await
    }

    /// Links the user to a Congressus member, so the member's group memberships find the user,
    /// unless another user of the vereniging is that member already.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped, and the database's error.
    pub async fn keep_congressus_member(&mut self, member: i64) -> laravel::Result<()> {
        let index = Self::index_of_congressus_member(self.vereniging_id, member).await?;
        let taken = Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::congressus_member_index.eq(&index))
            .exists()
            .await?;
        if taken {
            return Ok(());
        }
        let record = format!("users/{}/congressus_member", self.id);
        let id = member.to_string();
        let sealed = encryption::encrypt(self.vereniging_id, &record, id.as_bytes()).await?;
        update!(self {
            congressus_member: Some(sealed),
            congressus_member_index: Some(index),
        })
        .await
        .map(drop)
    }

    /// Decrypts the person fields.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when a field does not decrypt for this user.
    pub async fn person(&self) -> laravel::Result<Person> {
        let open = async |column: &str, value: &[u8]| -> laravel::Result<String> {
            let record = encryption::record("users", self.id, column);
            encryption::decrypt_text(self.vereniging_id, &record, value).await
        };

        Ok(Person {
            name: open("name", &self.name).await?,
            email: open("email", &self.email).await?,
        })
    }

    /// Decrypts the IBAN the issuer gave at the last sign-in, while one is kept.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this user.
    pub async fn decrypt_issuer_iban(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.issuer_iban else {
            return Ok(None);
        };
        let record = encryption::record("users", self.id, "issuer_iban");
        encryption::decrypt_text(self.vereniging_id, &record, sealed)
            .await
            .map(Some)
    }

    /// Returns the language of the user's e-mail: the last one the user chose, or Dutch.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the language does not decrypt for this user.
    pub async fn language(&self) -> laravel::Result<Locale> {
        let Some(sealed) = &self.locale else {
            return Ok(Locale::default());
        };
        let opened = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("users", self.id, "locale"),
            sealed,
        )
        .await?;

        Ok(serde_json::from_slice(&opened)?)
    }

    /// Stores the language the user chose, for the user's e-mail.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the database's error.
    pub async fn choose_language(mut self, chosen: Locale) -> laravel::Result<()> {
        let record = encryption::record("users", self.id, "locale");
        let locale = Some(encryption::encrypt(self.vereniging_id, &record, &serde_json::to_vec(&chosen)?).await?);

        update!(self { locale }).await.map(drop)
    }

    /// Ends every session of `user` in `actor`'s vereniging: a session signed in before now is
    /// over at its next request.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: ASVS 5.0 7.4.1: `scope_to_vereniging` refuses a session signed in before `sessions_ended_at`.
    pub async fn end_sessions(actor: &User, user: UserId) -> laravel::Result<()> {
        update!(Self::query().filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(user)) {
            sessions_ended_at: laravel::now().timestamp(),
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::SessionsEnded, user.into(), None).await
    }

    /// Returns the role the user holds in the vereniging, if any; none while the user's own
    /// sign-in proved one factor only.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn role(&self) -> laravel::Result<Option<Role>> {
        // NOTE: ASVS 5.0 6.8.4 (ARCHITECTURE 4.4): every role-based check reads the role here, so a
        // one-factor sign-in denies them all, as for a member without a role.
        if laravel::context::get_hidden::<UserId>(ONE_FACTOR) == Some(self.id) {
            return Ok(None);
        }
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

/// An account of the signed-in user's e-mail address in a vereniging, which the switcher offers.
#[derive(Debug, Clone, PartialEq, Eq, db::FromRow)]
pub struct SignInAccount {
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub name: String,
    /// The path of the vereniging's approved logo.
    pub logo: Option<String>,
}

impl SignInAccount {
    /// Returns the accounts that can sign in of the address whose platform-wide blind index is
    /// `address` ([`User::sign_in_index`]), by the name of their vereniging, outside any
    /// vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(address: &[u8]) -> laravel::Result<Vec<Self>> {
        db::query!("SELECT vereniging_id, user_id, name, approved_logo_url(vereniging_id) AS logo FROM sign_in_accounts({address})")
            .select_as::<Self>()
            .await
    }
}
