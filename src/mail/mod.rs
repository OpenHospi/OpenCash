// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The e-mails OpenCash sends with the jobs that send them, their strings, and the `smtp` mail
//! transport, which sends through an SMTP relay that knows the server by its IPv4 address (Google Workspace's `smtp-relay.gmail.com`).

mod agreement;
mod boekjaar;
mod decision;
mod declaratie;
mod dormancy;
mod email_change;
mod invitation;
mod known_device;
mod kvk_extract;
mod leaving;
mod mcp;
mod notice;
mod passkey;
mod ponto_consent;
mod retention;
mod second_factor;
mod signup;
mod takeover;
mod vereniging_details;

pub use agreement::{AgreementMail, AgreementMailing};
pub use boekjaar::{Reopened, ReopenedMail, ReopenedNotice};
pub use decision::{DecisionMail, DecisionMailing, TeamAnswerMail, TeamAnswerNotice};
pub use declaratie::{DeclaratieMail, DeclaratieNotice};
pub use dormancy::{DormancyMail, DormancyMailing};
pub use email_change::{EmailConfirmation, EmailConfirmationMail};
pub use invitation::{InvitationMail, SendInvitation};
pub use known_device::{UnknownDeviceMail, UnknownDeviceNotice};
pub use kvk_extract::{TeamKvkExtractMail, TeamKvkExtractNotice};
pub use leaving::{DeletionConfirmedMail, LeavingMail, LeavingNotice, LeavingWithdrawnMail, LeavingWithdrawnNotice};
pub use mcp::{McpSwitchNotice, McpSwitchedMail};
pub use notice::{NoticeMail, NoticeMailingJob};
pub use passkey::{HardwareKeyMail, HardwareKeyNotice, PasskeyChangedMail, PasskeyNotice, RecoveryCodeMail};
pub use ponto_consent::{PontoConsentMail, PontoConsentNotice};
pub use retention::{KeptMail, KeptMailing, RetentionMail, RetentionMailing, Year};
pub use second_factor::{FailedSecondFactorMail, FailedSecondFactorNotice};
pub use signup::{SignupCodeMail, TeamSignupMail, TeamSignupNotice};
pub use takeover::{
    TakeoverMailing, TakeoverObjectedMail, TakeoverRequestedMail, TeamTakeoverMail, TeamTakeoverNotice,
};
pub use vereniging_details::{VerenigingDetailsMail, VerenigingDetailsNotice};

use std::net::Ipv4Addr;
use std::time::Duration;

use laravel::config::Env;
use laravel::mail::{Email, SentMessage, Transport};
use lettre::Address;
use lettre::address::{AddressError, Envelope};
use lettre::transport::smtp::client::{AsyncSmtpConnection, Certificate, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use serde::Deserialize;
use serde_json::Value;

use crate::models::Locale;

/// Returns the e-mail strings of `locale` (`lang/<locale>/mail.json`) with the subject of `mail`.
///
/// The mail views have no translation helper, so each mailable passes the strings as `t`, and
/// the subject and the footer's [`why`] as text of their own.
///
/// # Errors
///
/// Returns an error when the file is no valid JSON or `mail` has no subject.
pub fn strings(locale: Locale, mail: &str) -> laravel::Result<(Value, String)> {
    let t: Value = serde_json::from_str(match locale {
        Locale::Nl => include_str!("../../lang/nl/mail.json"),
        Locale::En => include_str!("../../lang/en/mail.json"),
    })?;
    let subject = String::deserialize(&t[mail]["subject"])?;
    Ok((t, subject))
}

/// Returns the footer line of `mail` that says why the recipient gets it.
///
/// # Errors
///
/// Returns an error when `mail` has no such line in `t`.
pub fn why(t: &Value, mail: &str) -> laravel::Result<String> {
    Ok(String::deserialize(&t[mail]["why"])?)
}

/// How long one delivery may take, from the connection to the relay's reply to the message.
const TIMEOUT: Duration = Duration::from_secs(60);

/// The relay of the `smtp` mailer, from `MAIL_HOST`, `MAIL_PORT`, `MAIL_REPLY_TO_ADDRESS` and
/// `MAIL_CA_FILE`.
#[derive(Debug, Clone)]
pub struct SmtpRelay {
    pub host: String,
    pub port: u16,
    /// The address of every message's `Reply-To` header, unless the message names its own.
    pub reply_to: String,
    /// A PEM file of one more CA the relay's certificate may chain to, for a local relay such as
    /// Mailpit; never set in production.
    pub ca_file: Option<String>,
}

impl SmtpRelay {
    /// Reads the relay; a missing variable stops the application at startup.
    pub fn from_env(env: &Env) -> Self {
        Self {
            host: env.require("MAIL_HOST"),
            port: env.require("MAIL_PORT"),
            reply_to: env.require("MAIL_REPLY_TO_ADDRESS"),
            ca_file: env.get::<String>("MAIL_CA_FILE").filter(|path| !path.is_empty()),
        }
    }

    /// Returns the TLS parameters that check the relay's certificate against the public roots and
    /// the CA of `MAIL_CA_FILE`, if set.
    ///
    /// # Errors
    ///
    /// Returns an error when the CA file cannot be read or holds no certificate.
    pub fn tls(&self) -> laravel::Result<TlsParameters> {
        let builder = TlsParameters::builder(self.host.clone());
        let builder = match &self.ca_file {
            Some(path) => builder.add_root_certificate(Certificate::from_pem(&std::fs::read(path)?)?),
            None => builder,
        };
        Ok(builder.build_rustls()?)
    }
}

/// Sends each email over its own connection, which must upgrade with STARTTLS before any mail
/// command.
pub struct SmtpTransport {
    pub host: String,
    pub port: u16,
    pub reply_to: Address,
    pub tls: TlsParameters,
    pub timeout: Duration,
}

impl SmtpTransport {
    /// Builds the transport for `relay`, checking the server's certificate with `tls`.
    ///
    /// # Errors
    ///
    /// Returns [`SmtpError::Address`] when the reply-to address is invalid.
    pub fn new(relay: &SmtpRelay, tls: TlsParameters) -> Result<Self, SmtpError> {
        Ok(Self {
            host: relay.host.clone(),
            port: relay.port,
            reply_to: relay.reply_to.parse()?,
            tls,
            timeout: TIMEOUT,
        })
    }

    async fn deliver(&self, envelope: &Envelope, hello: &ClientId, message: &[u8]) -> Result<(), SmtpError> {
        // NOTE: the relay's allowlist holds this server's IPv4 address (owner, #109), so binding to
        // 0.0.0.0 makes lettre connect to the A records only.
        let mut connection = AsyncSmtpConnection::connect_tokio1(
            (self.host.as_str(), self.port),
            None,
            hello,
            None,
            Some(Ipv4Addr::UNSPECIFIED.into()),
        )
        .await?;
        // NOTE: RFC 3207 §4: a server without STARTTLS fails here, before any mail command.
        connection.starttls(self.tls.clone(), hello).await?;
        connection.send(envelope, message).await?;
        // NOTE: RFC 5321 §4.1.1.4: the relay took the message with its reply to the end of DATA, so a
        // failed QUIT must not fail the send and have it sent twice.
        let _ = connection.quit().await;

        Ok(())
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut message = email.to_mime().await?;
        if email.reply_to().is_empty() {
            message.splice(0..0, format!("Reply-To: {}\r\n", self.reply_to).into_bytes());
        }
        let from: Address = email.from().email().parse().map_err(SmtpError::from)?;
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(|address| address.email().parse())
            .collect::<Result<Vec<Address>, _>>()
            .map_err(SmtpError::from)?;
        // NOTE: Google asks for the sender's own domain in EHLO, not a generic name such as localhost
        // ("Route outgoing SMTP relay messages through Google", Workspace Admin Help).
        let hello = ClientId::Domain(from.domain().to_owned());
        let envelope = Envelope::new(Some(from), recipients).map_err(SmtpError::from)?;

        tokio::time::timeout(self.timeout, self.deliver(&envelope, &hello, &message))
            .await
            .map_err(|_| SmtpError::TimedOut(self.timeout))??;

        Ok(SentMessage::default())
    }
}

/// Why the relay did not take an email. The relay's reply text can quote an address, so only its
/// code is shown; the full error stays the source.
#[derive(Debug, thiserror::Error)]
pub enum SmtpError {
    #[error("an address of the email is invalid")]
    Address(#[from] AddressError),
    #[error("the email has no recipient")]
    Envelope(#[from] lettre::error::Error),
    #[error("the SMTP relay did not finish within {0:?}")]
    TimedOut(Duration),
    #[error("{}", describe(.0))]
    Smtp(#[from] lettre::transport::smtp::Error),
}

fn describe(error: &lettre::transport::smtp::Error) -> String {
    match error.status() {
        Some(code) => format!("the SMTP relay replied {code}"),
        None => format!("the SMTP relay failed: {error}"),
    }
}
