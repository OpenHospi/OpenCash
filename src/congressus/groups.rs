// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The groups, group folders and group memberships of a Congressus administration, whose mapped
//! ones propose roles (`docs/ARCHITECTURE.md` 4.4, "Rollen uit Congressus-groepen").

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{Congressus, CongressusError, Listed};

/// A group or a group folder to map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub id: i64,
    pub name: String,
}

/// A membership of a group, with the dates and the function Congressus keeps.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Membership {
    pub id: i64,
    pub member_id: i64,
    #[serde(default)]
    pub start: Option<Date>,
    #[serde(default)]
    pub end: Option<Date>,
    #[serde(default)]
    pub function: Option<String>,
}

impl Membership {
    /// Returns whether the membership runs on `day`: started, and not ended before it.
    #[must_use]
    pub fn runs_on(&self, day: Date) -> bool {
        self.start.is_none_or(|start| start <= day) && self.end.is_none_or(|end| end >= day)
    }

    /// Returns whether the membership's function is `function`, ignoring case and outer spaces.
    #[must_use]
    pub fn has_function(&self, function: &str) -> bool {
        self.function
            .as_deref()
            .is_some_and(|own| own.trim().to_lowercase() == function.trim().to_lowercase())
    }
}

// NOTE: Congressus API v30 OpenAPI, schemas `Group` and `GroupFolder`: a name may be null, and a
// folder's `breadcrumbs` is its full path.
#[derive(Deserialize)]
struct WireSource {
    id: i64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    breadcrumbs: Option<String>,
}

impl From<WireSource> for Source {
    fn from(wire: WireSource) -> Self {
        let name = [wire.breadcrumbs, wire.name]
            .into_iter()
            .flatten()
            .map(|name| name.trim().to_owned())
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| wire.id.to_string());

        Self { id: wire.id, name }
    }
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

    /// Returns the groups, or only those in `folder`, the groups of every year it holds.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/groups`: `folder_id` filters by folder.
    pub async fn groups(&self, folder: Option<i64>) -> Result<Listed<Source>, CongressusError> {
        let filter: Vec<(&str, String)> = folder.map(|id| ("folder_id", id.to_string())).into_iter().collect();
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
