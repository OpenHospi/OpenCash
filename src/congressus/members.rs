// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The members of a Congressus administration and their statuses, which the member sync reads.

use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{Congressus, CongressusError, Listed};

/// A member status of the administration.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Status {
    pub id: i64,
    pub name: String,
    /// Members with this status cannot sign in on the vereniging's website.
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub deceased: bool,
}

/// One membership of a member: a status from a day, and to a day once it ended.
// NOTE: Congressus API v30 OpenAPI, schema `MembershipStatus`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembershipStatus {
    pub status_id: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub member_from: Option<Date>,
    #[serde(default)]
    pub member_to: Option<Date>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub deceased: bool,
}

/// A member's current status and every status it held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Membership {
    pub status: Option<MembershipStatus>,
    pub history: Vec<MembershipStatus>,
}

impl Membership {
    /// Returns the name of the status that held on `day`, else the current one's.
    #[must_use]
    pub fn status_on(&self, day: Date) -> Option<&str> {
        self.history
            .iter()
            .find(|status| {
                status.member_from.is_some_and(|from| from <= day) && status.member_to.is_none_or(|to| day <= to)
            })
            .or(self.status.as_ref())
            .and_then(|status| status.name.as_deref())
    }
}

/// A member as OpenCash keeps it: the name, the member number, the e-mail address, the IBAN and
/// the membership.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    pub id: i64,
    pub name: String,
    /// The association's own member number ("Lid Id" in Congressus Manager), which it may change.
    pub username: Option<String>,
    pub email: Option<String>,
    pub iban: Option<String>,
    pub membership: Membership,
}

#[derive(Deserialize)]
struct WireBankAccount {
    #[serde(default)]
    iban: Option<String>,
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
    #[serde(default)]
    bank_account: Option<WireBankAccount>,
    #[serde(default)]
    status: Option<MembershipStatus>,
    #[serde(default)]
    statuses: Vec<MembershipStatus>,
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
        let filled = |value: Option<String>| {
            value
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let username = filled(wire.username);
        let name = if name.is_empty() {
            username.clone().unwrap_or_else(|| wire.id.to_string())
        } else {
            name
        };

        Self {
            id: wire.id,
            name,
            username,
            email: filled(wire.email),
            iban: filled(wire.bank_account.and_then(|account| account.iban)),
            membership: Membership {
                status: wire.status,
                history: wire.statuses,
            },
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
    // unless asked for; `archived` and `deceased` flag the statuses of former members.
    pub async fn member_statuses(&self) -> Result<Listed<Status>, CongressusError> {
        self.all("/member-statuses", &[]).await
    }

    /// Returns the members with one of `statuses`.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no list.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/members`: `status_id` is an exploded array.
    pub async fn members(&self, statuses: &[i64]) -> Result<Listed<Member>, CongressusError> {
        let filter: Vec<(&str, String)> = statuses.iter().map(|id| ("status_id", id.to_string())).collect();
        let listed: Listed<WireMember> = self.all("/members", &filter).await?;

        Ok(Listed {
            items: listed.items.into_iter().map(Member::from).collect(),
            more: listed.more,
        })
    }

    /// Returns one member.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses, does not answer or sends no member.
    // NOTE: Congressus API v30 OpenAPI, `GET /v30/members/{obj_id}`.
    pub async fn member(&self, id: i64) -> Result<Member, CongressusError> {
        let response = self.send(self.api().get(format!("/members/{id}"))).await?;
        let wire: WireMember = serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)?;

        Ok(Member::from(wire))
    }
}
