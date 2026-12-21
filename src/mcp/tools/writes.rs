// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What every write tool shares: its idempotency key, and the budget reminder a person confirms.

use std::future::Future;
use std::sync::Arc;

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use rmcp::Json;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::mcp::server::Caller;
use crate::models::{Boekjaar, BudgetWarnings, Kostenplaats, User, VerenigingId};

/// Runs `work` as the caller once per idempotency key of its grant, in one transaction with the
/// key: a retried call returns the stored result, and a refused or failed one leaves no key.
///
/// # Errors
///
/// Returns a message for the client when the vereniging reads only, the key is too long or empty
/// or was used by another tool, or `work` was refused, as [`Caller::run`] does.
// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Tool annotations" (`idempotentHint`); the result holds
// ids only, so the stored row keeps no personal data.
pub async fn once<T, F, Fut>(caller: &Caller, key: String, tool: &'static str, work: F) -> Result<Json<T>, String>
where
    T: Serialize + DeserializeOwned + Send + 'static,
    F: FnOnce(Arc<User>) -> Fut + Send + 'static,
    Fut: Future<Output = laravel::Result<T>> + Send + 'static,
{
    let grant = caller.grant();
    caller
        .run(move |user| async move {
            // A 403 would read as the role's refusal; the client hears that the vereniging reads only.
            if let Some(refusal) = user.vereniging_id.read_only().await? {
                return Err(laravel::Error::new(http::StatusCode::CONFLICT, refusal));
            }
            if key.is_empty() || key.chars().count() > 100 {
                return Err(InvalidInput::new().with("idempotency_key", "length").into());
            }
            db::transaction(async |_| {
                let fresh = db::query!(
                    "INSERT INTO mcp_writes (grant_id, key, tool) VALUES ({grant}, {key}, {tool})
                     ON CONFLICT (grant_id, key) DO NOTHING RETURNING id"
                )
                .select_as::<i64>()
                .await?;
                if fresh.is_empty() {
                    let (used_by, result) =
                        db::query!("SELECT tool, result FROM mcp_writes WHERE grant_id = {grant} AND key = {key}")
                            .select_as::<(String, Option<Value>)>()
                            .await?
                            .into_iter()
                            .next()
                            .or_abort(500)?;
                    if used_by != tool {
                        return Err(InvalidInput::new().with("idempotency_key", "usedByAnotherTool").into());
                    }
                    return Ok(serde_json::from_value(result.or_abort(500)?)?);
                }
                let done = work(user).await?;
                let result = serde_json::to_value(&done)?;
                db::query!("UPDATE mcp_writes SET result = {result} WHERE grant_id = {grant} AND key = {key}")
                    .statement()
                    .await?;
                Ok(done)
            })
            .await
            .map(Json)
        })
        .await
}

/// Runs `work`, and refuses it unless `confirmed` when it brings a kostenplaats of the boekjaar
/// that holds `on` to its warning threshold or over its begroting, as the booking form warns.
///
/// # Errors
///
/// Returns a validation error on `field`, the argument that confirms the reminder with a reason,
/// naming the kostenplaatsen; it rolls `work` back in the caller's transaction. Also returns the
/// errors of `work`.
// NOTE: people decide, OpenCash reminds (docs/ARCHITECTURE.md 4.5, the owner's answer on #391):
// the app shows the warning and books on; a client confirms it with a reason instead.
pub async fn reminded<T>(
    vereniging: VerenigingId,
    on: Date,
    confirmed: bool,
    field: &'static str,
    work: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    let boekjaar = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::starts_on.le(on) & Boekjaar::ends_on.ge(on))
        .first()
        .await?;
    let (Some(boekjaar), false) = (boekjaar, confirmed) else {
        return work.await;
    };
    let before = BudgetWarnings::of(&boekjaar).await?;
    let done = work.await?;
    let after = BudgetWarnings::of(&boekjaar).await?;
    let labels = Kostenplaats::labels(vereniging).await?;
    let mut warned: Vec<&str> = after
        .lasten
        .keys()
        .filter(|id| after.of_kostenplaats(**id) > before.of_kostenplaats(**id))
        .filter_map(|id| labels.get(id).map(String::as_str))
        .collect();
    if warned.is_empty() {
        return Ok(done);
    }
    warned.sort_unstable();
    Err(InvalidInput::new()
        .with(
            field,
            format!(
                "budget: this reaches the warning threshold or goes over the begroting of {}; call again with \
                 {field} set to the reason to book it anyway",
                warned.join(", ")
            ),
        )
        .into())
}
