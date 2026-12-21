// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Json};
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{
    Admission, AuditAction, AuditRecord, BankLine, CongressusKey, CongressusMemberSync, Invitation, InvitationId,
    Notice, Passkey, PasskeyChange, SignInDomain, User, UserId, VerenigingId,
};
use crate::oidc::{Discovery, IdToken, SigningAlg, UserInfo};
use opencash_bank::Iban;

/// The issuer address of every Microsoft Entra ID tenant, followed by its tenant.
pub const MICROSOFT: &str = "https://login.microsoftonline.com/";
/// Google's issuer, for every Google Workspace.
pub const GOOGLE: &str = "https://accounts.google.com";

/// What kind of issuer a vereniging signs in with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IssuerKind {
    /// The vereniging's own Congressus website, where every account is a member.
    Congressus,
    /// Any other OpenID Connect issuer, such as Google Workspace or Microsoft Entra ID.
    Generic,
}

/// The OpenID Connect issuer a vereniging signs in with, as its discovery document gave it.
#[model]
pub struct Issuer {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub kind: IssuerKind,
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: String,
    pub jwks_uri: String,
    pub algorithms: Json<Vec<SigningAlg>>,
    #[default]
    pub sends_iss: bool,
    pub client_id: String,
    /// Encrypted under the vereniging's key as record `issuers/<id>/client_secret`; never shown.
    pub client_secret: Vec<u8>,
    #[default]
    pub prefill_iban: bool,
    /// The issuer lists `offline_access` in its discovery document.
    pub offline_access: bool,
    /// Whether the last sign-in through the issuer gave a refresh token; none before the first.
    #[default]
    pub refresh_tokens: Option<bool>,
    /// The first sign-in or link through the issuer since it was connected; until then it is not
    /// listed and no domain routes to it.
    #[default]
    pub confirmed_at: Option<Timestamp>,
    /// Whether the last sign-in through the issuer vouched for the address; none before the first.
    #[default]
    pub vouches_email: Option<bool>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Why a sign-in through the issuer made no session. The callback answers each with a message.
#[derive(Debug, thiserror::Error, Status)]
pub enum IssuerError {
    #[error("the issuer's account has no invitation")]
    #[status(403)]
    NotInvited,
    #[error("the issuer's account or the invited user is linked to another account")]
    #[status(403)]
    OtherAccount,
    #[error("the user's access as a member ended")]
    #[status(403)]
    NoAccess,
    #[error("a new connection needs its client secret")]
    #[status(422)]
    SecretMissing,
}

/// The open invitation a sign-in through the issuer accepts, as its link named it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Invited {
    pub user: UserId,
    pub invitation: InvitationId,
}

/// How a penningmeester connects an issuer: what the discovery gave and what they typed.
pub struct Connection<'a> {
    pub kind: IssuerKind,
    pub discovery: Discovery,
    pub client_id: &'a str,
    /// `None` keeps the stored secret.
    pub client_secret: Option<&'a str>,
}

impl Issuer {
    /// Returns the issuer of the current vereniging, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Stores the issuer of the actor's vereniging, or replaces it, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns [`IssuerError::SecretMissing`] for a first connection without a secret, a
    /// [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the database's error.
    pub async fn connect(actor: &User, connection: Connection<'_>) -> laravel::Result<Self> {
        let vereniging = actor.vereniging_id;
        let Connection {
            kind,
            discovery,
            client_id,
            client_secret,
        } = connection;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        let issuer = match existing {
            Some(mut existing) => {
                let client_secret = match client_secret {
                    Some(secret) => seal(vereniging, existing.id, secret).await?,
                    None => existing.client_secret.clone(),
                };
                update!(existing {
                    kind,
                    issuer: discovery.issuer,
                    authorization_endpoint: discovery.authorization_endpoint,
                    token_endpoint: discovery.token_endpoint,
                    userinfo_endpoint: discovery.userinfo_endpoint,
                    jwks_uri: discovery.jwks_uri,
                    algorithms: discovery.algorithms,
                    sends_iss: discovery.sends_iss,
                    offline_access: discovery.offline_access,
                    refresh_tokens: None,
                    confirmed_at: None,
                    vouches_email: None,
                    client_id,
                    client_secret,
                })
                .await?;
                existing
            }
            None => {
                let secret = client_secret.ok_or(IssuerError::SecretMissing)?;
                // The id comes first, because it is bound into the ciphertext.
                let id = db::query!("SELECT nextval('issuers_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                create!(Issuer {
                    id,
                    vereniging_id: vereniging,
                    kind,
                    issuer: discovery.issuer,
                    authorization_endpoint: discovery.authorization_endpoint,
                    token_endpoint: discovery.token_endpoint,
                    userinfo_endpoint: discovery.userinfo_endpoint,
                    jwks_uri: discovery.jwks_uri,
                    algorithms: discovery.algorithms,
                    sends_iss: discovery.sends_iss,
                    offline_access: discovery.offline_access,
                    client_id,
                    client_secret: seal(vereniging, id, secret).await?,
                })
                .await?
            }
        };
        AuditRecord::write(Some(actor.id), AuditAction::IssuerConnected, issuer.id, None).await?;
        // A key saved before the issuer synced without admitting anyone; the members get in now.
        if kind == IssuerKind::Congressus && CongressusKey::of(vereniging).await?.is_some() {
            CongressusMemberSync { vereniging }
                .dispatch()
                .delay(0.seconds())
                .await?;
        }

        Ok(issuer)
    }

    /// Removes the issuer of the actor's vereniging, with an audit record; its accounts keep their
    /// passkeys.
    ///
    /// # Errors
    ///
    /// Returns a `404` without an issuer, and the database's error.
    pub async fn disconnect(actor: &User) -> laravel::Result<()> {
        let issuer = Self::of(actor.vereniging_id).await?.or_abort(404)?;
        let id = issuer.id;
        issuer.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::IssuerDisconnected, id, None).await
    }

    /// Returns the provider the issuer is, for the settings: Congressus, Microsoft Entra ID or Google
    /// by their fixed issuer hosts, otherwise a generic issuer.
    pub fn provider(&self) -> &'static str {
        match self.kind {
            IssuerKind::Congressus => "congressus",
            IssuerKind::Generic if self.issuer.starts_with(MICROSOFT) => "microsoft",
            IssuerKind::Generic if self.google() => "google",
            IssuerKind::Generic => "generic",
        }
    }

    /// Records a sign-in or link that worked through the issuer, which lists it and lets its domains
    /// route, and whether its ID token vouched for the address.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn confirm(&mut self, token: &IdToken) -> laravel::Result<()> {
        let vouches = token.email_verified || token.email_domain_verified || token.hosted_domain.is_some();
        if self.confirmed_at.is_some() && self.vouches_email == Some(vouches) {
            return Ok(());
        }
        let confirmed_at = self.confirmed_at.or_else(|| Some(laravel::now().timestamp()));
        update!(self {
            confirmed_at,
            vouches_email: Some(vouches),
        })
        .await
        .map(drop)
    }

    /// Returns the client secret.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt.
    pub async fn secret(&self) -> laravel::Result<String> {
        let record = encryption::record("issuers", self.id, "client_secret");
        encryption::decrypt_text(self.vereniging_id, &record, &self.client_secret).await
    }

    /// Whether the issuer is Google, which gives a refresh token for `access_type=offline` and not
    /// for the `offline_access` scope.
    pub fn google(&self) -> bool {
        self.kind == IssuerKind::Generic && self.issuer == GOOGLE
    }

    /// Returns the scopes a sign-in asks.
    // NOTE: ASVS 5.0 10.2.3 and AVG art. 5 lid 1 onder c: `openid email profile`, plus Congressus's
    // `bank` only while the vereniging prefills the IBAN (Congressus kennisbank 2637210), and a generic
    // issuer's `offline_access` for the refresh token that shows a revocation (OIDC Core 1.0 section 11).
    pub fn scopes(&self) -> &'static str {
        match self.kind {
            IssuerKind::Congressus if self.prefill_iban => "openid email profile bank",
            IssuerKind::Congressus => "openid email profile",
            IssuerKind::Generic if self.offline_access => "openid email profile offline_access",
            IssuerKind::Generic => "openid email profile",
        }
    }

    /// Records whether the issuer's last sign-in that asked a refresh token gave one, which the
    /// settings warn about when it did not; `google_offline` tells that the sign-in asked Google.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn saw_refresh_token(&mut self, google_offline: bool, given: bool) -> laravel::Result<()> {
        // A generic issuer without `offline_access` is never asked for one, and Google only on the
        // re-authentication of an MCP consent.
        let asked = self.kind == IssuerKind::Congressus || self.offline_access || google_offline;
        if self.refresh_tokens == Some(given) || !asked {
            return Ok(());
        }
        update!(self {
            refresh_tokens: Some(given)
        })
        .await
        .map(drop)
    }

    /// Returns the user the issuer's subject signs in as. A subject without an account signs in
    /// through an open invitation, which links the subject to the invited user and is accepted, or,
    /// at a Congressus issuer, as the user the member sync keeps for the member the subject names.
    ///
    /// # Errors
    ///
    /// Returns [`IssuerError::NotInvited`] for an unknown subject without an invitation,
    /// [`IssuerError::OtherAccount`] when the subject or the invited user is linked to another
    /// account, an [`InvitationError`](crate::models::InvitationError) for a used or voided invitation, a [`KeyError`](encryption::KeyError) when the
    /// data key cannot be unwrapped, and the database's error.
    // NOTE: ASVS 5.0 6.8.1 and OIDC Core 1.0 section 5.7: an account is keyed by issuer plus `sub`, and
    // an e-mail address links nothing. Owner decision on #995 (2026-12-19): the member list is the
    // access list, and a Congressus `sub` is the member id (verified against the demo on #995).
    pub async fn account(&self, token: &IdToken, invitation: Option<Invited>) -> laravel::Result<(User, Notice)> {
        let vereniging = self.vereniging_id;
        let subject = format!("{}\n{}", self.issuer, token.subject);
        let indexes = self.subject_indexes(&subject).await?;
        let known = User::query()
            .filter(User::vereniging_id.eq(vereniging))
            .filter(User::issuer_subject_index.is_in(&indexes))
            .first()
            .await?;
        let Some(invited) = invitation else {
            if let Some(user) = known {
                return Ok((user, Notice::Send));
            }
            let mut user = match self.member(token).await? {
                Some(user) => user,
                None => self.domain_member(token).await?.ok_or(IssuerError::NotInvited)?,
            };
            if user.issuer_subject_index.is_some() {
                return Err(IssuerError::OtherAccount.into());
            }
            self.keep_subject(&mut user, &subject, &indexes).await?;
            return Ok((user, Notice::Skip));
        };

        let open = Invitation::open(invited.user, invited.invitation).await?;
        let mut user = User::find_or_fail(invited.user).await?;
        match known {
            Some(known) if known.id == user.id => {
                open.accept().await?;
                return Ok((user, Notice::Send));
            }
            Some(_) => return Err(IssuerError::OtherAccount.into()),
            None if user.issuer_subject_index.is_some() => return Err(IssuerError::OtherAccount.into()),
            None => {}
        }
        self.keep_subject(&mut user, &subject, &indexes).await?;
        open.accept().await?;

        Ok((user, Notice::Skip))
    }

    /// Links the issuer's account in `token` to `user`, who signed in with a passkey and has no
    /// issuer account yet, and tells them and, for a penningmeester, the bestuur.
    ///
    /// # Errors
    ///
    /// Returns [`IssuerError::OtherAccount`] when `user` has an issuer account already or another
    /// account holds this one, a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the
    /// database's error.
    // NOTE: OIDC Core 1.0 section 5.7 and ASVS 5.0 6.8.1: the link is issuer plus `sub`, never the
    // e-mail address; ASVS 5.0 6.3.7: a new way to sign in is notified (decision on #480, 2026-12-18).
    pub async fn link(&self, token: &IdToken, user: &mut User) -> laravel::Result<()> {
        let subject = format!("{}\n{}", self.issuer, token.subject);
        let indexes = self.subject_indexes(&subject).await?;
        let taken = User::query()
            .filter(User::vereniging_id.eq(self.vereniging_id))
            .filter(User::issuer_subject_index.is_in(&indexes))
            .exists()
            .await?;
        if taken || user.issuer_subject_index.is_some() {
            return Err(IssuerError::OtherAccount.into());
        }
        self.keep_subject(user, &subject, &indexes).await?;
        if let (IssuerKind::Congressus, None, Ok(member)) =
            (self.kind, &user.congressus_member_index, token.subject.parse::<i64>())
        {
            user.keep_congressus_member(member).await?;
        }

        Passkey::notify(user, PasskeyChange::IssuerLinked).await
    }

    /// Returns the user the member sync keeps for the Congressus member the token's `sub` names; none
    /// at another issuer.
    async fn member(&self, token: &IdToken) -> laravel::Result<Option<User>> {
        if self.kind != IssuerKind::Congressus {
            return Ok(None);
        }
        let Ok(member) = token.subject.parse::<i64>() else {
            return Ok(None);
        };
        let index = User::index_of_congressus_member(self.vereniging_id, member).await?;

        User::query()
            .filter(User::vereniging_id.eq(self.vereniging_id) & User::congressus_member_index.eq(index))
            .first()
            .await
    }

    /// Makes a user without a role, and without a mail, for an address at a proven domain whose
    /// switch lets everyone at it sign in, when the issuer vouches for the address; none otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`IssuerError::OtherAccount`] when a user of the vereniging has the address, and the
    /// errors of [`User::register`].
    // NOTE: ASVS 5.0 6.8.1 and OIDC Core 1.0 section 5.1: the address counts only when the issuer
    // vouches for it by `email_verified`, Google's `hd` or Entra's `xms_edov` (optional claims reference).
    async fn domain_member(&self, token: &IdToken) -> laravel::Result<Option<User>> {
        let Some(email) = token.email.as_deref().map(str::to_lowercase) else {
            return Ok(None);
        };
        let Some((local, domain)) = email.rsplit_once('@') else {
            return Ok(None);
        };
        let vouched =
            token.email_verified || token.email_domain_verified || token.hosted_domain.as_deref() == Some(domain);
        if self.kind != IssuerKind::Generic || !vouched {
            return Ok(None);
        }
        let vereniging = self.vereniging_id;
        let Some(proven) = SignInDomain::query()
            .filter(SignInDomain::vereniging_id.eq(vereniging) & SignInDomain::domain.eq(domain))
            .filter(SignInDomain::members_sign_in.eq(true) & SignInDomain::verified_at.is_not_null())
            .first()
            .await?
        else {
            return Ok(None);
        };
        let index = encryption::blind_index(vereniging, "users.email", email.as_bytes()).await?;
        let taken = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
            .exists()
            .await?;
        if taken {
            return Err(IssuerError::OtherAccount.into());
        }
        let name = token
            .name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(local);
        let mut user = User::register(vereniging, name, &email).await?;
        update!(user {
            admitted_by: Admission::Domain,
            sign_in_domain_id: Some(proven.id),
        })
        .await?;
        AuditRecord::write(Some(user.id), AuditAction::MemberAdmitted, user.id.into(), None).await?;

        Ok(Some(user))
    }

    /// Keeps the issuer's `subject` on `user`, encrypted and with its blind index, with an audit
    /// record.
    async fn keep_subject(&self, user: &mut User, subject: &str, indexes: &[Vec<u8>]) -> laravel::Result<()> {
        let record = encryption::record("users", user.id, "issuer_subject");
        let sealed = encryption::encrypt(self.vereniging_id, &record, subject.as_bytes()).await?;
        update!(user {
            issuer_subject: Some(sealed),
            issuer_subject_index: indexes.first().cloned(),
        })
        .await?;

        AuditRecord::write(Some(user.id), AuditAction::IssuerAccountLinked, user.id.into(), None).await
    }

    /// Keeps the IBAN the issuer gave `user` while the vereniging prefills it, so the declaratie form
    /// offers it; an IBAN that is missing or does not parse removes the one kept before.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the database's error.
    // NOTE: Congressus kennisbank 2637210: the `bank` scope gives `IBAN` and `BIC`, no holder.
    pub async fn keep_iban(&self, user: &mut User, info: &UserInfo) -> laravel::Result<()> {
        if self.kind != IssuerKind::Congressus || !self.prefill_iban {
            return Ok(());
        }
        let iban = info.iban.as_deref().and_then(|typed| {
            let compact: String = typed.split_whitespace().collect();
            Iban::parse(&compact.to_ascii_uppercase()).ok()
        });
        let (issuer_iban, issuer_iban_index) = match iban {
            Some(iban) => {
                let record = encryption::record("users", user.id, "issuer_iban");
                let sealed = encryption::encrypt(self.vereniging_id, &record, iban.as_str().as_bytes()).await?;
                let index = BankLine::index_of_counterparty(self.vereniging_id, iban.as_str()).await?;
                (Some(sealed), Some(index))
            }
            None => (None, None),
        };

        update!(user {
            issuer_iban,
            issuer_iban_index,
        })
        .await
        .map(drop)
    }

    /// Switches the IBAN prefill of the actor's Congressus issuer on or off, with an audit record.
    /// Switching it off removes every IBAN kept from the issuer.
    ///
    /// # Errors
    ///
    /// Returns a `404` without a Congressus issuer, and the database's error.
    // NOTE: AVG art. 5 lid 1 onder c and e: OpenCash keeps the IBANs only while it uses them.
    pub async fn prefill(actor: &User, on: bool) -> laravel::Result<()> {
        let vereniging = actor.vereniging_id;
        let mut issuer = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .filter(Self::kind.eq(IssuerKind::Congressus))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        let id = issuer.id;
        update!(issuer { prefill_iban: on }).await?;
        if !on {
            db::query!(
                "UPDATE users SET issuer_iban = NULL, issuer_iban_index = NULL
                 WHERE vereniging_id = {vereniging} AND issuer_iban IS NOT NULL"
            )
            .update()
            .await?;
        }
        let action = if on {
            AuditAction::IbanPrefillOn
        } else {
            AuditAction::IbanPrefillOff
        };

        AuditRecord::write(Some(actor.id), action, id, None).await
    }

    /// Returns the blind index of `subject` under the current key, then under a retiring one.
    async fn subject_indexes(&self, subject: &str) -> laravel::Result<Vec<Vec<u8>>> {
        let vereniging = self.vereniging_id;
        let index = encryption::blind_index(vereniging, "users.issuer_subject", subject.as_bytes()).await?;
        let retiring = encryption::retiring_blind_index(vereniging, "users.issuer_subject", subject.as_bytes()).await?;

        Ok(std::iter::once(index).chain(retiring).collect())
    }

    /// Tells whether the ID token names the issuer identity `user` signs in as.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped.
    pub async fn signs_in_as(&self, token: &IdToken, user: &User) -> laravel::Result<bool> {
        let Some(index) = &user.issuer_subject_index else {
            return Ok(false);
        };
        let subject = format!("{}\n{}", self.issuer, token.subject);

        Ok(self.subject_indexes(&subject).await?.contains(index))
    }
}

async fn seal(vereniging: VerenigingId, id: i64, secret: &str) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(
        vereniging,
        &encryption::record("issuers", id, "client_secret"),
        secret.as_bytes(),
    )
    .await
}
