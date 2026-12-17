// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Gebruikers en rollen.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::home;
use crate::models::{
    Grant, Invitation, InvitationError, InvitationPolicy, LedgerPolicy, Passkey, Person, Role, RoleKind, RolePolicy,
    User, UserId,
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
    /// Whether the user has no passkey yet, so the invitation is still open.
    invited: bool,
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
    let enrolled: Vec<UserId> = Passkey::query()
        .filter(Passkey::vereniging_id.eq(user.vereniging_id))
        .get()
        .await?
        .into_iter()
        .map(|passkey| passkey.user_id)
        .collect();
    let mut people = Vec::with_capacity(users.len());
    for member in &users {
        let person = member.person().await?;
        let role = roles.remove(&member.id);
        people.push(Row {
            id: member.id,
            name: person.name,
            email: person.email,
            role: key(role.as_ref().map(|role| role.kind)),
            may_book: role.as_ref().is_some_and(|role| role.may_book),
            appointed_on: role.as_ref().and_then(|role| role.appointed_on),
            proposed_by: role.and_then(|role| role.proposed_by),
            invited: !enrolled.contains(&member.id),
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
        if user.can(InvitationPolicy::create, &kind).await? {
            invites.push(key);
        }
    }

    Ok(inertia::render(
        "Settings/Users",
        props! {
            shell => home::shell(&user).await?,
            people,
            invites,
            me => user.id,
            can => serde_json::json!({
                "change": user.can(RolePolicy::change, ()).await?,
                "propose": user.can(RolePolicy::grant, ()).await?,
                "book": user.can(LedgerPolicy::book, ()).await?,
            }),
        },
    ))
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
            _ => Err(error),
        },
    }
}
