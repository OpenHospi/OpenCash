// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::time::Duration;

use laravel::cache;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::SignedDuration;

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, BankStatement, ForeignLine, PontoAccount, PontoConnection, PontoConnectionError,
    ReadOutcome, VerenigingId, today,
};
use crate::ponto::{Access, PontoClient, PontoError, PontoLine, SynchronizationStatus, WebhookKeys};

/// The source an audit record names for a read on the schedule.
const SCHEDULE: &str = "ponto-read";
/// How long a read may run, so a mark of a read that never ended lapses with it.
const JOB_TIMEOUT: SignedDuration = SignedDuration::from_mins(10);
/// How long a read the penningmeester asked for waits on Ponto's synchronization with the bank.
const SYNCHRONIZATION_WAIT: Duration = Duration::from_secs(60);
/// The cache key of the API Hub's webhook keys.
const WEBHOOK_KEYS: &str = "ponto:webhook-keys";
/// The cache key that marks a fetch of the webhook keys for an unknown `kid` in the last minute.
const WEBHOOK_KEYS_FETCHED: &str = "ponto:webhook-keys:fetched";

/// The read of one vereniging's bank accounts through Ponto Connect: on the schedule, or at the
/// request of a penningmeester using OpenCash, whose IP address Ponto then asks for. It waits on
/// the queue with the vereniging's id and that address only.
#[derive(Debug, Queueable)]
pub struct PontoRead {
    pub vereniging: VerenigingId,
    /// The address of the penningmeester who asked, for a synchronization with the bank first.
    pub customer_ip: Option<String>,
}

impl PontoRead {
    /// Queues a read with a synchronization for the penningmeester at `customer_ip`, which the
    /// Ponto page shows as running until it ends.
    ///
    /// # Errors
    ///
    /// Returns the cache's or the queue's error.
    pub async fn requested(vereniging: VerenigingId, customer_ip: String) -> laravel::Result<()> {
        cache::put(&running_key(vereniging), true, JOB_TIMEOUT).await?;
        Self {
            vereniging,
            customer_ip: Some(customer_ip),
        }
        .dispatch()
        .await
        .map(drop)
    }

    /// Returns whether a read the penningmeester asked for is waiting or running.
    ///
    /// # Errors
    ///
    /// Returns the cache's error.
    pub async fn running(vereniging: VerenigingId) -> laravel::Result<bool> {
        cache::has(&running_key(vereniging)).await
    }

    /// Queues a read for every active vereniging with a Ponto connection.
    ///
    /// # Errors
    ///
    /// Returns the database's or the queue's error.
    pub async fn dispatch_all() -> laravel::Result<()> {
        let today = today()?;
        let due = db::query!("SELECT verenigingen_with_ponto({today})")
            .select_as::<VerenigingId>()
            .await?;
        for vereniging in due {
            Self {
                vereniging,
                customer_ip: None,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}

impl PontoConnection {
    /// Checks a call of Ponto's webhooks and queues a read of the vereniging whose organisation it
    /// names. The read asks Ponto itself, so the call's event only says when; a replayed call, an
    /// event of no linked organisation and one outside Ponto Connect do nothing.
    ///
    /// # Errors
    ///
    /// Aborts with 401 for a call that fails its signature check, and returns the API Hub's, the
    /// cache's, the database's or the queue's error.
    // NOTE: Isabel API Hub webhooks, "Handling webhooks" and "Key Rotation": the keys may be kept
    // for an hour, a `jti` seen before is a replay, and the event carries ids only.
    pub async fn heard(body: &[u8], signature: &str) -> laravel::Result<()> {
        let ponto = laravel::resolve::<PontoClient>().await?;
        if !ponto.enabled() {
            return None.or_abort(404);
        }
        let keys: WebhookKeys = cache::remember(WEBHOOK_KEYS, 1.hour(), async || {
            Ok(ponto.webhook_keys().await.map_err(PontoConnectionError::Ponto)?)
        })
        .await?;
        let mut checked = ponto.webhook(&keys, body, signature);
        // NOTE: Isabel API Hub webhooks, "Key Rotation": the keys rotate, so a `kid` the kept set
        // lacks fetches them once more; at most once a minute, so forged calls cannot make OpenCash
        // call the API Hub on every request.
        if matches!(checked, Err(PontoError::Unsigned("kid")))
            && cache::add(WEBHOOK_KEYS_FETCHED, true, 1.minute()).await?
        {
            let keys = ponto.webhook_keys().await.map_err(PontoConnectionError::Ponto)?;
            checked = ponto.webhook(&keys, body, signature);
            cache::put(WEBHOOK_KEYS, &keys, 1.hour()).await?;
        }
        let webhook = match checked {
            Err(PontoError::Unsigned(check)) => {
                tracing::warn!(check, "a Ponto webhook call failed its signature check");
                return None.or_abort(401);
            }
            checked => checked.map_err(PontoConnectionError::Ponto)?,
        };
        let left = webhook.expires - laravel::now().timestamp().as_second();
        let first = cache::add(
            &format!("ponto:webhook:{}", webhook.id),
            true,
            SignedDuration::from_secs(left.max(0) + 60),
        )
        .await?;
        let Some(organization) = webhook
            .organization
            .filter(|_| first && webhook.kind.starts_with("pontoConnect."))
        else {
            return Ok(());
        };

        let today = today()?;
        let found = db::query!("SELECT ponto_webhook_vereniging({organization}, {today})")
            .select_as::<VerenigingId>()
            .await?;
        let Some(vereniging) = found.into_iter().next() else {
            return Ok(());
        };
        // NOTE: Ponto Connect v2 services, "Disabled Integrations": a blocked organisation gets "an
        // explicit error code" the reference does not name, so the signed event marks it, and a
        // read would only be refused.
        if webhook.kind == "pontoConnect.organization.blocked" {
            return vereniging
                .scope(async || {
                    let mut connection = Self::of(vereniging).await?.or_abort(404)?;
                    update!(connection {
                        read_outcome: Some(ReadOutcome::Blocked)
                    })
                    .await
                    .map(drop)
                })
                .await;
        }
        PontoRead {
            vereniging,
            customer_ip: None,
        }
        .dispatch()
        .await
        .map(drop)
    }
}

// NOTE: Ponto Connect v2 services, "Synchronizations": Ponto synchronizes four times a day by
// itself; one queued read per vereniging takes the schedule and a request together, and the next
// scheduled read retries a failure.
/// The cache key that marks a requested read of `vereniging` as running.
fn running_key(vereniging: VerenigingId) -> String {
    format!("ponto:reading:{vereniging}")
}

#[job(name = "ponto.read", unique_for = 10.minutes(), timeout = 10.minutes())]
impl PontoRead {
    fn unique_id(&self) -> VerenigingId {
        self.vereniging
    }

    async fn handle(self) -> laravel::Result<()> {
        let read = PontoConnection::read(self.vereniging, self.customer_ip.as_deref()).await;
        // NOTE: no specification governs this: our own design. The mark ends with the read,
        // whatever its outcome, so the page stops waiting; the outcome shows on the page itself.
        cache::forget(&running_key(self.vereniging)).await?;
        read
    }
}

impl PontoConnection {
    /// Reads `vereniging`'s accounts and the new booked lines of each account linked to a bank
    /// account, from its first day; with `customer_ip`, Ponto first synchronizes them with the
    /// bank. Each account's lines are stored in a transaction of their own, so a failure halfway
    /// keeps what was stored and the next read takes the rest. The connection keeps how the read
    /// ended, so the pages say why reading stopped.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoConnectionError::Ponto`] when Ponto refuses or does not answer, a
    /// [`encryption::KeyError`] and the database's error.
    pub async fn read(vereniging: VerenigingId, customer_ip: Option<&str>) -> laravel::Result<()> {
        let read = Self::read_through(vereniging, customer_ip).await;
        if let Err(error) = &read
            && let Some(PontoConnectionError::Ponto(failure)) = error.downcast_ref()
        {
            vereniging
                .scope(async || {
                    let Some(mut connection) = Self::of(vereniging).await? else {
                        return Ok(());
                    };
                    let read_outcome = ReadOutcome::of(failure, connection.read_outcome);
                    if read_outcome.is_none() || read_outcome == connection.read_outcome {
                        return Ok(());
                    }
                    update!(connection { read_outcome }).await.map(drop)
                })
                .await?;
        }

        read
    }

    /// Reads as [`PontoConnection::read`] describes, and records a read that went through.
    async fn read_through(vereniging: VerenigingId, customer_ip: Option<&str>) -> laravel::Result<()> {
        let ponto = laravel::resolve::<PontoClient>().await?;
        if !ponto.enabled() {
            return Ok(());
        }
        let Some(access) = Self::access(vereniging, &ponto).await? else {
            return Ok(());
        };
        let mut linked = Self::list(vereniging, &ponto, &access).await?;
        if let Some(ip) = customer_ip {
            synchronize(&ponto, &access, &linked, ip).await?;
            linked = Self::list(vereniging, &ponto, &access).await?;
        }
        for account in &linked {
            let (Some(bank), Some(starts_on)) = (account.bank_account_id, account.starts_on) else {
                continue;
            };
            let transactions = ponto
                .transactions(&access, &account.ponto_account_id.to_string())
                .await
                .map_err(PontoConnectionError::Ponto)?;
            let mut lines = Vec::with_capacity(transactions.len());
            let mut foreign = Vec::new();
            for transaction in &transactions {
                match transaction.to_line().map_err(PontoConnectionError::Ponto)? {
                    Some(PontoLine::Euro(line)) => lines.push(line),
                    Some(PontoLine::Foreign(line)) => foreign.push(line),
                    None => {}
                }
            }
            // NOTE: decision of 2026-12-20 on #1124: a line in another currency waits for the
            // penningmeester, so the read goes on.
            vereniging
                .scope(async || {
                    BankStatement::store_read(vereniging, bank, starts_on, &lines, SCHEDULE).await?;
                    ForeignLine::store_read(vereniging, bank, starts_on, &foreign, SCHEDULE).await
                })
                .await?;
        }

        vereniging
            .scope(async || {
                let mut connection = Self::of(vereniging).await?.or_abort(404)?;
                let id = connection.id;
                update!(connection {
                    read_at: Some(laravel::now()),
                    read_outcome: Some(ReadOutcome::Read),
                })
                .await?;
                AuditRecord::write(None, AuditAction::PontoRead, id, Some(SCHEDULE)).await
            })
            .await
    }

    /// Spends the refresh token for an access token and keeps the new refresh token, in a
    /// transaction of its own that commits before any other call, under a lock that keeps two reads
    /// apart. Returns `None` without a connection, or once Ponto refused the token, which marks the
    /// connection for a renewed consent.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoConnectionError::Ponto`] when Ponto refuses or does not answer, a
    /// [`encryption::KeyError`] and the database's error.
    // NOTE: Ponto Connect v2 services, "Token Basics": a refresh token works once, and the one
    // issued with it replaces it; RFC 6749 section 5.2: `invalid_grant` for a revoked or expired
    // grant.
    pub async fn access(vereniging: VerenigingId, ponto: &PontoClient) -> laravel::Result<Option<Access>> {
        let refreshed = vereniging
            .scope(async || {
                let Some(mut connection) = Self::query()
                    .filter(Self::vereniging_id.eq(vereniging))
                    .lock_for_update()
                    .first()
                    .await?
                    .filter(|connection| !connection.reauthorize())
                else {
                    return Ok(None);
                };
                let token = connection.decrypt_refresh_token().await?;
                let tokens = match ponto.refresh(&token).await {
                    Ok(tokens) => tokens,
                    Err(error) if error.grant_refused() => {
                        update!(connection {
                            read_outcome: Some(ReadOutcome::RefusedToken)
                        })
                        .await?;
                        return Ok(Some(Err(error)));
                    }
                    Err(error) => return Err(PontoConnectionError::Ponto(error).into()),
                };
                let next = tokens
                    .refresh_token
                    .as_deref()
                    .ok_or(PontoConnectionError::Ponto(PontoError::Unreadable("refresh token")))?;
                let refresh_token = encryption::encrypt(
                    vereniging,
                    &encryption::record("ponto_connections", connection.id, "refresh_token"),
                    next.as_bytes(),
                )
                .await?;
                update!(connection { refresh_token }).await?;

                Ok(Some(Ok(Access::new(tokens.access_token))))
            })
            .await?;

        match refreshed {
            None => Ok(None),
            Some(Ok(access)) => Ok(Some(access)),
            Some(Err(error)) => Err(PontoConnectionError::Ponto(error).into()),
        }
    }

    /// Reads the integration's accounts from Ponto, brings the stored ones in line, and returns them.
    async fn list(
        vereniging: VerenigingId,
        ponto: &PontoClient,
        access: &Access,
    ) -> laravel::Result<Vec<PontoAccount>> {
        let listed = ponto.accounts(access).await.map_err(PontoConnectionError::Ponto)?;

        vereniging
            .scope(async || {
                let connection = Self::of(vereniging).await?.or_abort(404)?;
                PontoAccount::sync(&connection, &listed).await?;
                PontoAccount::of(vereniging).await
            })
            .await
    }
}

/// Asks Ponto to synchronize each linked account's details and transactions with the bank, and
/// waits for them up to [`SYNCHRONIZATION_WAIT`]. A refusal (another synchronization within 5
/// minutes, or 50 that day) or a failed synchronization leaves the read with what Ponto holds.
// NOTE: Ponto Connect v2 services, "Initiating a synchronization request from your software":
// create the synchronization, then read its state until it succeeds before listing again.
async fn synchronize(ponto: &PontoClient, access: &Access, accounts: &[PontoAccount], ip: &str) -> laravel::Result<()> {
    let mut started = Vec::new();
    for account in accounts.iter().filter(|account| account.bank_account_id.is_some()) {
        let id = account.ponto_account_id.to_string();
        for subtype in ["accountDetails", "accountTransactions"] {
            match ponto.synchronize(access, &id, subtype, ip).await {
                Ok(synchronization) => started.push(synchronization),
                // NOTE: reliability.md, "Fail loud, never guess": a refused synchronization still
                // leaves Ponto's last data, which the read takes; the warning names the status.
                Err(error @ PontoError::Refused { .. }) => {
                    tracing::warn!(error = %error, "Ponto refused a synchronization");
                }
                Err(error) => return Err(PontoConnectionError::Ponto(error).into()),
            }
        }
    }
    let deadline = tokio::time::Instant::now() + SYNCHRONIZATION_WAIT;
    while !started.is_empty() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let mut waiting = Vec::new();
        for synchronization in started {
            match ponto
                .synchronization(access, &synchronization)
                .await
                .map_err(PontoConnectionError::Ponto)?
            {
                SynchronizationStatus::Pending | SynchronizationStatus::Running => waiting.push(synchronization),
                SynchronizationStatus::Success | SynchronizationStatus::Error(_) => {}
            }
        }
        started = waiting;
    }

    Ok(())
}
