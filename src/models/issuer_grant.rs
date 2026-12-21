// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, Issuer, McpGrant, Passkey, SESSION_LIFETIME, User, UserId, VerenigingId,
};
use crate::oidc::{self, Standing};

/// The refresh token of a sign-in through the vereniging's issuer, which OpenCash uses only to ask
/// whether the issuer still admits the user.
#[model]
pub struct IssuerGrant {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    /// Encrypted under the vereniging's key as record `issuer_grants/<id>/refresh_token`.
    pub refresh_token: Vec<u8>,
    #[default]
    pub checked_at: Timestamp,
    #[default]
    pub created_at: Timestamp,
}

/// How long after its last check a grant is asked about again, in seconds.
// NOTE: Congressus kennisbank 2579968 and 2743284: an access token lives 240 seconds by default, and a
// refresh token stops working once the member is no longer active (ARCHITECTURE 4.4).
const CHECK_EVERY: i64 = 240;

/// What one check needs from the database, read before the issuer is asked.
struct Due {
    token_endpoint: String,
    client_id: String,
    secret: String,
    refresh_token: String,
}

impl IssuerGrant {
    /// Keeps the refresh token of `user`'s sign-in through the issuer.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the database's error.
    pub async fn keep(user: &User, refresh_token: &str) -> laravel::Result<()> {
        let vereniging = user.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('issuer_grants_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let sealed = encryption::encrypt(
            vereniging,
            &encryption::record("issuer_grants", id, "refresh_token"),
            refresh_token.as_bytes(),
        )
        .await?;
        create!(IssuerGrant {
            id,
            vereniging_id: vereniging,
            user_id: user.id,
            refresh_token: sealed,
        })
        .await?;

        Ok(())
    }

    /// Whether the issuer confirmed `user` of `vereniging` through a kept refresh token within one
    /// session time before `now`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn confirms(vereniging: VerenigingId, user: UserId, now: Timestamp) -> laravel::Result<bool> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::user_id.eq(user))
            .filter(Self::checked_at.gt(now - SESSION_LIFETIME))
            .exists()
            .await
    }

    /// Asks the issuer about every grant whose last check is older than [`CHECK_EVERY`], in every
    /// vereniging, and ends the sessions of a user the issuer no longer admits. A grant that fails
    /// is logged by its id and the others are still checked.
    ///
    /// # Errors
    ///
    /// Returns the first database error or [`KeyError`](encryption::KeyError) once every grant was
    /// tried; an issuer that does not answer is asked again at the next run.
    pub async fn check_due() -> laravel::Result<()> {
        let before = laravel::now().minus(CHECK_EVERY.seconds()).timestamp();
        let verenigingen = db::query!("SELECT verenigingen_with_due_issuer_grants({before})")
            .select_as::<VerenigingId>()
            .await?;
        let mut first_error = None;
        for vereniging in verenigingen {
            let due = vereniging
                .scope(async || {
                    Self::query()
                        .filter(Self::vereniging_id.eq(vereniging) & Self::checked_at.lt(before))
                        .order_by(Self::id)
                        .get()
                        .await
                })
                .await;
            let due = match due {
                Ok(due) => due,
                Err(error) => {
                    tracing::error!(vereniging = %vereniging, reason = %error, "the issuer grants could not be read");
                    first_error.get_or_insert(error);
                    continue;
                }
            };
            for grant in due {
                let id = grant.id;
                if let Err(error) = grant.check().await {
                    tracing::error!(grant = id, vereniging = %vereniging, reason = %error, "an issuer grant check failed");
                    first_error.get_or_insert(error);
                }
            }
        }

        first_error.map_or(Ok(()), Err)
    }

    /// Asks the issuer whether it still admits the grant's user.
    async fn check(self) -> laravel::Result<()> {
        let vereniging = self.vereniging_id;
        let user_id = self.user_id;
        let Some(due) = vereniging.scope(async || self.read().await).await? else {
            return Ok(());
        };
        let standing = oidc::refresh(&due.token_endpoint, &due.client_id, &due.secret, &due.refresh_token).await;

        vereniging
            .scope(async || match standing {
                Ok(Standing::Admitted(rotated)) => self.admitted(rotated).await,
                Ok(Standing::Revoked) => withdrawn(vereniging, user_id).await,
                // NOTE: ASVS 5.0 7.4.2: past the session time only an MCP grant keeps this one, and
                // it never runs longer than a session without the issuer's answer.
                Err(_) if self.unconfirmed() => revoked(vereniging, user_id).await,
                // NOTE: reliability.md, "Fail loud, never guess": an issuer that does not answer says
                // nothing about the member, so the grant is asked again at the next run.
                Err(error) => {
                    tracing::info!(grant = self.id, vereniging = %vereniging, reason = %error, "an issuer grant could not be checked");
                    Ok(())
                }
            })
            .await
    }

    /// Records the issuer's answer on the grant and the user, keeping the refresh token it rotated in.
    async fn admitted(&self, rotated: Option<String>) -> laravel::Result<()> {
        let query = Self::query().filter(Self::vereniging_id.eq(self.vereniging_id) & Self::id.eq(self.id));
        let now = laravel::now().timestamp();
        update!(User::query().filter(User::vereniging_id.eq(self.vereniging_id) & User::id.eq(self.user_id)) {
            issuer_confirmed_at: Some(now),
        })
        .await?;
        match rotated {
            Some(token) => {
                let sealed = encryption::encrypt(
                    self.vereniging_id,
                    &encryption::record("issuer_grants", self.id, "refresh_token"),
                    token.as_bytes(),
                )
                .await?;
                update!(query {
                    checked_at: now,
                    refresh_token: sealed,
                })
                .await
            }
            None => update!(query { checked_at: now }).await,
        }
        .map(drop)
    }

    /// Whether the issuer last confirmed the user a whole session time ago.
    fn unconfirmed(&self) -> bool {
        laravel::now().timestamp().duration_since(self.checked_at) >= SESSION_LIFETIME
    }

    /// Returns what the check needs, or `None` when the grant is over: removed once its sign-in ran
    /// its full time and neither an MCP grant nor a passkey keeps it, its user ended their sessions
    /// or its issuer is gone, in which last case a grant that keeps either ends the user's sessions.
    async fn read(&self) -> laravel::Result<Option<Due>> {
        let vereniging = self.vereniging_id;
        let user = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::id.eq(self.user_id))
            .first()
            .await?;
        let ended = user
            .as_ref()
            .is_none_or(|user| user.sessions_ended_at.is_some_and(|ended| ended > self.created_at));
        let newest = self.newest().await?;
        let keeps_mcp = !ended && newest && self.keeps_mcp().await?;
        let keeps_passkey = newest && keeps_passkey(user.as_ref()).await?;
        let lapsed = laravel::now().timestamp().duration_since(self.created_at) >= SESSION_LIFETIME;
        let issuer = match Issuer::of(vereniging).await? {
            Some(issuer) if keeps_passkey || (!ended && (!lapsed || keeps_mcp)) => issuer,
            None if keeps_mcp || keeps_passkey => return revoked(vereniging, self.user_id).await.map(|()| None),
            _ => {
                Self::query()
                    .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(self.id))
                    .delete()
                    .await?;
                return Ok(None);
            }
        };
        Ok(Some(Due {
            token_endpoint: issuer.token_endpoint.clone(),
            client_id: issuer.client_id.clone(),
            secret: issuer.secret().await?,
            refresh_token: encryption::decrypt_text(
                vereniging,
                &encryption::record("issuer_grants", self.id, "refresh_token"),
                &self.refresh_token,
            )
            .await?,
        }))
    }

    /// Whether this is the user's newest grant, the only one a passkey or an MCP grant keeps.
    async fn newest(&self) -> laravel::Result<bool> {
        let newer = Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::user_id.eq(self.user_id) & Self::id.gt(self.id))
            .exists()
            .await?;
        Ok(!newer)
    }

    /// Whether the user has an MCP grant that is not over, so the issuer is still asked about the
    /// user (ASVS 5.0 7.4.2).
    async fn keeps_mcp(&self) -> laravel::Result<bool> {
        let (vereniging, user) = (self.vereniging_id, self.user_id);
        let now = laravel::now().timestamp();
        McpGrant::query()
            .filter(McpGrant::vereniging_id.eq(vereniging) & McpGrant::user_id.eq(user))
            .filter(McpGrant::revoked_at.is_null())
            .filter(McpGrant::ends_at.gt(now) | McpGrant::code_expires_at.gt(now))
            .exists()
            .await
    }
}

/// Whether `user` signs in with a passkey while the issuer's word decides their access, so the
/// issuer is asked about them for as long (decision on #1350, owner 2026-12-21; ASVS 5.0 7.4.2).
async fn keeps_passkey(user: Option<&User>) -> laravel::Result<bool> {
    let Some(user) = user else {
        return Ok(false);
    };
    Ok(user.bound_to_issuer().await? && Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await?)
}

/// Records that the issuer refused `user`, so a passkey no longer signs them in where the issuer's
/// word decides their access ([`User::access`]), and revokes them.
async fn withdrawn(vereniging: VerenigingId, user: UserId) -> laravel::Result<()> {
    update!(User::query().filter(User::vereniging_id.eq(vereniging) & User::id.eq(user)) {
        issuer_confirmed_at: None,
    })
    .await?;

    revoked(vereniging, user).await
}

/// Ends every session of a user the issuer no longer admits, removes their grants and records it;
/// the ended sessions end their MCP grants too.
// NOTE: ASVS 5.0 7.4.1 and ARCHITECTURE 4.4 ("Uitloggen en intrekken"): `scope_to_vereniging` refuses a
// session signed in before `sessions_ended_at`.
async fn revoked(vereniging: VerenigingId, user: UserId) -> laravel::Result<()> {
    update!(User::query().filter(User::vereniging_id.eq(vereniging) & User::id.eq(user)) {
        sessions_ended_at: laravel::now().timestamp(),
    })
    .await?;
    IssuerGrant::query()
        .filter(IssuerGrant::vereniging_id.eq(vereniging) & IssuerGrant::user_id.eq(user))
        .delete()
        .await?;

    AuditRecord::write(None, AuditAction::IssuerRevoked, user.into(), None).await
}
