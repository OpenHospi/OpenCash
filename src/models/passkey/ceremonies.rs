// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The ceremonies of a passkey: enrolment, sign-in and the fresh sign-in before a change.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use laravel::db;
use webauthn_rs::prelude::{
    AuthenticationResult, CreationChallengeResponse, DiscoverableAuthentication, Passkey as Credential,
    PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential,
    RequestChallengeResponse, Webauthn,
};

use super::{Passkey, PasskeyError, credential_hash, device_bound, lock, owner, registration};
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, PasskeyChange, Person, User, UserId, VerenigingId};

/// How many recovery codes a user gets with the first passkey.
// NOTE: proposal on #57 (10 codes, 120 bits each); ASVS 5.0 6.5.2 lets a secret of 112 bits or
// more be stored as a plain SHA-256.
const RECOVERY_CODES: usize = 10;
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

        registration(webauthn, user.vereniging_id, user.id, &user.person().await?, None)
    }

    /// Starts the enrolment of the first passkey of an applicant whose vereniging and account the
    /// enrolment itself founds, under the ids taken for them.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the options cannot be made.
    pub fn start_signup(
        webauthn: &Webauthn,
        vereniging: VerenigingId,
        user: UserId,
        applicant: &Person,
    ) -> laravel::Result<(CreationChallengeResponse, PasskeyRegistration)> {
        registration(webauthn, vereniging, user, applicant, None)
    }

    /// Verifies the authenticator's answer to an enrolment against its challenge, the origin and
    /// user verification.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify.
    pub fn verify(
        webauthn: &Webauthn,
        answer: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
    ) -> laravel::Result<Credential> {
        Ok(webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?)
    }

    /// Stores a user's first passkey, which [`Passkey::verify`] verified, and returns the recovery
    /// codes, which are shown only once.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Used`] when the user already holds a passkey, and a unique violation
    /// when the credential belongs to another account.
    pub async fn enrol(user: &User, credential: &Credential, name: &str) -> laravel::Result<Vec<String>> {
        // The lock makes a second enrolment through the same link wait, and then refuses it.
        lock(user).await?;
        Self::refuse_a_second(user).await?;
        Self::store(user, credential, name).await?;

        issue_recovery_codes(user).await
    }

    /// Replaces the recovery codes of `user`, who signed in afresh, with a new set: the old codes
    /// stop working at once. Returns the new codes, which are shown only once.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the user holds no passkey, and the database's error.
    // NOTE: decision on #1091 (owner, 2026-12-20); ASVS 5.0 7.5.1 and 6.3.7: a new set asks a fresh
    // sign-in and the user hears of it.
    pub async fn renew_recovery_codes(user: &User) -> laravel::Result<Vec<String>> {
        lock(user).await?;
        if Self::of(user).await?.is_empty() {
            return Err(PasskeyError::Refused.into());
        }
        db::query!("DELETE FROM recovery_codes WHERE user_id = {user.id}")
            .delete()
            .await?;
        let codes = issue_recovery_codes(user).await?;
        Self::notify(user, PasskeyChange::RecoveryCodesRenewed).await?;

        Ok(codes)
    }

    /// Counts the recovery codes of `user`: those left and those issued.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn recovery_codes_left(user: &User) -> laravel::Result<(i64, i64)> {
        let row = db::query!(
            "SELECT count(*) FILTER (WHERE used_at IS NULL) AS left, count(*) AS issued
               FROM recovery_codes WHERE user_id = {user.id}"
        )
        .select_one()
        .await?
        .ok_or(PasskeyError::Refused)?;

        Ok((row.try_get("left")?, row.try_get("issued")?))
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
    /// another vereniging is refused there. Returns the user, and whether the user must add a
    /// passkey that cannot be backed up before anything else.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify (origin, challenge, user
    /// verification, signature, signature counter) or comes through another vereniging's link,
    /// [`PasskeyError::Unknown`] when it names a passkey the user does not hold, and
    /// [`PasskeyError::NotDeviceBound`] for a passkey that can be backed up of a user who needs and
    /// holds one that cannot.
    pub async fn sign_in(
        webauthn: &Webauthn,
        answer: &PublicKeyCredential,
        state: DiscoverableAuthentication,
        link: Option<VerenigingId>,
    ) -> laravel::Result<(User, bool)> {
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
                    .ok_or(PasskeyError::Unknown)?;
                let opened = encryption::decrypt(
                    vereniging,
                    &encryption::record("passkeys", row.id, "passkey"),
                    &row.passkey,
                )
                .await?;
                let credential: Credential = serde_json::from_slice(&opened)?;
                let result = webauthn
                    .finish_discoverable_authentication_v2(answer, state, &credential)
                    .map_err(|_| PasskeyError::Refused)?;
                let user = User::find(user).await?.ok_or(PasskeyError::Refused)?;

                Ok(Self::admit(&user, &credential, &result).await?.map(|due| (user, due)))
            })
            .await?
            .ok_or_else(|| PasskeyError::NotDeviceBound.into())
    }

    /// Starts the switch of a signed-in user to the account `user` of the same address in another
    /// vereniging: only that account's own passkeys answer.
    // NOTE: WebAuthn Level 3, 5.2.2: with allowCredentials the authenticator MAY leave out the user
    // handle, so the switch names its account itself instead of a discoverable sign-in.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the account holds no passkey, and the database's error.
    pub async fn start_switch(
        webauthn: &Webauthn,
        user: &User,
    ) -> laravel::Result<(RequestChallengeResponse, PasskeyAuthentication)> {
        let held: Vec<Credential> = Self::of(user)
            .await?
            .into_iter()
            .map(|(_, credential)| credential)
            .collect();

        Ok(Self::start_confirming(webauthn, &held)?)
    }

    /// Signs `user` in on a switch with one of the user's own passkeys, and returns whether the user
    /// must add a passkey that cannot be backed up before anything else, or `None` when the passkey
    /// can be backed up and the user holds one that cannot. Runs in the user's vereniging, whose
    /// scope commits the record of a refusal.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify or names no passkey of the
    /// user, and the database's error.
    pub async fn switch_in(
        webauthn: &Webauthn,
        user: &User,
        answer: &PublicKeyCredential,
        state: &PasskeyAuthentication,
    ) -> laravel::Result<Option<bool>> {
        let result = webauthn
            .finish_passkey_authentication(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        let credential = Self::of(user)
            .await?
            .into_iter()
            .map(|(_, credential)| credential)
            .find(|credential| credential.cred_id() == result.cred_id())
            .ok_or(PasskeyError::Refused)?;

        Self::admit(user, &credential, &result).await
    }

    /// Admits a verified passkey sign-in of `user` and returns whether a hardware key is due: the
    /// counter must grow, and once the user holds a passkey that cannot be backed up, one that can is
    /// refused with `None`. Writes the audit record either way.
    async fn admit(
        user: &User,
        credential: &Credential,
        result: &AuthenticationResult,
    ) -> laravel::Result<Option<bool>> {
        Self::used(user.vereniging_id, user.id, result).await?;
        let due = !device_bound(credential) && Self::needs_hardware_key(user).await?;
        // NOTE: decision on #444 (2026-12-17): once the user holds a passkey that cannot be
        // backed up, one that can no longer counts; the refusal is recorded, so it commits.
        if due && Self::holds_device_bound(user).await? {
            AuditRecord::write(Some(user.id), AuditAction::SyncedPasskeyRefused, user.id.into(), None).await?;
            return Ok(None);
        }
        AuditRecord::write(Some(user.id), AuditAction::SignedIn, user.id.into(), None).await?;

        Ok(Some(due))
    }
}

/// Makes a set of recovery codes for `user`, stores their hashes and returns the codes.
async fn issue_recovery_codes(user: &User) -> laravel::Result<Vec<String>> {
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
