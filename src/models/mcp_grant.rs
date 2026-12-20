// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The grants a user gives an MCP client, their authorization code and their tokens
//! (docs/ARCHITECTURE.md 4.15). Every code and token is a random value stored only as its SHA-256.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::mcp::client::{McpClient, index};
use crate::mcp::{ACCESS_LIFETIME, CODE_LIFETIME, GRANT_LIFETIME, REFRESH_IDLE, Scopes};
use crate::models::{AuditAction, AuditRecord, User, UserId, Vereniging, VerenigingId};

super::id! {
    /// Identifies a grant.
    McpGrantId
}

/// The system gave no random bytes for a code or token.
#[derive(Debug, thiserror::Error, Status)]
#[error("no random code or token could be drawn")]
#[status(500)]
pub struct RandomError;

/// An error of the token or revocation endpoint, by its registered code.
// NOTE: draft-ietf-oauth-v2-1-13 3.2.4; RFC 8707 section 2 (`invalid_target`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OAuthError {
    #[error("invalid_request")]
    InvalidRequest,
    #[error("invalid_client")]
    InvalidClient,
    #[error("invalid_grant")]
    InvalidGrant,
    #[error("unsupported_grant_type")]
    UnsupportedGrantType,
    #[error("invalid_scope")]
    InvalidScope,
    #[error("invalid_target")]
    InvalidTarget,
}

/// What a grant gives: the vereniging and user it acts as, for one client and one resource.
#[model(table = "mcp_grants")]
pub struct McpGrant {
    pub id: McpGrantId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// The index of the Client Identifier URL, which the token endpoint compares.
    pub client_index: String,
    /// The Client Identifier URL, encrypted as record `mcp_grants/<id>/client_id`.
    pub client_id: Vec<u8>,
    /// The client's name, encrypted as record `mcp_grants/<id>/client_name`.
    pub client_name: Vec<u8>,
    /// The SHA-256 of the redirect URI the code was sent to.
    pub redirect_uri_hash: Vec<u8>,
    /// The PKCE `S256` challenge of the authorization request.
    pub code_challenge: String,
    /// The SHA-256 of the authorization code.
    pub code_hash: Vec<u8>,
    pub code_expires_at: Timestamp,
    /// When the code was presented first, whether that succeeded or not.
    #[default]
    pub code_used_at: Option<Timestamp>,
    pub scopes: String,
    pub resource: String,
    #[default]
    pub created_at: Timestamp,
    /// When the code was redeemed for the first tokens.
    #[default]
    pub connected_at: Option<Timestamp>,
    /// When the grant ends whatever its use: 90 days after `connected_at`.
    #[default]
    pub ends_at: Option<Timestamp>,
    #[default]
    pub revoked_at: Option<Timestamp>,
}

/// Which token a row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Access,
    Refresh,
}

/// An access or refresh token of a grant.
#[model(table = "mcp_tokens")]
pub struct McpToken {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub grant_id: McpGrantId,
    pub kind: TokenKind,
    pub token_hash: Vec<u8>,
    pub scopes: String,
    #[default]
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    /// When a refresh token was exchanged; a second exchange is a replay.
    #[default]
    pub used_at: Option<Timestamp>,
    #[default]
    pub revoked_at: Option<Timestamp>,
}

/// The tokens the token endpoint hands out.
pub struct Issued {
    pub access_token: String,
    pub refresh_token: String,
    pub scopes: Scopes,
}

/// A token request of the `authorization_code` grant.
pub struct Redemption<'a> {
    pub code: &'a str,
    pub client_id: &'a str,
    pub code_verifier: &'a str,
    pub redirect_uri: Option<&'a str>,
    pub resource: Option<&'a str>,
}

/// A token request of the `refresh_token` grant.
pub struct Refresh<'a> {
    pub refresh_token: &'a str,
    pub client_id: &'a str,
    pub scope: Option<&'a str>,
    pub resource: Option<&'a str>,
}

/// What a request of the token or revocation endpoint ends in: the database's error, or an answer
/// that commits whatever it decided, a refusal included.
pub type OAuthAnswer<T> = laravel::Result<Result<T, OAuthError>>;

impl McpGrant {
    /// Records that `user` lets `client` act for them with `scopes`, and returns the authorization
    /// code to send to `redirect_uri`.
    ///
    /// # Errors
    ///
    /// Returns [`RandomError`], a [`crate::encryption::KeyError`] and the database's error.
    // NOTE: ASVS 5.0 10.4.2, 10.4.3: the code is bound to the client, the redirect URI, the PKCE
    // challenge, the resource, the user and the vereniging, and lives 60 seconds.
    pub async fn start(
        user: &User,
        client: &McpClient,
        redirect_uri: &str,
        code_challenge: &str,
        scopes: Scopes,
        source: &str,
    ) -> laravel::Result<String> {
        let vereniging = user.vereniging_id;
        let id = db::query!("SELECT nextval('mcp_grants_id_seq')")
            .scalar::<McpGrantId>()
            .await?
            .or_abort(500)?;
        let code = secret()?;
        let sealed = async |column: &str, value: &str| {
            encryption::encrypt(
                vereniging,
                &encryption::record("mcp_grants", id, column),
                value.as_bytes(),
            )
            .await
        };
        create!(McpGrant {
            id,
            vereniging_id: vereniging,
            user_id: user.id,
            client_index: index(&client.id),
            client_id: sealed("client_id", &client.id).await?,
            client_name: sealed("client_name", &client.name).await?,
            redirect_uri_hash: hash(redirect_uri),
            code_challenge: code_challenge.to_owned(),
            code_hash: hash(&code),
            code_expires_at: laravel::now().timestamp() + CODE_LIFETIME,
            scopes: scopes.to_string(),
            resource: crate::mcp::resource(),
        })
        .await?;
        AuditRecord::write(Some(user.id), AuditAction::McpGrantApproved, id.into(), Some(source)).await?;

        Ok(code)
    }

    /// Exchanges an authorization code for the grant's first tokens, once.
    ///
    /// A code presented a second time is refused and ends its grant, with every token issued from it.
    ///
    /// # Errors
    ///
    /// Returns [`RandomError`] and the database's error.
    // NOTE: draft-ietf-oauth-v2-1-13 4.1.3; ASVS 5.0 10.4.2 and 10.4.6; RFC 7636 4.6.
    pub async fn redeem(request: Redemption<'_>, source: &str) -> OAuthAnswer<Issued> {
        let code_hash = hash(request.code);
        let Some(vereniging) = db::query!("SELECT mcp_code_vereniging({code_hash})")
            .scalar::<Option<VerenigingId>>()
            .await?
            .flatten()
        else {
            return Ok(Err(OAuthError::InvalidGrant));
        };
        vereniging
            .scope(async || {
                let Some(mut grant) = Self::query()
                    .filter(Self::code_hash.eq(&code_hash))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(Err(OAuthError::InvalidGrant));
                };
                let now = laravel::now().timestamp();
                if grant.code_used_at.is_some() {
                    grant.end(now).await?;
                    AuditRecord::write(None, AuditAction::McpCodeReplayed, grant.id.into(), Some(source)).await?;
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                update!(grant {
                    code_used_at: Some(now)
                })
                .await?;
                let bound = grant.code_expires_at > now
                    && grant.revoked_at.is_none()
                    && grant.client_index == index(request.client_id)
                    && request
                        .redirect_uri
                        .is_none_or(|uri| hash(uri) == grant.redirect_uri_hash)
                    && pkce_matches(request.code_verifier, &grant.code_challenge);
                if !bound {
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                if request.resource.is_some_and(|resource| resource != grant.resource) {
                    return Ok(Err(OAuthError::InvalidTarget));
                }
                if !switched_on(vereniging).await? {
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                update!(grant {
                    connected_at: Some(now),
                    ends_at: Some(now + GRANT_LIFETIME),
                })
                .await?;
                let scopes = Scopes::parse(&grant.scopes).or_abort(500)?;

                Ok(Ok(grant.issue(scopes, now).await?))
            })
            .await
    }

    /// Exchanges a refresh token for a new access token and a new refresh token.
    ///
    /// A refresh token presented after it was exchanged is a replay: it ends the whole grant.
    ///
    /// # Errors
    ///
    /// Returns [`RandomError`] and the database's error.
    // NOTE: draft-ietf-oauth-v2-1-13 4.3.1 (rotation with replay detection); ASVS 5.0 10.4.5, 10.4.8.
    pub async fn rotate(request: Refresh<'_>, source: &str) -> OAuthAnswer<Issued> {
        let token_hash = hash(request.refresh_token);
        let Some(vereniging) = token_vereniging(&token_hash).await? else {
            return Ok(Err(OAuthError::InvalidGrant));
        };
        vereniging
            .scope(async || {
                let Some(mut token) = McpToken::query()
                    .filter(McpToken::token_hash.eq(&token_hash))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(Err(OAuthError::InvalidGrant));
                };
                let mut grant = Self::query()
                    .filter(Self::id.eq(token.grant_id))
                    .lock_for_update()
                    .first()
                    .await?
                    .or_abort(500)?;
                let now = laravel::now().timestamp();
                if token.kind != TokenKind::Refresh || grant.client_index != index(request.client_id) {
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                if token.used_at.is_some() {
                    if grant.revoked_at.is_none() {
                        grant.end(now).await?;
                        AuditRecord::write(
                            None,
                            AuditAction::McpRefreshTokenReplayed,
                            grant.id.into(),
                            Some(source),
                        )
                        .await?;
                    }
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                if token.revoked_at.is_some()
                    || grant.revoked_at.is_some()
                    || token.expires_at <= now
                    || !switched_on(vereniging).await?
                {
                    return Ok(Err(OAuthError::InvalidGrant));
                }
                if request.resource.is_some_and(|resource| resource != grant.resource) {
                    return Ok(Err(OAuthError::InvalidTarget));
                }
                let granted = Scopes::parse(&grant.scopes).or_abort(500)?;
                let scopes = match request.scope {
                    None => granted,
                    Some(asked) => match Scopes::parse(asked) {
                        Some(asked) if asked.within(granted) => asked,
                        _ => return Ok(Err(OAuthError::InvalidScope)),
                    },
                };
                update!(token { used_at: Some(now) }).await?;

                Ok(Ok(grant.issue(scopes, now).await?))
            })
            .await
    }

    /// Revokes a token on its client's request: an access token alone, a refresh token with its
    /// whole grant. An unknown or ended token is no error.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: RFC 7009 2.1 (the token must be the requesting client's) and 2.2 (`200` for an invalid
    // token).
    pub async fn revoke(token: &str, client_id: &str, source: &str) -> OAuthAnswer<()> {
        let token_hash = hash(token);
        let Some(vereniging) = token_vereniging(&token_hash).await? else {
            return Ok(Ok(()));
        };
        vereniging
            .scope(async || {
                let Some(mut token) = McpToken::query()
                    .filter(McpToken::token_hash.eq(&token_hash))
                    .lock_for_update()
                    .first()
                    .await?
                else {
                    return Ok(Ok(()));
                };
                let mut grant = Self::query()
                    .filter(Self::id.eq(token.grant_id))
                    .lock_for_update()
                    .first()
                    .await?
                    .or_abort(500)?;
                if grant.client_index != index(client_id) {
                    return Ok(Err(OAuthError::InvalidClient));
                }
                if grant.revoked_at.is_some() || token.revoked_at.is_some() {
                    return Ok(Ok(()));
                }
                let now = laravel::now().timestamp();
                match token.kind {
                    TokenKind::Refresh => {
                        grant.end(now).await?;
                        AuditRecord::write(None, AuditAction::McpGrantRevoked, grant.id.into(), Some(source)).await?;
                    }
                    TokenKind::Access => {
                        let id = token.id;
                        update!(token { revoked_at: Some(now) }).await?;
                        AuditRecord::write(None, AuditAction::McpAccessTokenRevoked, id, Some(source)).await?;
                    }
                }

                Ok(Ok(()))
            })
            .await
    }

    /// Ends the grant and every token issued under it.
    async fn end(&mut self, now: Timestamp) -> laravel::Result<()> {
        let id = self.id;
        db::query!("UPDATE mcp_tokens SET revoked_at = {now} WHERE grant_id = {id} AND revoked_at IS NULL")
            .statement()
            .await?;
        update!(self { revoked_at: Some(now) }).await.map(drop)
    }

    /// Issues an access token and a refresh token for `scopes`, the refresh token no longer than
    /// the grant lasts.
    async fn issue(&self, scopes: Scopes, now: Timestamp) -> laravel::Result<Issued> {
        let ends = self.ends_at.or_abort(500)?;
        let access_token = secret()?;
        let refresh_token = secret()?;
        for (kind, token, expires_at) in [
            (TokenKind::Access, &access_token, now + ACCESS_LIFETIME),
            (TokenKind::Refresh, &refresh_token, ends.min(now + REFRESH_IDLE)),
        ] {
            create!(McpToken {
                vereniging_id: self.vereniging_id,
                grant_id: self.id,
                kind,
                token_hash: hash(token),
                scopes: scopes.to_string(),
                expires_at,
            })
            .await?;
        }

        Ok(Issued {
            access_token,
            refresh_token,
            scopes,
        })
    }
}

/// Tells whether the vereniging has the MCP-koppeling on.
///
/// # Errors
///
/// Returns the database's error.
pub async fn switched_on(vereniging: VerenigingId) -> laravel::Result<bool> {
    Ok(Vereniging::find_or_fail(vereniging).await?.mcp_enabled)
}

/// Finds the vereniging of a token by its hash, which no session names.
async fn token_vereniging(token_hash: &[u8]) -> laravel::Result<Option<VerenigingId>> {
    Ok(db::query!("SELECT mcp_token_vereniging({token_hash})")
        .scalar::<Option<VerenigingId>>()
        .await?
        .flatten())
}

/// Tells whether a PKCE verifier is well formed and its `S256` transform is the challenge.
// NOTE: RFC 7636 4.1 (43 to 128 unreserved characters) and 4.6.
fn pkce_matches(verifier: &str, challenge: &str) -> bool {
    let unreserved = verifier
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'));
    (43..=128).contains(&verifier.len())
        && unreserved
        && URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes())) == challenge
}

/// Draws 256 random bits, written in base64url.
fn secret() -> laravel::Result<String> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| RandomError)?;

    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Returns the SHA-256 of a code, token or redirect URI, as the database stores it.
pub(crate) fn hash(value: &str) -> Vec<u8> {
    digest(&SHA256, value.as_bytes()).as_ref().to_vec()
}
