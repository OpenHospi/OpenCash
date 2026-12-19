// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The members of a Congressus administration, by member status or by a filter saved in
//! Congressus, to invite them into OpenCash.

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{Congressus, CongressusError, Listed, send};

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

/// A member's statuses over time, to name the status a contributie invoice charged.
// NOTE: Congressus API v30 OpenAPI, schema `Member`: `status` is the current `MembershipStatus`,
// `statuses` every one, each with its name and the days it runs from and to.
#[derive(Debug, Deserialize)]
pub struct Statuses {
    pub id: i64,
    #[serde(default)]
    status: Option<Membership>,
    #[serde(default)]
    statuses: Vec<Membership>,
}

#[derive(Debug, Deserialize)]
struct Membership {
    name: Option<String>,
    member_from: Option<Date>,
    member_to: Option<Date>,
}

impl Statuses {
    /// Returns the name of the status the member had on `day`, or the current one when no status
    /// covers the day.
    #[must_use]
    pub fn on(&self, day: Date) -> Option<&str> {
        self.statuses
            .iter()
            .find(|status| {
                status.member_from.is_none_or(|from| from <= day) && status.member_to.is_none_or(|to| day <= to)
            })
            .or(self.status.as_ref())
            .and_then(|status| status.name.as_deref())
    }
}

// NOTE: Congressus API v30 OpenAPI, schema `Member`: the name comes in parts, each of which may be
// null, and so may the e-mail address.
#[derive(Deserialize)]
struct WireMember {
    id: i64,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    nobility_title: Option<String>,
    #[serde(default)]
    primary_last_name_prefix: Option<String>,
    #[serde(default)]
    primary_last_name_main: Option<String>,
    #[serde(default)]
    additional_nobility_title: Option<String>,
    #[serde(default)]
    additional_last_name_prefix: Option<String>,
    #[serde(default)]
    additional_last_name_main: Option<String>,
    #[serde(default)]
    email: Option<String>,
}

impl From<WireMember> for Member {
    fn from(wire: WireMember) -> Self {
        // NOTE: Congressus API v30 OpenAPI, schema `Member`: the read-only `last_name` joins the
        // primary and the additional last name; the secondary one is a name of its own. Each
        // nobility title stands before the last name it belongs to.
        let parts = [
            wire.first_name.as_deref(),
            wire.nobility_title.as_deref(),
            wire.primary_last_name_prefix.as_deref(),
            wire.primary_last_name_main.as_deref(),
            wire.additional_nobility_title.as_deref(),
            wire.additional_last_name_prefix.as_deref(),
            wire.additional_last_name_main.as_deref(),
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

    /// Returns every member with their statuses over time.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/members`.
    pub async fn member_statuses_over_time(&self) -> Result<Listed<Statuses>, CongressusError> {
        self.all("/members", &[]).await
    }

    /// Returns one member.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no member.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/members/{obj_id}`.
    pub async fn member(&self, id: i64) -> Result<Member, CongressusError> {
        let response = send(self.api().get(format!("/members/{id}"))).await?;
        let wire: WireMember = serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)?;

        Ok(Member::from(wire))
    }
}
