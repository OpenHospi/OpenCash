// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::config::mollie::Mollie;
use crate::encryption::{self, KeyError};
use crate::models::{AuditAction, AuditRecord, IntegrationPolicy, User, UserId, VerenigingId};
use crate::mollie::{self, MollieError, Organization, Tokens};

/// The vereniging's own Mollie account, connected through Mollie Connect (`docs/ARCHITECTURE.md`
/// 5.1). A vereniging has at most one.
#[model(table = "mollie_connections")]
pub struct MollieConnection {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Encrypted as record `mollie_connections/<id>/refresh_token`; never shown or logged.
    pub refresh_token: Vec<u8>,
    /// The Mollie organisation's id and name, encrypted as record
    /// `mollie_connections/<id>/organization`.
    pub organization: Vec<u8>,
    pub connected_by: UserId,
    #[default]
    pub connected_at: Timestamp,
    /// The day the first pull reads back to; until the penningmeester chose it, nothing is pulled.
    #[default]
    pub pull_from: Option<Date>,
    /// The newest balance transaction the scheduled pull has read.
    #[default]
    pub pulled_until: Option<String>,
}

/// Why connecting or disconnecting Mollie did not happen.
#[derive(Debug, thiserror::Error, Status)]
pub enum MollieConnectionError {
    /// This server has no Mollie Connect app.
    #[error("this server has no Mollie Connect app")]
    #[status(503)]
    NotConfigured,
    /// The merchant granted fewer permissions than OpenCash asks.
    #[error("Mollie granted fewer permissions than OpenCash asks")]
    #[status(422)]
    MissingScope,
    /// Mollie gave no usable answer.
    #[error(transparent)]
    #[status(502)]
    Mollie(#[from] MollieError),
}

/// The Mollie organisation as it is stored encrypted.
#[derive(Serialize, Deserialize)]
struct StoredOrganization {
    id: String,
    name: String,
}

impl MollieConnection {
    /// Returns the Mollie connection of `vereniging`, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Stores the tokens Mollie issued to `actor`'s vereniging, or replaces those of an earlier
    /// connection, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, [`MollieConnectionError::MissingScope`]
    /// when the merchant granted less than [`mollie::SCOPES`], a [`KeyError`] and the database's
    /// error.
    pub async fn connect(
        actor: &User,
        tokens: &Tokens,
        organization: &Organization,
        source: &str,
    ) -> laravel::Result<Self> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let granted: Vec<&str> = tokens.scope.split_whitespace().collect();
        if !mollie::SCOPES.split(' ').all(|scope| granted.contains(&scope)) {
            return Err(MollieConnectionError::MissingScope.into());
        }
        let vereniging = actor.vereniging_id;
        let stored = serde_json::to_vec(&StoredOrganization {
            id: organization.id.clone(),
            name: organization.name.clone(),
        })?;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        let connection = match existing {
            Some(mut existing) => {
                let id = existing.id;
                update!(existing {
                    refresh_token: seal(vereniging, id, "refresh_token", tokens.refresh_token.as_bytes()).await?,
                    organization: seal(vereniging, id, "organization", &stored).await?,
                    connected_by: actor.id,
                    connected_at: laravel::now().timestamp(),
                })
                .await?;
                existing
            }
            None => {
                // The id comes first, because it is bound into the ciphertext.
                let id = db::query!("SELECT nextval('mollie_connections_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                create!(MollieConnection {
                    id,
                    vereniging_id: vereniging,
                    refresh_token: seal(vereniging, id, "refresh_token", tokens.refresh_token.as_bytes()).await?,
                    organization: seal(vereniging, id, "organization", &stored).await?,
                    connected_by: actor.id,
                })
                .await?
            }
        };
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieConnected,
            connection.id,
            Some(source),
        )
        .await?;

        Ok(connection)
    }

    /// Revokes the connection of `actor`'s vereniging at Mollie and removes it, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, a `404` without a connection, and the
    /// errors of [`Self::end`].
    pub async fn disconnect(actor: &User, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        connection.end(Some(actor.id), source).await
    }

    /// Revokes and removes the connection of `vereniging`, if it has one, with no person acting:
    /// for a vereniging that leaves OpenCash, before its key goes, or that falls dormant.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::end`].
    pub async fn end_unattended(vereniging: VerenigingId, source: &str) -> laravel::Result<()> {
        match Self::of(vereniging).await? {
            Some(connection) => connection.end(None, source).await,
            None => Ok(()),
        }
    }

    /// Revokes the refresh token at Mollie, then removes the connection with an audit record.
    ///
    /// # Errors
    ///
    /// Returns [`MollieConnectionError::NotConfigured`] without a Mollie app, a
    /// [`MollieConnectionError::Mollie`] when Mollie cannot be reached, a [`KeyError`] and the
    /// database's error; the connection stays then, so a retry revokes it.
    async fn end(self, actor: Option<UserId>, source: &str) -> laravel::Result<()> {
        let config = laravel::config();
        let app = config
            .section::<Mollie>()
            .app()
            .ok_or(MollieConnectionError::NotConfigured)?;
        let token = self.decrypt_refresh_token().await?;
        // NOTE: Mollie docs "Authentication (via OAuth)": either party may revoke; a token the
        // merchant revoked already is refused, and the connection has ended all the same.
        match mollie::revoke(app, &token).await {
            Ok(()) | Err(MollieError::Refused(_)) => {}
            Err(error) => return Err(MollieConnectionError::Mollie(error).into()),
        }
        let id = self.id;
        self.delete().await?;

        AuditRecord::write(actor, AuditAction::MollieDisconnected, id, Some(source)).await
    }

    /// Returns a fresh access token for the connection, and keeps the refresh token Mollie
    /// issues with it.
    ///
    /// # Errors
    ///
    /// Returns [`MollieConnectionError::NotConfigured`] without a Mollie app, a
    /// [`MollieConnectionError::Mollie`] when Mollie refuses or does not answer, a [`KeyError`]
    /// and the database's error.
    // NOTE: Mollie docs "Generate tokens": the refresh grant answers with a new access token,
    // valid an hour, and a refresh token, which OpenCash stores in place of the old one.
    pub async fn access(&mut self) -> laravel::Result<mollie::Access> {
        let config = laravel::config();
        let app = config
            .section::<Mollie>()
            .app()
            .ok_or(MollieConnectionError::NotConfigured)?;
        let token = self.decrypt_refresh_token().await?;
        let tokens = mollie::refresh(app, &token)
            .await
            .map_err(MollieConnectionError::Mollie)?;
        if tokens.refresh_token != token {
            let sealed = seal(
                self.vereniging_id,
                self.id,
                "refresh_token",
                tokens.refresh_token.as_bytes(),
            )
            .await?;
            update!(self { refresh_token: sealed }).await?;
        }

        Ok(mollie::Access::connected(tokens.access_token))
    }

    /// Decrypts the refresh token.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt_refresh_token(&self) -> laravel::Result<String> {
        let plain = encryption::decrypt(
            self.vereniging_id,
            &record(self.id, "refresh_token"),
            &self.refresh_token,
        )
        .await?;

        String::from_utf8(plain).map_err(|_| KeyError::Undecryptable.into())
    }

    /// Decrypts the name of the Mollie organisation.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this connection.
    pub async fn organization_name(&self) -> laravel::Result<String> {
        let plain =
            encryption::decrypt(self.vereniging_id, &record(self.id, "organization"), &self.organization).await?;
        let stored: StoredOrganization = serde_json::from_slice(&plain).map_err(|_| KeyError::Undecryptable)?;

        Ok(stored.name)
    }
}

fn record(id: i64, field: &str) -> String {
    format!("mollie_connections/{id}/{field}")
}

async fn seal(vereniging: VerenigingId, id: i64, field: &str, plaintext: &[u8]) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(vereniging, &record(id, field), plaintext).await
}
