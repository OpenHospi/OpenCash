// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Passkeys, the WebAuthn credentials that sign a user in (W3C Web Authentication Level 3,
//! <https://www.w3.org/TR/webauthn-3/>), and the recovery codes issued with the first one.

mod ceremonies;
mod challenge;
mod hardware_key;
mod management;
pub mod notice;
mod recovery;
mod reset;

pub use challenge::{CHALLENGE_LIFETIME, Challenge};
pub use hardware_key::device_bound;
pub(crate) use recovery::six_digits;
pub use recovery::{Check, RECOVERY_CODE_LIFETIME, Recovered, Recovery};
pub use reset::{PasskeyReset, ResetError};

use aws_lc_rs::digest::{SHA256, digest};
use laravel::container::singleton;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use webauthn_rs::prelude::{
    AuthenticationResult, COSEAlgorithm, CreationChallengeResponse, Credential as WebauthnCredential, CredentialID,
    Passkey as Credential, PasskeyRegistration, Url, Uuid, Webauthn, WebauthnBuilder, WebauthnError,
};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::config::site::Site;
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, Person, User, UserId, VerenigingId};

/// Why a passkey ceremony failed.
#[derive(Debug, thiserror::Error, Status)]
pub enum PasskeyError {
    /// The answer of the authenticator does not verify, or comes through another vereniging's link.
    #[error("the passkey was refused")]
    #[status(422)]
    Refused,
    /// The answer names a passkey no user holds, such as one removed or reset.
    #[error("the passkey is unknown")]
    #[status(422)]
    Unknown,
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
    /// A role that reads the whole ledger needs a passkey that cannot be backed up, and this one can.
    #[error("the passkey can be backed up")]
    #[status(422)]
    NotDeviceBound,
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

/// Builds the relying party of `APP_URL`, the only origin allowed. The RP ID is the site's host, so
/// one passkey serves every host under it; without a site of its own, the app's host.
// NOTE: WebAuthn Level 3, 4 "RP ID": an RP ID may be a registrable domain suffix of the origin's host.
#[singleton]
async fn relying_party() -> laravel::Result<Webauthn> {
    let config = laravel::config();
    let origin = Url::parse(&config.app.url).map_err(|_| PasskeyError::Origin)?;
    let hosts = config.section::<Site>().hosts(&config.app.url);
    let id = match &hosts {
        Some(hosts) => hosts.site.as_str(),
        None => origin.domain().ok_or(PasskeyError::Origin)?,
    };

    Ok(WebauthnBuilder::new(id, &origin)
        .and_then(|builder| builder.rp_name("OpenCash").build())
        .map_err(|_| PasskeyError::Origin)?)
}
impl Passkey {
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
        let opened = encryption::decrypt(
            vereniging,
            &encryption::record("passkeys", row.id, "passkey"),
            &row.passkey,
        )
        .await?;
        let mut credential: Credential = serde_json::from_slice(&opened)?;
        let stored = WebauthnCredential::from(credential.clone()).counter;
        if (result.counter() != 0 || stored != 0) && result.counter() <= stored {
            return Err(PasskeyError::Refused.into());
        }
        let used_at = Some(laravel::now().timestamp());
        if credential.update_credential(result) == Some(true) {
            let passkey = encryption::encrypt(
                vereniging,
                &encryption::record("passkeys", row.id, "passkey"),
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
    /// audit log; refuses one that can be backed up while the user needs one that cannot.
    async fn store(user: &User, credential: &Credential, name: &str) -> laravel::Result<i64> {
        if !device_bound(credential) && Self::needs_hardware_key(user).await? {
            return Err(PasskeyError::NotDeviceBound.into());
        }
        let id = db::query!("SELECT nextval('passkeys_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let passkey = encryption::encrypt(
            user.vereniging_id,
            &encryption::record("passkeys", id, "passkey"),
            &serde_json::to_vec(credential)?,
        )
        .await?;
        let name = encryption::encrypt(
            user.vereniging_id,
            &encryption::record("passkeys", id, "name"),
            name.as_bytes(),
        )
        .await?;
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

/// Tells whether a passkey is backed up, such as in a password manager that syncs it, as its
/// authenticator last reported (WebAuthn Level 3, 6.1, the BS flag).
pub fn backed_up(credential: &Credential) -> bool {
    WebauthnCredential::from(credential.clone()).backup_state
}

/// Makes the creation options of a discoverable passkey with user verification, ES384 first.
fn registration(
    webauthn: &Webauthn,
    vereniging: VerenigingId,
    user: UserId,
    person: &Person,
    exclude: Option<Vec<CredentialID>>,
) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
    let (mut options, state) = webauthn
        .start_passkey_registration(handle(vereniging, user), &person.email, &person.name, exclude)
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

/// Logs why WebAuthn refused an answer and returns the refusal the user sees.
// NOTE: ASVS 5.0 16.3.1: a failed authentication is logged; the error's text names only the check
// that failed, never a value of the answer.
fn refused(error: &WebauthnError) -> PasskeyError {
    tracing::info!(reason = %error, "WebAuthn refused a passkey answer");
    PasskeyError::Refused
}

fn credential_hash(credential_id: &[u8]) -> Vec<u8> {
    digest(&SHA256, credential_id).as_ref().to_vec()
}
