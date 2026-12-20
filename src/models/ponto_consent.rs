// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The end of the bank's consent to read an account through Ponto: a banner from 14 days before,
//! and the daily check whose mail [`PontoConsentNotice`] sends (#181, decision of 2026-12-19).

use jiff::SignedDuration;
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::mail::PontoConsentNotice;
use crate::models::{IntegrationPolicy, PontoAccount, PontoConnection, ReadOutcome, User, VerenigingId, today};

/// How long before the consent ends the banner shows and Koppelingen asks for attention.
pub const BANNER: SignedDuration = SignedDuration::from_hours(14 * 24);

/// A consent that ends soon or ended, for the banner that offers to renew it.
#[derive(Debug)]
pub struct PontoConsent {
    /// The first end among the linked accounts; `None` once Ponto refused the refresh token.
    pub ends_at: Option<Timestamp>,
    /// The linked account whose consent ends first, renewed at Ponto; `None` when only linking again
    /// renews it.
    pub account: Option<i64>,
    /// Whether reading stopped.
    pub lapsed: bool,
}

impl PontoConsent {
    /// Returns the consent of `vereniging` when it ends within `within` or ended. Runs inside the
    /// vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: Ponto Connect v2 API reference, "Account": `authorizationExpirationExpectedAt` is "when the
    // authorization towards the account is expected to end".
    pub async fn due(vereniging: VerenigingId, within: SignedDuration) -> laravel::Result<Option<Self>> {
        let Some(connection) = PontoConnection::of(vereniging).await? else {
            return Ok(None);
        };
        if connection.reauthorize() {
            return Ok(Some(Self {
                ends_at: None,
                account: None,
                lapsed: true,
            }));
        }
        let first = PontoAccount::query()
            .filter(
                PontoAccount::vereniging_id.eq(vereniging)
                    & PontoAccount::bank_account_id.is_not_null()
                    & PontoAccount::authorization_expires_at.is_not_null(),
            )
            .order_by(PontoAccount::authorization_expires_at)
            .first()
            .await?;
        let now = laravel::now().timestamp();
        Ok(first.and_then(|account| {
            let ends_at = account.authorization_expires_at?;
            (ends_at <= now.checked_add(within).ok()?).then(|| Self {
                ends_at: Some(ends_at),
                account: Some(account.id),
                lapsed: ends_at <= now,
            })
        }))
    }

    /// Returns the banner's props for `user`, only someone who may act on Ponto: the consent that
    /// ends within 14 days or ended, and why the last read stopped when Ponto blocked the
    /// organisation, did not answer or refused it, with the time of the last read that went through.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn banner(user: &User) -> laravel::Result<Option<Value>> {
        if !user.can(IntegrationPolicy::connect, ()).await? {
            return Ok(None);
        }
        let vereniging = user.vereniging_id;
        let Some(connection) = PontoConnection::of(vereniging).await? else {
            return Ok(None);
        };
        let consent = Self::due(vereniging, BANNER).await?;
        let stopped = connection.read_outcome.filter(|outcome| {
            matches!(
                outcome,
                ReadOutcome::Blocked
                    | ReadOutcome::Unreachable
                    | ReadOutcome::Unreadable
                    | ReadOutcome::ForeignCurrency
                    | ReadOutcome::Refused
            )
        });
        if consent.is_none() && stopped.is_none() {
            return Ok(None);
        }

        Ok(Some(json!({
            "endsAt": consent.as_ref().and_then(|consent| consent.ends_at),
            "account": consent.as_ref().and_then(|consent| consent.account),
            "lapsed": consent.as_ref().is_some_and(|consent| consent.lapsed),
            "stopped": stopped,
            "readAt": connection.read_at,
        })))
    }
}

/// Queues the consent check of every active vereniging with a Ponto connection.
///
/// # Errors
///
/// Returns the database's or the queue's error.
pub async fn notify_due() -> laravel::Result<()> {
    let today = today()?;
    let due = db::query!("SELECT verenigingen_with_ponto({today})")
        .select_as::<VerenigingId>()
        .await?;
    for vereniging in due {
        PontoConsentNotice { vereniging }.dispatch().await?;
    }

    Ok(())
}
