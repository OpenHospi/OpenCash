// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::cache;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::recommand_connection::{client_id, seal};
use crate::models::{
    AuditAction, AuditRecord, Document, DocumentError, DocumentId, FetchOutcome, RecommandConnection,
    RecommandConnectionError, VerenigingId, today,
};
use crate::recommand::{self, Access, Received, RecommandError};

/// The source an audit record names for a fetch.
const SOURCE: &str = "recommand-fetch";
/// How long a fetch may run, so a mark of a fetch that never ended lapses with it.
const JOB_TIMEOUT: SignedDuration = SignedDuration::from_mins(10);

/// A document of the vereniging's Peppol inbox OpenCash fetched once, under Recommand's id.
#[model(table = "recommand_documents")]
pub struct RecommandDocument {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub recommand_id: String,
    pub outcome: ReceivedOutcome,
    /// The document it became, while that document is kept.
    #[default]
    pub document_id: Option<DocumentId>,
    /// The key of the message that says why the reader refused it.
    #[default]
    pub reason: Option<String>,
    /// The sender's Peppol address, encrypted as record `recommand_documents/<id>/sender`.
    #[default]
    pub sender: Option<Vec<u8>>,
    #[default]
    pub fetched_at: Timestamp,
}

/// What became of a fetched document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReceivedOutcome {
    /// Kept as a document in Te verwerken.
    Kept,
    /// The same e-invoice of the same seller is kept already, from an upload or an earlier fetch.
    Duplicate,
    /// The reader refused it; the reason says why.
    Refused,
    /// A Peppol document that is no invoice or credit note, such as a message level response.
    Skipped,
}

impl RecommandDocument {
    /// Returns the documents of `vereniging` the reader refused, newest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn refused(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::outcome.eq(ReceivedOutcome::Refused))
            .order_by(Self::id.desc())
            .limit(20)
            .get()
            .await
    }

    /// Decrypts the sender's Peppol address.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this document.
    pub async fn decrypt_sender(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.sender else {
            return Ok(None);
        };

        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("recommand_documents", self.id, "sender"),
            sealed,
        )
        .await
        .map(Some)
    }
}

/// The fetch of one vereniging's Peppol inbox at Recommand: on the schedule, after a signed webhook
/// call, or when the penningmeester asks. It waits on the queue with the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct RecommandFetch {
    pub vereniging: VerenigingId,
}

impl RecommandFetch {
    /// Queues a fetch the penningmeester asked for, which the page shows as running until it ends.
    ///
    /// # Errors
    ///
    /// Returns the cache's or the queue's error.
    pub async fn requested(vereniging: VerenigingId) -> laravel::Result<()> {
        cache::put(&running_key(vereniging), true, JOB_TIMEOUT).await?;
        Self { vereniging }.dispatch().await.map(drop)
    }

    /// Returns whether a fetch the penningmeester asked for is waiting or running.
    ///
    /// # Errors
    ///
    /// Returns the cache's error.
    pub async fn running(vereniging: VerenigingId) -> laravel::Result<bool> {
        cache::has(&running_key(vereniging)).await
    }

    /// Queues a fetch for every active vereniging with a Recommand connection.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_all() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_with_recommand({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            Self { vereniging }.dispatch().await?;
        }

        Ok(())
    }
}

/// The cache key that marks a requested fetch of `vereniging` as running.
fn running_key(vereniging: VerenigingId) -> String {
    format!("recommand:fetching:{vereniging}")
}

// NOTE: Recommand docs, "Receiving documents", "Best Practices": overlapping polls and webhook
// retries are handled idempotently; one queued fetch per vereniging takes them together.
#[job(name = "recommand.fetch", unique_for = 10.minutes(), timeout = 10.minutes())]
impl RecommandFetch {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    async fn handle(self) -> laravel::Result<()> {
        let fetched = RecommandConnection::fetch(self.vereniging).await;
        // NOTE: no specification governs this: our own design. The mark ends with the fetch,
        // whatever its outcome, so the page stops waiting; the outcome shows on the page itself.
        cache::forget(&running_key(self.vereniging)).await?;
        fetched
    }
}

impl RecommandConnection {
    /// Checks a webhook call for `connection` against its vereniging's secret and queues that
    /// vereniging's fetch. The body is read for the signature only: the fetch asks Recommand.
    ///
    /// # Errors
    ///
    /// Returns a `401` for an unknown connection or a signature that does not match; a
    /// [`encryption::KeyError`], the database's and the queue's error.
    // NOTE: Recommand docs, "Working with webhooks", "Verifying Webhook Signatures": verify the
    // `X-Signature` before parsing; "Receiving documents": fetch the document from the API.
    pub async fn heard(connection: i64, body: &[u8], signature: &str) -> laravel::Result<()> {
        let today = today()?;
        let vereniging = db::query!("SELECT recommand_webhook_vereniging({connection}, {today})")
            .select_as::<VerenigingId>()
            .await?
            .into_iter()
            .next()
            .or_abort(401)?;
        let secret = vereniging
            .scope(async || {
                let found = Self::query()
                    .filter(Self::id.eq(connection) & Self::vereniging_id.eq(vereniging))
                    .first()
                    .await?
                    .or_abort(401)?;
                found.decrypt("webhook_secret", &found.webhook_secret).await
            })
            .await?;
        if !recommand::signed(&secret, body, signature) {
            tracing::warn!("a Recommand webhook call failed its signature check");
            return None.or_abort(401);
        }

        RecommandFetch { vereniging }.dispatch().await.map(drop)
    }

    /// Fetches `vereniging`'s Peppol inbox: each unread document is kept once into Te verwerken as
    /// an uploaded e-invoice is, recorded under Recommand's id, then marked read at Recommand. Each
    /// document is stored in a transaction of its own, so a failure halfway keeps what was stored
    /// and the next fetch takes the rest. The connection keeps how the fetch ended.
    ///
    /// # Errors
    ///
    /// Returns a [`RecommandConnectionError::Recommand`] when Recommand refuses or does not answer,
    /// a [`encryption::KeyError`] and the database's error.
    pub async fn fetch(vereniging: VerenigingId) -> laravel::Result<()> {
        let fetched = Self::fetch_through(vereniging).await;
        if let Err(error) = &fetched
            && let Some(RecommandConnectionError::Recommand(failure)) = error.downcast_ref()
        {
            let fetch_outcome = Some(FetchOutcome::of(failure));
            vereniging
                .scope(async || {
                    let Some(mut connection) = Self::of(vereniging).await? else {
                        return Ok(());
                    };
                    if connection.fetch_outcome == fetch_outcome {
                        return Ok(());
                    }
                    update!(connection { fetch_outcome }).await.map(drop)
                })
                .await?;
        }

        fetched
    }

    async fn fetch_through(vereniging: VerenigingId) -> laravel::Result<()> {
        let Some((access, uploaded_by)) = Self::access(vereniging).await? else {
            return Ok(());
        };
        let failed = RecommandConnectionError::Recommand;
        let documents = recommand::inbox(&access).await.map_err(failed)?;
        for received in &documents {
            let known = vereniging
                .scope(async || {
                    RecommandDocument::query()
                        .filter(
                            RecommandDocument::vereniging_id.eq(vereniging)
                                & RecommandDocument::recommand_id.eq(received.id.as_str()),
                        )
                        .exists()
                        .await
                })
                .await?;
            if !known {
                keep(vereniging, uploaded_by, &access, received).await?;
            }
            recommand::mark_read(&access, &received.id).await.map_err(failed)?;
        }

        let peppol_ids = recommand::peppol_ids(&access).await.map_err(failed)?.join(", ");
        vereniging
            .scope(async || {
                let mut connection = Self::of(vereniging).await?.or_abort(404)?;
                let id = connection.id;
                // NOTE: no specification governs this: our own design. Each fetch registers
                // OpenCash's webhook until one is, so a registration that failed is retried.
                let webhook_id = match connection.webhook_id.take() {
                    Some(webhook) => webhook,
                    None => {
                        let secret = connection
                            .decrypt_text("webhook_secret", &connection.webhook_secret)
                            .await?;
                        // NOTE: the path of `recommand_webhooks::store` in src/routes/api.rs.
                        let url = laravel::url::to(&format!("/api/webhooks/recommand/{id}"));
                        recommand::add_webhook(&access, &url, &secret).await.map_err(failed)?
                    }
                };
                let peppol_id = match peppol_ids.is_empty() {
                    true => None,
                    false => Some(seal(vereniging, id, "peppol_id", peppol_ids.as_bytes()).await?),
                };
                update!(connection {
                    webhook_id: Some(webhook_id),
                    peppol_id,
                    fetched_at: Some(laravel::now()),
                    fetch_outcome: Some(FetchOutcome::Fetched),
                })
                .await?;
                AuditRecord::write(None, AuditAction::RecommandFetched, id, Some(SOURCE)).await
            })
            .await
    }

    /// Spends the refresh token for an access token and keeps the new refresh token, in a
    /// transaction of its own that commits before any other call, under a lock that keeps two
    /// fetches apart. Returns the access with the user that linked, or `None` without a connection
    /// or once Recommand refused the grant, which marks the connection for linking again.
    // NOTE: Recommand docs, "OAuth for apps", "Refreshing": a refresh token presented twice ends
    // the authorization, so the new one is stored before the access is used.
    async fn access(vereniging: VerenigingId) -> laravel::Result<Option<(Access, crate::models::UserId)>> {
        let client_id = client_id()?;
        let refreshed = vereniging
            .scope(async || {
                let Some(mut connection) = Self::query()
                    .filter(Self::vereniging_id.eq(vereniging))
                    .lock_for_update()
                    .first()
                    .await?
                    .filter(|connection| !connection.relink())
                else {
                    return Ok(None);
                };
                let token = connection
                    .decrypt_text("refresh_token", &connection.refresh_token)
                    .await?;
                let tokens = match recommand::refresh(&client_id, &token).await {
                    Ok(tokens) => tokens,
                    Err(error) if error.grant_refused() => {
                        update!(connection {
                            fetch_outcome: Some(FetchOutcome::RefusedToken)
                        })
                        .await?;
                        return Ok(Some(Err(error)));
                    }
                    Err(error) => return Err(RecommandConnectionError::Recommand(error).into()),
                };
                let next = tokens
                    .refresh_token
                    .as_deref()
                    .ok_or(RecommandConnectionError::Recommand(RecommandError::Unreadable(
                        "refresh token",
                    )))?;
                let refresh_token = seal(vereniging, connection.id, "refresh_token", next.as_bytes()).await?;
                let team = connection.team_id.clone();
                let uploaded_by = connection.connected_by;
                update!(connection { refresh_token }).await?;

                Ok(Some(Ok((Access::new(tokens.access_token, team), uploaded_by))))
            })
            .await?;

        match refreshed {
            None => Ok(None),
            Some(Ok(access)) => Ok(Some(access)),
            Some(Err(error)) => Err(RecommandConnectionError::Recommand(error).into()),
        }
    }
}

/// Fetches and keeps one document OpenCash has no record of, and records what became of it. A
/// malware scan or decode slot that is unavailable records nothing, so the next fetch tries again.
async fn keep(
    vereniging: VerenigingId,
    uploaded_by: crate::models::UserId,
    access: &Access,
    received: &Received,
) -> laravel::Result<()> {
    // NOTE: Recommand docs, "Receiving documents", "Best Practices": the inbox also holds other
    // Peppol documents; only an invoice or a credit note is an e-invoice OpenCash reads.
    let read = if matches!(received.kind.as_str(), "invoice" | "creditNote") {
        let xml = recommand::xml(access, &received.id)
            .await
            .map_err(RecommandConnectionError::Recommand)?;
        Some(Document::read_einvoice(format!("peppol-{}.xml", received.id), xml).await)
    } else {
        None
    };
    let read = match read {
        Some(Err(error @ (DocumentError::Busy | DocumentError::ScanUnavailable(_) | DocumentError::Failed(_)))) => {
            return Err(error.into());
        }
        read => read,
    };

    vereniging
        .scope(async || {
            let (outcome, document_id, reason) = match &read {
                None => (ReceivedOutcome::Skipped, None, None),
                Some(Ok(upload)) => {
                    // A savepoint, so a duplicate leaves the transaction usable for the record.
                    let kept = db::transaction(async |_| {
                        Document::keep(vereniging, uploaded_by, None, Some("recommand"), upload, None).await
                    })
                    .await;
                    match kept {
                        Ok(document) => (ReceivedOutcome::Kept, Some(document.id), None),
                        Err(error) if matches!(error.downcast_ref(), Some(DocumentError::Duplicate)) => {
                            (ReceivedOutcome::Duplicate, None, None)
                        }
                        Err(error) => return Err(error),
                    }
                }
                Some(Err(error)) => (ReceivedOutcome::Refused, None, error.message()),
            };
            // The id comes first, because it is bound into the ciphertext.
            let id = db::query!("SELECT nextval('recommand_documents_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?;
            let sender = match &received.sender_id {
                Some(sender) => Some(
                    encryption::encrypt(
                        vereniging,
                        &encryption::record("recommand_documents", id, "sender"),
                        sender.as_bytes(),
                    )
                    .await?,
                ),
                None => None,
            };
            create!(RecommandDocument {
                id,
                vereniging_id: vereniging,
                recommand_id: received.id.clone(),
                outcome,
                document_id,
                reason,
                sender,
            })
            .await
            .map(drop)
        })
        .await
}
