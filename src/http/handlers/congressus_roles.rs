// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus groups and folders that propose roles, and the roles they proposed (#56).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::congressus::CongressusError;
use crate::congressus::groups::Source;
use crate::http::handlers::{congressus_invitations, home};
use crate::models::{
    CongressusKey, CongressusRoleMapping, CongressusRoleProposal, MappedRole, MappedSource, ProposedRole, RolePolicy,
    User,
};

/// A mapping as the page lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MappingRow {
    id: i64,
    label: String,
    kind: MappedRole,
    folder: bool,
    function: Option<String>,
}

/// An open proposal as the page lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProposalRow {
    id: i64,
    name: String,
    kind: ProposedRole,
    starts_on: Option<Date>,
    /// Whether OpenCash knows the member as a user; otherwise confirming sends an invitation.
    known: bool,
    by_email: bool,
}

/// A confirmed role whose membership in Congressus ended, as the page lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EndedRow {
    id: i64,
    name: String,
    kind: ProposedRole,
    ended_on: Option<Date>,
}

/// The groups and folders the penningmeester can map.
#[derive(Serialize)]
struct Sources {
    groups: Vec<Source>,
    folders: Vec<Source>,
}

/// Lists the mappings, the open proposals and, for the penningmeester, what Congressus can map.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let can_map = user.can(RolePolicy::change, ()).await?;
    let can_appoint = user.can(RolePolicy::appoint, ()).await?;
    let key = CongressusKey::of(vereniging).await?;
    let mut mappings = Vec::new();
    for mapping in CongressusRoleMapping::query()
        .filter(CongressusRoleMapping::vereniging_id.eq(vereniging))
        .order_by(CongressusRoleMapping::id)
        .get()
        .await?
    {
        mappings.push(MappingRow {
            id: mapping.id,
            label: mapping.decrypt_label().await?,
            kind: mapping.kind,
            folder: mapping.folder_id.is_some(),
            function: mapping.decrypt_function().await?,
        });
    }
    let mut proposals = Vec::new();
    for proposal in CongressusRoleProposal::open_of(vereniging).await? {
        proposals.push(ProposalRow {
            id: proposal.id,
            name: proposal.decrypt_name().await?,
            kind: proposal.kind,
            starts_on: proposal.starts_on,
            known: proposal.user_id.is_some(),
            by_email: proposal.by_email,
        });
    }
    let mut ended = Vec::new();
    for proposal in CongressusRoleProposal::ended_of(vereniging).await? {
        ended.push(EndedRow {
            id: proposal.id,
            name: proposal.decrypt_name().await?,
            kind: proposal.kind,
            ended_on: proposal.ended_on,
        });
    }
    let (sources, error) = match (&key, can_map) {
        (Some(key), true) => {
            let congressus = key.api().await?;
            let listed = async {
                Ok::<_, CongressusError>(Sources {
                    groups: congressus.groups(None).await?.items,
                    folders: congressus.group_folders().await?.items,
                })
            }
            .await;
            match listed {
                Ok(sources) => (Some(sources), None),
                Err(error) => (None, Some(congressus_invitations::reason(&error))),
            }
        }
        _ => (None, None),
    };

    Ok(inertia::render(
        "Settings/CongressusRoles",
        props! {
            shell => home::shell(&user).await?,
            connected => key.is_some(),
            canMap => can_map,
            canAppoint => can_appoint,
            mappings,
            proposals,
            ended,
            sources,
            error,
        },
    ))
}

/// A group or folder to map, by its Congressus id.
#[laravel::input]
#[validate(authorize(RolePolicy::change))]
pub struct NewMapping {
    #[validate(required_without(folder_id).message("source"))]
    group_id: Option<i64>,
    folder_id: Option<i64>,
    kind: MappedRole,
    // NOTE: decision 2 on #56 (2026-12-19): only a bestuur mapping names the penningmeester's function.
    #[validate(max_length(255).message("function"), prohibited_unless(kind, "bestuur").message("function"))]
    function: Option<String>,
}

/// Maps a group or folder, with the name Congressus gives it now.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<NewMapping>,
) -> laravel::Result<Redirect> {
    let congressus = CongressusKey::of(actor.vereniging_id)
        .await?
        .or_abort(404)?
        .api()
        .await?;
    let (source, listed) = match (input.group_id, input.folder_id) {
        (Some(_), Some(_)) | (None, None) => invalid!(source => "source"),
        (Some(group), None) => (MappedSource::Group(group), congressus.groups(None).await),
        (None, Some(folder)) => (MappedSource::Folder(folder), congressus.group_folders().await),
    };
    let listed = match listed {
        Ok(listed) => listed,
        Err(error) => invalid!(source => congressus_invitations::reason(&error)),
    };
    let id = match source {
        MappedSource::Group(id) | MappedSource::Folder(id) => id,
    };
    let Some(found) = listed.items.into_iter().find(|item| item.id == id) else {
        invalid!(source => "source");
    };
    let mapped = CongressusRoleMapping::query()
        .filter(CongressusRoleMapping::vereniging_id.eq(actor.vereniging_id))
        .filter(match source {
            MappedSource::Group(id) => CongressusRoleMapping::group_id.eq(id),
            MappedSource::Folder(id) => CongressusRoleMapping::folder_id.eq(id),
        })
        .exists()
        .await?;
    if mapped {
        invalid!(source => "mapped");
    }
    CongressusRoleMapping::add(&actor, source, input.kind, &found.name, input.function.as_deref()).await?;

    Ok(redirect!(index))
}

/// Removes a mapping and its open and decided proposals; the roles confirmed stay.
pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    Params(mapping): Params<i64>,
) -> laravel::Result<Redirect> {
    CongressusRoleMapping::remove(&actor, mapping).await?;

    Ok(redirect!(index))
}
