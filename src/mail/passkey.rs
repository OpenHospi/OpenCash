// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails about passkeys: a change, the hardware-key requirement and a recovery code.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::{account_passkeys, users};
use crate::models::{Locale, MailKind, PasskeyChange, RECOVERY_CODE_LIFETIME, User, UserId, Vereniging, VerenigingId};

/// The e-mail that tells the bestuur the penningmeester switched the hardware-key requirement.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.hardware-key")]
pub struct HardwareKeyMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    change: &'static str,
    vereniging: String,
    link: String,
}

impl HardwareKeyMail {
    /// Writes the notice that the requirement went on or off in `vereniging`, with `link` to the
    /// own passkeys, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, on: bool, vereniging: &str, link: String) -> laravel::Result<Self> {
        let change = if on { "hardware_key_on" } else { "hardware_key_off" };
        let (t, subject) = crate::mail::strings(locale, change)?;
        let why = crate::mail::why(&t, change)?.replace(":vereniging", vereniging);

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            change,
            vereniging: vereniging.to_owned(),
            link,
        })
    }
}

/// The job that sends [`HardwareKeyMail`] to one member of the bestuur.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct HardwareKeyNotice {
    pub vereniging: VerenigingId,
    pub recipient: UserId,
    pub on: bool,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "passkey.hardware_key_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl HardwareKeyNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, notice) = vereniging
            .scope(async || {
                let recipient = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(self.recipient))
                    .first_or_fail()
                    .await?;
                let link = url::route(account_passkeys::index, ())?;
                let locale = recipient.language().await?;
                let named = Vereniging::find_or_fail(vereniging).await?.name;
                let notice = HardwareKeyMail::new(locale, self.on, &named, link)?;

                Ok((recipient.person().await?, notice))
            })
            .await?;

        match MailKind::HardwareKeyRequired.to(&person).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}

/// The e-mail that tells a user, and for a penningmeester's passkeys or a reset the penningmeester
/// and the bestuur, that a passkey of the user was added or removed.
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
    link: String,
}

impl PasskeyChangedMail {
    /// Writes the notice of `change` to the passkeys of `name` in `vereniging`, with `link` to the
    /// account, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(
        locale: Locale,
        change: PasskeyChange,
        name: &str,
        vereniging: &str,
        link: String,
    ) -> laravel::Result<Self> {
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
            link,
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
                let recipient = user(self.recipient).await?;
                // The recipient's own passkeys, or the users of the vereniging for the bestuur.
                let link = if self.recipient == self.user {
                    url::route(account_passkeys::index, ())?
                } else {
                    url::route(users::index, ())?
                };
                let changed = user(self.user).await?.person().await?;
                let locale = recipient.language().await?;
                let named = Vereniging::find_or_fail(vereniging).await?.name;
                let notice = PasskeyChangedMail::new(locale, self.change, &changed.name, &named, link)?;

                Ok((recipient.person().await?, notice))
            })
            .await?;

        match MailKind::PasskeyChanged.to(&person).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}

/// The e-mail with the code that, with a recovery code, lets a user make a new passkey.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.recovery-code")]
pub struct RecoveryCodeMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    code: String,
    minutes: i64,
}

impl RecoveryCodeMail {
    /// Writes the e-mail of `code` in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, code: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "recovery_code")?;
        let why = crate::mail::why(&t, "recovery_code")?;

        Ok(Self {
            subject,
            t,
            why,
            locale,
            code: code.to_owned(),
            minutes: RECOVERY_CODE_LIFETIME.as_mins(),
        })
    }
}

impl RecoveryCodeMail {
    /// Returns the code the e-mail carries.
    pub fn code(&self) -> &str {
        &self.code
    }
}
