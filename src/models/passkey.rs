// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! Passkeys, the WebAuthn credentials that sign a user in (W3C Web Authentication Level 3,
//! <https://www.w3.org/TR/webauthn-3/>), and the recovery codes issued with the first one.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use laravel::container::singleton;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{model, update};
use laravel::prelude::*;
use webauthn_rs::prelude::{
    COSEAlgorithm, CreationChallengeResponse, DiscoverableAuthentication, Passkey as Credential, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, RequestChallengeResponse, Url, Uuid, Webauthn, WebauthnBuilder,
};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::encryption;
use crate::models::{AuditAction, AuditRecord, User, UserId, VerenigingId};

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
        let person = user.person().await?;
        let (mut options, state) = webauthn
            .start_passkey_registration(handle(user.vereniging_id, user.id), &person.email, &person.name, None)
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
    ) -> laravel::Result<Vec<String>> {
        let credential = webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        // The lock makes a second enrolment through the same link wait, and then refuses it.
        User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        Self::refuse_a_second(user).await?;

        let id = db::query!("SELECT nextval('passkeys_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let passkey = encryption::encrypt(user.vereniging_id, &record(id), &serde_json::to_vec(&credential)?).await?;
        let hash = credential_hash(credential.cred_id());
        db::query!(
            "INSERT INTO passkeys (id, user_id, credential, passkey) VALUES ({id}, {user.id}, {hash}, {passkey})"
        )
        .insert()
        .await?;
        AuditRecord::write(Some(user.id), AuditAction::PasskeyAdded, id, None).await?;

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
                let mut row = Self::query()
                    .filter(Self::user_id.eq(user))
                    .filter(Self::credential.eq(credential_hash(credential_id)))
                    .lock_for_update()
                    .first()
                    .await?
                    .ok_or(PasskeyError::Refused)?;
                let opened = encryption::decrypt(vereniging, &record(row.id), &row.passkey).await?;
                let mut credential: Credential = serde_json::from_slice(&opened)?;
                let result = webauthn
                    .finish_discoverable_authentication_v2(answer, state, &credential)
                    .map_err(|_| PasskeyError::Refused)?;
                if credential.update_credential(&result) == Some(true) {
                    let passkey =
                        encryption::encrypt(vereniging, &record(row.id), &serde_json::to_vec(&credential)?).await?;
                    update!(row { passkey }).await?;
                }
                let user = User::find(user).await?.ok_or(PasskeyError::Refused)?;
                AuditRecord::write(Some(user.id), AuditAction::SignedIn, user.id.into(), None).await?;

                Ok(user)
            })
            .await
    }

    async fn refuse_a_second(user: &User) -> laravel::Result<()> {
        let exists = Self::query().filter(Self::user_id.eq(user.id)).exists().await?;

        if exists { Err(PasskeyError::Used.into()) } else { Ok(()) }
    }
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

fn record(id: i64) -> String {
    format!("passkeys/{id}/passkey")
}
