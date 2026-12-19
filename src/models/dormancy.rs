// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The dormancy of a vereniging where no role holder signs in: notices at 12 and 18 months, then
//! at 24 months it reads only, its Mollie connection ends, and a notice goes every year
//! (docs/ARCHITECTURE.md 4.11, "Inactief"). The retention schedule runs on; dormancy deletes
//! nothing.

use laravel::db;
use laravel::errors::Status;
use laravel::mail::Mailable;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Unit;
use laravel::time::civil::Date;
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::http::handlers::sign_in;
use crate::models::{MailKind, MollieConnection, Role, RoleKind, User, Vereniging, VerenigingId, today};

/// The months without a role holder's sign-in after which the first notice goes.
const FIRST_NOTICE: i32 = 12;

/// The months without a role holder's sign-in after which the second notice goes.
const SECOND_NOTICE: i32 = 18;

/// The months without a role holder's sign-in after which the vereniging is dormant.
const DORMANT: i32 = 24;

/// Why a dormant vereniging refuses a change.
#[derive(Debug, thiserror::Error, Status)]
pub enum DormancyError {
    #[error("no role holder signed in for 24 months, so the vereniging reads only")]
    #[status(403)]
    Dormant,
}

/// A notice sent about a vereniging where no role holder signs in, so each goes once.
#[model(table = "dormancy_notices")]
struct DormancyNotice {
    id: i64,
    #[default]
    vereniging_id: VerenigingId,
    since: Date,
    months: i16,
}

impl Vereniging {
    /// Tells whether the vereniging is dormant: no role holder signed in for 24 months.
    ///
    /// # Errors
    ///
    /// Returns an error when the time zone database lacks Europe/Amsterdam.
    pub fn is_dormant(&self) -> laravel::Result<bool> {
        Ok(self.role_signed_in_on.checked_add(DORMANT.months())? <= today()?)
    }
}

/// Sends the notices that are due and ends the Mollie connection of every dormant vereniging.
///
/// # Errors
///
/// Returns the database's error, a [`crate::encryption::KeyError`], and the errors of ending a
/// Mollie connection; a later run finishes what failed.
pub async fn run() -> laravel::Result<()> {
    let today = today()?;
    let signed_in_before = today.checked_sub(FIRST_NOTICE.months())?;
    let due = db::query!("SELECT verenigingen_with_dormancy_due({signed_in_before})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        vereniging.scope(async || keep_watch(vereniging, today).await).await?;
    }

    Ok(())
}

async fn keep_watch(vereniging: VerenigingId, today: Date) -> laravel::Result<()> {
    let since = Vereniging::find_or_fail(vereniging).await?.role_signed_in_on;
    let Some(months) = due_notice(since, today)? else {
        return Ok(());
    };
    if i32::from(months) >= DORMANT {
        MollieConnection::end_unattended(vereniging, "dormancy").await?;
    }
    let sent = DormancyNotice::query()
        .filter(DormancyNotice::vereniging_id.eq(vereniging))
        .filter(DormancyNotice::since.eq(since))
        .filter(DormancyNotice::months.eq(months))
        .exists()
        .await?;
    if sent {
        return Ok(());
    }
    create!(DormancyNotice { since, months }).await?;

    DormancyMailing {
        vereniging,
        since,
        months,
    }
    .dispatch()
    .await
    .map(drop)
}

/// Returns the notice due on `today` after a role holder last signed in on `since`: none before
/// 12 months, then 12, 18, 24 and every 12 months after that. A late run skips a notice it missed.
// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief", owner 2026-12-15): notices after 12 and 18
// months, dormant after 24 with a notice every year.
fn due_notice(since: Date, today: Date) -> laravel::Result<Option<i16>> {
    let months = today.since((Unit::Month, since))?.get_months();
    let due = match months {
        ..FIRST_NOTICE => return Ok(None),
        FIRST_NOTICE..SECOND_NOTICE => FIRST_NOTICE,
        SECOND_NOTICE..DORMANT => SECOND_NOTICE,
        _ => DORMANT + (months - DORMANT) / 12 * 12,
    };

    Ok(Some(i16::try_from(due)?))
}

/// The e-mail that tells the bestuur since when nobody with a role signed in at the vereniging,
/// and when the vereniging reads only or since when it does.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.dormancy")]
pub struct DormancyMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    kind: &'static str,
    vereniging: String,
    since: String,
    dormant_on: String,
    link: String,
}

impl DormancyMail {
    /// Writes the notice `months` after a role holder of `vereniging` last signed in on `since`,
    /// in `locale`: a warning before 24 months, the dormancy from then on.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read, or the date of the dormancy
    /// overflows.
    pub fn new(locale: Locale, vereniging: &str, since: Date, months: i16) -> laravel::Result<Self> {
        let kind = if i32::from(months) < DORMANT {
            "dormancy_notice"
        } else {
            "dormant"
        };
        let (t, subject) = crate::mail::strings(locale, kind)?;
        let why = crate::mail::why(&t, kind)?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            kind,
            vereniging: vereniging.to_owned(),
            since: since.strftime("%Y-%m-%d").to_string(),
            dormant_on: since.checked_add(DORMANT.months())?.strftime("%Y-%m-%d").to_string(),
            link: route!(sign_in::show)?,
        })
    }
}

/// The job that sends [`DormancyMail`] to every holder of the penningmeester, bestuur and
/// kascommissie roles and to the vereniging's role address, each person in their own language. It
/// waits on the queue with the vereniging's id, the day it counts from and the step.
#[derive(Debug, Queueable)]
pub struct DormancyMailing {
    pub vereniging: VerenigingId,
    pub since: Date,
    pub months: i16,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.dormancy_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl DormancyMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (people, named, role_address) = vereniging
            .scope(async || {
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur, RoleKind::Kascommissie]))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(holders))
                    .get()
                    .await?;
                let mut people = Vec::with_capacity(users.len());
                for user in &users {
                    people.push((user.person().await?, user.language().await?));
                }
                let found = Vereniging::find_or_fail(vereniging).await?;
                let role_address = found.decrypt_role_address().await?;

                Ok((people, found.name, role_address))
            })
            .await?;
        for (person, locale) in &people {
            if let Some(mail) = MailKind::Dormancy.to(person).await? {
                mail.send(DormancyMail::new(*locale, &named, self.since, self.months)?)
                    .await?;
            }
        }
        // NOTE: docs/ARCHITECTURE.md 4.3 and 4.11: the role address of the signup hears it too.
        if let Some(email) = role_address
            && let Some(mail) = MailKind::Dormancy.to(email.as_str()).await?
        {
            mail.send(DormancyMail::new(Locale::default(), &named, self.since, self.months)?)
                .await?;
        }

        Ok(())
    }
}
