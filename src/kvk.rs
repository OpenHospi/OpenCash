// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The KvK check of a signup: whether the handelsregister knows the number as an active legal
//! entity. The answer only moves a signup up the review queue; nothing passes or fails on it alone.

use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A KvK number: eight digits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct KvkNumber(String);

/// Why a text is no KvK number.
#[derive(Debug, thiserror::Error)]
#[error("a KvK number has eight digits")]
pub struct NotAKvkNumber;

impl TryFrom<String> for KvkNumber {
    type Error = NotAKvkNumber;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_digit()) {
            Ok(Self(text))
        } else {
            Err(NotAKvkNumber)
        }
    }
}

impl From<KvkNumber> for String {
    fn from(number: KvkNumber) -> Self {
        number.0
    }
}

impl KvkNumber {
    /// Returns the eight digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the KvK source said about a number, as the review sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum KvkCheck {
    /// An active legal entity (`Rechtspersoon`) has the number.
    Passed,
    NotFound,
    /// The legal entity with the number is no longer active.
    Inactive,
    /// The number belongs to something other than a legal entity, such as a sole trader.
    OtherType,
    /// The source answered in a shape the check does not know.
    Unexpected,
    /// The source did not answer in time, or answered with an error.
    Unavailable,
    /// Another administration held the number when the signup was founded.
    InUse,
    /// The vereniging has no KvK number.
    None,
}

/// What the KvK source knows of a number: the check, and the name and place it lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KvkAnswer {
    pub check: KvkCheck,
    pub name: Option<String>,
    pub city: Option<String>,
}

impl KvkAnswer {
    fn bare(check: KvkCheck) -> Self {
        Self {
            check,
            name: None,
            city: None,
        }
    }
}

/// A source of KvK answers, so the check can move to another source (`docs/ARCHITECTURE.md` 4.3).
pub trait KvkProvider {
    /// Looks a number up. Every failure is an answer that sends the signup to the review.
    fn lookup(&self, number: &KvkNumber) -> impl Future<Output = KvkAnswer> + Send;
}

/// The free source `free.bedrijfsdata.nl`, which knows the type and the activity of a number but
/// not its legal form.
pub struct Bedrijfsdata;

/// How long the check waits for the source.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

impl KvkProvider for Bedrijfsdata {
    // NOTE: docs/ARCHITECTURE.md 4.3: the answer `{status, found, kvk[]}` is known from use only, so
    // any other shape and every outage go to the review, never through as passed.
    async fn lookup(&self, number: &KvkNumber) -> KvkAnswer {
        let response = client::get("https://free.bedrijfsdata.nl/v1.1/kvk")
            .query([("kvk", number.as_str())])
            .timeout(TIMEOUT)
            .await;
        let Ok(response) = response else {
            return KvkAnswer::bare(KvkCheck::Unavailable);
        };
        if response.server_error() || response.status() == 429 {
            return KvkAnswer::bare(KvkCheck::Unavailable);
        }
        if !response.successful() {
            return KvkAnswer::bare(KvkCheck::Unexpected);
        }
        response
            .json::<Value>()
            .map_or(KvkAnswer::bare(KvkCheck::Unexpected), |answer| judge(&answer, number))
    }
}

/// Reads an answer of `free.bedrijfsdata.nl` for `number`.
fn judge(answer: &Value, number: &KvkNumber) -> KvkAnswer {
    let found = match &answer["found"] {
        Value::Bool(found) => *found,
        Value::Number(found) => found.as_u64() != Some(0),
        _ => return KvkAnswer::bare(KvkCheck::Unexpected),
    };
    let Some(items) = answer["kvk"].as_array() else {
        return KvkAnswer::bare(if found {
            KvkCheck::Unexpected
        } else {
            KvkCheck::NotFound
        });
    };
    if !found {
        return KvkAnswer::bare(KvkCheck::NotFound);
    }
    let same = |item: &&Value| match &item["coc"] {
        Value::String(coc) => coc == number.as_str(),
        Value::Number(coc) => coc.to_string().parse::<u64>().ok() == number.as_str().parse().ok(),
        _ => false,
    };
    let Some(item) = items.iter().find(same) else {
        return KvkAnswer::bare(KvkCheck::NotFound);
    };
    let active = match &item["active"] {
        Value::Number(active) => active.as_u64() == Some(1),
        Value::Bool(active) => *active,
        _ => return KvkAnswer::bare(KvkCheck::Unexpected),
    };
    let check = match item["type"].as_str() {
        Some("Rechtspersoon") if active => KvkCheck::Passed,
        Some("Rechtspersoon") => KvkCheck::Inactive,
        Some(_) => KvkCheck::OtherType,
        None => KvkCheck::Unexpected,
    };
    let text = |field: &str| {
        item[field]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(|text| text.chars().take(200).collect())
    };

    KvkAnswer {
        check,
        name: text("name"),
        city: text("city"),
    }
}
