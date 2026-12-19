// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Congressus groups and folders that propose roles, and the roles they proposed (#56).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::congressus::groups::{self, Source};
use crate::congressus::{Congressus, CongressusError};
use crate::http::handlers::{congressus_invitations, home};
use crate::models::{
    CongressusKey, CongressusRoleMapping, CongressusRoleProposal, MappedRole, MappedSource, ProposedRole, RolePolicy,
    User, today,
};

/// A mapping as the page lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MappingRow {
    id: i64,
    label: String,
    kind: MappedRole,
    folder: bool,
    /// The functions that propose the penningmeester.
    functions: Vec<String>,
    /// For the penningmeester, the functions of a bestuur mapping's current memberships to pick from.
    choices: Option<Vec<String>>,
    /// For the penningmeester, the group of a new year that takes over from a mapped group.
    suggestion: Option<Source>,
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
    let today = today()?;
    let congressus = match (&key, can_map) {
        (Some(key), true) => Some(key.api().await?),
        _ => None,
    };
    let mut error = None;
    let sources = match &congressus {
        Some(congressus) => match sources_of(congressus).await {
            Ok(sources) => Some(sources),
            Err(refused) => {
                error = Some(congressus_invitations::reason(&refused));
                None
            }
        },
        None => None,
    };
    let mut mappings = Vec::new();
    for mapping in CongressusRoleMapping::query()
        .filter(CongressusRoleMapping::vereniging_id.eq(vereniging))
        .order_by(CongressusRoleMapping::id)
        .get()
        .await?
    {
        let functions = mapping.decrypt_functions().await?;
        let choices = match (&congressus, &sources, mapping.kind) {
            (Some(congressus), Some(_), MappedRole::Bestuur) => match mapping.memberships(congressus, today).await {
                Ok(memberships) => {
                    // The picked spelling comes first, so it stays when a member's differs in case only.
                    let mut choices: Vec<String> = functions
                        .iter()
                        .cloned()
                        .chain(
                            memberships
                                .into_iter()
                                .filter(|membership| membership.runs_on(today))
                                .filter_map(|membership| membership.function)
                                .map(|function| function.trim().to_owned())
                                .filter(|function| !function.is_empty()),
                        )
                        .collect();
                    choices.sort_by_cached_key(|function| function.to_lowercase());
                    choices.dedup_by(|one, other| one.to_lowercase() == other.to_lowercase());
                    Some(choices)
                }
                Err(failed) => match failed.downcast_ref::<CongressusError>() {
                    Some(refused) => {
                        error.get_or_insert_with(|| congressus_invitations::reason(refused));
                        None
                    }
                    None => return Err(failed),
                },
            },
            _ => None,
        };
        let suggestion = match (&sources, mapping.group_id) {
            (Some(sources), Some(group)) => groups::successor(&sources.groups, group, today).cloned(),
            _ => None,
        };
        mappings.push(MappingRow {
            id: mapping.id,
            label: mapping.decrypt_label().await?,
            kind: mapping.kind,
            folder: mapping.folder_id.is_some(),
            functions,
            choices,
            suggestion,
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
        (Some(group), None) => (MappedSource::Group(group), congressus.groups(&[]).await),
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
    CongressusRoleMapping::add(&actor, source, input.kind, &found.name).await?;

    Ok(redirect!(index))
}

/// A change to a mapping: the group of a new year it moves to, or the functions that propose the
/// penningmeester.
#[laravel::input]
#[validate(authorize(RolePolicy::change))]
pub struct MappingChange {
    group_id: Option<i64>,
    #[validate(bail, max_items(50).message("function"), each(max_length(255).message("function")))]
    functions: Option<Vec<String>>,
}

/// Moves a group mapping to the group the page suggested, or picks a bestuur mapping's
/// penningmeester functions.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(input): Valid<MappingChange>,
) -> laravel::Result<Redirect> {
    let mapping = CongressusRoleMapping::of(&actor, id).await?;
    if let Some(functions) = &input.functions {
        if mapping.kind != MappedRole::Bestuur {
            invalid!(function => "function");
        }
        CongressusRoleMapping::pick_functions(&actor, id, functions).await?;
    }
    if let Some(group) = input.group_id {
        let Some(current) = mapping.group_id else {
            invalid!(source => "source");
        };
        let congressus = CongressusKey::of(actor.vereniging_id)
            .await?
            .or_abort(404)?
            .api()
            .await?;
        let listed = match congressus.groups(&[]).await {
            Ok(listed) => listed.items,
            Err(error) => invalid!(source => congressus_invitations::reason(&error)),
        };
        // NOTE: #1013: OpenCash only suggests the group of a new year; the penningmeester moves the
        // mapping, and only to that group.
        let Some(successor) = groups::successor(&listed, current, today()?).filter(|found| found.id == group) else {
            invalid!(source => "source");
        };
        let mapped = CongressusRoleMapping::query()
            .filter(CongressusRoleMapping::vereniging_id.eq(actor.vereniging_id))
            .filter(CongressusRoleMapping::group_id.eq(group))
            .exists()
            .await?;
        if mapped {
            invalid!(source => "mapped");
        }
        CongressusRoleMapping::move_to(&actor, id, successor).await?;
    }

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

/// Lists every group, with its folder and dates, and every folder.
async fn sources_of(congressus: &Congressus) -> Result<Sources, CongressusError> {
    Ok(Sources {
        groups: congressus.groups(&[]).await?.items,
        folders: congressus.group_folders().await?.items,
    })
}
