// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail with the link that confirms a user's new e-mail address.

use laravel::mail::{Address, Mailable};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::email_confirmations;
use crate::models::{EMAIL_CONFIRMATION_LIFETIME, Locale, MailKind, User, UserId, Vereniging, VerenigingId};

/// The confirmation e-mail to the new address.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.email-confirmation")]
pub struct EmailConfirmationMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    hours: i64,
    link: String,
}

impl EmailConfirmationMail {
    /// Writes the confirmation of a new address for an account at `vereniging`, with `link`, in
    /// `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "email_confirmation")?;
        let why = crate::mail::why(&t, "email_confirmation")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject,
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            hours: EMAIL_CONFIRMATION_LIFETIME,
            link,
        })
    }

    /// Returns the confirmation link.
    pub fn link(&self) -> &str {
        &self.link
    }
}

/// Sends [`EmailConfirmationMail`] to the address user `user` asked at `asked`, unless a later
/// request replaced it. It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct EmailConfirmation {
    pub vereniging: VerenigingId,
    pub user: UserId,
    /// When the address was asked, in microseconds, which the link names.
    pub asked: i64,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "user.email_confirmation", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl EmailConfirmation {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let message = vereniging
            .scope(async || {
                let Some(user) = User::awaiting_email(self.user, self.asked).await? else {
                    return Ok(None);
                };
                let Some(address) = user.decrypt_pending_email().await? else {
                    return Ok(None);
                };
                let link = url::temporary_signed_route(
                    email_confirmations::show,
                    EMAIL_CONFIRMATION_LIFETIME.hours(),
                    [
                        ("user", user.id.to_string()),
                        ("vereniging", vereniging.to_string()),
                        ("asked", self.asked.to_string()),
                    ],
                )?;
                let named = Vereniging::find_or_fail(vereniging).await?.name;
                let message = EmailConfirmationMail::new(user.language().await?, &named, link)?;

                Ok(Some((address, message)))
            })
            .await?;

        match message {
            Some((address, message)) => match MailKind::EmailConfirmation.to(Address::new(address)).await? {
                Some(mail) => mail.send(message).await.map(drop),
                None => Ok(()),
            },
            None => Ok(()),
        }
    }
}
