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
use std::collections::HashSet;

use crate::congressus::members::Member;
use crate::models::{AuditAction, AuditRecord, CongressusKey, Locale, PasskeyError, Role, SignInDomain, VerenigingId};

/// The field of the blind index of a Congressus member id, for a user and a relatie alike.
pub const CONGRESSUS_MEMBER_INDEX: &str = "users.congressus_member";

super::id! {
    /// Identifies a user.
    UserId
}

/// How long a signed-in session lasts at most.
// NOTE: ASVS 5.0 7.3.2; the cheat sheet gives 4 to 8 hours for a working day. Decided on #66.
pub const SESSION_LIFETIME: SignedDuration = SignedDuration::from_hours(8);

/// How long after the vereniging's issuer last vouched for a user a proven domain let in that user
/// still signs in with a passkey.
// NOTE: ASVS 5.0 7.4.2 and the decision on #1350 (owner, 2026-12-21): without the issuer's answer
// OpenCash never learns that the issuer disabled the user, so the passkey works one session time.
pub const ISSUER_CONFIRMATION: SignedDuration = SESSION_LIFETIME;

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
    /// A new e-mail address that waits for its confirmation link, encrypted as record
    /// `users/<id>/pending_email`.
    pub pending_email: Option<Vec<u8>>,
    /// When the user asked for `pending_email`; the confirmation link names this moment.
    pub pending_email_at: Option<Timestamp>,
    /// The Congressus member id, encrypted as record `users/<id>/congressus_member`.
    pub congressus_member: Option<Vec<u8>>,
    /// The blind index of `congressus_member`, which the member sync and a Congressus `sub` find
    /// the user by.
    pub congressus_member_index: Option<Vec<u8>>,
    /// How the user came in.
    #[default]
    pub admitted_by: Admission,
    /// When the Congressus member sync last found the member outside the chosen statuses.
    #[default]
    pub left_at: Option<Timestamp>,
    /// The proven domain whose switch let the user in, while that domain exists.
    #[default]
    pub sign_in_domain_id: Option<i64>,
    /// When the vereniging's issuer last vouched for the user, by a sign-in or a refresh; cleared
    /// when it refuses them.
    #[default]
    pub issuer_confirmed_at: Option<Timestamp>,
}

/// Whether a user may sign in now, and why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInAccess {
    Admitted,
    /// The admission ended: the member left, or the vereniging closed the member list or the domain.
    Ended,
    /// The vereniging's issuer no longer admits the user.
    Withdrawn,
    /// The issuer has not vouched for the user within [`ISSUER_CONFIRMATION`]; a sign-in there
    /// admits them again.
    Unconfirmed,
}

/// The source of the audit records the Congressus member sync writes.
const MEMBER_SYNC: &str = "congressus.member_sync";

/// How a user came into the vereniging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Admission {
    /// An invitation, which a passkey or the issuer accepted.
    #[default]
    Invitation,
    /// The Congressus member sync, without a mail: the member signs in through the issuer while
    /// the vereniging lets members sign in and the member is in the chosen statuses.
    Congressus,
    /// The vereniging's issuer vouched for an address at a proven domain whose switch lets everyone
    /// at it sign in, without a mail; the user signs in while that switch is on.
    Domain,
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

    /// Links the user to a Congressus member, so the member sync and the member's sign-in find the
    /// user, unless another user of the vereniging is that member already.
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

    /// Tells whether the user may sign in now ([`User::access`]).
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn admitted(&self) -> laravel::Result<bool> {
        Ok(self.access().await? == SignInAccess::Admitted)
    }

    /// Tells whether the user may sign in now: an invited user and a role holder always, a user the
    /// member sync admitted only while the vereniging keeps its Congressus key, lets members sign in,
    /// and finds the member in the chosen statuses, and a user a proven domain admitted only while
    /// that domain's switch is on and the issuer vouched for them within [`ISSUER_CONFIRMATION`].
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: decision on #995 (owner, 2026-12-19): the member list is the access list, and a role is
    // given apart from it; the same holds for a proven domain (2026-12-20), which the issuer's word
    // decides for a passkey too (#1350, 2026-12-21).
    pub async fn access(&self) -> laravel::Result<SignInAccess> {
        if self.admitted_by == Admission::Invitation || self.holds_role().await? {
            return Ok(SignInAccess::Admitted);
        }
        let open = match self.admitted_by {
            Admission::Invitation => true,
            Admission::Congressus => {
                self.left_at.is_none()
                    && CongressusKey::of(self.vereniging_id)
                        .await?
                        .is_some_and(|key| key.members_sign_in)
            }
            Admission::Domain => match self.sign_in_domain_id {
                Some(domain) => {
                    SignInDomain::query()
                        .filter(SignInDomain::vereniging_id.eq(self.vereniging_id) & SignInDomain::id.eq(domain))
                        .filter(SignInDomain::members_sign_in.eq(true) & SignInDomain::verified_at.is_not_null())
                        .exists()
                        .await?
                }
                None => false,
            },
        };
        if !open {
            return Ok(SignInAccess::Ended);
        }
        if self.admitted_by != Admission::Domain {
            return Ok(SignInAccess::Admitted);
        }
        Ok(match self.issuer_confirmed_at {
            None => SignInAccess::Withdrawn,
            Some(at) if laravel::now().timestamp().duration_since(at) >= ISSUER_CONFIRMATION => {
                SignInAccess::Unconfirmed
            }
            Some(_) => SignInAccess::Admitted,
        })
    }

    /// Whether the issuer's word decides the user's access: a proven domain let them in and they
    /// hold no role.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn bound_to_issuer(&self) -> laravel::Result<bool> {
        Ok(self.admitted_by == Admission::Domain && !self.holds_role().await?)
    }

    /// Whether the user waits for the vereniging's issuer: a proven domain let them in, they hold no
    /// role, and the issuer has not vouched for them within [`ISSUER_CONFIRMATION`]. Their sessions
    /// end until a sign-in there.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: ASVS 5.0 7.4.2 (#1437): without a refresh token OpenCash never hears that the issuer
    // disabled the user, so a session lasts no longer than the issuer's last word.
    pub async fn awaits_issuer(&self) -> laravel::Result<bool> {
        let confirmed = self
            .issuer_confirmed_at
            .is_some_and(|at| laravel::now().timestamp().duration_since(at) < ISSUER_CONFIRMATION);
        Ok(!confirmed && self.bound_to_issuer().await?)
    }

    /// Records that the vereniging's issuer vouched for the user now.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn confirmed_by_issuer(&mut self) -> laravel::Result<()> {
        update!(self {
            issuer_confirmed_at: Some(laravel::now().timestamp()),
        })
        .await
        .map(drop)
    }

    async fn holds_role(&self) -> laravel::Result<bool> {
        Role::current()
            .filter(Role::vereniging_id.eq(self.vereniging_id) & Role::user_id.eq(self.id))
            .exists()
            .await
    }

    /// Finds the user of Congressus member `member`, or, when `admit` holds, makes one without a role
    /// and without a mail from the member's name and e-mail address. Brings back a member who left,
    /// and keeps the name and the address current. A member without an address, or whose address
    /// another user of the vereniging has, gets no user.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    // NOTE: ASVS 5.0 6.8.1: the user is found by the member id, which is the issuer's `sub`; an
    // address that another user has links nothing.
    pub async fn keep_member(vereniging: VerenigingId, member: &Member, admit: bool) -> laravel::Result<Option<Self>> {
        let index = Self::index_of_congressus_member(vereniging, member.id).await?;
        let found = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::congressus_member_index.eq(&index))
            .first()
            .await?;
        // An address another user of the vereniging has is no address for this member.
        let email = match member.email.as_deref().filter(|email| usable(email)) {
            Some(email) => {
                let email_index = Self::index_of_email(vereniging, email).await?;
                let taken = Self::query()
                    .filter(Self::vereniging_id.eq(vereniging) & Self::email_index.eq(&email_index))
                    .filter(!Self::id.is_in(found.iter().map(|user| user.id).collect::<Vec<_>>()))
                    .exists()
                    .await?;
                (!taken).then_some((email, email_index))
            }
            None => None,
        };
        match (found, email) {
            (Some(mut user), email) => {
                user.take_member(&member.name, email).await?;
                Ok(Some(user))
            }
            (None, Some((email, _))) if admit => {
                let id = Self::next_id().await?;
                let mut user = Self::register_as(id, vereniging, &member.name, email).await?;
                user.keep_congressus_member(member.id).await?;
                update!(user {
                    admitted_by: Admission::Congressus
                })
                .await?;
                AuditRecord::write(None, AuditAction::MemberAdmitted, id.into(), Some(MEMBER_SYNC)).await?;
                Ok(Some(user))
            }
            (None, _) => Ok(None),
        }
    }

    /// Brings a member back who left, and takes the name and, when given, the address Congressus
    /// holds now.
    async fn take_member(&mut self, name: &str, email: Option<(&str, Vec<u8>)>) -> laravel::Result<()> {
        let person = self.person().await?;
        let moved = email.filter(|(email, _)| !email.eq_ignore_ascii_case(&person.email));
        if self.left_at.is_none() && person.name == name && moved.is_none() {
            return Ok(());
        }
        let vereniging = self.vereniging_id;
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("users", self.id, "name"),
            name.as_bytes(),
        )
        .await?;
        let Some((email, email_index)) = moved else {
            return update!(self { name, left_at: None }).await.map(drop);
        };
        let sign_in_index = Some(encryption::sign_in_index(&email.to_lowercase()).await?);
        let email = encryption::encrypt(
            vereniging,
            &encryption::record("users", self.id, "email"),
            email.as_bytes(),
        )
        .await?;

        update!(self {
            name,
            email,
            email_index,
            sign_in_index,
            left_at: None,
        })
        .await
        .map(drop)
    }

    /// Marks the users of the Congressus members `leaving` names as left and ends the sessions of
    /// those without a role, with an audit record each.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: ASVS 5.0 7.4.2: a member who leaves the list is a disabled account, so the sessions end.
    pub async fn leave_members(vereniging: VerenigingId, leaving: Leaving<'_>) -> laravel::Result<()> {
        let mut members = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::left_at.is_null())
            .filter(!Self::congressus_member_index.is_null());
        if let Leaving::Only(index) = leaving {
            members = members.filter(Self::congressus_member_index.eq(index));
        }
        let members = members.get().await?;
        let now = laravel::now().timestamp();
        for mut user in members {
            if !user
                .congressus_member_index
                .as_deref()
                .is_some_and(|index| leaving.leaves(index))
            {
                continue;
            }
            let role = Role::current()
                .filter(Role::vereniging_id.eq(vereniging) & Role::user_id.eq(user.id))
                .exists()
                .await?;
            let sessions_ended_at = if role { user.sessions_ended_at } else { Some(now) };
            let id = user.id;
            update!(user {
                left_at: Some(now),
                sessions_ended_at,
            })
            .await?;
            AuditRecord::write(None, AuditAction::MemberLeft, id.into(), Some(MEMBER_SYNC)).await?;
        }

        Ok(())
    }

    /// Ends the sessions of every user without a role the member sync admitted, when the vereniging
    /// stops letting members sign in.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn end_member_sessions(vereniging: VerenigingId) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        db::query!(
            "UPDATE users u SET sessions_ended_at = {now}
              WHERE u.vereniging_id = {vereniging} AND u.admitted_by = 'congressus'
                AND NOT EXISTS (SELECT 1 FROM roles r
                                 WHERE r.vereniging_id = u.vereniging_id AND r.user_id = u.id AND r.ended_at IS NULL)"
        )
        .update()
        .await
        .map(drop)
    }

    /// Ends the sessions of every user without a role that proven domain `domain` let in, when the
    /// domain stops letting everyone at it sign in or goes.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn end_domain_sessions(vereniging: VerenigingId, domain: i64) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        db::query!(
            "UPDATE users u SET sessions_ended_at = {now}
              WHERE u.vereniging_id = {vereniging} AND u.admitted_by = 'domain' AND u.sign_in_domain_id = {domain}
                AND NOT EXISTS (SELECT 1 FROM roles r
                                 WHERE r.vereniging_id = u.vereniging_id AND r.user_id = u.id AND r.ended_at IS NULL)"
        )
        .update()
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

/// Whether an address can take mail: one `@` between a local part and a domain with a dot, no space,
/// and at most 254 characters.
// NOTE: RFC 5321 section 4.5.3.1.3: a path holds at most 256 octets, so an address at most 254.
#[must_use]
pub fn usable(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };

    email.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !email.chars().any(char::is_whitespace)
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

/// Which Congressus members a member sync marks as left, by member index.
#[derive(Clone, Copy, Debug)]
pub enum Leaving<'a> {
    /// Every member but these: the full sync, which read the whole list.
    AllBut(&'a HashSet<Vec<u8>>),
    /// This one member: a member webhook named it and it no longer counts.
    Only(&'a Vec<u8>),
}

impl Leaving<'_> {
    /// Whether the member of `index` leaves.
    #[must_use]
    pub fn leaves(self, index: &[u8]) -> bool {
        match self {
            Self::AllBut(kept) => !kept.contains(index),
            Self::Only(one) => one.as_slice() == index,
        }
    }
}
