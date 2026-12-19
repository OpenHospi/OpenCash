// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging that leaves OpenCash: its own end date, the days it stays readable after it, and
//! its deletion by the schedule once they passed (docs/ARCHITECTURE.md 4.11).

use std::collections::BTreeSet;

use laravel::auth::{Authorizable, policy};
use laravel::db::{self, col};
use laravel::errors::Status;
use laravel::mail::Mailable;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::url;
use serde::Deserialize;
use serde_json::Value;

use super::{
    AuditAction, AuditRecord, MailKind, MollieConnection, Person, Role, RoleKind, User, UserId, Vereniging,
    VerenigingId, today,
};
use crate::encryption::{self, KeyError};
use crate::http::handlers::exports;
use crate::http::handlers::language::Locale;

/// The days after the end date that everything stays readable and the export downloads.
// NOTE: Verordening (EU) 2023/2854 art. 25 lid 2 onder a and g; verwerkersovereenkomst art. 15 lid 4.
pub const READ_ONLY_DAYS: i32 = 30;
/// The days after the vereffening ended that the vereffenaar or bewaarder downloads the export.
// NOTE: BW 2:24 (the bewaarder keeps the books seven years); verwerkersovereenkomst art. 17 lid 3.
pub const LIQUIDATION_DAYS: i32 = 90;

/// Why the end date cannot be set or withdrawn.
#[derive(Debug, thiserror::Error, Status)]
pub enum LeaveError {
    #[error("the end date lies in the past")]
    #[status(422)]
    Past,
    #[error("the end date has passed, so it no longer moves")]
    #[status(422)]
    Passed,
    #[error("the vereniging left OpenCash and reads only")]
    #[status(403)]
    ReadOnly,
}

/// Who may set and withdraw the end date: the penningmeester and the bestuur.
pub struct LeavePolicy;

#[policy]
impl LeavePolicy {
    /// Allows the penningmeester and the other bestuursleden (verwerkersovereenkomst art. 15 lid 2).
    pub async fn leave(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur)))
    }
}

/// An end date a bestuurslid set, which keeps who was in the bestuur that day.
#[model]
pub struct LeaveDate {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub leaves_on: Date,
    pub set_by: UserId,
    #[default]
    pub set_at: Timestamp,
}

// NOTE: verwerkersovereenkomst art. 15 lid 2 and 3; decision 10 on #759 (2026-12-18): one bestuurslid
// sets the end date, the bestuur and the role address hear of it, and any bestuurslid withdraws it
// until that day.
impl Vereniging {
    /// Sets the last day everything works for `actor`'s vereniging, today or later, keeps who is in
    /// the bestuur today for the confirmation of the deletion, and tells the bestuur and the role
    /// address. The bestuurslid confirmed that the vereniging keeps its administratie itself, which
    /// the validation of the form requires.
    ///
    /// # Errors
    ///
    /// Returns a `403` for a user who is no bestuurslid, [`LeaveError`] for a date in the past or an
    /// end date that passed, and the database's error.
    // NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 keep the bewaarplicht with the vereniging.
    pub async fn set_leaving(actor: &User, leaves_on: Date) -> laravel::Result<()> {
        Self::check_leaving(actor).await?;
        if leaves_on < today()? {
            return Err(LeaveError::Past.into());
        }
        let set = create!(LeaveDate {
            vereniging_id: actor.vereniging_id,
            leaves_on,
            set_by: actor.id,
        })
        .await?;
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        update!(vereniging {
            leaves_on: Some(leaves_on)
        })
        .await?;
        db::query!(
            "INSERT INTO leave_recipients (vereniging_id, leave_date_id, user_id)
             SELECT vereniging_id, {set.id}, user_id FROM roles
              WHERE vereniging_id = {actor.vereniging_id} AND ended_at IS NULL
                AND kind IN ('penningmeester', 'bestuur')"
        )
        .insert()
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::LeaveDateSet,
            actor.vereniging_id.into(),
            None,
        )
        .await?;

        LeavingNotice {
            vereniging: actor.vereniging_id,
            leaves_on,
        }
        .dispatch()
        .await
        .map(drop)
    }

    /// Withdraws the end date, until it passes.
    ///
    /// # Errors
    ///
    /// Returns a `403` for a user who is no bestuurslid, a `404` when there is nothing to withdraw,
    /// [`LeaveError::Passed`] once the end date passed, and the database's error.
    pub async fn withdraw_leaving(actor: &User) -> laravel::Result<()> {
        let current = Self::check_leaving(actor).await?;
        if current.leaves_on.is_none() {
            return Err(laravel::abort(404));
        }
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        update!(vereniging { leaves_on: None }).await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::LeaveDateWithdrawn,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }

    /// Checks that `actor` is in the bestuur and that the end date has not passed, and returns the
    /// vereniging locked, so two bestuursleden change it one at a time.
    async fn check_leaving(actor: &User) -> laravel::Result<Self> {
        actor.authorize(LeavePolicy::leave, ()).await?;
        let current = Self::query()
            .filter(Self::id.eq(actor.vereniging_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let today = today()?;
        if current.leaves_on.is_some_and(|on| on < today) {
            return Err(LeaveError::Passed.into());
        }

        Ok(current)
    }

    /// Records the day the vereffening of a dissolved vereniging ended, as the vereffenaar reported
    /// it or the handelsregister shows it; the OpenCash team runs this from the console.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: BW 2:19 lid 5: a dissolved vereniging exists while it is liquidated, so everything works
    // until this day; verwerkersovereenkomst art. 17 lid 3: the 90 days of export count from the later
    // of this day and the day it is recorded, so a late or mistyped date never cuts them short.
    pub async fn liquidated(id: VerenigingId, ended_on: Date, source: &str) -> laravel::Result<()> {
        let vereniging = Self::query().filter(Self::id.eq(id));
        update!(vereniging {
            liquidation_ended_on: Some(ended_on),
            liquidation_recorded_on: Some(today()?),
        })
        .await?;

        AuditRecord::write(None, AuditAction::LiquidationEnded, id.into(), Some(source)).await
    }

    /// The first day on which nothing changes any more: the day after the end date or after the
    /// vereffening ended, whichever comes first.
    pub fn read_only_from(&self) -> Option<Date> {
        [self.leaves_on, self.liquidation_ended_on]
            .into_iter()
            .flatten()
            .min()
            .and_then(|last| last.tomorrow().ok())
    }

    /// Returns the last of the read-only days when `today` is one of them, or after them while the
    /// deletion waits.
    ///
    /// # Errors
    ///
    /// Returns an error when the date leaves the calendar.
    pub fn read_only_until(&self, today: Date) -> laravel::Result<Option<Date>> {
        Ok(self
            .read_only_from()
            .filter(|from| *from <= today)
            .and(self.deletable_from())
            .map(|from| from.yesterday())
            .transpose()?)
    }

    /// Returns the day the bezwaar against its rejection came in, while that bezwaar runs; the
    /// scheduled deletion skips the vereniging until then (verwerkersovereenkomst artikel 15 lid 6).
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn objection_received_on(&self) -> laravel::Result<Option<Date>> {
        let id = self.id;
        Ok(db::query!("SELECT objection_received_on({id})")
            .scalar::<Option<Date>>()
            .await?
            .flatten())
    }

    /// The first day on which the deletion may start: after the 30 days after the end date, or the
    /// 90 days after the vereffening ended or was recorded, whichever is later.
    pub fn deletable_from(&self) -> Option<Date> {
        let after = |last: Option<Date>, days: i32| last.and_then(|last| last.checked_add((days + 1).days()).ok());

        [
            after(self.leaves_on, READ_ONLY_DAYS),
            after(
                self.liquidation_ended_on.max(self.liquidation_recorded_on),
                LIQUIDATION_DAYS,
            ),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// The e-mail that tells the bestuur and the address of the signup the end date a bestuurslid set.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.leaving-set")]
pub struct LeavingMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    leaves_on: String,
    link: String,
}

impl LeavingMail {
    /// Writes the notice that `vereniging` leaves OpenCash after `leaves_on`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the link cannot be made.
    pub fn new(locale: Locale, vereniging: &str, leaves_on: Date) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "leaving_set")?;
        let why = crate::mail::why(&t, "leaving_set")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            leaves_on: leaves_on.strftime("%Y-%m-%d").to_string(),
            link: url::route(exports::index, ())?,
        })
    }
}

/// The job that sends [`LeavingMail`] to every current penningmeester and bestuurslid, each in
/// their own language, and to the role address of the signup. It waits on the queue with the
/// vereniging's id and the end date only.
#[derive(Debug, Queueable)]
pub struct LeavingNotice {
    pub vereniging: VerenigingId,
    pub leaves_on: Date,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "vereniging.leaving_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl LeavingNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (people, named, role_address) = vereniging
            .scope(async || {
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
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
            if let Some(pending) = MailKind::LeavingSet.to(person).await? {
                pending.send(LeavingMail::new(*locale, &named, self.leaves_on)?).await?;
            }
        }
        if let Some(email) = role_address
            && let Some(pending) = MailKind::LeavingSet.to(email.as_str()).await?
        {
            pending
                .send(LeavingMail::new(Locale::default(), &named, self.leaves_on)?)
                .await?;
        }

        Ok(())
    }
}

/// The e-mail that tells the bestuur and the address of the signup that the vereniging is deleted,
/// backups included.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.deletion-confirmed")]
pub struct DeletionConfirmedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
}

impl DeletionConfirmedMail {
    /// Writes the confirmation that `vereniging` is deleted, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "deletion_confirmed")?;
        let why = crate::mail::why(&t, "deletion_confirmed")?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
        })
    }
}

impl Vereniging {
    /// Returns who hears that the vereniging is deleted, each with the mail in their language: the
    /// bestuur of the day the end date was set and the role address the signup gave, or the
    /// first penningmeester of a vereniging `vereniging:create` made. Read before the key goes,
    /// since nothing decrypts after.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] when an address does not decrypt, and the
    /// database's error.
    // NOTE: decisions on #104 and #494 (2026-12-18): the bestuursleden with an account when the end
    // date was set and the contact address of the signup, in the first penningmeester's language.
    pub async fn deletion_recipients(&self) -> laravel::Result<Vec<(Person, DeletionConfirmedMail)>> {
        #[derive(db::FromRow)]
        struct Recipient {
            user_id: UserId,
        }
        let rows = db::query!(
            "SELECT r.user_id FROM leave_recipients r
              WHERE r.vereniging_id = {self.id}
                AND r.leave_date_id = (SELECT max(id) FROM leave_dates WHERE vereniging_id = {self.id})"
        )
        .select_as::<Recipient>()
        .await?;
        let mut ids: Vec<UserId> = rows.into_iter().map(|row| row.user_id).collect();
        let first = User::query()
            .filter(User::vereniging_id.eq(self.id))
            .order_by(User::id)
            .first_or_fail()
            .await?;
        let mut recipients = Vec::with_capacity(ids.len() + 1);
        match self.decrypt_role_address().await? {
            Some(email) => {
                let mail = DeletionConfirmedMail::new(first.language().await?, &self.name)?;
                recipients.push((
                    Person {
                        name: self.name.clone(),
                        email,
                    },
                    mail,
                ));
            }
            None => ids.push(first.id),
        }
        for user in User::query()
            .filter(User::vereniging_id.eq(self.id) & User::id.is_in(ids))
            .get()
            .await?
        {
            let mail = DeletionConfirmedMail::new(user.language().await?, &self.name)?;
            recipients.push((user.person().await?, mail));
        }

        Ok(recipients)
    }
}

/// Every table that holds rows of a vereniging, each before the tables it refers to, so one
/// statement per table deletes the vereniging whole. The test
/// `the_deletion_knows_every_table_of_a_vereniging` fails for a table with a `vereniging_id` that
/// is not here.
pub const TENANT_TABLES: &[&str] = &[
    "congressus_collections",
    "congressus_invoices",
    "congressus_revenue_accounts",
    "herziening_ratios",
    "congressus_keys",
    "dormancy_notices",
    "notice_deliveries",
    "notice_mailings",
    "decision_notices",
    "recurring_bookings",
    "mollie_transactions",
    "mollie_codings",
    "mollie_settlements",
    "mollie_invoices",
    "retention_deletions",
    "retention_notices",
    "mollie_connections",
    "signups",
    "kvk_extracts",
    "takeover_requests",
    "xaf_lines",
    "xaf_codes",
    "xaf_accounts",
    "xaf_files",
    "xaf_switches",
    "asset_depreciations",
    "assets",
    "betalingen_aan_personen",
    "ontvanger_jaren",
    "ontvangers",
    "vrijwilligersregeling_jaren",
    "leave_recipients",
    "agreement_acceptances",
    "leave_dates",
    "payment_file_declaraties",
    "payment_files",
    "declaraties",
    "bank_files",
    "bank_lines",
    "bank_statements",
    "bank_accounts",
    "redactions",
    "documents",
    "invitations",
    "begroting_regels",
    "begrotingen",
    "concepts",
    "btw_status",
    "btw_aangiften",
    "aangifteschema",
    "issuers",
    "sign_in_domains",
    "recovery_codes",
    "known_devices",
    "bestuurswissels",
    "passkey_resets",
    "passkeys",
    "reserve_transfers",
    "resultaatbestemmingen",
    "reserves",
    "carried_saldi",
    "journal_lines",
    "kept_entries",
    "journal_entries",
    "year_end_checks",
    "jaarstukken_extensions",
    "boekjaar_reopenings",
    "boekjaar_accounts",
    "rgs_moves",
    "boekjaren",
    "audit_records",
    "accounts",
    "kostenplaatsgroepen",
    "subkostenplaatsen",
    "kostenplaatsen",
    "roles",
    "issuer_grants",
    "users",
    "data_keys",
];

impl Vereniging {
    /// Returns the e-mail addresses of every user of the vereniging, in lower case, to find its
    /// queued mail by. Read before the key goes, since nothing decrypts after.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] when an address does not decrypt, and the
    /// database's error.
    pub async fn addresses(&self) -> laravel::Result<BTreeSet<String>> {
        let mut addresses = BTreeSet::new();
        for user in User::query().filter(User::vereniging_id.eq(self.id)).get().await? {
            addresses.insert(user.person().await?.email.to_lowercase());
        }

        Ok(addresses)
    }

    /// Deletes every vereniging whose read-only days have passed, unless an order to preserve its
    /// data runs: its key first, then its documents, its queued jobs and its rows, then the
    /// confirmation to its bestuur. The schedule runs it every day.
    ///
    /// # Errors
    ///
    /// Returns [`ExitError::Capped`] when the daily cap kept a vereniging for the next run, which
    /// fails the scheduled run so the team hears of it, and the first error of a deletion.
    // NOTE: decision 4 on #759 (2026-12-18), docs/ARCHITECTURE.md 4.11 and 4.14; verwerkersovereenkomst
    // art. 16: the key goes first, so whatever a later step leaves behind no longer decrypts.
    pub async fn delete_departed() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_to_delete({today})")
            .select_as::<VerenigingId>()
            .await?;
        let mut capped = 0;
        for vereniging in due {
            if !delete_departed(vereniging, today).await? {
                capped += 1;
            }
        }
        if capped > 0 {
            return Err(ExitError::Capped(capped).into());
        }

        Ok(())
    }
}

/// Why the scheduled exit deletion stopped.
#[derive(Debug, thiserror::Error)]
pub enum ExitError {
    /// More verenigingen were due than the three keys a day the database lets go.
    #[error("{0} verenigingen wait for the next run: the daily cap of deleted keys is reached")]
    Capped(usize),
}

/// Deletes one vereniging that left; tells false when the daily cap keeps it for the next run.
async fn delete_departed(vereniging: VerenigingId, today: Date) -> laravel::Result<bool> {
    // The checks, the admin record and the key's deletion share one transaction, so a key that
    // OpenBao keeps leaves no record. A run after a restored backup finds the key gone already.
    let started = vereniging
        .scope(async || {
            let outcome = db::query!("SELECT start_exit_deletion({today})")
                .scalar::<String>()
                .await?
                .unwrap_or_default();
            if !matches!(outcome.as_str(), "deleting" | "deleted_before") {
                return Ok((outcome, Vec::new(), BTreeSet::new()));
            }
            let found = Vereniging::find(vereniging).await?.or_abort(404)?;
            let read: laravel::Result<_> =
                async { Ok((found.deletion_recipients().await?, found.addresses().await?)) }.await;
            let (recipients, addresses) = match read {
                Err(error) if error.is::<KeyError>() => Default::default(),
                read => read?,
            };
            // NOTE: docs/ARCHITECTURE.md 5.1: the refresh token decrypts only while the key exists, so
            // it is revoked first; when OpenBao then keeps the key, the next run revokes it again,
            // which Mollie refuses and `end` takes as ended.
            match MollieConnection::end_unattended(vereniging, "exit.delete").await {
                Err(error) if error.is::<KeyError>() => {}
                ended => ended?,
            }
            encryption::delete_key(vereniging).await?;
            Ok((outcome, recipients, addresses))
        })
        .await?;
    let (outcome, recipients, addresses) = started;
    match outcome.as_str() {
        "deleting" | "deleted_before" => {}
        "capped" => return Ok(false),
        _ => return Ok(true),
    }

    // The documents go before the rows, so a failed storage leaves the vereniging for the next run.
    for folder in ["documents", "bank_files"] {
        storage::delete_directory(&format!("{folder}/{vereniging}")).await?;
    }
    erase_jobs(vereniging, &addresses).await?;
    let tables = TENANT_TABLES.to_vec();
    vereniging
        .scope(async || {
            db::query!("SELECT erase_vereniging(ARRAY(SELECT jsonb_array_elements_text({tables}::jsonb)))")
                .statement()
                .await
                .map(drop)
        })
        .await?;
    // NOTE: AVG art. 28 lid 3 onder g: the mail says the backups that still hold the vereniging
    // expire within 35 days.
    for (person, mail) in recipients {
        if let Some(pending) = MailKind::DeletionConfirmed.to(&person).await? {
            pending.queue(mail).await?;
        }
    }

    Ok(true)
}

/// The recipients of a queued mail, as the framework seals it with the application key.
#[derive(Deserialize)]
struct Sealed {
    to: Vec<Mailbox>,
    cc: Vec<Mailbox>,
    bcc: Vec<Mailbox>,
}

#[derive(Deserialize)]
struct Mailbox {
    email: String,
}

/// Deletes the queued and failed jobs of `vereniging`: OpenCash's own jobs name it by id, and a
/// queued mail, whose payload the application key seals, names one of its `addresses`.
// NOTE: OWASP ASVS 5.0 14.2.7 and AVG art. 17: personal data in a queue goes with the vereniging.
// The deletion's own confirmation is queued after this, so it stays.
async fn erase_jobs(vereniging: VerenigingId, addresses: &BTreeSet<String>) -> laravel::Result<()> {
    let id = vereniging.to_string();
    for table in ["jobs", "failed_jobs"] {
        db::table(table)
            .filter(db::raw!("payload::jsonb -> 'data' ->> 'vereniging' = {id}"))
            .delete()
            .await?;
        let mails = db::table(table)
            .select(["id", "payload"])
            .filter(db::raw!("payload::jsonb -> 'data' ->> 'email' IS NOT NULL"))
            .get::<(i64, String)>()
            .await?;
        let mut theirs = Vec::new();
        for (row, payload) in mails {
            let payload: Value = serde_json::from_str(&payload)?;
            let sealed = payload["data"]["email"].as_str().unwrap_or_default();
            let mail: Sealed = laravel::crypt::decrypt(sealed)?;
            let names_one = mail
                .to
                .iter()
                .chain(&mail.cc)
                .chain(&mail.bcc)
                .any(|mailbox| addresses.contains(&mailbox.email.to_lowercase()));
            if names_one {
                theirs.push(row);
            }
        }
        if !theirs.is_empty() {
            db::table(table).filter(col("id").is_in(theirs)).delete().await?;
        }
    }

    Ok(())
}
