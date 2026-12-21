// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup of a new vereniging as a wizard of three steps (`docs/ARCHITECTURE.md` 4.3 and 4.4):
//! the vereniging found by its KvK number or without one, the vereniging's details, and the
//! applicant's account with the code that confirms the address and the passkey that founds the
//! pending administration.

pub mod account;
pub mod code;
pub mod in_use;
pub mod kvk;
pub mod passkey;
pub mod vereniging;
pub mod without_kvk;

use aws_lc_rs::digest::{SHA256, digest};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::PasskeyRegistration;

use crate::config::signup::SignupLimits;
use crate::http::middleware::network;
use crate::kvk::{KvkAnswer, KvkNumber};
use crate::models::Locale;
use crate::models::{BoardRole, Challenge, MailKind, Person, SignupCode, SignupVereniging, UserId, VerenigingId};

pub(crate) const SIGNUP: &str = "signup";

/// The pages of the signup, in order. The account, its code and its passkey are the third step.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Page {
    Kvk,
    Vereniging,
    Account,
    Code,
    Passkey,
}

impl Page {
    /// Returns the step of the progress bar the page belongs to, out of three.
    pub(crate) fn step(self) -> u8 {
        match self {
            Self::Kvk => 1,
            Self::Vereniging => 2,
            Self::Account | Self::Code | Self::Passkey => 3,
        }
    }
}

/// A KvK number and what the KvK source said of it.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Found {
    pub number: KvkNumber,
    pub answer: KvkAnswer,
}

/// The applicant, the place in the bestuur and the code that confirms the address.
#[derive(Serialize, Deserialize)]
pub(crate) struct Account {
    pub applicant: Person,
    pub board_role: BoardRole,
    pub code: SignupCode,
    pub confirmed: bool,
}

/// The ids taken for the vereniging and the account a passkey founds, with its challenge.
#[derive(Serialize, Deserialize)]
pub(crate) struct Enrolment {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub state: Challenge<PasskeyRegistration>,
}

/// A signup in progress, kept in the session that started it (ASVS 5.0 6.6.2). It starts with the
/// first step, with a KvK number found or without one.
#[derive(Serialize, Deserialize)]
pub(crate) struct Applying {
    pub found: Option<Found>,
    pub vereniging: Option<SignupVereniging>,
    pub account: Option<Account>,
    pub enrolment: Option<Enrolment>,
}

impl Applying {
    /// Starts a signup with the vereniging a KvK number found, or without a number.
    fn start(found: Option<Found>) -> Self {
        Self {
            found,
            vereniging: None,
            account: None,
            enrolment: None,
        }
    }

    /// Returns the first page this signup has not done.
    fn next(&self) -> Page {
        match &self.account {
            _ if self.vereniging.is_none() => Page::Vereniging,
            None => Page::Account,
            Some(account) if !account.confirmed => Page::Code,
            Some(_) => Page::Passkey,
        }
    }
}

/// Returns the signup of the session when it reached `page`, or the redirect to the page it is at.
pub(crate) fn reached(session: &Session, page: Page) -> Result<Applying, Redirect> {
    match session.get::<Applying>(SIGNUP) {
        Some(applying) if applying.next() >= page => Ok(applying),
        Some(applying) => Err(redirect_to(applying.next())),
        None => Err(redirect_to(Page::Kvk)),
    }
}

/// Returns the redirect to `page`.
pub(crate) fn redirect_to(page: Page) -> Redirect {
    match page {
        Page::Kvk => redirect!(kvk::show),
        Page::Vereniging => redirect!(vereniging::show),
        Page::Account => redirect!(account::show),
        Page::Code => redirect!(code::show),
        Page::Passkey => redirect!(passkey::show),
    }
}

/// Returns the key the cache counts an e-mail address under, a hash rather than the address.
pub(crate) fn address_key(email: &str) -> String {
    digest(&SHA256, email.to_lowercase().as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Counts a code for `email` and e-mails it.
pub(crate) async fn send_code(email: &str, locale: Locale, limits: &SignupLimits) -> laravel::Result<SignupCode> {
    rate_limit::attempt(
        &format!("signup-codes|address:{}", address_key(email)),
        Limit::per_hour(limits.codes_per_hour),
    )
    .await??;
    let (code, mail) = SignupCode::issue(locale)?;
    // NOTE: laravel-rust 0.4 mail.md, "Queueing mail": a queued mail is encrypted with the
    // application key, so the code is no plaintext in the queue.
    if let Some(pending) = MailKind::SignupCode.to(email).await? {
        pending.queue(mail).await?;
    }

    Ok(code)
}

/// The keys and limits of new administrations: per client network in 24 hours, and in total per day.
pub(crate) fn founding_limits(request: &Request, limits: &SignupLimits) -> [(String, Limit); 2] {
    [
        (
            format!("signups|address:{}", network(request.ip())),
            Limit::per_day(limits.per_address),
        ),
        ("signups|all".to_owned(), Limit::per_day(limits.per_day)),
    ]
}

/// Refuses with a `429` when a signup could not found its administration anyway.
pub(crate) async fn refuse_past_the_limits(request: &Request, limits: &SignupLimits) -> laravel::Result<()> {
    for (key, limit) in founding_limits(request, limits) {
        rate_limit::check(&key, limit).await??;
    }

    Ok(())
}
