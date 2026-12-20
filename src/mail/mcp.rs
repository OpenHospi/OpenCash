// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mail that tells the bestuur the MCP-koppeling was switched on or off.

use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{Locale, MailKind, RoleKind, User, UserId, Vereniging, VerenigingId};

/// The job that mails the bestuur and the role address, each in their own language, who switched
/// the MCP-koppeling and which way. It waits on the queue with ids only.
// NOTE: owner decisions 3 and 8 on #1135 (docs/ARCHITECTURE.md 4.15): a mail on every change of the
// switch, none on a new connection.
#[derive(Debug, Queueable)]
pub struct McpSwitchNotice {
    pub vereniging: VerenigingId,
    pub actor: UserId,
    pub on: bool,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "mcp.switch_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl McpSwitchNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (named, actor, recipients) = vereniging
            .scope(async || {
                let found = Vereniging::find_or_fail(vereniging).await?;
                let actor = User::query()
                    .filter(User::vereniging_id.eq(vereniging) & User::id.eq(self.actor))
                    .first_or_fail()
                    .await?
                    .person()
                    .await?
                    .name;
                let recipients = found.notice_recipients(&RoleKind::BESTUUR).await?;
                Ok((found.name, actor, recipients))
            })
            .await?;
        for recipient in recipients {
            if let Some(mail) = MailKind::McpSwitched(vereniging).to(recipient.address).await? {
                mail.send(McpSwitchedMail::new(recipient.locale, &named, &actor, self.on)?)
                    .await?;
            }
        }

        Ok(())
    }
}

/// The e-mail that says who switched the MCP-koppeling on or off, with a link to its page.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.mcp-switched")]
pub struct McpSwitchedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    key: &'static str,
    vereniging: String,
    actor: String,
    link: String,
}

impl McpSwitchedMail {
    /// Writes the notice that `actor` switched the MCP-koppeling of `vereniging` on or off, in
    /// `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, vereniging: &str, actor: &str, on: bool) -> laravel::Result<Self> {
        let key = if on { "mcp_on" } else { "mcp_off" };
        let (t, subject) = crate::mail::strings(locale, key)?;
        let why = crate::mail::why(&t, key)?.replace(":vereniging", vereniging);
        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            t,
            why,
            locale,
            key,
            vereniging: vereniging.to_owned(),
            actor: actor.to_owned(),
            link: route!(integrations::show, Integration::Mcp.slug())?,
        })
    }
}
