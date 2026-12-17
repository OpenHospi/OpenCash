// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Passkeys, the WebAuthn credentials that sign a user in (W3C Web Authentication Level 3,
//! <https://www.w3.org/TR/webauthn-3/>), and the recovery codes issued with the first one.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use laravel::container::singleton;
use laravel::db;
use laravel::errors::Status;
use laravel::mail::{self, Mailable};
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webauthn_rs::prelude::{
    AuthenticationResult, COSEAlgorithm, CreationChallengeResponse, Credential as WebauthnCredential, CredentialID,
    DiscoverableAuthentication, Passkey as Credential, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, RequestChallengeResponse, Url, Uuid, Webauthn, WebauthnBuilder,
};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::encryption;
use crate::http::handlers::language::Locale;
use crate::models::{AuditAction, AuditRecord, Role, RoleKind, User, UserId, Vereniging, VerenigingId};

/// How many recovery codes a user gets with the first passkey.
// NOTE: proposal on #57 (10 codes, 120 bits each); ASVS 5.0 6.5.2 lets a secret of 112 bits or
// more be stored as a plain SHA-256.
const RECOVERY_CODES: usize = 10;

/// Why a passkey ceremony failed.
#[derive(Debug, thiserror::Error, Status)]
pub enum PasskeyError {
    /// The answer of the authenticator does not verify, or names no passkey of the vereniging.
    #[error("the passkey was refused")]
    #[status(422)]
    Refused,
    /// The user already holds a passkey, so the invitation is used.
    #[error("the invitation was used")]
    #[status(410)]
    Used,
    /// `APP_URL` is no origin a passkey can be bound to.
    #[error("APP_URL is no WebAuthn origin")]
    Origin,
    /// The user's only passkey cannot be removed: without it the user cannot sign in.
    #[error("the last passkey stays")]
    #[status(422)]
    Last,
    /// The session guard asked for a password, which no OpenCash user has.
    #[error("OpenCash users have no password")]
    NoPassword,
}

/// A passkey of a user, encrypted under the vereniging's data key.
#[model]
pub struct Passkey {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// The SHA-256 of the credential id.
    pub credential: Vec<u8>,
    pub passkey: Vec<u8>,
    /// The name the user gave the passkey.
    pub name: Vec<u8>,
    #[default]
    pub created_at: Timestamp,
    pub used_at: Option<Timestamp>,
}

/// Builds the relying party of `APP_URL`: its host is the RP ID and its origin the only one allowed.
#[singleton]
async fn relying_party() -> laravel::Result<Webauthn> {
    let origin = Url::parse(&laravel::config().app.url).map_err(|_| PasskeyError::Origin)?;
    let id = origin.domain().ok_or(PasskeyError::Origin)?;

    Ok(WebauthnBuilder::new(id, &origin)
        .and_then(|builder| builder.rp_name("OpenCash").build())
        .map_err(|_| PasskeyError::Origin)?)
}

impl Passkey {
    /// Starts the enrolment of a user's first passkey.
    ///
    /// The passkey must be discoverable, so that it names its user and vereniging at sign-in.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Used`] when the user already holds a passkey, and the database's
    /// error.
    pub async fn start_enrolment(
        webauthn: &Webauthn,
        user: &User,
    ) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
        Self::refuse_a_second(user).await?;

        registration(webauthn, user, None).await
    }

    /// Stores a user's first passkey and returns the recovery codes, which are shown only once.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the authenticator's answer does not verify against the
    /// challenge, the origin and user verification, [`PasskeyError::Used`] when the user already
    /// holds a passkey, and a unique violation when the credential belongs to another account.
    pub async fn enrol(
        webauthn: &Webauthn,
        user: &User,
        answer: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
        name: &str,
    ) -> laravel::Result<Vec<String>> {
        let credential = webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        // The lock makes a second enrolment through the same link wait, and then refuses it.
        lock(user).await?;
        Self::refuse_a_second(user).await?;
        Self::store(user, &credential, name).await?;

        let random = SystemRandom::new();
        let mut codes = Vec::with_capacity(RECOVERY_CODES);
        for _ in 0..RECOVERY_CODES {
            let mut bytes = [0_u8; 15];
            random.fill(&mut bytes).map_err(|_| PasskeyError::Refused)?;
            let code: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            let hash = digest(&SHA256, code.as_bytes()).as_ref().to_vec();
            db::query!("INSERT INTO recovery_codes (user_id, hash) VALUES ({user.id}, {hash})")
                .insert()
                .await?;
            codes.push(code);
        }
        AuditRecord::write(Some(user.id), AuditAction::RecoveryCodesIssued, user.id.into(), None).await?;

        Ok(codes)
    }

    /// Returns the passkeys of a signed-in user with their decrypted credentials, oldest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or the key service's when a credential cannot be decrypted.
    pub async fn of(user: &User) -> laravel::Result<Vec<(Self, Credential)>> {
        let rows = Self::query()
            .filter(Self::user_id.eq(user.id))
            .order_by(Self::id)
            .get()
            .await?;
        let mut passkeys = Vec::with_capacity(rows.len());
        for row in rows {
            let opened = encryption::decrypt(user.vereniging_id, &record(row.id, "passkey"), &row.passkey).await?;
            let credential = serde_json::from_slice(&opened)?;
            passkeys.push((row, credential));
        }

        Ok(passkeys)
    }

    /// Decrypts the name the user gave the passkey.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the name does not decrypt for this
    /// passkey.
    pub async fn label(&self) -> laravel::Result<String> {
        let opened = encryption::decrypt(self.vereniging_id, &record(self.id, "name"), &self.name).await?;

        String::from_utf8(opened).map_err(|_| crate::encryption::KeyError::Undecryptable.into())
    }

    /// Gives a passkey of a signed-in user another name.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a passkey that is not the user's, and the database's error.
    pub async fn rename(user: &User, id: i64, name: &str) -> laravel::Result<()> {
        let mut row = Self::query()
            .filter(Self::vereniging_id.eq(user.vereniging_id))
            .filter(Self::user_id.eq(user.id))
            .filter(Self::id.eq(id))
            .first_or_fail()
            .await?;
        let name = encryption::encrypt(user.vereniging_id, &record(row.id, "name"), name.as_bytes()).await?;

        update!(row { name }).await.map(drop)
    }

    /// Starts adding another passkey for a signed-in user. The options list the user's passkeys, so
    /// an authenticator that holds one already refuses (WebAuthn Level 3, 5.4, `excludeCredentials`).
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when no challenge can be made, and the database's error.
    pub async fn start_adding(
        webauthn: &Webauthn,
        user: &User,
        held: &[Credential],
    ) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
        let held = held.iter().map(|credential| credential.cred_id().clone()).collect();

        registration(webauthn, user, Some(held)).await
    }

    /// Stores another passkey of a signed-in user and queues the notice of it.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify or the credential is
    /// already stored, and the database's error.
    pub async fn add(
        webauthn: &Webauthn,
        user: &User,
        answer: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
        name: &str,
    ) -> laravel::Result<i64> {
        let credential = webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        lock(user).await?;

        let id = Self::store(user, &credential, name).await.map_err(|error| {
            if db::is_unique_violation(&error) {
                PasskeyError::Refused.into()
            } else {
                error
            }
        })?;
        Self::notify(user, PasskeyChange::Added).await?;

        Ok(id)
    }

    /// Removes a passkey of a signed-in user, never the last one, and queues the notice of it.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Last`] for the user's only passkey, a `404` for a passkey that is
    /// not the user's, and the database's error.
    pub async fn remove(user: &User, id: i64) -> laravel::Result<()> {
        // The lock keeps two removals at once from taking the last two passkeys.
        lock(user).await?;
        let held = Self::query().filter(Self::user_id.eq(user.id)).count().await?;
        let removed = Self::query()
            .filter(Self::user_id.eq(user.id))
            .filter(Self::id.eq(id))
            .first()
            .await?
            .or_abort(404)?;
        if held < 2 {
            return Err(PasskeyError::Last.into());
        }
        removed.delete().await?;
        AuditRecord::write(Some(user.id), AuditAction::PasskeyRemoved, id, None).await?;

        Self::notify(user, PasskeyChange::Removed).await
    }

    /// Queues the notice of a change, in the transaction that makes it.
    /// Queues one notice of `change` for the user and for each current penningmeester; when the user
    /// is the penningmeester, for each current bestuurslid as well.
    // NOTE: ASVS 5.0 6.3.7; the bestuur is told so that a takeover of the only penningmeester reaches
    // a second person (decision on #288).
    async fn notify(user: &User, change: PasskeyChange) -> laravel::Result<()> {
        let holders = || Role::current().filter(Role::vereniging_id.eq(user.vereniging_id));
        let penningmeester = holders()
            .filter(Role::user_id.eq(user.id))
            .filter(Role::kind.eq(RoleKind::Penningmeester))
            .exists()
            .await?;
        let kinds = if penningmeester {
            vec![RoleKind::Penningmeester, RoleKind::Bestuur]
        } else {
            vec![RoleKind::Penningmeester]
        };
        let others = holders()
            .filter(Role::kind.is_in(kinds))
            .filter(Role::user_id.ne(user.id))
            .get()
            .await?;
        let recipients = std::iter::once(user.id).chain(others.iter().map(|role| role.user_id));
        for recipient in recipients {
            PasskeyNotice {
                vereniging: user.vereniging_id,
                user: user.id,
                recipient,
                change,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }

    /// Starts a fresh sign-in of a signed-in user with one of the passkeys the user holds, as a
    /// change to the passkeys asks first (ASVS 5.0 7.5.1).
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when no challenge can be made.
    pub fn start_confirming(
        webauthn: &Webauthn,
        held: &[Credential],
    ) -> Result<(RequestChallengeResponse, PasskeyAuthentication), PasskeyError> {
        let (mut options, state) = webauthn
            .start_passkey_authentication(held)
            .map_err(|_| PasskeyError::Refused)?;
        options.mediation = None;

        Ok((options, state))
    }

    /// Checks the fresh sign-in of a signed-in user: a passkey of the user signed the challenge with
    /// user verification and a counter that grew.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify or names no passkey of the
    /// user, and the database's error.
    pub async fn confirm(
        webauthn: &Webauthn,
        user: &User,
        answer: &PublicKeyCredential,
        state: &PasskeyAuthentication,
    ) -> laravel::Result<()> {
        let result = webauthn
            .finish_passkey_authentication(answer, state)
            .map_err(|_| PasskeyError::Refused)?;

        Self::used(user.vereniging_id, user.id, &result).await
    }

    /// Starts a sign-in with a discoverable passkey: the authenticator names the account.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when no challenge can be made.
    pub fn start_sign_in(
        webauthn: &Webauthn,
    ) -> Result<(RequestChallengeResponse, DiscoverableAuthentication), PasskeyError> {
        let (mut options, state) = webauthn
            .start_discoverable_authentication()
            .map_err(|_| PasskeyError::Refused)?;
        // The page chooses the mediation: conditional on the e-mail page, the modal prompt elsewhere.
        options.mediation = None;

        Ok((options, state))
    }

    /// Signs a user in with a passkey, in the vereniging the passkey names.
    ///
    /// `link` is the vereniging of the sign-in link the user came through, if any; a passkey of
    /// another vereniging is refused there.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify (origin, challenge, user
    /// verification, signature, signature counter) or names no passkey of the vereniging.
    pub async fn sign_in(
        webauthn: &Webauthn,
        answer: &PublicKeyCredential,
        state: DiscoverableAuthentication,
        link: Option<VerenigingId>,
    ) -> laravel::Result<User> {
        let (handle, credential_id) = webauthn
            .identify_discoverable_authentication(answer)
            .map_err(|_| PasskeyError::Refused)?;
        let (vereniging, user) = owner(handle);
        if link.is_some_and(|link| link != vereniging) {
            return Err(PasskeyError::Refused.into());
        }

        vereniging
            .scope(async || {
                let row = Self::query()
                    .filter(Self::user_id.eq(user))
                    .filter(Self::credential.eq(credential_hash(credential_id)))
                    .first()
                    .await?
                    .ok_or(PasskeyError::Refused)?;
                let opened = encryption::decrypt(vereniging, &record(row.id, "passkey"), &row.passkey).await?;
                let credential: Credential = serde_json::from_slice(&opened)?;
                let result = webauthn
                    .finish_discoverable_authentication_v2(answer, state, &credential)
                    .map_err(|_| PasskeyError::Refused)?;
                Self::used(vereniging, user, &result).await?;
                let user = User::find(user).await?.ok_or(PasskeyError::Refused)?;
                AuditRecord::write(Some(user.id), AuditAction::SignedIn, user.id.into(), None).await?;

                Ok(user)
            })
            .await
    }

    /// Records a verified use of a passkey: its time, and the counter and backup state it reported.
    ///
    /// A counter that did not grow past the stored one is refused, checked under the row's lock so
    /// two answers at once cannot both pass with one counter.
    // NOTE: WebAuthn Level 3, 7.2 steps 21 and 22: a counter at or below the stored one may be a
    // clone; the stored counter and flags follow each use.
    async fn used(vereniging: VerenigingId, user: UserId, result: &AuthenticationResult) -> laravel::Result<()> {
        let mut row = Self::query()
            .filter(Self::user_id.eq(user))
            .filter(Self::credential.eq(credential_hash(result.cred_id())))
            .lock_for_update()
            .first()
            .await?
            .ok_or(PasskeyError::Refused)?;
        let opened = encryption::decrypt(vereniging, &record(row.id, "passkey"), &row.passkey).await?;
        let mut credential: Credential = serde_json::from_slice(&opened)?;
        let stored = WebauthnCredential::from(credential.clone()).counter;
        if (result.counter() != 0 || stored != 0) && result.counter() <= stored {
            return Err(PasskeyError::Refused.into());
        }
        let used_at = Some(laravel::now().timestamp());
        if credential.update_credential(result) == Some(true) {
            let passkey = encryption::encrypt(
                vereniging,
                &record(row.id, "passkey"),
                &serde_json::to_vec(&credential)?,
            )
            .await?;
            update!(row { passkey, used_at }).await?;
        } else {
            update!(row { used_at }).await?;
        }

        Ok(())
    }

    /// Stores a verified credential of a user with its name, both encrypted, and records it in the
    /// audit log.
    async fn store(user: &User, credential: &Credential, name: &str) -> laravel::Result<i64> {
        let id = db::query!("SELECT nextval('passkeys_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let passkey = encryption::encrypt(
            user.vereniging_id,
            &record(id, "passkey"),
            &serde_json::to_vec(credential)?,
        )
        .await?;
        let name = encryption::encrypt(user.vereniging_id, &record(id, "name"), name.as_bytes()).await?;
        let hash = credential_hash(credential.cred_id());
        db::query!(
            "INSERT INTO passkeys (id, user_id, credential, passkey, name)
             VALUES ({id}, {user.id}, {hash}, {passkey}, {name})"
        )
        .insert()
        .await?;
        AuditRecord::write(Some(user.id), AuditAction::PasskeyAdded, id, None).await?;

        Ok(id)
    }

    async fn refuse_a_second(user: &User) -> laravel::Result<()> {
        let exists = Self::query().filter(Self::user_id.eq(user.id)).exists().await?;

        if exists { Err(PasskeyError::Used.into()) } else { Ok(()) }
    }
}

/// What changed in a user's passkeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasskeyChange {
    Added,
    Removed,
}

impl PasskeyChange {
    fn strings(self) -> &'static str {
        match self {
            Self::Added => "passkey_added",
            Self::Removed => "passkey_removed",
        }
    }
}

/// The e-mail that tells a user, the penningmeester and, for a change to the penningmeester's own
/// passkeys, the bestuur that a passkey of the user was added or removed.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.passkey-changed")]
pub struct PasskeyChangedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    change: &'static str,
    name: String,
    vereniging: String,
}

impl PasskeyChangedMail {
    /// Writes the notice of `change` to the passkeys of `name` in `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, change: PasskeyChange, name: &str, vereniging: &str) -> laravel::Result<Self> {
        let change = change.strings();
        let (t, subject) = crate::mail::strings(locale, change)?;
        let why = crate::mail::why(&t, change)?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":name", name),
            t,
            why,
            locale,
            change,
            name: name.to_owned(),
            vereniging: vereniging.to_owned(),
        })
    }
}

/// The job that sends [`PasskeyChangedMail`] to one recipient, in the recipient's language.
///
/// It waits on the queue with ids only; the address is decrypted when it runs, and a retry sends
/// only this recipient's mail again.
#[derive(Debug, Queueable)]
pub struct PasskeyNotice {
    pub vereniging: VerenigingId,
    /// The user whose passkeys changed.
    pub user: UserId,
    pub recipient: UserId,
    pub change: PasskeyChange,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "passkey.notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl PasskeyNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, notice) = vereniging
            .scope(async || {
                let user = |id: UserId| {
                    User::query()
                        .filter(User::vereniging_id.eq(vereniging))
                        .filter(User::id.eq(id))
                        .first_or_fail()
                };
                let changed = user(self.user).await?.person().await?;
                let recipient = user(self.recipient).await?;
                let notice = PasskeyChangedMail::new(
                    recipient.language().await?,
                    self.change,
                    &changed.name,
                    &Vereniging::find_or_fail(vereniging).await?.name,
                )?;

                Ok((recipient.person().await?, notice))
            })
            .await?;

        mail::to(&person).send(notice).await.map(drop)
    }
}

/// Tells whether a passkey is backed up, such as in a password manager that syncs it, as its
/// authenticator last reported (WebAuthn Level 3, 6.1, the BS flag).
pub fn backed_up(credential: &Credential) -> bool {
    WebauthnCredential::from(credential.clone()).backup_state
}

/// Makes the creation options of a discoverable passkey with user verification, ES384 first.
async fn registration(
    webauthn: &Webauthn,
    user: &User,
    exclude: Option<Vec<CredentialID>>,
) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
    let person = user.person().await?;
    let (mut options, state) = webauthn
        .start_passkey_registration(
            handle(user.vereniging_id, user.id),
            &person.email,
            &person.name,
            exclude,
        )
        .map_err(|_| PasskeyError::Refused)?;
    let selection = options.public_key.authenticator_selection.get_or_insert_default();
    selection.resident_key = Some(ResidentKeyRequirement::Required);
    selection.require_resident_key = true;
    // NOTE: #80 orders ES384 before ES256; webauthn-rs 0.6 offers no ML-DSA, and whether to keep
    // RS256 (-257) is open on #80, so it goes last.
    options
        .public_key
        .pub_key_cred_params
        .sort_by_key(|param| param.alg == COSEAlgorithm::RS256 as i64);

    Ok((options, state))
}

/// Locks the user's row until the transaction ends, so changes to the user's passkeys run one at a time.
async fn lock(user: &User) -> laravel::Result<()> {
    User::query()
        .filter(User::id.eq(user.id))
        .lock_for_update()
        .first_or_fail()
        .await
        .map(drop)
}

/// Returns the WebAuthn user handle of a user: the vereniging id and the user id, 8 bytes each.
// NOTE: WebAuthn Level 3, 5.4.3: the user handle is opaque and holds no personal data; carrying
// the vereniging lets a discoverable passkey sign in without a search over every vereniging.
fn handle(vereniging: VerenigingId, user: UserId) -> Uuid {
    let mut bytes = [0_u8; 16];
    bytes[..8].copy_from_slice(&i64::from(vereniging).to_be_bytes());
    bytes[8..].copy_from_slice(&i64::from(user).to_be_bytes());

    Uuid::from_bytes(bytes)
}

fn owner(handle: Uuid) -> (VerenigingId, UserId) {
    let (vereniging, user) = handle.as_bytes().split_at(8);
    let id = |bytes: &[u8]| i64::from_be_bytes(bytes.try_into().unwrap_or_default());

    (id(vereniging).into(), id(user).into())
}

fn credential_hash(credential_id: &[u8]) -> Vec<u8> {
    digest(&SHA256, credential_id).as_ref().to_vec()
}

/// Names a column of a passkey row as the associated data of its ciphertext.
fn record(id: i64, column: &str) -> String {
    format!("passkeys/{id}/{column}")
}
