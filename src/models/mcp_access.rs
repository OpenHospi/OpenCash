// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What an access token lets a request to the MCP server do (docs/ARCHITECTURE.md 4.15).

use laravel::db;
use laravel::prelude::*;

use super::mcp_grant::hash;
use crate::mcp::{self, Scopes};
use crate::models::{McpGrant, McpGrantId, McpToken, TokenKind, User, VerenigingId, switched_on};

/// The grant a request to the MCP server comes through: the vereniging it runs in and the scopes
/// its token carries. The user's role is read on every call and is never part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpAccess {
    pub grant: McpGrantId,
    pub vereniging: VerenigingId,
    pub scopes: Scopes,
}

impl McpAccess {
    /// Finds what `token` gives and the user it acts as, or `None` when the token is unknown, not an
    /// access token, expired or revoked, issued for another resource, of a grant that ended, of a
    /// vereniging whose MCP-koppeling is off, or of a user who is gone.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: draft-ietf-oauth-v2-1-13 5.2 (the resource server checks the token); RFC 8707 section 2
    // and MCP 2026-07-28 `basic/authorization/index.mdx`, "Token Handling" (only tokens issued for
    // this resource); ASVS 5.0 10.3.1 and 10.3.2.
    pub async fn of(token: &str) -> laravel::Result<Option<(Self, User)>> {
        let token_hash = hash(token);
        let Some(vereniging) = db::query!("SELECT mcp_token_vereniging({token_hash})")
            .scalar::<Option<VerenigingId>>()
            .await?
            .flatten()
        else {
            return Ok(None);
        };
        vereniging
            .scope(async || {
                let now = laravel::now().timestamp();
                let Some(token) = McpToken::query()
                    .filter(
                        McpToken::token_hash.eq(&token_hash)
                            & McpToken::kind.eq(TokenKind::Access)
                            & McpToken::revoked_at.is_null()
                            & McpToken::expires_at.gt(now),
                    )
                    .first()
                    .await?
                else {
                    return Ok(None);
                };
                let Some(grant) = McpGrant::query()
                    .filter(
                        McpGrant::id.eq(token.grant_id)
                            & McpGrant::revoked_at.is_null()
                            & McpGrant::resource.eq(mcp::resource()),
                    )
                    .first()
                    .await?
                else {
                    return Ok(None);
                };
                if grant.ends_at.is_none_or(|ends| ends <= now) || !switched_on(vereniging).await? {
                    return Ok(None);
                }
                let Some(user) = User::find(grant.user_id).await? else {
                    return Ok(None);
                };
                let scopes = Scopes::parse(&token.scopes).or_abort(500)?;

                Ok(Some((
                    Self {
                        grant: grant.id,
                        vereniging,
                        scopes,
                    },
                    user,
                )))
            })
            .await
    }
}
