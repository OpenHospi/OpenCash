// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::encryption;
use crate::http::middleware::ABSOLUTE;
use crate::models::{AuditAction, AuditRecord, Issuer, User, UserId, VerenigingId};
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

    /// Asks the issuer about every grant whose last check is older than [`CHECK_EVERY`], in every
    /// vereniging, and ends the sessions of a user the issuer no longer admits.
    ///
    /// # Errors
    ///
    /// Returns the database's error and a [`KeyError`](encryption::KeyError); an issuer that does not answer is asked
    /// again at the next run.
    pub async fn check_due() -> laravel::Result<()> {
        let before = laravel::now().minus(CHECK_EVERY.seconds()).timestamp();
        let verenigingen = db::query!("SELECT verenigingen_with_due_issuer_grants({before})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in verenigingen {
            let due = vereniging
                .scope(async || {
                    Self::query()
                        .filter(Self::vereniging_id.eq(vereniging) & Self::checked_at.lt(before))
                        .get()
                        .await
                })
                .await?;
            for grant in due {
                grant.check().await?;
            }
        }

        Ok(())
    }

    /// Asks the issuer whether it still admits the grant's user. A grant whose sign-in has run its
    /// full time, whose user ended their sessions, or whose vereniging has no issuer any more goes.
    async fn check(self) -> laravel::Result<()> {
        let vereniging = self.vereniging_id;
        let user_id = self.user_id;
        let Some(due) = vereniging.scope(async || self.read().await).await? else {
            return Ok(());
        };
        let standing = oidc::refresh(&due.token_endpoint, &due.client_id, &due.secret, &due.refresh_token).await;

        vereniging
            .scope(async || match standing {
                Ok(Standing::Admitted) => {
                    let now = laravel::now().timestamp();
                    update!(Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(self.id)) {
                        checked_at: now,
                    })
                    .await
                    .map(drop)
                }
                Ok(Standing::Revoked) => revoked(vereniging, user_id).await,
                // NOTE: reliability.md, "Fail loud, never guess": an issuer that does not answer says
                // nothing about the member, so the grant is asked again at the next run.
                Err(error) => {
                    tracing::info!(grant = self.id, vereniging = %vereniging, reason = %error, "an issuer grant could not be checked");
                    Ok(())
                }
            })
            .await
    }

    /// Returns what the check needs, or removes the grant and returns `None` when it is over.
    async fn read(&self) -> laravel::Result<Option<Due>> {
        let vereniging = self.vereniging_id;
        let user = User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::id.eq(self.user_id))
            .first()
            .await?;
        let issuer = Issuer::of(vereniging).await?;
        let lapsed = laravel::now().timestamp().duration_since(self.created_at) >= ABSOLUTE;
        let ended = user
            .as_ref()
            .is_none_or(|user| user.sessions_ended_at.is_some_and(|ended| ended > self.created_at));
        let (Some(issuer), false, false) = (issuer, lapsed, ended) else {
            Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(self.id))
                .delete()
                .await?;
            return Ok(None);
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
}

/// Ends every session of a user the issuer no longer admits, removes their grants and records it.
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
