// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::errors::Status;
use laravel::mail::{self, Mailable};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::url;
use serde_json::Value;

use crate::config::invitations::InvitationLimits;
use crate::http::handlers::language::Locale;
use crate::http::handlers::{invitations, sign_in};
use crate::models::boekjaar::today;
use crate::models::{
    AuditAction, AuditRecord, Grant, Passkey, Person, Role, RoleKind, User, UserId, Vereniging, VerenigingId,
    VerenigingStatus,
};

super::id! {
    /// Identifies an invitation.
    InvitationId
}

/// One e-mail with an invitation link, and the role it offers. Only the user's latest invitation
/// is open, so sending again voids the earlier link. A passkey accepts it once: the user's first,
/// or a fresh sign-in with the one the user has.
#[model]
pub struct Invitation {
    pub id: InvitationId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// Who sent it: `None` for the OpenCash team at the console.
    pub sent_by: Option<UserId>,
    /// The role it offers; `None` for a member who only submits declaraties.
    pub kind: Option<RoleKind>,
    /// The date the ALV appointed an invited kascommissie member.
    pub appointed_on: Option<Date>,
    /// When a passkey accepted it, which uses the link up.
    pub accepted_at: Option<Timestamp>,
    /// The day its mail goes out, for an invitation from the Congressus member list.
    #[default]
    pub mailed_on: Option<Date>,
}

/// What an invitation from the Congressus member list did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct FromCongressus {
    /// Invited, with the mail going out today.
    pub sent: u32,
    /// Invited, with the mail waiting for a later day.
    pub waiting: u32,
    /// Already a user of the vereniging, so not invited again.
    pub skipped: u32,
}

/// What the OpenCash team invites someone as at the console.
#[derive(Clone, Copy, Debug)]
pub enum Offer {
    /// The first penningmeester of a vereniging the team founds.
    Penningmeester,
    /// A role one person can give another.
    Role(Grant),
    /// A member who only submits declaraties.
    Member,
}

impl Offer {
    fn columns(self) -> (Option<RoleKind>, Option<Date>) {
        match self {
            Self::Penningmeester => (Some(RoleKind::Penningmeester), None),
            Self::Role(Grant::Kascommissie { appointed_on }) => (Some(RoleKind::Kascommissie), Some(appointed_on)),
            Self::Role(grant) => (Some(grant.kind()), None),
            Self::Member => (None, None),
        }
    }
}

/// Whom an invitation is for: the role it offers, and the user it goes to again, if any.
#[derive(Clone, Copy, Debug)]
pub struct Invitee {
    pub kind: Option<RoleKind>,
    pub user: Option<UserId>,
}

/// Why an invitation cannot be sent or opened.
#[derive(Debug, thiserror::Error, Status)]
pub enum InvitationError {
    /// The address belongs to a user with a role.
    #[error("the address belongs to a user with a role")]
    #[status(422)]
    Taken,
    /// The address belongs to a bestuurslid, who cannot be in the kascommissie.
    #[error("a bestuurslid cannot be in the kascommissie")]
    #[status(422)]
    Bestuurslid,
    /// A passkey accepted the invitation, so its link is used.
    #[error("the invitation was accepted")]
    #[status(410)]
    Accepted,
    /// A later invitation to the same user voided this one.
    #[error("a later invitation replaced this one")]
    #[status(410)]
    Superseded,
}

impl Invitation {
    /// Invites a person into the actor's vereniging with one role, or none for a member who only
    /// submits declaraties. The role becomes the person's when a passkey accepts the invitation.
    /// An address with an open invitation gets a new one, which voids the earlier link.
    ///
    /// # Errors
    ///
    /// Returns a `429` past the limits, a `403` when `actor` may not invite into the role,
    /// [`InvitationError::Bestuurslid`] when a kascommissie invitation names a bestuurslid,
    /// [`InvitationError::Taken`] when the address is a role holder's or a signed-up member's
    /// without a role to offer, and a key error when the data key cannot be unwrapped.
    pub async fn send(actor: &User, person: &Person, grant: Option<Grant>) -> laravel::Result<()> {
        lock_vereniging(actor.vereniging_id).await?;
        throttle(actor).await?;
        let index = User::index_of_email(actor.vereniging_id, &person.email).await?;
        let existing = User::query()
            .filter(User::vereniging_id.eq(actor.vereniging_id))
            .filter(User::email_index.eq(index))
            .first()
            .await?;
        let invitee = Invitee {
            kind: grant.map(Grant::kind),
            user: existing.as_ref().map(|user| user.id),
        };
        actor.authorize(InvitationPolicy::create, &invitee).await?;
        let user = match existing {
            Some(existing) => {
                let role = existing.role().await?.map(|role| role.kind);
                // NOTE: BW 2:48 lid 2: the kascommissie is no part of the bestuur.
                let bestuur = matches!(role, Some(RoleKind::Penningmeester | RoleKind::Bestuur));
                if bestuur && matches!(grant, Some(Grant::Kascommissie { .. })) {
                    return Err(InvitationError::Bestuurslid.into());
                }
                let enrolled = Passkey::query()
                    .filter(Passkey::user_id.eq(existing.id))
                    .exists()
                    .await?;
                if role.is_some() || (enrolled && grant.is_none()) {
                    return Err(InvitationError::Taken.into());
                }
                existing
            }
            None => User::register(actor.vereniging_id, &person.name, &person.email).await?,
        };
        let offer = grant.map_or(Offer::Member, Offer::Role);

        Self::issue(Some(actor.id), user.id, offer.columns(), None)
            .await
            .map(drop)
    }

    /// Invites people from the vereniging's Congressus member list as members who submit
    /// declaraties, and mails each on the first day with room under the vereniging's daily number.
    /// A person already a user of the vereniging is skipped.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not invite members, a [`crate::encryption::KeyError`] and
    /// the database's and the queue's errors.
    // NOTE: ASVS 5.0 2.4.1 and the decision on #709 (2026-12-18): the addresses come from the
    // vereniging's own member administration, so a daily number per vereniging limits the mail,
    // and the per-user hourly limit of a typed address does not apply.
    pub async fn send_from_congressus(actor: &User, people: Vec<Person>) -> laravel::Result<FromCongressus> {
        let vereniging = actor.vereniging_id;
        lock_vereniging(vereniging).await?;
        actor
            .authorize(InvitationPolicy::create, &Invitee { kind: None, user: None })
            .await?;
        let per_day = u64::from(laravel::config().section::<InvitationLimits>().from_congressus);
        let today = today()?;
        let (mut day, mut used) = (today, Self::mailed(today).await?);
        let mut done = FromCongressus::default();
        for person in people {
            let index = User::index_of_email(vereniging, &person.email).await?;
            let known = User::query()
                .filter(User::vereniging_id.eq(vereniging))
                .filter(User::email_index.eq(index))
                .exists()
                .await?;
            if known {
                done.skipped += 1;
                continue;
            }
            while used >= per_day {
                day = day.tomorrow()?;
                used = Self::mailed(day).await?;
            }
            let user = User::register(vereniging, &person.name, &person.email).await?;
            let invitation = create!(Invitation {
                user_id: user.id,
                sent_by: Some(actor.id),
                kind: None,
                appointed_on: None,
                mailed_on: Some(day),
            })
            .await?;
            AuditRecord::write(Some(actor.id), AuditAction::InvitationSent, invitation.id.into(), None).await?;
            let job = SendInvitation {
                vereniging,
                invitation: invitation.id,
            };
            if day == today {
                job.dispatch().await?;
                done.sent += 1;
            } else {
                job.dispatch().delay(day.in_tz("Europe/Amsterdam")?).await?;
                done.waiting += 1;
            }
            used += 1;
        }

        Ok(done)
    }

    /// Counts the invitations from the Congressus member list whose mail goes out on `day`.
    async fn mailed(day: Date) -> laravel::Result<u64> {
        Self::query().filter(Self::mailed_on.eq(day)).count().await
    }

    /// Sends a user the open latest invitation again, which voids the earlier link.
    ///
    /// # Errors
    ///
    /// Returns a `429` past the limits, a `403` when `actor` may not invite into the role, a `404`
    /// when the user is not in the vereniging or was never invited, and
    /// [`InvitationError::Accepted`] when a passkey accepted the latest invitation.
    pub async fn resend(actor: &User, user: UserId) -> laravel::Result<Self> {
        lock_vereniging(actor.vereniging_id).await?;
        throttle(actor).await?;
        let latest = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::user_id.eq(user))
            .order_by(Self::id.desc())
            .first_or_fail()
            .await?;
        let invitee = Invitee {
            kind: latest.kind,
            user: Some(user),
        };
        actor.authorize(InvitationPolicy::create, &invitee).await?;
        if latest.accepted_at.is_some() {
            return Err(InvitationError::Accepted.into());
        }

        Self::issue(Some(actor.id), user, (latest.kind, latest.appointed_on), None).await
    }

    /// Invites a user again after a reset of the user's passkeys, without a role to offer, so the
    /// user keeps the role in force and enrols a new passkey through the link.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn after_reset(actor: &User, user: UserId) -> laravel::Result<Self> {
        Self::issue(Some(actor.id), user, (None, None), None).await
    }

    /// Invites a user for the OpenCash team, without a policy or a limit; `source` names the
    /// command or seeder in the audit record.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn from_console(user: &User, offer: Offer, source: &str) -> laravel::Result<Self> {
        Self::issue(None, user.id, offer.columns(), Some(source)).await
    }

    /// Finds the invitation of a link, which must be the user's latest and not accepted.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the invitation is not the user's, [`InvitationError::Accepted`] when a
    /// passkey accepted it, and [`InvitationError::Superseded`] when a later invitation replaced
    /// it.
    pub async fn open(user: UserId, invitation: InvitationId) -> laravel::Result<Self> {
        let invitation = Self::query()
            .filter(Self::user_id.eq(user) & Self::id.eq(invitation))
            .first_or_fail()
            .await?;
        if invitation.accepted_at.is_some() {
            return Err(InvitationError::Accepted.into());
        }

        if invitation.is_latest().await? {
            Ok(invitation)
        } else {
            Err(InvitationError::Superseded.into())
        }
    }

    /// Tells whether no later invitation to the same user voided this one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn is_latest(&self) -> laravel::Result<bool> {
        let latest = Self::query()
            .filter(Self::user_id.eq(self.user_id))
            .order_by(Self::id.desc())
            .first_or_fail()
            .await?;

        Ok(latest.id == self.id)
    }

    /// Uses the invitation up and gives the user the role it offers, once a passkey accepted it.
    /// The sender is the actor of the audit record.
    ///
    /// # Errors
    ///
    /// Returns the database's refusal of a second role or of a bestuurslid in the kascommissie.
    pub async fn accept(mut self) -> laravel::Result<Option<Role>> {
        update!(self {
            accepted_at: laravel::now().timestamp()
        })
        .await?;
        let Some(kind) = self.kind else {
            return Ok(None);
        };
        let role = create!(Role {
            vereniging_id: self.vereniging_id,
            user_id: self.user_id,
            kind,
            appointed_on: self.appointed_on,
            may_book: kind == RoleKind::Penningmeester,
        })
        .await?;
        AuditRecord::write(self.sent_by, AuditAction::RoleGranted, role.id, None).await?;

        Ok(Some(role))
    }

    async fn issue(
        sent_by: Option<UserId>,
        user: UserId,
        (kind, appointed_on): (Option<RoleKind>, Option<Date>),
        source: Option<&str>,
    ) -> laravel::Result<Self> {
        let invitation = create!(Invitation {
            user_id: user,
            sent_by,
            kind,
            appointed_on,
        })
        .await?;
        AuditRecord::write(sent_by, AuditAction::InvitationSent, invitation.id.into(), source).await?;
        SendInvitation {
            vereniging: invitation.vereniging_id,
            invitation: invitation.id,
        }
        .dispatch()
        .await?;

        Ok(invitation)
    }
}

/// Locks the vereniging's row, so two invitations at once cannot both pass the policy's count.
async fn lock_vereniging(id: VerenigingId) -> laravel::Result<()> {
    Vereniging::query()
        .filter(Vereniging::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await
        .map(drop)
}

/// Counts an invitation against the limits of its sender and its vereniging, before anything
/// about the address is looked up, so every address gets the same refusal.
// NOTE: ASVS 5.0 2.4.1: anti-automation on a function that sends e-mail from the OpenCash domain.
// The count lives on the cache's own connection, so a refused request still counts.
async fn throttle(actor: &User) -> laravel::Result<()> {
    let config = laravel::config();
    let limits = config.section::<InvitationLimits>();
    rate_limit::attempt(
        &format!("invitations|user:{}", actor.id),
        Limit::per_hour(limits.per_user),
    )
    .await??;
    rate_limit::attempt(
        &format!("invitations|vereniging:{}", actor.vereniging_id),
        Limit::per_day(limits.per_vereniging),
    )
    .await??;

    Ok(())
}

/// Who may invite whom.
pub struct InvitationPolicy;

#[policy]
impl InvitationPolicy {
    /// Allows the penningmeester and every bestuurslid to invite into a role below the
    /// penningmeester's, or none (owner, 2026-12-16). A pending vereniging invites one person, a
    /// second bestuurslid, who may get the invitation again; a rejected or suspended one none.
    // NOTE: docs/ARCHITECTURE.md 4.3 and 4.5: the bestuur grants the aspirant-penningmeester and
    // invites the kascommissie; appointing a penningmeester takes two bestuursleden.
    pub async fn create(user: &User, invitee: &Invitee) -> laravel::Result<bool> {
        let inviter = user
            .role()
            .await?
            .is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur));
        if !inviter || invitee.kind == Some(RoleKind::Penningmeester) {
            return Ok(false);
        }
        let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

        Ok(match vereniging.status {
            VerenigingStatus::Active => true,
            VerenigingStatus::Pending => {
                let others = Invitation::query()
                    .filter(Invitation::vereniging_id.eq(user.vereniging_id))
                    .filter(Invitation::sent_by.is_not_null());
                let others = match invitee.user {
                    Some(again) => others.filter(Invitation::user_id.ne(again)),
                    None => others,
                };
                invitee.kind == Some(RoleKind::Bestuur) && !others.exists().await?
            }
            VerenigingStatus::Rejected | VerenigingStatus::Suspended => false,
        })
    }
}

/// How long an invitation link works.
// NOTE: ASVS 5.0 6.4.1: an activation link expires after a short period or its first use; the
// first passkey uses it up.
const INVITATION_LIFETIME: i64 = 24;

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
            Some((person, message)) => mail::to(&person).send(message).await.map(drop),
            None => Ok(()),
        }
    }
}
