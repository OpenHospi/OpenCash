// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Gebruikers en rollen.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::time::civil::Date;
use serde::Serialize;

use crate::http::handlers::home;
use crate::models::{LedgerPolicy, Role, RoleKind, RolePolicy, User, UserId};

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
    let mut people = Vec::with_capacity(users.len());
    for member in &users {
        let person = member.person().await?;
        let role = roles.remove(&member.id);
        people.push(Row {
            id: member.id,
            name: person.name,
            email: person.email,
            role: role.as_ref().map_or("declaratieIndiener", |role| match role.kind {
                RoleKind::Penningmeester => "penningmeester",
                RoleKind::Bestuur => "bestuur",
                RoleKind::Kascommissie => "kascommissie",
                RoleKind::AspirantPenningmeester => "aspirant",
            }),
            may_book: role.as_ref().is_some_and(|role| role.may_book),
            appointed_on: role.as_ref().and_then(|role| role.appointed_on),
            proposed_by: role.and_then(|role| role.proposed_by),
        });
    }
    let order = [
        "penningmeester",
        "bestuur",
        "aspirant",
        "kascommissie",
        "declaratieIndiener",
    ];
    people.sort_by_cached_key(|row| (order.iter().position(|key| *key == row.role), row.name.to_lowercase()));

    Ok(inertia::render(
        "Settings/Users",
        props! {
            shell => home::shell(&user).await?,
            people,
            me => user.id,
            can => serde_json::json!({
                "change": user.can(RolePolicy::change, ()).await?,
                "propose": user.can(RolePolicy::grant, ()).await?,
                "book": user.can(LedgerPolicy::book, ()).await?,
            }),
        },
    ))
}
