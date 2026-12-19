// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The notice that tells people a passkey of a user was added or removed.

use laravel::mail::Mailable;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::http::handlers::{account_passkeys, users};
use crate::models::{MailKind, User, UserId, Vereniging, VerenigingId};

/// What changed in a user's passkeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasskeyChange {
    Added,
    Removed,
    /// A recovery code and an e-mailed code gave the account a new passkey.
    Recovered,
    /// A bestuurslid proposed to reset the passkeys of the penningmeester.
    ResetProposed,
    /// Every passkey of the account was revoked, and a new invitation is on its way.
    Reset,
    /// The account signs in through the vereniging's issuer as well.
    IssuerLinked,
}

impl PasskeyChange {
    fn strings(self) -> &'static str {
        match self {
            Self::Added => "passkey_added",
            Self::Removed => "passkey_removed",
            Self::Recovered => "passkey_recovered",
            Self::ResetProposed => "passkey_reset_proposed",
            Self::Reset => "passkey_reset",
            Self::IssuerLinked => "issuer_linked",
        }
    }

    /// Tells whether the bestuur hears of the change whoever the user is: a reset is never the
    /// user's own doing.
    pub(super) fn tells_the_bestuur(self) -> bool {
        match self {
            Self::ResetProposed | Self::Reset => true,
            Self::Added | Self::Removed | Self::Recovered | Self::IssuerLinked => false,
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
