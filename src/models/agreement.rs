// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The verwerkersovereenkomst and the gebruiksvoorwaarden, which one bestuurslid accepts for the
//! vereniging in the signup (docs/ARCHITECTURE.md 4.13).

use aws_lc_rs::digest::{SHA256, digest};
use laravel::errors::Status;
use laravel::mail::{Attachment, Mailable};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AuditAction, AuditRecord, BoardRole, MailKind, User, UserId, Vereniging, VerenigingId};
use crate::config::agreement::ProcessingAgreement;
use crate::http::handlers::language::Locale;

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

    fn file_name(self, version: &str) -> String {
        let name = match self {
            Self::Verwerkersovereenkomst => "verwerkersovereenkomst",
            Self::Gebruiksvoorwaarden => "gebruiksvoorwaarden",
        };
        format!("{name}-{version}.md")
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

/// Tells whether the signup asks to accept the texts: once the verwerkersovereenkomst is adopted,
/// or before when the configuration turns it on.
// NOTE: verwerkersovereenkomst, opening note: nobody accepts a concept.
pub fn required() -> bool {
    !LegalText::Verwerkersovereenkomst.text().contains(CONCEPT)
        || laravel::config().section::<ProcessingAgreement>().required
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

/// The e-mail that confirms the acceptance, with both texts attached.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.agreement")]
pub struct AgreementMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    name: String,
    vereniging: String,
    function: BoardRole,
    agreement: String,
    terms: String,
    #[mail(attach)]
    agreement_text: Attachment,
    #[mail(attach)]
    terms_text: Attachment,
}

impl AgreementMail {
    /// Writes the confirmation that `name` accepted the current texts as `function` for
    /// `vereniging`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or a text names no version.
    pub fn new(locale: Locale, name: &str, vereniging: &str, function: BoardRole) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "agreement_confirmed")?;
        let why = crate::mail::why(&t, "agreement_confirmed")?.replace(":vereniging", vereniging);
        let attach = |document: LegalText, version: &str| {
            Attachment::from_bytes(document.text().as_bytes(), document.file_name(version))
                .content_type("text/markdown; charset=utf-8")
        };
        let agreement = LegalText::Verwerkersovereenkomst.version()?.label;
        let terms = LegalText::Gebruiksvoorwaarden.version()?.label;

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            name: name.to_owned(),
            vereniging: vereniging.to_owned(),
            function,
            agreement_text: attach(LegalText::Verwerkersovereenkomst, &agreement),
            terms_text: attach(LegalText::Gebruiksvoorwaarden, &terms),
            agreement,
            terms,
        })
    }
}

/// The job that sends [`AgreementMail`] to the bestuurslid who accepted and to the role address of
/// the signup, each in their own language. It waits on the queue with ids only.
#[derive(Debug, Queueable)]
pub struct AgreementMailing {
    pub vereniging: VerenigingId,
    pub user: UserId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "signup.agreement_mail", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl AgreementMailing {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (person, locale, function, named, role_address) = vereniging
            .scope(async || {
                let user = User::find_or_fail(self.user).await?;
                let function = AgreementAcceptance::query()
                    .filter(AgreementAcceptance::user_id.eq(self.user))
                    .first_or_fail()
                    .await?
                    .function;
                let found = Vereniging::find_or_fail(vereniging).await?;
                let role_address = found.decrypt_role_address().await?;

                Ok((
                    user.person().await?,
                    user.language().await?,
                    function,
                    found.name,
                    role_address,
                ))
            })
            .await?;
        // NOTE: BW 6:227c and AVG art. 28 lid 9: who accepted gets the texts, and the role address.
        if let Some(mail) = MailKind::AgreementConfirmed.to(&person).await? {
            mail.send(AgreementMail::new(locale, &person.name, &named, function)?)
                .await?;
        }
        if let Some(email) = role_address
            && let Some(mail) = MailKind::AgreementConfirmed.to(email.as_str()).await?
        {
            mail.send(AgreementMail::new(Locale::default(), &person.name, &named, function)?)
                .await?;
        }

        Ok(())
    }
}
