// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Gebruikers en rollen.

use std::collections::{HashMap, HashSet};

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{
    CongressusKey, Grant, Invitation, InvitationError, InvitationPolicy, Invitee, Issuer, LedgerPolicy, PasskeyReset,
    Person, Role, RoleKind, RolePolicy, StartPolicy, User, UserId, Vereniging,
};

/// One row of the section: a user of the vereniging with the role in force.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: UserId,
    name: String,
    email: String,
    /// The role's key in the UI; a user without a role only submits declaraties.
    role: &'static str,
    may_book: bool,
    appointed_on: Option<Date>,
    /// Who proposed the user as penningmeester, waiting for a second bestuurslid.
    proposed_by: Option<UserId>,
    /// Whether the user's latest invitation waits for a passkey to accept it.
    invited: bool,
    /// Whether the signed-in user may send the open invitation again.
    resend: bool,
    /// Whether the user holds a passkey, which a reset revokes.
    passkey: bool,
    /// Who proposed to reset the passkeys of this penningmeester, waiting for a second bestuurslid.
    reset_proposed_by: Option<UserId>,
    /// The new person's name when that proposal hands the account over.
    handover_to: Option<String>,
    /// Whether the signed-in user may change or revoke the role, which the server would accept.
    can_revoke: bool,
}

/// The role keys of the UI with the role each stands for; no role only submits declaraties.
const KINDS: [(&str, Option<RoleKind>); 5] = [
    ("penningmeester", Some(RoleKind::Penningmeester)),
    ("bestuur", Some(RoleKind::Bestuur)),
    ("aspirant", Some(RoleKind::AspirantPenningmeester)),
    ("kascommissie", Some(RoleKind::Kascommissie)),
    ("declaratieIndiener", None),
];

fn key(kind: Option<RoleKind>) -> &'static str {
    KINDS
        .iter()
        .find(|(_, of)| *of == kind)
        .map_or("declaratieIndiener", |(key, _)| key)
}

/// Lists the users of the vereniging with their roles.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let mut roles: HashMap<UserId, Role> = Role::current()
        .filter(Role::vereniging_id.eq(user.vereniging_id))
        .get()
        .await?
        .into_iter()
        .map(|role| (role.user_id, role))
        .collect();
    let users = User::query()
        .filter(User::vereniging_id.eq(user.vereniging_id))
        .get()
        .await?;
    // Later invitations overwrite earlier ones, so each user keeps the latest.
    let offers: HashMap<UserId, Invitation> = Invitation::query()
        .filter(Invitation::vereniging_id.eq(user.vereniging_id))
        .order_by(Invitation::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|invitation| (invitation.user_id, invitation))
        .collect();
    let enrolled: HashSet<UserId> =
        db::query!("SELECT DISTINCT user_id FROM passkeys WHERE vereniging_id = {user.vereniging_id}")
            .select_as::<UserId>()
            .await?
            .into_iter()
            .collect();
    let mut resets: HashMap<UserId, (UserId, Option<String>)> = HashMap::new();
    for reset in PasskeyReset::open(user.vereniging_id).get().await? {
        if !reset.expired() {
            resets.insert(reset.user_id, (reset.proposed_by, reset.new_name().await?));
        }
    }
    let penningmeesters = roles
        .values()
        .filter(|role| role.kind == RoleKind::Penningmeester)
        .count();
    let can_change = user.can(RolePolicy::change, ()).await?;
    let mut people = Vec::with_capacity(users.len());
    for member in &users {
        let person = member.person().await?;
        let role = roles.remove(&member.id);
        let open = offers.get(&member.id).filter(|offer| offer.accepted_at.is_none());
        let invited = open.is_some();
        // Until a passkey accepts it, an invitation's role shows as the user's.
        let offer = open.filter(|_| role.is_none());
        let kind = role
            .as_ref()
            .map(|role| role.kind)
            .or(offer.and_then(|offer| offer.kind));
        let resend = invited
            && user
                .can(
                    InvitationPolicy::create,
                    &Invitee {
                        kind,
                        user: Some(member.id),
                    },
                )
                .await?;
        // A penningmeester hands their own account over, never by revoking the role.
        let can_revoke = can_change
            && role.as_ref().is_some_and(|role| {
                Role::may_end(role.kind, penningmeesters)
                    && !(role.kind == RoleKind::Penningmeester && member.id == user.id)
            });
        people.push(Row {
            can_revoke,
            id: member.id,
            name: person.name,
            email: person.email,
            role: key(kind),
            may_book: role.as_ref().is_some_and(|role| role.may_book),
            appointed_on: role
                .as_ref()
                .and_then(|role| role.appointed_on)
                .or(offer.and_then(|offer| offer.appointed_on)),
            proposed_by: role.and_then(|role| role.proposed_by),
            invited,
            resend,
            passkey: enrolled.contains(&member.id),
            reset_proposed_by: resets.get(&member.id).map(|(by, _)| *by),
            handover_to: resets.remove(&member.id).and_then(|(_, name)| name),
        });
    }
    people.sort_by_cached_key(|row| {
        (
            KINDS.iter().position(|(key, _)| *key == row.role),
            row.name.to_lowercase(),
        )
    });
    let mut invites = Vec::new();
    for (key, kind) in KINDS {
        if user
            .can(InvitationPolicy::create, &Invitee { kind, user: None })
            .await?
        {
            invites.push(key);
        }
    }

    // NOTE: decision on #995 (owner, 2026-12-19): a list of addresses only without an issuer.
    let list = invites.contains(&"declaratieIndiener") && Issuer::of(user.vereniging_id).await?.is_none();

    Ok(inertia::render(
        "Settings/Users",
        props! {
            people,
            invites,
            me => user.id,
            can => serde_json::json!({
                "change": can_change,
                "propose": user.can(RolePolicy::appoint, ()).await?,
                "book": user.can(LedgerPolicy::book, ()).await?,
                "configure": user.can(LedgerPolicy::configure, ()).await?,
            }),
            hardwareKey => Vereniging::hardware_key_required(user.vereniging_id).await?,
            tooFew => Role::too_few(user.vereniging_id).await?,
            startSkipped => skipped_start_items(&user).await?,
            congressus => congressus_roles(&user).await?,
            list,
        },
    ))
}

/// Tells whether the page links to the roles from Congressus groups.
async fn congressus_roles(user: &User) -> laravel::Result<bool> {
    if CongressusKey::of(user.vereniging_id).await?.is_none() {
        return Ok(false);
    }

    user.can(InvitationPolicy::create, &Invitee { kind: None, user: None })
        .await
}

/// Tells the penningmeester of an approved vereniging whether an item of "Aan de slag" is skipped,
/// so the page offers to show the list again.
async fn skipped_start_items(user: &User) -> laravel::Result<bool> {
    if !user.can(LedgerPolicy::configure, ()).await? || !user.can(StartPolicy::view, ()).await? {
        return Ok(false);
    }

    Ok(!Vereniging::find_or_fail(user.vereniging_id)
        .await?
        .skipped_start_items
        .is_empty())
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewInvitation {
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: String,
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
    /// Empty for a member who only submits declaraties.
    #[validate(one_of([RoleKind::Bestuur, RoleKind::Kascommissie, RoleKind::AspirantPenningmeester]).message("inviteKind"))]
    kind: Option<RoleKind>,
    // NOTE: BW 2:48 lid 2: the ALV appoints the kascommissie, so its invitation records the date.
    #[validate(
        required_if(kind, "kascommissie").message("appointedOn"),
        prohibited_unless(kind, "kascommissie").message("appointedOn")
    )]
    appointed_on: Option<Date>,
}

/// Invites a person by e-mail into one role, or none.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<NewInvitation>,
) -> laravel::Result<Redirect> {
    let grant = match (input.kind, input.appointed_on) {
        (Some(RoleKind::Kascommissie), Some(appointed_on)) => Some(Grant::Kascommissie { appointed_on }),
        (Some(RoleKind::AspirantPenningmeester), _) => Some(Grant::AspirantPenningmeester),
        (Some(_), _) => Some(Grant::Bestuur),
        (None, _) => None,
    };
    let person = Person {
        name: input.name,
        email: input.email,
    };
    match Invitation::send(&actor, &person, grant).await {
        Ok(_) => Ok(redirect!(index)),
        Err(error) => match error.downcast_ref::<InvitationError>() {
            Some(InvitationError::Bestuurslid) => invalid!(email => "bestuurslid"),
            Some(InvitationError::Taken) => invalid!(email => "emailTaken"),
            _ if error.downcast_ref::<TooManyAttempts>().is_some() => invalid!(email => "tooManyInvitations"),
            _ => Err(error),
        },
    }
}
