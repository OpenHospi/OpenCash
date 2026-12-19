// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The groups, group folders and group memberships of a Congressus administration, whose mapped
//! ones propose roles (`docs/ARCHITECTURE.md` 4.4, "Rollen uit Congressus-groepen").

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{Congressus, CongressusError, Listed, send};

/// A group or a group folder to map. A group carries its folder and the dates it runs, so a
/// board of this year can be told from last year's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: i64,
    /// The folder's breadcrumbs, or the group's name after its folder's breadcrumbs.
    pub name: String,
    #[serde(skip)]
    pub folder_id: Option<i64>,
    pub start: Option<Date>,
    pub end: Option<Date>,
}

impl Source {
    /// Returns whether the group has started by `day` and not ended before it.
    #[must_use]
    pub fn runs_on(&self, day: Date) -> bool {
        self.start.is_none_or(|start| start <= day) && self.end.is_none_or(|end| end >= day)
    }
}

/// Returns the groups that run on `day` and, of those, only the ones that started last: the
/// current year's group in a folder that keeps one group per year.
// NOTE: Congressus kennisbank 1744723: "Door een groep aan te maken voor elke bestuur en/of
// commissie per jaar …"; the old year groups stay as the archive (#1013).
#[must_use]
pub fn current<'a>(groups: impl IntoIterator<Item = &'a Source>, day: Date) -> Vec<&'a Source> {
    let running: Vec<&Source> = groups.into_iter().filter(|group| group.runs_on(day)).collect();
    let latest = running.iter().filter_map(|group| group.start).max();

    running.into_iter().filter(|group| group.start == latest).collect()
}

/// A membership of a group, with the dates and the function Congressus keeps.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Membership {
    pub id: i64,
    pub member_id: i64,
    pub group_id: i64,
    #[serde(default)]
    pub start: Option<Date>,
    #[serde(default)]
    pub end: Option<Date>,
    #[serde(default)]
    pub function: Option<String>,
    /// The start of the membership's group, which OpenCash fills in from the group.
    #[serde(skip)]
    pub group_start: Option<Date>,
}

impl Membership {
    /// Returns whether the membership runs on `day`: started, and not ended before it.
    #[must_use]
    pub fn runs_on(&self, day: Date) -> bool {
        self.start.is_none_or(|start| start <= day) && self.end.is_none_or(|end| end >= day)
    }

    /// Returns whether the membership's function is one of `functions`, ignoring case and outer
    /// spaces. A function that only contains one of them is another function.
    #[must_use]
    pub fn has_function(&self, functions: &[String]) -> bool {
        self.function.as_deref().is_some_and(|own| {
            let own = own.trim().to_lowercase();
            functions.iter().any(|function| function.trim().to_lowercase() == own)
        })
    }
}

/// Returns the group that takes over from mapped group `id` in its folder: the latest current one
/// there that started after it. `None` while `id` is the newest, or when Congressus no longer has it.
#[must_use]
pub fn successor(groups: &[Source], id: i64, day: Date) -> Option<&Source> {
    let own = groups.iter().find(|group| group.id == id)?;
    let newer = groups
        .iter()
        .filter(|group| group.folder_id == own.folder_id && group.start > own.start);

    current(newer, day).first().copied()
}

// NOTE: Congressus API v30 OpenAPI, schemas `Group`, `GroupFolder` and `GroupFolderWithChildren`:
// a name may be null, a folder's `breadcrumbs` is its full path, a group embeds its `folder` and
// has an optional `start` and `end`.
#[derive(Deserialize)]
struct WireSource {
    id: i64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    breadcrumbs: Option<String>,
    #[serde(default)]
    folder_id: Option<i64>,
    #[serde(default)]
    folder: Option<Box<WireSource>>,
    #[serde(default)]
    start: Option<Date>,
    #[serde(default)]
    end: Option<Date>,
    #[serde(default)]
    children: Vec<WireSource>,
}

impl From<WireSource> for Source {
    fn from(wire: WireSource) -> Self {
        let text = |name: Option<String>| name.map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
        let own = text(wire.breadcrumbs).or_else(|| text(wire.name));
        let name = match (wire.folder.and_then(|folder| text(folder.breadcrumbs)), own) {
            (Some(folder), Some(own)) => format!("{folder} / {own}"),
            (folder, own) => own.or(folder).unwrap_or_else(|| wire.id.to_string()),
        };

        Self {
            id: wire.id,
            name,
            folder_id: wire.folder_id,
            start: wire.start,
            end: wire.end,
        }
    }
}

/// Adds `folder`'s id and those of every folder under it to `ids`.
fn descendants(folder: &WireSource, ids: &mut Vec<i64>) {
    ids.push(folder.id);
    for child in &folder.children {
        descendants(child, ids);
    }
}

/// Finds folder `id` in the tree.
fn find(folders: &[WireSource], id: i64) -> Option<&WireSource> {
    folders.iter().find_map(|folder| {
        if folder.id == id {
            Some(folder)
        } else {
            find(&folder.children, id)
        }
    })
}

impl Congressus {
    /// Returns the group folders.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/group-folders`.
    pub async fn group_folders(&self) -> Result<Listed<Source>, CongressusError> {
        let listed: Listed<WireSource> = self.all("/group-folders", &[]).await?;

        Ok(sources(listed))
    }

    /// Returns `folder` and every folder under it, read from the whole tree; empty when Congressus
    /// no longer knows the folder.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/group-folders/recursive`: every folder with its
    // `children`; the `folder_id` filter of `GET /v30/groups` does not say whether it reaches them.
    pub async fn folder_tree(&self, folder: i64) -> Result<Vec<i64>, CongressusError> {
        let tree: Listed<WireSource> = self.all("/group-folders/recursive", &[]).await?;
        let mut ids = Vec::new();
        if let Some(found) = find(&tree.items, folder) {
            descendants(found, &mut ids);
        }

        Ok(ids)
    }

    /// Returns group `id`, or `None` when Congressus no longer has it.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no group.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/groups/{obj_id}`.
    pub async fn group(&self, id: i64) -> Result<Option<Source>, CongressusError> {
        let response = match send(self.api().get(format!("/groups/{id}"))).await {
            Ok(response) => response,
            Err(CongressusError::Failed(404)) => return Ok(None),
            Err(error) => return Err(error),
        };
        let wire: WireSource = serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)?;

        Ok(Some(Source::from(wire)))
    }

    /// Returns the groups, or only those in `folders`, the groups of every year they hold.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/groups`: `folder_id` takes several folders.
    pub async fn groups(&self, folders: &[i64]) -> Result<Listed<Source>, CongressusError> {
        let filter: Vec<(&str, String)> = folders.iter().map(|id| ("folder_id", id.to_string())).collect();
        let listed: Listed<WireSource> = self.all("/groups", &filter).await?;

        Ok(sources(listed))
    }

    /// Returns the memberships of `groups`.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/groups/memberships`: `group_id` takes several ids.
    pub async fn group_memberships(&self, groups: &[i64]) -> Result<Listed<Membership>, CongressusError> {
        let filter: Vec<(&str, String)> = groups.iter().map(|id| ("group_id", id.to_string())).collect();

        self.all("/groups/memberships", &filter).await
    }
}

fn sources(listed: Listed<WireSource>) -> Listed<Source> {
    Listed {
        items: listed.items.into_iter().map(Source::from).collect(),
        more: listed.more,
    }
}
