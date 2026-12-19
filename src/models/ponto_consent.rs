// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The end of the bank's consent to read an account through Ponto: a banner from 14 days before
//! and one mail to the penningmeester 7 days before (#181, decision of 2026-12-19).

use jiff::SignedDuration;
use laravel::db;
use laravel::mail::Mailable;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::http::handlers::integrations;
use crate::http::handlers::language::Locale;
use crate::models::{
    IntegrationPolicy, MailKind, PontoAccount, PontoConnection, RoleKind, User, Vereniging, VerenigingId, today,
};

/// How long before the consent ends the banner shows.
const BANNER: SignedDuration = SignedDuration::from_hours(14 * 24);
/// How long before the consent ends the one mail goes.
const MAIL: SignedDuration = SignedDuration::from_hours(7 * 24);

/// A consent that ends soon or ended, for the banner that offers to renew it.
#[derive(Debug)]
pub struct PontoConsent {
    /// The first end among the linked accounts; `None` once Ponto refused the refresh token.
    pub ends_at: Option<Timestamp>,
    /// The linked account whose consent ends first, renewed at Ponto; `None` when only linking again
    /// renews it.
    pub account: Option<i64>,
    /// Whether reading stopped.
    pub lapsed: bool,
}

impl PontoConsent {
    /// Returns the consent of `vereniging` when it ends within `within` or ended. Runs inside the
    /// vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: Ponto Connect v2 API reference, "Account": `authorizationExpirationExpectedAt` is "when the
    // authorization towards the account is expected to end".
    pub async fn due(vereniging: VerenigingId, within: SignedDuration) -> laravel::Result<Option<Self>> {
        let Some(connection) = PontoConnection::of(vereniging).await? else {
            return Ok(None);
        };
        if connection.reauthorize {
            return Ok(Some(Self {
                ends_at: None,
                account: None,
                lapsed: true,
            }));
        }
        let first = PontoAccount::query()
            .filter(
                PontoAccount::vereniging_id.eq(vereniging)
                    & PontoAccount::bank_account_id.is_not_null()
                    & PontoAccount::authorization_expires_at.is_not_null(),
            )
            .order_by(PontoAccount::authorization_expires_at)
            .first()
            .await?;
        let now = laravel::now().timestamp();
        Ok(first.and_then(|account| {
            let ends_at = account.authorization_expires_at?;
            (ends_at <= now.checked_add(within).ok()?).then(|| Self {
                ends_at: Some(ends_at),
                account: Some(account.id),
                lapsed: ends_at <= now,
            })
        }))
    }

    /// Returns the banner's props for `user`: only someone who may renew the consent sees it.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn banner(user: &User) -> laravel::Result<Option<Value>> {
        if !user.can(IntegrationPolicy::connect, ()).await? {
            return Ok(None);
        }
        Ok(Self::due(user.vereniging_id, BANNER)
            .await?
            .map(|consent| json!({ "endsAt": consent.ends_at, "account": consent.account, "lapsed": consent.lapsed })))
    }
}

/// Queues the consent check of every active vereniging with a Ponto connection.
///
/// # Errors
///
/// Returns the database's or the queue's error.
pub async fn notify_due() -> laravel::Result<()> {
    let today = today()?;
    let due = db::query!("SELECT verenigingen_with_ponto({today})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        PontoConsentNotice { vereniging }.dispatch().await?;
    }

    Ok(())
}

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
            link: route!(integrations::index)?,
        })
    }
}
