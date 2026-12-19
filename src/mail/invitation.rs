// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that invites a person to a vereniging.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::{invitations, sign_in};
use crate::models::{
    INVITATION_LIFETIME, Invitation, InvitationId, Locale, MailKind, User, Vereniging, VerenigingId, VerenigingStatus,
    today,
};

/// The invitation e-mail: the link that enrols a passkey and the vereniging's own sign-in link.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.invitation")]
pub struct InvitationMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    name: String,
    vereniging: String,
    hours: i64,
    enrol: String,
    sign_in: String,
}

impl InvitationMail {
    /// Writes the invitation of `name` to `vereniging`, with the links `enrol` and `sign_in`, in
    /// `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, name: &str, vereniging: &str, enrol: String, sign_in: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "invitation")?;
        let why = crate::mail::why(&t, "invitation")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            name: name.to_owned(),
            vereniging: vereniging.to_owned(),
            hours: INVITATION_LIFETIME,
            enrol,
            sign_in,
        })
    }

    /// Returns the link that enrols the passkey.
    pub fn enrol(&self) -> &str {
        &self.enrol
    }
}

/// Sends the e-mail of an invitation: the link that enrols a passkey, with the vereniging's own
/// sign-in link.
///
/// It waits on the queue with ids only; the address is decrypted when it runs.
#[derive(Debug, Queueable)]
pub struct SendInvitation {
    pub vereniging: VerenigingId,
    pub invitation: InvitationId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "user.invitation", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendInvitation {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let message = vereniging
            .scope(async || {
                let invitation = Invitation::find_or_fail(self.invitation).await?;
                let user = User::find_or_fail(invitation.user_id).await?;
                let voided = invitation.accepted_at.is_some() || !invitation.is_latest().await?;
                // An accepted or a later invitation voided this link, so its e-mail would only mislead.
                if voided {
                    return Ok(None);
                }
                let vereniging = Vereniging::find_or_fail(vereniging).await?;
                // A mail the queue held for a later day still goes only to a vereniging that may
                // invite: not a suspended or rejected one, nor one that is leaving.
                let today = today()?;
                let stopped = matches!(
                    vereniging.status,
                    VerenigingStatus::Rejected | VerenigingStatus::Suspended
                ) || vereniging.read_only_from().is_some_and(|from| from <= today);
                if stopped {
                    return Ok(None);
                }
                let person = user.person().await?;
                let enrol = url::temporary_signed_route(
                    invitations::show,
                    INVITATION_LIFETIME.hours(),
                    [
                        ("user", user.id.to_string()),
                        ("vereniging", vereniging.id.to_string()),
                        ("invitation", invitation.id.to_string()),
                    ],
                )?;
                let sign_in = url::route(sign_in::show, ())?;
                let message =
                    InvitationMail::new(user.language().await?, &person.name, &vereniging.name, enrol, sign_in)?;

                Ok(Some((person, message)))
            })
            .await?;

        match message {
            Some((person, message)) => match MailKind::Invitation.to(&person).await? {
                Some(mail) => mail.send(message).await.map(drop),
                None => Ok(()),
            },
            None => Ok(()),
        }
    }
}
