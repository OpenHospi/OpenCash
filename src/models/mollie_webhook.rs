// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie webhook subscription of a connection, and the signed call that starts its pull
//! sooner (`docs/ARCHITECTURE.md` 5.1). The pull is the source of truth: a call is never read for
//! its content, so a missed, repeated or forged one costs time at most, never a booking.

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};

use crate::encryption;
use crate::models::boekjaar::today;
use crate::models::mollie_connection::seal;
use crate::models::{MollieConnection, MollieConnectionError, MollieTransaction, VerenigingId};
use crate::mollie::{self, Access, MollieError};

impl MollieConnection {
    /// Subscribes `url` to Mollie's payment and balance events for this connection and keeps the
    /// signing secret, after removing every earlier subscription to `url` or of this connection.
    ///
    /// # Errors
    ///
    /// Returns a [`MollieConnectionError::Mollie`] when Mollie refuses or does not answer, a
    /// [`KeyError`](crate::encryption::KeyError) and the database's error.
    // NOTE: Mollie docs `reference/webhooks-new.md`, "Limits": an organisation holds at most three
    // subscriptions (two in test mode), so one left by a reconnect or a lost answer goes first.
    pub async fn subscribe(&mut self, access: &Access, url: &str) -> laravel::Result<()> {
        let existing = mollie::webhooks(access).await.map_err(MollieConnectionError::from)?;
        let earlier = existing
            .iter()
            .filter(|webhook| webhook.url == url || self.webhook_id.as_deref() == Some(webhook.id.as_str()));
        for webhook in earlier {
            mollie::delete_webhook(access, &webhook.id)
                .await
                .map_err(MollieConnectionError::from)?;
        }
        let webhook = mollie::create_webhook(access, url)
            .await
            .map_err(MollieConnectionError::from)?;
        let secret = webhook.webhook_secret.as_deref().unwrap_or_default();
        let sealed = seal(self.vereniging_id, self.id, "webhook_secret", secret.as_bytes()).await?;
        update!(self {
            webhook_id: Some(webhook.id),
            webhook_secret: Some(sealed),
        })
        .await?;

        Ok(())
    }

    /// Removes the connection's webhook subscription at Mollie, if it has one. An authorization
    /// the merchant revoked already leaves nothing OpenCash can reach.
    ///
    /// # Errors
    ///
    /// Returns a [`MollieConnectionError::Mollie`] when Mollie cannot be reached, and the errors
    /// of [`MollieConnection::access`].
    pub(super) async fn unsubscribe(&mut self) -> laravel::Result<()> {
        let Some(webhook) = self.webhook_id.take() else {
            return Ok(());
        };
        let access = match self.access().await {
            Ok(access) => access,
            Err(error)
                if matches!(
                    error.downcast_ref::<MollieConnectionError>(),
                    Some(MollieConnectionError::Mollie(MollieError::Refused(_)))
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        mollie::delete_webhook(&access, &webhook)
            .await
            .map_err(MollieConnectionError::from)?;

        Ok(())
    }

    /// Checks a webhook call for `connection` against the signing secret of its vereniging and
    /// queues that vereniging's pull. The body is read for the signature only.
    ///
    /// # Errors
    ///
    /// Returns a `401` for an unknown connection, one without a subscription or the pull, or a
    /// signature that does not match; a [`KeyError`](crate::encryption::KeyError), the database's
    /// and the queue's error.
    // NOTE: Mollie docs `reference/webhooks-new.md`, "Set up webhook signature verification":
    // every delivery carries `X-Mollie-Signature`, which must be checked against spoofing.
    pub async fn heard<'a>(
        connection: i64,
        body: &[u8],
        signatures: impl IntoIterator<Item = &'a str>,
    ) -> laravel::Result<()> {
        let today = today()?;
        let vereniging = db::query!("SELECT mollie_webhook_vereniging({connection}, {today})")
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
                let sealed = found.webhook_secret.as_deref().or_abort(401)?;
                encryption::decrypt(
                    vereniging,
                    &encryption::record("mollie_connections", found.id, "webhook_secret"),
                    sealed,
                )
                .await
            })
            .await?;
        mollie::signed(&secret, body, signatures).then_some(()).or_abort(401)?;

        MolliePull { vereniging }.dispatch().await?;

        Ok(())
    }
}

/// The job a webhook queues: the pull of one vereniging, sooner than the schedule. It waits on
/// the queue with the vereniging's id only.
#[derive(Debug, Queueable)]
pub struct MolliePull {
    pub vereniging: VerenigingId,
}

// NOTE: Mollie docs `reference/webhooks-new.md`, "Retry schema": one change may bring several
// calls; one queued pull per vereniging takes them all, and the scheduled pull retries a failure.
#[job(name = "mollie.pull", unique_for = 15.minutes(), timeout = 10.minutes())]
impl MolliePull {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    async fn handle(self) -> laravel::Result<()> {
        MollieTransaction::pull(self.vereniging).await
    }
}
