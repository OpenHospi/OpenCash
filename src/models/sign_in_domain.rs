// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::future::Future;
use std::pin::Pin;

use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::RData;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{AuditAction, AuditRecord, Issuer, IssuerKind, User, VerenigingId};

/// A mail domain a vereniging routes to its issuer once a DNS TXT record proves it controls it.
#[model]
pub struct SignInDomain {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub domain: String,
    /// The value the TXT record at [`SignInDomain::record_name`] must hold.
    pub token: String,
    pub verified_at: Option<Timestamp>,
    #[default]
    pub created_at: Timestamp,
    /// "Iedereen met een @domein-account mag declaraties indienen": the issuer's vouched accounts at
    /// the domain sign in without an invitation.
    #[default]
    pub members_sign_in: bool,
}

/// Why a domain cannot route.
#[derive(Debug, thiserror::Error, Status)]
pub enum DomainError {
    #[error("the domain is no host name")]
    #[status(422)]
    Malformed,
    #[error("a public mail domain never routes to one vereniging")]
    #[status(422)]
    Public,
    #[error("the TXT record was not found")]
    #[status(422)]
    NotProven,
    #[error("another vereniging routes this domain")]
    #[status(422)]
    Taken,
    #[error("only a generic issuer takes domains")]
    #[status(422)]
    NoIssuer,
}

/// Mail domains anyone can get an address at; none of them ever routes.
// NOTE: ASVS 5.0 6.8.1 and ARCHITECTURE 4.4: no specification lists them; these are the providers
// students mail from, kept as a second lock behind the DNS proof that their owners would never give.
const PUBLIC: [&str; 17] = [
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "hotmail.nl",
    "live.com",
    "live.nl",
    "msn.com",
    "icloud.com",
    "me.com",
    "yahoo.com",
    "proton.me",
    "protonmail.com",
    "ziggo.nl",
    "kpnmail.nl",
    "gmx.com",
    "aol.com",
];

/// Reads the TXT records of a name.
pub trait Dns: Send + Sync {
    /// Returns the text of each TXT record at `name`; none when the name has none.
    fn txt<'a>(&'a self, name: &'a str) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<String>>> + Send + 'a>>;
}

/// The system's DNS resolver.
pub struct SystemDns(TokioResolver);

impl SystemDns {
    /// Builds the resolver from the system's configuration.
    ///
    /// # Errors
    ///
    /// Returns the resolver's error when the system configuration cannot be read.
    pub fn new() -> laravel::Result<Self> {
        Ok(Self(TokioResolver::builder_tokio()?.build()?))
    }
}

impl Dns for SystemDns {
    fn txt<'a>(&'a self, name: &'a str) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<String>>> + Send + 'a>> {
        Box::pin(async move {
            match self.0.txt_lookup(name).await {
                Ok(lookup) => Ok(lookup
                    .answers()
                    .iter()
                    .filter_map(|record| match &record.data {
                        RData::TXT(txt) => {
                            Some(txt.txt_data.iter().map(|part| String::from_utf8_lossy(part)).collect())
                        }
                        _ => None,
                    })
                    .collect()),
                Err(error) if error.is_no_records_found() || error.is_nx_domain() => Ok(Vec::new()),
                Err(error) => {
                    tracing::info!(error = %error, "a TXT lookup failed");
                    Err(DomainError::NotProven.into())
                }
            }
        })
    }
}

impl SignInDomain {
    /// Returns the name whose TXT record proves the domain.
    pub fn record_name(&self) -> String {
        format!("_opencash.{}", self.domain)
    }

    /// Returns the text the TXT record must hold.
    pub fn record_value(&self) -> String {
        format!("opencash-domain-verification={}", self.token)
    }

    /// Adds a domain to the actor's vereniging, waiting for its proof; a domain already added is
    /// returned as it is.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::Public`] for a public mail domain, and the database's error.
    pub async fn add(actor: &User, domain: &str) -> laravel::Result<Self> {
        let domain = domain.trim().trim_end_matches('.').to_lowercase();
        let label = |label: &str| {
            (1..=63).contains(&label.len())
                && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        };
        if domain.len() > 253 || !domain.contains('.') || !domain.split('.').all(label) {
            return Err(DomainError::Malformed.into());
        }
        if PUBLIC.contains(&domain.as_str()) {
            return Err(DomainError::Public.into());
        }
        let vereniging = actor.vereniging_id;
        generic(vereniging).await?;
        if let Some(existing) = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::domain.eq(&domain))
            .first()
            .await?
        {
            return Ok(existing);
        }

        create!(SignInDomain {
            vereniging_id: vereniging,
            domain,
            token: laravel::str::random(32),
        })
        .await
    }

    /// Checks the TXT record of one of the actor's domains and marks it verified when it holds the
    /// token, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::NotProven`] without the record, [`DomainError::Taken`] when another
    /// vereniging proved the domain first, a `404` for a domain of another vereniging, and the
    /// database's error.
    // NOTE: ASVS 5.0 6.8.1: a domain routes only after its proof, and only for one vereniging, which
    // the partial unique index `sign_in_domains_verified_unique` enforces.
    pub async fn verify(actor: &User, id: i64, dns: &dyn Dns) -> laravel::Result<Self> {
        let mut domain = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if domain.verified_at.is_some() {
            return Ok(domain);
        }
        generic(actor.vereniging_id).await?;
        let wanted = domain.record_value();
        let proven = dns
            .txt(&domain.record_name())
            .await?
            .iter()
            .any(|text| text.trim() == wanted);
        if !proven {
            return Err(DomainError::NotProven.into());
        }
        update!(domain {
            verified_at: Some(laravel::now().timestamp()),
        })
        .await
        .map_err(|error| {
            if db::is_unique_violation(&error) {
                DomainError::Taken.into()
            } else {
                error
            }
        })?;
        AuditRecord::write(Some(actor.id), AuditAction::SignInDomainVerified, domain.id, None).await?;

        Ok(domain)
    }

    /// Removes one of the actor's domains, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a domain of another vereniging, and the database's error.
    pub async fn remove(actor: &User, id: i64) -> laravel::Result<()> {
        let domain = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        User::end_domain_sessions(actor.vereniging_id, id).await?;
        domain.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::SignInDomainRemoved, id, None).await
    }

    /// Lets everyone the issuer vouches for at one of the actor's domains sign in without an
    /// invitation, or stops it and ends the sessions of those without a role, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a domain of another vereniging, and the database's error.
    // NOTE: decision on #995 (owner, 2026-12-19): off by default; ASVS 5.0 7.4.2: switching it off
    // ends the sessions it allowed.
    pub async fn set_members(actor: &User, id: i64, on: bool) -> laravel::Result<()> {
        let mut domain = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if domain.members_sign_in == on {
            return Ok(());
        }
        update!(domain { members_sign_in: on }).await?;
        if !on {
            User::end_domain_sessions(actor.vereniging_id, id).await?;
        }

        AuditRecord::write(Some(actor.id), AuditAction::DomainAccessChanged, id, None).await
    }

    /// Tells whether a verified domain lets everyone at it sign in through the vereniging's generic
    /// issuer, which takes the place of a pasted list of invitations.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn admits(vereniging: VerenigingId) -> laravel::Result<bool> {
        if generic(vereniging).await.is_err() {
            return Ok(false);
        }
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::members_sign_in.eq(true))
            .filter(Self::verified_at.is_not_null())
            .exists()
            .await
    }

    /// Returns the vereniging whose verified domain the address is at, outside any vereniging's
    /// scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn route(email: &str) -> laravel::Result<Option<VerenigingId>> {
        let Some((_, domain)) = email.rsplit_once('@') else {
            return Ok(None);
        };
        let domain = domain.to_lowercase();
        // The policy `sign_in` shows the verified row whose domain the transaction names, and no other.
        db::transaction(async |_| {
            db::query!("SELECT set_config('opencash.sign_in_domain', {domain}, true)")
                .statement()
                .await?;
            Ok(Self::query()
                .filter(Self::domain.eq(&domain))
                .filter(Self::verified_at.is_not_null())
                .first()
                .await?
                .map(|row| row.vereniging_id))
        })
        .await
    }
}

/// Refuses a domain unless the vereniging signs in through a generic issuer: a Congressus member
/// signs in with an own account at any address (owner, 2026-12-20, #1261).
async fn generic(vereniging: VerenigingId) -> laravel::Result<()> {
    match Issuer::of(vereniging).await? {
        Some(issuer) if issuer.kind == IssuerKind::Generic => Ok(()),
        _ => Err(DomainError::NoIssuer.into()),
    }
}

/// A vereniging that "Inloggen via je vereniging" offers: approved by the OpenCash team, with an
/// issuer, named by its KvK name and plaats, with the address of its approved logo.
#[derive(Debug, Clone, PartialEq, Eq, db::FromRow, Serialize)]
pub struct ListedVereniging {
    pub id: VerenigingId,
    pub name: String,
    pub city: Option<String>,
    pub logo: Option<String>,
}

impl ListedVereniging {
    /// Returns every listed vereniging, by name, outside any vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn all() -> laravel::Result<Vec<Self>> {
        db::query!("SELECT id, name, city, approved_logo_url(id) AS logo FROM sign_in_verenigingen()")
            .select_as::<Self>()
            .await
    }

    /// Returns the vereniging when it is listed, outside any vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn find(id: VerenigingId) -> laravel::Result<Option<Self>> {
        db::query!("SELECT id, name, city, approved_logo_url(id) AS logo FROM sign_in_verenigingen() WHERE id = {id}")
            .select_one_as::<Self>()
            .await
    }
}
