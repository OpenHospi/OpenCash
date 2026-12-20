// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::config::invitations::InvitationLimits;
use crate::mail::SendInvitation;
use crate::models::{
    AddressList, AuditAction, AuditRecord, Grant, ListError, Passkey, Person, Role, RoleKind, SignInDomain, User,
    UserId, Vereniging, VerenigingId, VerenigingStatus,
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
        actor.vereniging_id.lock().await?;
        throttle(actor).await?;
        Self::offer(actor, person, grant).await
    }

    /// Invites every person of a pasted list into the actor's vereniging without a role, one
    /// invitation each, and returns how many went out. An address that already has a role or a
    /// passkey is passed over.
    ///
    /// # Errors
    ///
    /// Returns [`ListError::TooLong`] when the list holds more addresses than the vereniging may
    /// still send today, a `404` when a domain switch lets everyone at it in, a `403` when
    /// `actor` may not invite members, and a key error when the data key cannot be unwrapped.
    // NOTE: decision on #995 (owner, 2026-12-20): only the vereniging's daily limit counts, and a
    // list that does not fit is refused whole; ASVS 5.0 2.4.1.
    pub async fn send_list(actor: &User, list: &AddressList) -> laravel::Result<usize> {
        let vereniging = actor.vereniging_id;
        vereniging.lock().await?;
        actor
            .authorize(InvitationPolicy::create, &Invitee { kind: None, user: None })
            .await?;
        (!SignInDomain::admits(vereniging).await?).then_some(()).or_abort(404)?;
        let config = laravel::config();
        let limit = Limit::per_day(config.section::<InvitationLimits>().per_vereniging);
        let key = format!("invitations|vereniging:{vereniging}");
        let room = rate_limit::check(&key, limit)
            .await?
            .map_or(0, |quota| quota.remaining());
        if u32::try_from(list.people().len()).map_or(true, |wanted| wanted > room) {
            return Err(ListError::TooLong { room }.into());
        }
        let mut sent = 0;
        for person in list.people() {
            rate_limit::hit(&key, limit).await?;
            match Self::offer(actor, person, None).await {
                Ok(()) => sent += 1,
                Err(error) if matches!(error.downcast_ref(), Some(InvitationError::Taken)) => {}
                Err(error) => return Err(error),
            }
        }

        Ok(sent)
    }

    /// Invites one person once the limits allowed it.
    async fn offer(actor: &User, person: &Person, grant: Option<Grant>) -> laravel::Result<()> {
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
                let bestuur = role.is_some_and(RoleKind::is_bestuur);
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

    /// Sends a user the open latest invitation again, which voids the earlier link.
    ///
    /// # Errors
    ///
    /// Returns a `429` past the limits, a `403` when `actor` may not invite into the role, a `404`
    /// when the user is not in the vereniging or was never invited, and
    /// [`InvitationError::Accepted`] when a passkey accepted the latest invitation.
    pub async fn resend(actor: &User, user: UserId) -> laravel::Result<Self> {
        actor.vereniging_id.lock().await?;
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
    /// penningmeester's, or none (owner, 2026-12-16). A pending vereniging invites only into the
    /// bestuur; a rejected or suspended one invites nobody.
    // NOTE: docs/ARCHITECTURE.md 4.3 and 4.5: the bestuur grants the aspirant-penningmeester and
    // invites the kascommissie; appointing a penningmeester takes two bestuursleden.
    pub async fn create(user: &User, invitee: &Invitee) -> laravel::Result<bool> {
        let inviter = user.role().await?.is_some_and(|role| role.kind.is_bestuur());
        if !inviter || invitee.kind == Some(RoleKind::Penningmeester) {
            return Ok(false);
        }
        let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

        Ok(match vereniging.status {
            VerenigingStatus::Active => true,
            // NOTE: #759 (2026-12-18): a pending vereniging invites its whole bestuur.
            VerenigingStatus::Pending => invitee.kind == Some(RoleKind::Bestuur),
            VerenigingStatus::Rejected | VerenigingStatus::Suspended => false,
        })
    }
}

/// How long an invitation link works.
// NOTE: ASVS 5.0 6.4.1: an activation link expires after a short period or its first use; the
// first passkey uses it up.
pub const INVITATION_LIFETIME: i64 = 24;
