// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail to the penningmeester a week before the bank's consent for Ponto ends.

use jiff::SignedDuration;
use laravel::mail::Mailable;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{Locale, MailKind, PontoConnection, PontoConsent, RoleKind, Vereniging, VerenigingId};

/// How long before the consent ends the one mail goes.
const MAIL: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The job that mails the penningmeester once, 7 days before the bank's consent ends.
#[derive(Debug, Queueable)]
pub struct PontoConsentNotice {
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). The mail
// is marked sent after it went, so a retry after a failed send tries again.
#[job(name = "ponto.consent_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl PontoConsentNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let due = vereniging
            .scope(async || {
                let Some(consent) = PontoConsent::due(vereniging, MAIL).await? else {
                    return Ok(None);
                };
                let Some(ends_at) = consent.ends_at.filter(|_| !consent.lapsed) else {
                    return Ok(None);
                };
                let mailed = PontoConnection::of(vereniging)
                    .await?
                    .and_then(|connection| connection.consent_mailed_for);
                if mailed == Some(ends_at) {
                    return Ok(None);
                }
                let found = Vereniging::find_or_fail(vereniging).await?;
                let recipients = found.notice_recipients(&[RoleKind::Penningmeester]).await?;
                Ok(Some((ends_at, found.name, recipients)))
            })
            .await?;
        let Some((ends_at, named, recipients)) = due else {
            return Ok(());
        };
        for recipient in recipients {
            if let Some(mail) = MailKind::PontoConsent(vereniging).to(recipient.address).await? {
                mail.send(PontoConsentMail::new(recipient.locale, &named, ends_at)?)
                    .await?;
            }
        }

        vereniging
            .scope(async || {
                let mut connection = PontoConnection::of(vereniging).await?.or_abort(404)?;
                update!(connection {
                    consent_mailed_for: Some(ends_at),
                })
                .await
                .map(drop)
            })
            .await
    }
}

/// The e-mail that tells the penningmeester the bank's consent ends in a week, with a link to
/// renew it.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.ponto-consent")]
pub struct PontoConsentMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    ends_on: String,
    link: String,
}

impl PontoConsentMail {
    /// Writes the notice to `vereniging` that the consent ends at `ends_at`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, ends_at: Timestamp) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "ponto_consent")?;
        let why = crate::mail::why(&t, "ponto_consent")?.replace(":vereniging", vereniging);
        let ends_on = ends_at.in_tz("Europe/Amsterdam")?.date().to_string();
        Ok(Self {
            subject: subject.replace(":date", &ends_on),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            ends_on,
            link: route!(integrations::show, Integration::Ponto.slug())?,
        })
    }
}
