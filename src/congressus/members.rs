// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The members of a Congressus administration, by member status or by a filter saved in
//! Congressus, to invite them into OpenCash.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{Congressus, CongressusError, send};

// NOTE: Congressus API v30, "Pagination": `page_size` is at most 100.
const PAGE_SIZE: u32 = 100;

/// The most pages one list reads, so a selection reaches at most 2,000 members.
const MAX_PAGES: u32 = 20;

/// Which members a list holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "by", content = "id")]
pub enum Selection {
    /// The members with this member status.
    Status(i64),
    /// The members of a filter saved in Congressus.
    Filter(i64),
}

/// A member status or a saved filter to choose from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Choice {
    pub id: i64,
    pub name: String,
}

/// A member as the invitation needs it: the name and the e-mail address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
}

/// A list Congressus gave, and whether it holds more than OpenCash read.
#[derive(Debug)]
pub struct Listed<T> {
    pub items: Vec<T>,
    pub more: bool,
}

#[derive(Deserialize)]
struct Paged<T> {
    data: Vec<T>,
    has_next: bool,
}

// NOTE: Congressus API v30 OpenAPI, schema `Member`: the name comes in parts, the e-mail address may
// be null.
#[derive(Deserialize)]
struct WireMember {
    id: i64,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    primary_last_name_prefix: Option<String>,
    #[serde(default)]
    primary_last_name_main: Option<String>,
    #[serde(default)]
    email: Option<String>,
}

impl From<WireMember> for Member {
    fn from(wire: WireMember) -> Self {
        let parts = [
            wire.first_name.as_deref(),
            wire.primary_last_name_prefix.as_deref(),
            wire.primary_last_name_main.as_deref(),
        ];
        let name = parts
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let name = if name.is_empty() {
            wire.username.unwrap_or_else(|| wire.id.to_string())
        } else {
            name
        };
        let email = wire
            .email
            .map(|email| email.trim().to_owned())
            .filter(|email| !email.is_empty());

        Self {
            id: wire.id,
            name,
            email,
        }
    }
}

impl Congressus {
    /// Returns the member statuses in use; Congressus leaves out the hidden ones.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/member-statuses`: hidden statuses are left out
    // unless asked for.
    pub async fn member_statuses(&self) -> Result<Listed<Choice>, CongressusError> {
        self.all("/member-statuses", &[]).await
    }

    /// Returns the filters saved in Congressus.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/filters`.
    pub async fn member_filters(&self) -> Result<Listed<Choice>, CongressusError> {
        self.all("/filters", &[]).await
    }

    /// Returns the members of `selection`.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/members`: `status_id` filters by member status,
    // `filter_id` lists the members a saved filter finds.
    pub async fn members(&self, selection: Selection) -> Result<Listed<Member>, CongressusError> {
        let (name, id) = match selection {
            Selection::Status(id) => ("status_id", id),
            Selection::Filter(id) => ("filter_id", id),
        };
        let listed: Listed<WireMember> = self.all("/members", &[(name, id.to_string())]).await?;

        Ok(Listed {
            items: listed.items.into_iter().map(Member::from).collect(),
            more: listed.more,
        })
    }

    async fn all<T: DeserializeOwned>(
        &self,
        path: &str,
        filter: &[(&str, String)],
    ) -> Result<Listed<T>, CongressusError> {
        let mut items = Vec::new();
        for page in 1..=MAX_PAGES {
            let mut query: Vec<(&str, String)> = filter.to_vec();
            query.push(("page", page.to_string()));
            query.push(("page_size", PAGE_SIZE.to_string()));
            let response = send(self.api().get(path).query(&query)).await?;
            let paged: Paged<T> = serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)?;
            items.extend(paged.data);
            if !paged.has_next {
                return Ok(Listed { items, more: false });
            }
        }

        Ok(Listed { items, more: true })
    }
}
