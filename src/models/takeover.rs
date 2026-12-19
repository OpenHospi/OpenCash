// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The takeover of an administration by a new bestuur, the fallback when no role holder of the
//! vereniging is left or answers (#557, `docs/ARCHITECTURE.md` 4.3). A normal bestuurswissel needs
//! none of it: the bestuur invites its successors itself.
//!
//! The applicant files a request with a signed KvK extract that names them as bestuurder. Every
//! role holder hears of it at once and may object in OpenCash for 14 days. After those days the
//! stichting's bestuur approves or refuses it on the admin dashboard, and the app then sends the
//! applicant the normal invitation as penningmeester. Nobody of the team grants a role itself.

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::errors::Status;
use laravel::mail::Mailable;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::url;
use serde_json::Value;

use crate::config::admin::AdminDashboard;
use crate::encryption;
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::kvk::extract::{Extract, Outcome};
use crate::models::boekjaar::today;
use crate::models::{
    AuditAction, AuditRecord, BoardRole, Invitation, MailKind, Offer, Person, Role, User, UserId, Vereniging,
    VerenigingId, VerenigingStatus,
};

/// The days every role holder has to object to a takeover request.
// NOTE: decision on #557 (owner, 2026-12-18): 14 days, in the app.
pub const OBJECTION_DAYS: i64 = 14;

/// A request of a new bestuur to take an administration over. The applicant's name and address
/// are kept while the request is open, and cleared when it ends.
#[model(table = "takeover_requests")]
pub struct TakeoverRequest {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The applicant's name, sealed as `takeover_requests/<id>/applicant_name`.
    pub applicant_name: Option<Vec<u8>>,
    /// The applicant's address, sealed as `takeover_requests/<id>/applicant_email`.
    pub applicant_email: Option<Vec<u8>>,
    pub board_role: BoardRole,
    /// When the KvK sealed the extract that named the applicant.
    pub extract_signed_at: Timestamp,
    /// The SHA-256 of that extract, in hex.
    pub extract_sha256: String,
    #[default]
    pub requested_at: Timestamp,
    #[default]
    pub objected_at: Option<Timestamp>,
    #[default]
    pub objected_by: Option<UserId>,
    #[default]
    pub approved_at: Option<Timestamp>,
    #[default]
    pub refused_at: Option<Timestamp>,
    #[default]
    pub invited_at: Option<Timestamp>,
    /// The user the invitation went to.
    #[default]
    pub user_id: Option<UserId>,
}

/// A KvK extract that passed the check and names the applicant as bestuurder: the only proof a
/// request starts with.
pub struct NamingExtract {
    signed_at: Timestamp,
    sha256: String,
}

impl NamingExtract {
    /// Returns the proof in `extract`, of the file with hash `sha256`, when it passed and names the
    /// applicant.
    #[must_use]
    pub fn of(extract: &Extract, sha256: String) -> Option<Self> {
        match (extract.outcome, extract.uploader_is_bestuurder, extract.signed_at) {
            (Outcome::Passed, Some(true), Some(signed_at)) => Some(Self { signed_at, sha256 }),
            _ => None,
        }
    }
}

/// Why a takeover request cannot be filed or objected to.
#[derive(Debug, thiserror::Error, Status)]
pub enum TakeoverError {
    /// The vereniging is rejected, suspended or leaving, so nobody takes it over.
    #[error("the vereniging cannot be taken over")]
    #[status(409)]
    Closed,
    /// Another request of the vereniging is open.
    #[error("another takeover request is open")]
    #[status(409)]
    Open,
    /// The applicant holds a role and signs in.
    #[error("the applicant holds a role")]
    #[status(422)]
    RoleHolder,
    /// The 14 days to object are over.
    #[error("the days to object are over")]
    #[status(410)]
    Late,
}

/// Who may object to a takeover request: every holder of a role in the vereniging.
pub struct TakeoverPolicy;

#[policy]
impl TakeoverPolicy {
    /// Allows a user with a current role.
    pub async fn object(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some())
    }
}

impl TakeoverRequest {
    /// Returns the vereniging that holds KvK number `number`, found before anyone signed in.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn vereniging_of(number: &str) -> laravel::Result<Option<VerenigingId>> {
        db::query!("SELECT vereniging_of_kvk_number({number})")
            .scalar::<Option<VerenigingId>>()
            .await
            .map(Option::flatten)
    }

    /// Returns the open request of the current vereniging.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn open(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::objected_at.is_null() & Self::refused_at.is_null() & Self::invited_at.is_null())
            .first()
            .await
    }

    /// Returns the last day to object, the 14th after the request.
    ///
    /// # Errors
    ///
    /// Returns an error when the time does not fit.
    pub fn objections_end(&self) -> laravel::Result<Timestamp> {
        Ok(self.requested_at.checked_add((OBJECTION_DAYS * 24).hours())?)
    }

    /// Files the request of `applicant` as `board_role` to take vereniging `vereniging` over, and
    /// tells every role holder and the OpenCash team. `source` names the request in the audit record.
    ///
    /// # Errors
    ///
    /// Returns [`TakeoverError::Closed`] for a rejected, suspended or leaving vereniging,
    /// [`TakeoverError::RoleHolder`] when the address holds a role, [`TakeoverError::Open`] while
    /// another request is open, and the database's, the key's and the queue's errors.
    pub async fn file(
        vereniging: VerenigingId,
        applicant: &Person,
        board_role: BoardRole,
        extract: NamingExtract,
        source: &str,
    ) -> laravel::Result<Self> {
        let request = vereniging
            .scope(async || {
                vereniging.lock().await?;
                let found = Vereniging::find_or_fail(vereniging).await?;
                let today = today()?;
                let closed = !matches!(found.status, VerenigingStatus::Active | VerenigingStatus::Pending)
                    || found.read_only_from().is_some_and(|from| from <= today);
                if closed {
                    return Err(TakeoverError::Closed.into());
                }
                let index = User::index_of_email(vereniging, &applicant.email).await?;
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .select_column(Role::user_id);
                let holds = User::query()
                    .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
                    .filter(User::id.is_in(holders))
                    .exists()
                    .await?;
                if holds {
                    return Err(TakeoverError::RoleHolder.into());
                }
                if Self::open(vereniging).await?.is_some() {
                    return Err(TakeoverError::Open.into());
                }
                let id = db::query!("SELECT nextval('takeover_requests_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                let request = create!(TakeoverRequest {
                    id,
                    applicant_name: Some(
                        encryption::encrypt(
                            vereniging,
                            &encryption::record("takeover_requests", id, "applicant_name"),
                            applicant.name.as_bytes()
                        )
                        .await?
                    ),
                    applicant_email: Some(
                        encryption::encrypt(
                            vereniging,
                            &encryption::record("takeover_requests", id, "applicant_email"),
                            applicant.email.as_bytes()
                        )
                        .await?
                    ),
                    board_role,
                    extract_signed_at: extract.signed_at,
                    extract_sha256: extract.sha256,
                })
                .await?;
                AuditRecord::write(None, AuditAction::TakeoverRequested, id, Some(source)).await?;
                TakeoverMailing {
                    vereniging,
                    request: id,
                }
                .dispatch()
                .await?;

                Ok(request)
            })
            .await?;
        // NOTE: decision on #557: the request stands, so a notice the queue refuses is reported and
        // never fails it.
        if laravel::config().section::<AdminDashboard>().notify_address().is_some()
            && let Err(error) = (TeamTakeoverNotice { vereniging }).dispatch().await
        {
            laravel::report(error);
        }

        Ok(request)
    }

    /// Decrypts the applicant, while the request is open.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when a field does not decrypt.
    pub async fn applicant(&self) -> laravel::Result<Option<Person>> {
        let (Some(name), Some(email)) = (&self.applicant_name, &self.applicant_email) else {
            return Ok(None);
        };
        Ok(Some(Person {
            name: encryption::decrypt_text(
                self.vereniging_id,
                &encryption::record("takeover_requests", self.id, "applicant_name"),
                name,
            )
            .await?,
            email: encryption::decrypt_text(
                self.vereniging_id,
                &encryption::record("takeover_requests", self.id, "applicant_email"),
                email,
            )
            .await?,
        }))
    }

    /// Stops the open request of `actor`'s vereniging on `actor`'s objection, tells the applicant
    /// and clears the applicant's name and address.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` holds a role, a `404` without an open request,
    /// [`TakeoverError::Late`] after the 14 days, and the database's, the key's and the queue's
    /// errors.
    pub async fn object(actor: &User, source: &str) -> laravel::Result<()> {
        actor.authorize(TakeoverPolicy::object, ()).await?;
        actor.vereniging_id.lock().await?;
        let mut request = Self::open(actor.vereniging_id).await?.or_abort(404)?;
        if request.approved_at.is_some() || laravel::now().timestamp() >= request.objections_end()? {
            return Err(TakeoverError::Late.into());
        }
        let applicant = request.applicant().await?.or_abort(404)?;
        let vereniging = Vereniging::find_or_fail(actor.vereniging_id).await?.name;
        // NOTE: laravel-rust 0.4 mail.md, "Queueing mail": the queue keeps the mail encrypted with
        // the application key, so the address can be cleared now.
        if let Some(mail) = MailKind::TakeoverObjected.to(&applicant).await? {
            mail.queue(TakeoverObjectedMail::new(Locale::default(), &vereniging)?)
                .await?;
        }
        update!(request {
            objected_at: Some(laravel::now().timestamp()),
            objected_by: Some(actor.id),
            applicant_name: None,
            applicant_email: None,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::TakeoverObjected, request.id, Some(source)).await
    }

    /// Sends the invitation as penningmeester for every request the stichting's bestuur approved,
    /// each inside its own vereniging, and clears the applicant's name and address.
    ///
    /// # Errors
    ///
    /// Returns the database's, the key's and the queue's errors; the next run invites what failed.
    pub async fn invite_approved() -> laravel::Result<()> {
        let due = db::query!("SELECT vereniging_id, request_id FROM takeover_invitations_due()")
            .select_as::<(VerenigingId, i64)>()
            .await?;
        for (vereniging, id) in due {
            vereniging.scope(async || Self::invite(vereniging, id).await).await?;
        }

        Ok(())
    }

    async fn invite(vereniging: VerenigingId, id: i64) -> laravel::Result<()> {
        let request = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .filter(Self::approved_at.is_not_null() & Self::invited_at.is_null())
            .lock_for_update()
            .first()
            .await?;
        let Some(mut request) = request else {
            return Ok(());
        };
        let applicant = request.applicant().await?.or_abort(500)?;
        let index = User::index_of_email(vereniging, &applicant.email).await?;
        let known = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
            .first()
            .await?;
        let user = match known {
            Some(user) => user,
            None => User::register(vereniging, &applicant.name, &applicant.email).await?,
        };
        // NOTE: decision on #557: the team never grants access; the applicant gets the normal
        // invitation and becomes penningmeester only by accepting it.
        Invitation::from_console(&user, Offer::Penningmeester, "takeover:invite").await?;
        update!(request {
            invited_at: Some(laravel::now().timestamp()),
            user_id: Some(user.id),
            applicant_name: None,
            applicant_email: None,
        })
        .await?;
        AuditRecord::write(None, AuditAction::TakeoverInvited, id, Some("takeover:invite")).await
    }
}

/// The e-mail that tells a role holder someone asks to take the administration over, with who,
/// the place in the bestuur they claim and the last day to object.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.takeover-requested")]
pub struct TakeoverRequestedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
    applicant: String,
    board_role: BoardRole,
    until: String,
    link: String,
}

impl TakeoverRequestedMail {
    /// Writes the e-mail about `request` of `applicant` in `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or the date does not fit.
    pub fn new(locale: Locale, vereniging: &str, applicant: &str, request: &TakeoverRequest) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "takeover_requested")?;
        let why = crate::mail::why(&t, "takeover_requested")?.replace(":vereniging", vereniging);
        let until = request
            .objections_end()?
            .in_tz("Europe/Amsterdam")?
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
            applicant: applicant.to_owned(),
            board_role: request.board_role,
            until,
            link: url::route(home::show, ())?,
        })
    }
}

/// The e-mail that tells the applicant a role holder objected, so the request stopped.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.takeover-objected")]
pub struct TakeoverObjectedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    vereniging: String,
}

impl TakeoverObjectedMail {
    /// Writes the e-mail about the stopped request for `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "takeover_objected")?;
        let why = crate::mail::why(&t, "takeover_objected")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            vereniging: vereniging.to_owned(),
        })
    }
}

/// The job that sends [`TakeoverRequestedMail`] to every holder of a role and to the role address
/// of the signup, each person in their own language. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct TakeoverMailing {
    pub vereniging: VerenigingId,
    pub request: i64,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "takeover.requested_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TakeoverMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let mails = vereniging
            .scope(async || {
                let request = TakeoverRequest::query()
                    .filter(TakeoverRequest::vereniging_id.eq(vereniging) & TakeoverRequest::id.eq(self.request))
                    .first_or_fail()
                    .await?;
                // A request that ended before the queue got to it tells nobody.
                let Some(applicant) = request.applicant().await? else {
                    return Ok(Vec::new());
                };
                let found = Vereniging::find_or_fail(vereniging).await?;
                let holders = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .select_column(Role::user_id);
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging) & User::id.is_in(holders))
                    .get()
                    .await?;
                let mut mails = Vec::with_capacity(users.len() + 1);
                for user in &users {
                    let mail =
                        TakeoverRequestedMail::new(user.language().await?, &found.name, &applicant.name, &request)?;
                    mails.push((user.person().await?.email, mail));
                }
                // NOTE: decision on #557: every role holder hears of it at once, and the role
                // address of the signup too, which may outlast the bestuur that set it.
                if let Some(email) = found.decrypt_role_address().await? {
                    let mail = TakeoverRequestedMail::new(Locale::default(), &found.name, &applicant.name, &request)?;
                    mails.push((email, mail));
                }

                Ok(mails)
            })
            .await?;
        for (email, mail) in mails {
            if let Some(pending) = MailKind::TakeoverRequested.to(email.as_str()).await? {
                pending.send(mail).await?;
            }
        }

        Ok(())
    }
}

/// The e-mail that tells the OpenCash team a takeover request waits: the name the admin dashboard
/// shows and a link to it, nothing of the applicant.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-takeover")]
pub struct TeamTakeoverMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    link: String,
}

impl TeamTakeoverMail {
    /// Writes the notice of a request to take `vereniging` over, with a `link` to it in the admin
    /// dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_takeover")?;
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why: crate::mail::why(&t, "team_takeover")?,
            locale,
            vereniging: vereniging.to_owned(),
            link,
            t,
        })
    }
}

/// The job that sends [`TeamTakeoverMail`] to the team's address. It waits on the queue with the
/// vereniging's id only.
#[derive(Debug, Queueable)]
pub struct TeamTakeoverNotice {
    pub vereniging: VerenigingId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "takeover.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamTakeoverNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let name = id.scope(async || Ok(Vereniging::find_or_fail(id).await?.name)).await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        let notice = TeamTakeoverMail::new(Locale::Nl, &name, link)?;
        match MailKind::TeamTakeoverNotice.to(address).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}
