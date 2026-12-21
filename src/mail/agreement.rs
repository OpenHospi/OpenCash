// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that sends the verwerkersovereenkomst a bestuurslid accepted.

use laravel::mail::{Attachment, Mailable};
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::models::{
    AgreementAcceptance, BoardRole, LegalText, Locale, MailKind, User, UserId, Vereniging, VerenigingId,
};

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
    /// `vereniging`, in `locale`, with each text attached as a PDF.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read, a text names no version or its
    /// PDF cannot be written.
    pub fn new(locale: Locale, name: &str, vereniging: &str, function: BoardRole) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "agreement_confirmed")?;
        let why = crate::mail::why(&t, "agreement_confirmed")?.replace(":vereniging", vereniging);
        let attach = |document: LegalText, version: &str| -> laravel::Result<Attachment> {
            Ok(
                Attachment::from_bytes(document.pdf(version)?, document.file_name(version))
                    .content_type("application/pdf"),
            )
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
            agreement_text: attach(LegalText::Verwerkersovereenkomst, &agreement)?,
            terms_text: attach(LegalText::Gebruiksvoorwaarden, &terms)?,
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
