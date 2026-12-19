// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails of a signup: its code and the notice to the OpenCash team.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::kvk::KvkCheck;
use crate::models::{CODE_LIFETIME, Locale, MailKind, Signup, Vereniging, VerenigingId, VerenigingKind};

/// The e-mail with the code that confirms the address of a signup.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.signup-code")]
pub struct SignupCodeMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    code: String,
    minutes: i64,
    sent: String,
}

impl SignupCodeMail {
    /// Writes the e-mail of `code`, sent at `sent`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, code: &str, sent: Timestamp) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "signup_code")?;
        let why = crate::mail::why(&t, "signup_code")?;
        let sent = sent.in_tz("Europe/Amsterdam").map_or_else(
            |_| sent.to_string(),
            |zoned| zoned.strftime("%d-%m-%Y %H:%M").to_string(),
        );

        Ok(Self {
            subject,
            t,
            why,
            locale,
            code: code.to_owned(),
            minutes: CODE_LIFETIME.as_mins(),
            sent,
        })
    }

    /// Returns the code the e-mail carries.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }
}

/// The e-mail that tells the OpenCash team a vereniging signed up, with the metadata the admin
/// dashboard shows of it: no applicant, no address and no ledger data.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-signup")]
pub struct TeamSignupMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    city: String,
    kind: Option<String>,
    kvk_check: String,
    link: String,
}

impl TeamSignupMail {
    /// Writes the notice of the signup of `vereniging` from `city`, with what its `kind` and KvK
    /// `check` are, and a `link` to it in the admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or lack a label of the signup.
    pub fn new(
        locale: Locale,
        vereniging: &str,
        city: &str,
        kind: Option<VerenigingKind>,
        check: KvkCheck,
        link: String,
    ) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_signup")?;
        let why = crate::mail::why(&t, "team_signup")?;
        let label = |group: &str, value: Value| -> laravel::Result<String> {
            let key = String::deserialize(value)?;
            Ok(String::deserialize(&t["team_signup"][group][key.as_str()])?)
        };
        let kind = kind
            .map(|kind| label("kinds", serde_json::to_value(kind)?))
            .transpose()?;
        let kvk_check = label("kvk_checks", serde_json::to_value(check)?)?;

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why,
            locale,
            vereniging: vereniging.to_owned(),
            city: city.to_owned(),
            kind,
            kvk_check,
            link,
            t,
        })
    }
}

/// The job that sends [`TeamSignupMail`] to the team's address. It waits on the queue with the
/// vereniging's id only and reads the rest when it runs.
#[derive(Debug, Queueable)]
pub struct TeamSignupNotice {
    pub vereniging: VerenigingId,
}

impl TeamSignupNotice {
    /// Queues the notice of a new signup, when the team's address is set.
    ///
    /// # Errors
    ///
    /// Returns the queue's error.
    pub async fn queue(vereniging: VerenigingId) -> laravel::Result<()> {
        if laravel::config().section::<AdminDashboard>().notify_address().is_none() {
            return Ok(());
        }
        Self { vereniging }.dispatch().await.map(drop)
    }
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "signup.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamSignupNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let (name, signup) = id
            .scope(async || {
                Ok((
                    Vereniging::find_or_fail(id).await?.name,
                    Signup::find_or_fail(id).await?,
                ))
            })
            .await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let notice = TeamSignupMail::new(Locale::Nl, &name, &signup.city, signup.kind, signup.kvk_check, link)?;
        match MailKind::TeamSignupNotice.to(address).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
