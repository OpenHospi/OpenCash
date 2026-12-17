// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::errors::Status;
use laravel::mail::{self, Mailable};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::url;
use serde_json::Value;

use crate::http::handlers::language::Locale;
use crate::http::handlers::{invitations, vereniging_sign_in};
use crate::models::{
    AuditAction, AuditRecord, Grant, Passkey, Person, Role, RoleKind, User, UserId, Vereniging, VerenigingId,
    VerenigingStatus,
};

super::id! {
    /// Identifies an invitation.
    InvitationId
}

/// One e-mail with an invitation link. Only the user's latest invitation opens enrolment, so
/// sending again voids the earlier link.
#[model]
pub struct Invitation {
    pub id: InvitationId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// Who sent it: `None` for the OpenCash team at the console.
    pub sent_by: Option<UserId>,
}

/// Why an invitation cannot be sent or opened.
#[derive(Debug, thiserror::Error, Status)]
pub enum InvitationError {
    /// The address belongs to a user of the vereniging already.
    #[error("the address belongs to a user of the vereniging")]
    #[status(422)]
    Taken,
    /// The address belongs to a bestuurslid, who cannot be in the kascommissie.
    #[error("a bestuurslid cannot be in the kascommissie")]
    #[status(422)]
    Bestuurslid,
    /// The user signed in with a passkey already, so an invitation has nothing left to do.
    #[error("the user has a passkey")]
    #[status(422)]
    Enrolled,
    /// A later invitation to the same user voided this one.
    #[error("a later invitation replaced this one")]
    #[status(410)]
    Superseded,
}

impl Invitation {
    /// Invites a person into the actor's vereniging with one role, or none for a member who only
    /// submits declaraties. A member without a role whose address it is gets the role, and an
    /// invitation only while without a passkey.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not invite into the role, [`InvitationError::Bestuurslid`]
    /// when a kascommissie invitation names a bestuurslid, [`InvitationError::Taken`] when the
    /// address is a user's with a role or with nothing to add, and a key error when the data key
    /// cannot be unwrapped.
    pub async fn send(actor: &User, person: &Person, grant: Option<Grant>) -> laravel::Result<()> {
        lock_vereniging(actor.vereniging_id).await?;
        actor
            .authorize(InvitationPolicy::create, &grant.map(Grant::kind))
            .await?;
        let index = User::index_of_email(actor.vereniging_id, &person.email).await?;
        let existing = User::query()
            .filter(User::vereniging_id.eq(actor.vereniging_id))
            .filter(User::email_index.eq(index))
            .first()
            .await?;
        let user = match existing {
            Some(existing) => {
                let role = existing.role().await?.map(|role| role.kind);
                // NOTE: BW 2:48 lid 2: the kascommissie is no part of the bestuur.
                let bestuur = matches!(role, Some(RoleKind::Penningmeester | RoleKind::Bestuur));
                if bestuur && matches!(grant, Some(Grant::Kascommissie { .. })) {
                    return Err(InvitationError::Bestuurslid.into());
                }
                if role.is_some() || grant.is_none() {
                    return Err(InvitationError::Taken.into());
                }
                existing
            }
            None => User::register(actor.vereniging_id, &person.name, &person.email).await?,
        };
        if let Some(grant) = grant {
            Role::grant(actor, user.id, grant).await?;
        }
        if Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await? {
            return Ok(());
        }

        Self::issue(Some(actor.id), user.id, None).await.map(drop)
    }

    /// Sends a user who has no passkey yet a new invitation, which voids the earlier link.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not invite into the user's role, a `404` when the user is
    /// not in the vereniging, and [`InvitationError::Enrolled`] when the user has a passkey.
    pub async fn resend(actor: &User, user: UserId) -> laravel::Result<Self> {
        lock_vereniging(actor.vereniging_id).await?;
        let user = User::query()
            .filter(User::vereniging_id.eq(actor.vereniging_id) & User::id.eq(user))
            .first_or_fail()
            .await?;
        let kind = user.role().await?.map(|role| role.kind);
        actor.authorize(InvitationPolicy::create, &kind).await?;
        if Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await? {
            return Err(InvitationError::Enrolled.into());
        }

        Self::issue(Some(actor.id), user.id, None).await
    }

    /// Invites the first penningmeester of a vereniging that the OpenCash team founds; `source`
    /// names the command or seeder in the audit record.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn first(user: &User, source: &str) -> laravel::Result<Self> {
        Self::issue(None, user.id, Some(source)).await
    }

    /// Finds the invitation of a link, which must be the user's latest.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the invitation is not the user's, and
    /// [`InvitationError::Superseded`] when a later invitation replaced it.
    pub async fn open(user: UserId, invitation: InvitationId) -> laravel::Result<Self> {
        let invitation = Self::query()
            .filter(Self::user_id.eq(user) & Self::id.eq(invitation))
            .first_or_fail()
            .await?;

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

    async fn issue(sent_by: Option<UserId>, user: UserId, source: Option<&str>) -> laravel::Result<Self> {
        let invitation = create!(Invitation { user_id: user, sent_by }).await?;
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

/// Who may invite whom.
pub struct InvitationPolicy;

#[policy]
impl InvitationPolicy {
    /// Allows the penningmeester and every bestuurslid to invite into a role below the
    /// penningmeester's, or none (owner, 2026-12-16). A pending vereniging sends one invitation,
    /// for a second bestuurslid; a rejected or suspended one sends none.
    // NOTE: docs/ARCHITECTURE.md 4.3 and 4.5: the bestuur grants the aspirant-penningmeester and
    // invites the kascommissie; appointing a penningmeester takes two bestuursleden.
    pub async fn create(user: &User, kind: &Option<RoleKind>) -> laravel::Result<bool> {
        let inviter = user
            .role()
            .await?
            .is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur));
        if !inviter || *kind == Some(RoleKind::Penningmeester) {
            return Ok(false);
        }
        let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

        Ok(match vereniging.status {
            VerenigingStatus::Active => true,
            VerenigingStatus::Pending => {
                *kind == Some(RoleKind::Bestuur)
                    && !Invitation::query()
                        .filter(Invitation::vereniging_id.eq(user.vereniging_id))
                        .filter(Invitation::sent_by.is_not_null())
                        .exists()
                        .await?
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
    /// Writes the invitation of `name` to `vereniging` in `locale`.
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
                let voided = !invitation.is_latest().await?
                    || Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await?;
                // A later invitation or a passkey voided this link, so its e-mail would only mislead.
                if voided {
                    return Ok(None);
                }
                let vereniging = Vereniging::find_or_fail(vereniging).await?;
                let person = user.person().await?;
                let enrol = url::temporary_signed_route(
                    invitations::show,
                    INVITATION_LIFETIME.hours(),
                    [
                        ("slug", vereniging.slug.clone()),
                        ("user", user.id.to_string()),
                        ("invitation", invitation.id.to_string()),
                    ],
                )?;
                let sign_in = url::route(vereniging_sign_in::show, &vereniging.slug)?;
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
