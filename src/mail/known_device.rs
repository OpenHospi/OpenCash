// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail about a sign-in from a device the user has not used before.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::url;
use serde_json::Value;

use crate::http::handlers::account_passkeys;
use crate::models::{Locale, MailKind, User, UserId, Vereniging, VerenigingId};

/// The e-mail that tells a user of a sign-in from a device the user did not use before.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.unknown-device")]
pub struct UnknownDeviceMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    time: String,
    link: String,
}

impl UnknownDeviceMail {
    /// Writes the notice of a sign-in to `vereniging` at `at`, with `link` to the own passkeys, in `locale`, with the
    /// time in the Netherlands and no place.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read, or the time zone database
    /// lacks Europe/Amsterdam.
    pub fn new(locale: Locale, vereniging: &str, at: Timestamp, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "unknown_device")?;
        let why = crate::mail::why(&t, "unknown_device")?.replace(":vereniging", vereniging);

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

/// The job that sends [`UnknownDeviceMail`] to the user who signed in.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct UnknownDeviceNotice {
    pub vereniging: VerenigingId,
    pub user: UserId,
    /// When the user signed in.
    pub at: Timestamp,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "user.unknown_device", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl UnknownDeviceNotice {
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
                let notice = UnknownDeviceMail::new(locale, &named, self.at, link)?;

                Ok((user.person().await?, notice))
            })
            .await?;

        match MailKind::UnknownDevice.to(&person).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
