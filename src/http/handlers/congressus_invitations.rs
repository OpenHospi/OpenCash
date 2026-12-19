// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Inviting members from the Congressus member list, by member status or by a filter saved in
//! Congressus (#709). OpenCash keeps only the members it invites.

use std::collections::HashSet;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::congressus::CongressusError;
use crate::congressus::members::{Member, Selection};
use crate::http::handlers::home;
use crate::models::{CongressusKey, Invitation, InvitationPolicy, Invitee, Person, User};

/// The member status or saved filter whose members the page lists.
#[laravel::query]
pub struct Pick {
    status: Option<i64>,
    filter: Option<i64>,
}

/// A Congressus member as the page lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i64,
    name: String,
    email: Option<String>,
    /// Already a user of the vereniging, so the page offers no invitation.
    known: bool,
}

/// Lists the member statuses and saved filters of Congressus, and the members of the one picked.
pub async fn index(Authenticated(user): Authenticated<User>, Query(pick): Query<Pick>) -> laravel::Result<Page> {
    authorize(&user).await?;
    let congressus = CongressusKey::of(user.vereniging_id)
        .await?
        .or_abort(404)?
        .api()
        .await?;
    let selection = selection(pick.status, pick.filter);
    let listed = async {
        let statuses = congressus.member_statuses().await?;
        let filters = congressus.member_filters().await?;
        let members = match selection {
            Some(selection) => Some(congressus.members(selection).await?),
            None => None,
        };

        Ok::<_, CongressusError>((statuses.items, filters.items, members))
    }
    .await;
    let (statuses, filters, members, more, error) = match listed {
        Ok((statuses, filters, members)) => {
            let more = members.as_ref().is_some_and(|members| members.more);
            let members = match members {
                Some(members) => Some(rows(&user, members.items).await?),
                None => None,
            };
            (statuses, filters, members, more, None)
        }
        Err(error) => (Vec::new(), Vec::new(), None, false, Some(reason(&error))),
    };

    Ok(inertia::render(
        "Settings/CongressusInvite",
        props! {
            shell => home::shell(&user).await?,
            statuses,
            filters,
            selection,
            members,
            more,
            error,
        },
    ))
}

/// The members to invite, from the list of one member status or saved filter.
#[laravel::input]
#[validate(authenticated)]
pub struct BulkInvitation {
    status: Option<i64>,
    filter: Option<i64>,
    #[validate(bail, required.message("members"), max_items(2000).message("members"))]
    members: Vec<i64>,
}

/// Invites the chosen members who are no user yet, each as a member who submits declaraties; the
/// mails past the vereniging's daily number wait for the next day.
// NOTE: decision on #707 and #709 (2026-12-18): OpenCash stores only those it invites, and takes
// their names and addresses from Congressus again, never from the request.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<BulkInvitation>,
) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let Some(selection) = selection(input.status, input.filter) else {
        invalid!(members => "selection");
    };
    let congressus = CongressusKey::of(actor.vereniging_id)
        .await?
        .or_abort(404)?
        .api()
        .await?;
    let listed = match congressus.members(selection).await {
        Ok(listed) => listed,
        Err(error) => invalid!(members => reason(&error)),
    };
    let chosen: HashSet<i64> = input.members.into_iter().collect();
    let people = listed
        .items
        .into_iter()
        .filter(|member| chosen.contains(&member.id))
        .filter_map(|member| {
            let email = member.email.filter(|email| usable(email))?;
            Some((
                member.id,
                Person {
                    name: member.name,
                    email,
                },
            ))
        })
        .collect();
    let done = Invitation::send_from_congressus(&actor, people).await?;
    inertia.flash("invited", done);

    Ok(match selection {
        Selection::Status(id) => Redirect::to(format!("/settings/users/congressus?status={id}")),
        Selection::Filter(id) => Redirect::to(format!("/settings/users/congressus?filter={id}")),
    })
}

async fn authorize(user: &User) -> laravel::Result<()> {
    user.authorize(InvitationPolicy::create, &Invitee { kind: None, user: None })
        .await
}

fn selection(status: Option<i64>, filter: Option<i64>) -> Option<Selection> {
    match (status, filter) {
        (Some(id), None) => Some(Selection::Status(id)),
        (None, Some(id)) => Some(Selection::Filter(id)),
        _ => None,
    }
}

/// The lowercase addresses of the vereniging's users.
async fn known(user: &User) -> laravel::Result<HashSet<String>> {
    let mut known = HashSet::new();
    for member in User::query()
        .filter(User::vereniging_id.eq(user.vereniging_id))
        .get()
        .await?
    {
        known.insert(member.person().await?.email.to_lowercase());
    }

    Ok(known)
}

async fn rows(user: &User, members: Vec<Member>) -> laravel::Result<Vec<Row>> {
    let known = known(user).await?;
    let mut rows: Vec<Row> = members
        .into_iter()
        .map(|member| {
            let email = member.email.filter(|email| usable(email));
            Row {
                id: member.id,
                known: email
                    .as_ref()
                    .is_some_and(|email| known.contains(&email.to_lowercase())),
                name: member.name,
                email,
            }
        })
        .collect();
    rows.sort_by_cached_key(|row| row.name.to_lowercase());

    Ok(rows)
}

/// Whether an address from Congressus can take an invitation: one `@` between a local part and a
/// domain with a dot, no space, and at most 254 characters, as the single invitation allows.
// NOTE: RFC 5321 section 4.5.3.1.3: a path holds at most 256 octets, so an address at most 254.
fn usable(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };

    email.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !email.chars().any(char::is_whitespace)
}

/// The key the page shows when Congressus gave no list.
pub(crate) fn reason(error: &CongressusError) -> &'static str {
    match error {
        CongressusError::Expired => "congressusExpired",
        CongressusError::Refused(_) => "congressusRefused",
        CongressusError::RateLimited(_) => "congressusBusy",
        _ => "congressusUnreachable",
    }
}
