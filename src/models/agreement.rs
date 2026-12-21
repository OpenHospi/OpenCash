// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The verwerkersovereenkomst and the gebruiksvoorwaarden, which one bestuurslid accepts for the
//! vereniging in the signup (docs/ARCHITECTURE.md 4.13).

use aws_lc_rs::digest::{SHA256, digest};
use laravel::errors::Status;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{AuditAction, AuditRecord, BoardRole, User, UserId, VerenigingId};

/// The line that marks a text a concept nobody can accept yet.
const CONCEPT: &str = "**Concept, nog niet vastgesteld.**";

/// A text the vereniging accepts; the Dutch text binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LegalText {
    Verwerkersovereenkomst,
    Gebruiksvoorwaarden,
}

impl LegalText {
    /// Both texts, in the order the signup names them.
    pub const ALL: [Self; 2] = [Self::Verwerkersovereenkomst, Self::Gebruiksvoorwaarden];

    /// Returns the text as it is published under `/juridisch`.
    pub fn text(self) -> &'static str {
        match self {
            Self::Verwerkersovereenkomst => include_str!("../../docs/legal/verwerkersovereenkomst.md"),
            Self::Gebruiksvoorwaarden => include_str!("../../docs/legal/gebruiksvoorwaarden.md"),
        }
    }

    /// Returns the SHA-256 of the text, which each acceptance keeps.
    pub fn sha256(self) -> Vec<u8> {
        digest(&SHA256, self.text().as_bytes()).as_ref().to_vec()
    }

    /// Returns the version of the text.
    ///
    /// # Errors
    ///
    /// Returns [`AgreementError::Unversioned`] when the text names no version.
    pub fn version(self) -> Result<Version, AgreementError> {
        version_of(self.text()).ok_or(AgreementError::Unversioned(self))
    }

    /// Returns the text as a PDF in OpenCash's house style, its footer naming `version`.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a font of the house style does not parse.
    pub fn pdf(self, version: &str) -> laravel::Result<Vec<u8>> {
        crate::legal_pdf::render(self.text(), version)
    }

    pub(crate) fn file_name(self, version: &str) -> String {
        let name = match self {
            Self::Verwerkersovereenkomst => "verwerkersovereenkomst",
            Self::Gebruiksvoorwaarden => "gebruiksvoorwaarden",
        };
        format!("{name}-{version}.pdf")
    }
}

/// The version of a text, as its version line names it.
#[derive(Debug, PartialEq, Eq)]
pub struct Version {
    /// The number, or the day as `2026-12-18` for a text without one.
    pub label: String,
    /// The day of the version.
    pub day: Date,
}

/// Reads the version from the first line `Versie [<number>] van <day> <month> <year>` of `text`.
pub fn version_of(text: &str) -> Option<Version> {
    const MONTHS: [&str; 12] = [
        "januari",
        "februari",
        "maart",
        "april",
        "mei",
        "juni",
        "juli",
        "augustus",
        "september",
        "oktober",
        "november",
        "december",
    ];
    let (_, rest) = text.split_once("Versie ")?;
    let mut words = rest.split_whitespace();
    let mut word = words.next()?;
    let number = (word != "van").then_some(word);
    if number.is_some() {
        word = words.next()?;
    }
    if word != "van" {
        return None;
    }
    let day_of_month = words.next()?.parse::<i8>().ok()?;
    let month_name = words.next()?;
    let month = MONTHS.iter().position(|name| *name == month_name)?;
    let year = words.next()?.trim_end_matches('.').parse::<i16>().ok()?;
    let day = Date::new(year, i8::try_from(month + 1).ok()?, day_of_month).ok()?;

    Some(Version {
        label: number.map_or_else(|| day.to_string(), str::to_owned),
        day,
    })
}

/// Tells whether the signup asks to accept the texts: whenever the verwerkersovereenkomst is
/// adopted.
pub fn required() -> bool {
    !is_concept(LegalText::Verwerkersovereenkomst.text())
}

/// Tells whether `text` carries the concept line, which nobody can accept.
pub fn is_concept(text: &str) -> bool {
    text.contains(CONCEPT)
}

/// Why an acceptance fails.
#[derive(Debug, thiserror::Error, Status)]
pub enum AgreementError {
    /// The text names no version, so nobody can accept it.
    #[error("the {0:?} names no version")]
    #[status(500)]
    Unversioned(LegalText),
}

/// One acceptance of one version of a text, by the bestuurslid who signed the vereniging up.
#[model]
pub struct AgreementAcceptance {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub document: LegalText,
    pub version: String,
    pub sha256: Vec<u8>,
    /// The place in the bestuur the bestuurslid declared.
    pub function: BoardRole,
    #[default]
    pub accepted_at: Timestamp,
}

impl AgreementAcceptance {
    /// Records that `user`, as `function` and authorised to represent the vereniging, accepts the
    /// current version of each text, in the current vereniging, with an audit record for each.
    ///
    /// # Errors
    ///
    /// Returns [`AgreementError::Unversioned`] for a text without a version, and the database's
    /// error.
    // NOTE: AVG art. 28 lid 9 (in writing, electronically included) and BW 2:45 and 3:61 lid 2: one
    // bestuurslid who declares the authority binds the vereniging (#759, decision 2).
    pub async fn record(user: &User, function: BoardRole) -> laravel::Result<()> {
        for document in LegalText::ALL {
            let acceptance = create!(Self {
                user_id: user.id,
                document,
                version: document.version()?.label,
                sha256: document.sha256(),
                function,
            })
            .await?;
            AuditRecord::write(Some(user.id), AuditAction::AgreementAccepted, acceptance.id, None).await?;
        }

        Ok(())
    }
}
