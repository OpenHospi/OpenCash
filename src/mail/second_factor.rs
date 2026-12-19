// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail about failed second-factor attempts.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::url;
use serde_json::Value;

use crate::http::handlers::account_passkeys;
use crate::models::{Locale, MailKind, User, UserId, Vereniging, VerenigingId};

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
