// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The dormancy of a vereniging where no role holder signs in: after 24 months one notice goes,
//! its Mollie connection ends and the Congressus sync stops, and everything else keeps working
//! (docs/ARCHITECTURE.md 4.11, "Inactief"). The retention schedule runs on; dormancy deletes
//! nothing.

use laravel::db;
use laravel::mail::Mailable;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::http::handlers::sign_in;
use crate::models::{MailKind, MollieConnection, Role, RoleKind, User, Vereniging, VerenigingId, today};

/// The months without a role holder's sign-in after which the vereniging is dormant.
const DORMANT: i32 = 24;

/// The notice sent about a vereniging where no role holder signs in, so it goes once per last
/// sign-in.
#[model(table = "dormancy_notices")]
struct DormancyNotice {
    id: i64,
    #[default]
    vereniging_id: VerenigingId,
    since: Date,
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

/// Sends the notice to every vereniging that fell dormant and ends its Mollie connection.
///
/// # Errors
///
/// Returns the database's error, a [`crate::encryption::KeyError`], and the errors of ending a
/// Mollie connection; a later run finishes what failed.
pub async fn run() -> laravel::Result<()> {
    let signed_in_before = today()?.checked_sub(DORMANT.months())?;
    let due = db::query!("SELECT verenigingen_with_dormancy_due({signed_in_before})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        vereniging.scope(async || fall_asleep(vereniging).await).await?;
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"; #759 decision 5): one notice at 24 months, the
// Mollie token revoked; the Congressus sync checks the dormancy itself.
async fn fall_asleep(vereniging: VerenigingId) -> laravel::Result<()> {
    let since = Vereniging::find_or_fail(vereniging).await?.role_signed_in_on;
    MollieConnection::end_unattended(vereniging, "dormancy").await?;
    let sent = DormancyNotice::query()
        .filter(DormancyNotice::vereniging_id.eq(vereniging))
        .filter(DormancyNotice::since.eq(since))
        .exists()
        .await?;
    if sent {
        return Ok(());
    }
    create!(DormancyNotice { since }).await?;

    DormancyMailing { vereniging, since }.dispatch().await.map(drop)
}

/// The e-mail that tells the bestuur since when nobody with a role signed in at the vereniging, and
/// that its Mollie connection ended and its Congressus sync stopped.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.dormancy")]
pub struct DormancyMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    since: String,
    link: String,
}

impl DormancyMail {
    /// Writes the notice to `vereniging`, where no role holder signed in since `since`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, since: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "dormant")?;
        let why = crate::mail::why(&t, "dormant")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            since: since.strftime("%Y-%m-%d").to_string(),
            link: route!(sign_in::show)?,
        })
    }
}

/// The job that sends [`DormancyMail`] to every holder of the penningmeester, bestuur and
/// kascommissie roles and to the vereniging's role address, each person in their own language. It
/// waits on the queue with the vereniging's id and the day it counts from.
#[derive(Debug, Queueable)]
pub struct DormancyMailing {
    pub vereniging: VerenigingId,
    pub since: Date,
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
                mail.send(DormancyMail::new(*locale, &named, self.since)?).await?;
            }
        }
        // NOTE: docs/ARCHITECTURE.md 4.3 and 4.11: the role address of the signup hears it too.
        if let Some(email) = role_address
            && let Some(mail) = MailKind::Dormancy.to(email.as_str()).await?
        {
            mail.send(DormancyMail::new(Locale::default(), &named, self.since)?)
                .await?;
        }

        Ok(())
    }
}
