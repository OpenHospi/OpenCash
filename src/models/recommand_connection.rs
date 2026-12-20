// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{AuditAction, AuditRecord, IntegrationPolicy, User, UserId, Vereniging, VerenigingId};
use crate::recommand::{self, RecommandError, Team};

/// The vereniging's link to its own Recommand team, through which it receives e-invoices over
/// Peppol (`docs/ARCHITECTURE.md` 5.3). A vereniging has at most one, and a team serves one
/// vereniging.
#[model(table = "recommand_connections")]
pub struct RecommandConnection {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Recommand's id of the team.
    pub team_id: String,
    /// Encrypted as record `recommand_connections/<id>/team_name`.
    pub team_name: Vec<u8>,
    /// Encrypted as record `recommand_connections/<id>/refresh_token`; never shown or logged.
    pub refresh_token: Vec<u8>,
    /// Encrypted as record `recommand_connections/<id>/webhook_secret`.
    pub webhook_secret: Vec<u8>,
    /// Recommand's id of OpenCash's webhook in the team, once a fetch registered it.
    #[default]
    pub webhook_id: Option<String>,
    /// The Peppol IDs of the team's companies, comma-separated, encrypted as record
    /// `recommand_connections/<id>/peppol_id`.
    #[default]
    pub peppol_id: Option<Vec<u8>>,
    pub connected_by: UserId,
    #[default]
    pub connected_at: Timestamp,
    #[default]
    pub fetched_at: Option<Timestamp>,
    #[default]
    pub fetch_outcome: Option<FetchOutcome>,
}

/// How the last fetch of a vereniging's Peppol inbox ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FetchOutcome {
    /// The inbox was fetched through.
    Fetched,
    /// Recommand refused the grant: revoked, unused for 30 days, or its user left the team.
    RefusedToken,
    /// Recommand did not answer.
    Unreachable,
    /// Recommand answered in a form OpenCash does not read.
    Unreadable,
    /// Recommand refused a call of the fetch.
    Refused,
}

impl FetchOutcome {
    /// The outcome of a fetch that `error` ended; a server error of Recommand counts as Recommand
    /// not answering.
    #[must_use]
    pub fn of(error: &RecommandError) -> Self {
        match error {
            error if error.grant_refused() => Self::RefusedToken,
            RecommandError::Refused { status, .. } if *status < 500 => Self::Refused,
            RecommandError::Refused { .. } | RecommandError::Unreachable(_) | RecommandError::Slow(_) => {
                Self::Unreachable
            }
            RecommandError::Unreadable(_) => Self::Unreadable,
        }
    }
}

/// Why linking or unlinking Recommand did not happen.
#[derive(Debug, thiserror::Error, Status)]
pub enum RecommandConnectionError {
    /// The vereniging has neither a KvK number nor a btw-id to receive Peppol on.
    #[error("the vereniging has no KvK number or btw-id")]
    #[status(422)]
    NoIdentifier,
    /// The grant lacks a permission OpenCash asks.
    #[error("Recommand granted fewer permissions than OpenCash asks")]
    #[status(422)]
    MissingScope,
    /// The grant covers more than one team.
    #[error("Recommand granted more than one team")]
    #[status(422)]
    Teams,
    /// No company of the team receives on the vereniging's KvK number or btw-id.
    #[error("no company of the Recommand team is this vereniging")]
    #[status(422)]
    OtherCompany,
    /// The team is linked to another vereniging.
    #[error("the Recommand team is linked to another vereniging")]
    #[status(409)]
    Taken,
    /// The system gave no random bytes for the webhook secret.
    #[error("no random webhook secret could be drawn")]
    #[status(500)]
    Random,
    /// Recommand gave no usable answer.
    #[error(transparent)]
    #[status(502)]
    Recommand(#[from] RecommandError),
}

impl RecommandConnection {
    /// Whether Recommand refused the grant, so only linking again lets OpenCash fetch.
    #[must_use]
    pub fn relink(&self) -> bool {
        self.fetch_outcome == Some(FetchOutcome::RefusedToken)
    }

    /// Returns the Recommand connection of `vereniging`, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Checks that `actor` may link Recommand for the vereniging: the penningmeester of an
    /// approved vereniging with a KvK number or a btw-id.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, and
    /// [`RecommandConnectionError::NoIdentifier`] without a KvK number or btw-id.
    // NOTE: NL PASR §1: a Dutch end user is registered with NL:KVK (0106), NL:OIN (0190) or NL:VAT
    // (9944); decision of 2026-12-20 on #1155: only with a KvK number or btw-nummer.
    pub async fn may_link(actor: &User) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        if !Self::eligible(actor.vereniging_id).await? {
            return Err(RecommandConnectionError::NoIdentifier.into());
        }

        Ok(())
    }

    /// Says whether `vereniging` has a KvK number or a btw-id to receive Peppol on.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn eligible(vereniging: VerenigingId) -> laravel::Result<bool> {
        let row = Vereniging::find_or_fail(vereniging).await?;

        Ok(row.kvk_number.is_some() || row.btw_id.is_some())
    }

    /// Checks that a company of the team receives on the vereniging's KvK number or btw-id, so
    /// another organisation's invoices never enter the books.
    ///
    /// # Errors
    ///
    /// Returns [`RecommandConnectionError::OtherCompany`] when none does, a
    /// [`RecommandConnectionError::Recommand`] when Recommand does not list the companies, a
    /// [`KeyError`](encryption::KeyError) and the database's error.
    // NOTE: NL PASR §1: a Dutch end user receives on NL:KVK (0106) or NL:VAT (9944); Recommand
    // OpenAPI, `GET /api/v1/companies`, gives each company's scheme and number.
    pub async fn check_company(vereniging: VerenigingId, access: &recommand::Access) -> laravel::Result<()> {
        let row = Vereniging::find_or_fail(vereniging).await?;
        let btw_id = row.decrypt_btw_id().await?;
        let ours: Vec<String> = row
            .kvk_number
            .iter()
            .map(|kvk| format!("0106:{kvk}"))
            .chain(btw_id.iter().map(|btw| format!("9944:{btw}")))
            .collect();
        let listed = recommand::peppol_ids(access)
            .await
            .map_err(RecommandConnectionError::from)?;
        let same = |id: &str| {
            let compact: String = id.split_whitespace().collect();
            ours.iter().any(|our| our.eq_ignore_ascii_case(&compact))
        };
        if !listed.iter().any(|id| same(id)) {
            return Err(RecommandConnectionError::OtherCompany.into());
        }

        Ok(())
    }

    /// Picks the one team of a grant, which must hold every permission OpenCash asks.
    ///
    /// # Errors
    ///
    /// Returns [`RecommandConnectionError::Teams`] for a grant of more than one team, and
    /// [`RecommandConnectionError::MissingScope`] for one team without them.
    // NOTE: Recommand docs, "OAuth for apps", "Asking the user for access": the user ticks one or
    // more teams and the permissions per team; one vereniging receives on one team.
    pub fn team(teams: &[Team]) -> Result<&Team, RecommandConnectionError> {
        match teams {
            [team] if team.grants_scopes() => Ok(team),
            [_] | [] => Err(RecommandConnectionError::MissingScope),
            _ => Err(RecommandConnectionError::Teams),
        }
    }

    /// Stores the grant of `team` for `actor`'s vereniging, with an audit record. Linking again
    /// keeps the connection, its webhook secret and what it fetched; the earlier grant is revoked.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::may_link`], [`RecommandConnectionError::Taken`] for a team
    /// another vereniging linked, a [`encryption::KeyError`] and the database's error.
    pub async fn connect(
        actor: &User,
        client_id: &str,
        team: &Team,
        refresh_token: &str,
        source: &str,
    ) -> laravel::Result<Self> {
        Self::may_link(actor).await?;
        let vereniging = actor.vereniging_id;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        // The id comes first, because it is bound into the ciphertexts.
        let id = match &existing {
            Some(connection) => connection.id,
            None => db::query!("SELECT nextval('recommand_connections_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?,
        };
        let refresh = seal(vereniging, id, "refresh_token", refresh_token.as_bytes()).await?;
        let team_name = seal(vereniging, id, "team_name", team.name.as_bytes()).await?;
        if let Some(mut connection) = existing {
            let earlier = connection
                .decrypt_text("refresh_token", &connection.refresh_token)
                .await?;
            // A webhook belongs to its team; another team gets one of its own at the next fetch.
            let webhook_id = connection.webhook_id.take().filter(|_| connection.team_id == team.id);
            update!(connection {
                team_id: team.id.clone(),
                team_name,
                webhook_id,
                refresh_token: refresh,
                fetch_outcome: None,
            })
            .await?;
            // NOTE: Recommand docs, "OAuth for apps", "Ending access": revoking the refresh token
            // ends the earlier authorization; the endpoint answers 200 for one it no longer knows.
            if let Err(error) = recommand::revoke(client_id, &earlier).await {
                tracing::warn!(error = %error, "the earlier Recommand grant could not be revoked");
            }
            AuditRecord::write(Some(actor.id), AuditAction::RecommandConnected, id, Some(source)).await?;
            return Ok(connection);
        }
        let secret = webhook_secret()?;
        let webhook_secret = seal(vereniging, id, "webhook_secret", secret.as_bytes()).await?;
        // A savepoint, so a refused insert leaves the request's transaction usable.
        let created = db::transaction(async |_| {
            create!(RecommandConnection {
                id,
                vereniging_id: vereniging,
                team_id: team.id.clone(),
                team_name,
                refresh_token: refresh,
                webhook_secret,
                connected_by: actor.id,
            })
            .await
        })
        .await;
        let connection = match created {
            Err(error) if db::is_unique_violation(&error) => return Err(RecommandConnectionError::Taken.into()),
            created => created?,
        };
        AuditRecord::write(Some(actor.id), AuditAction::RecommandConnected, id, Some(source)).await?;

        Ok(connection)
    }

    /// Revokes the grant at Recommand and removes the connection, with an audit record; the
    /// documents it fetched stay, and so does the record of each, so linking again keeps none twice.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a `404` without a connection, and
    /// the errors of [`Self::end`].
    pub async fn disconnect(actor: &User, client_id: &str, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        connection.end(Some(actor.id), client_id, source).await
    }

    /// Revokes and removes the connection of `vereniging`, if it has one, with no person acting: for
    /// a vereniging that leaves OpenCash or falls dormant.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::end`].
    pub async fn end_unattended(vereniging: VerenigingId, source: &str) -> laravel::Result<()> {
        let Some(connection) = Self::of(vereniging).await? else {
            return Ok(());
        };

        connection.end(None, &client_id()?, source).await
    }

    /// Deletes OpenCash's webhook, revokes the grant at Recommand, then removes the connection.
    ///
    /// # Errors
    ///
    /// Returns a [`RecommandConnectionError::Recommand`] when Recommand cannot be reached or
    /// refuses; the connection stays then, so a retry ends it.
    // NOTE: Recommand docs, "OAuth for apps", "Ending access": a revoked refresh token ends the
    // authorization with all its tokens, which is what unlinking should do.
    async fn end(self, actor: Option<UserId>, client_id: &str, source: &str) -> laravel::Result<()> {
        let mut token = self.decrypt_text("refresh_token", &self.refresh_token).await?;
        if let Some(webhook) = &self.webhook_id {
            match recommand::refresh(client_id, &token).await {
                Ok(tokens) => {
                    let access = recommand::Access::new(tokens.access_token, self.team_id.clone());
                    // NOTE: no specification governs this: our own design. A webhook left behind
                    // only posts to a connection that no longer exists, which refuses the call, so
                    // its failure does not keep the grant alive.
                    if let Err(error) = recommand::delete_webhook(&access, webhook).await {
                        tracing::warn!(error = %error, "the Recommand webhook could not be deleted");
                    }
                    token = tokens.refresh_token.unwrap_or(token);
                }
                // A refused grant has ended already, and its webhook with the access to delete it.
                Err(error) if error.grant_refused() => {}
                Err(error) => return Err(RecommandConnectionError::Recommand(error).into()),
            }
        }
        recommand::revoke(client_id, &token)
            .await
            .map_err(RecommandConnectionError::Recommand)?;
        let id = self.id;
        self.delete().await?;

        AuditRecord::write(actor, AuditAction::RecommandDisconnected, id, Some(source)).await
    }

    /// Decrypts the column `column` of this connection, sealed as `value`.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt(&self, column: &str, value: &[u8]) -> laravel::Result<Vec<u8>> {
        encryption::decrypt(
            self.vereniging_id,
            &encryption::record("recommand_connections", self.id, column),
            value,
        )
        .await
    }

    /// Decrypts the text column `column` of this connection, sealed as `value`.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt_text(&self, column: &str, value: &[u8]) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("recommand_connections", self.id, column),
            value,
        )
        .await
    }
}

/// Seals `value` as column `column` of connection `id`.
pub(crate) async fn seal(vereniging: VerenigingId, id: i64, column: &str, value: &[u8]) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(
        vereniging,
        &encryption::record("recommand_connections", id, column),
        value,
    )
    .await
}

/// Returns OpenCash's client id at Recommand: the address of its client ID metadata document.
///
/// # Errors
///
/// Returns the error of the URL generator.
// NOTE: Recommand docs, "OAuth for apps", "A client ID metadata document": the client id is the
// https URL the document is served from.
pub fn client_id() -> laravel::Result<String> {
    Ok(laravel::url::to(recommand::CLIENT_DOCUMENT))
}

/// Draws a webhook secret of 32 random bytes, as 64 hex characters.
// NOTE: Recommand docs, "Working with webhooks", "Webhook Fields": `secret` signs deliveries with
// HMAC SHA-256, so the secret has the 256 bits of a SHA-256 output.
fn webhook_secret() -> Result<String, RecommandConnectionError> {
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| RecommandConnectionError::Random)?;

    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
