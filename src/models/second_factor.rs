// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The passkey a role holder adds as the second factor after a sign-in through the issuer that
//! proved one factor, and the notice of a failed one.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::url;
use serde_json::Value;
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, RequestChallengeResponse, Webauthn};

use crate::http::handlers::account_passkeys;
use crate::http::handlers::language::Locale;
use crate::models::{
    AuditAction, AuditRecord, MailKind, Passkey, PasskeyError, Role, User, UserId, Vereniging, VerenigingId,
    device_bound,
};

/// The step that asks a role holder's passkey after a sign-in through the issuer.
pub struct SecondFactor;

impl SecondFactor {
    /// Tells whether `user`, signed in through the issuer without reaching a role, holds a role and
    /// a passkey to add as the second factor.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`crate::encryption::KeyError`].
    // NOTE: ASVS 5.0 6.8.4 and ARCHITECTURE 4.4: the issuer's `amr` proved one factor, so a role that
    // reads the whole ledger asks OpenCash's own passkey.
    pub async fn asked_of(user: &User) -> laravel::Result<bool> {
        Ok(Self::holds_role(user).await? && !Passkey::of(user).await?.is_empty())
    }

    /// Returns where a one-factor session of `user` that opened a page of the user's role goes to
    /// reach it: the second factor with a passkey, adding one without; none for a member.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`crate::encryption::KeyError`].
    // NOTE: owner, 2026-12-18 (#57): a role holder keeps the member pages with one factor and is sent
    // to the passkey at the first role page.
    pub async fn step(user: &User) -> laravel::Result<Option<&'static str>> {
        if !Self::holds_role(user).await? {
            return Ok(None);
        }
        if Passkey::of(user).await?.is_empty() {
            return Ok(Some("/account/passkeys"));
        }

        Ok(Some("/sign-in/second-factor"))
    }

    /// Tells whether `user` holds a role, read past `User::role`, which hides it during a
    /// one-factor session.
    async fn holds_role(user: &User) -> laravel::Result<bool> {
        Role::current()
            .filter(Role::vereniging_id.eq(user.vereniging_id))
            .filter(Role::user_id.eq(user.id))
            .exists()
            .await
    }

    /// Starts the second factor over the passkeys of `user` that count: only the ones that cannot
    /// be backed up, where the vereniging requires one and the user holds one.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the user holds no passkey, [`PasskeyError::Refused`] when no challenge
    /// can be made, and the database's error.
    // NOTE: decision on #444 (2026-12-17): once a user holds a passkey that cannot be backed up, one
    // that can no longer counts where the vereniging requires it.
    pub async fn start(
        webauthn: &Webauthn,
        user: &User,
    ) -> laravel::Result<(RequestChallengeResponse, PasskeyAuthentication)> {
        let held: Vec<_> = Passkey::of(user)
            .await?
            .into_iter()
            .map(|(_, credential)| credential)
            .collect();
        let strict = Passkey::needs_hardware_key(user).await? && held.iter().any(device_bound);
        let counted: Vec<_> = held
            .into_iter()
            .filter(|credential| !strict || device_bound(credential))
            .collect();
        if counted.is_empty() {
            return Err(laravel::abort(404));
        }

        Ok(Passkey::start_confirming(webauthn, &counted)?)
    }

    /// Checks the passkey `user` answered with, and returns whether the user must still add a
    /// passkey that cannot be backed up. A failed answer is recorded and the user is told of it.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify, and the database's or the
    /// queue's error.
    pub async fn finish(
        webauthn: &Webauthn,
        user: &User,
        answer: &PublicKeyCredential,
        state: &PasskeyAuthentication,
    ) -> laravel::Result<bool> {
        let vereniging = user.vereniging_id;
        let checked = vereniging
            .scope(async || Passkey::confirm(webauthn, user, answer, state).await)
            .await;
        if let Err(error) = checked {
            if error.status() != 422 {
                return Err(error);
            }
            // NOTE: ASVS 5.0 6.3.5: a failed second factor tells the user; the record is ids only.
            vereniging
                .scope(async || {
                    AuditRecord::write(Some(user.id), AuditAction::SecondFactorFailed, user.id.into(), None).await?;
                    FailedSecondFactorNotice {
                        vereniging,
                        user: user.id,
                        at: laravel::now().timestamp(),
                    }
                    .dispatch()
                    .await
                    .map(drop)
                })
                .await?;
            return Err(PasskeyError::Refused.into());
        }

        vereniging
            .scope(async || {
                AuditRecord::write(Some(user.id), AuditAction::SecondFactorPassed, user.id.into(), None).await?;
                let held = Passkey::of(user).await?;
                let due = Passkey::needs_hardware_key(user).await?
                    && !held.iter().any(|(_, credential)| device_bound(credential));

                Ok(due)
            })
            .await
    }
}

/// The e-mail that tells a user that a sign-in through the issuer failed at the passkey.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.second-factor-failed")]
pub struct FailedSecondFactorMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    time: String,
    link: String,
}

impl FailedSecondFactorMail {
    /// Writes the notice of a failed second factor at `vereniging` at `at`, with `link` to the own passkeys, in
    /// `locale`, with the time in the Netherlands and no place.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read, or the time zone database
    /// lacks Europe/Amsterdam.
    pub fn new(locale: Locale, vereniging: &str, at: Timestamp, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "second_factor_failed")?;
        let why = crate::mail::why(&t, "second_factor_failed")?.replace(":vereniging", vereniging);

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            time: at.in_tz("Europe/Amsterdam")?.strftime("%Y-%m-%d %H:%M").to_string(),
            link,
        })
    }
}

/// The job that sends [`FailedSecondFactorMail`] to the user.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct FailedSecondFactorNotice {
    pub vereniging: VerenigingId,
    pub user: UserId,
    /// When the second factor failed.
    pub at: Timestamp,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "user.second_factor_failed", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl FailedSecondFactorNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, notice) = vereniging
            .scope(async || {
                let user = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(self.user))
                    .first_or_fail()
                    .await?;
                let link = url::route(account_passkeys::index, ())?;
                let locale = user.language().await?;
                let named = Vereniging::find_or_fail(vereniging).await?.name;
                let notice = FailedSecondFactorMail::new(locale, &named, self.at, link)?;

                Ok((user.person().await?, notice))
            })
            .await?;

        match MailKind::FailedSecondFactor.to(&person).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
