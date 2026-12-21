// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What every write tool shares: its idempotency key bound to its arguments, and the budget
//! reminder a person confirms.

use std::future::Future;
use std::io::{self, Write as _};
use std::sync::Arc;

use aws_lc_rs::digest::{Context, SHA256, digest};

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use rmcp::Json;
use rmcp::model::JsonObject;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::mcp::GRANT_LIFETIME;
use crate::mcp::server::Caller;
use crate::models::{Boekjaar, BudgetWarnings, Kostenplaats, User, VerenigingId};

/// Runs `work` as the caller once per idempotency key of its grant, in one transaction with the
/// key: a retried call with the same arguments returns the stored result, and a refused or failed
/// one leaves no key.
///
/// # Errors
///
/// Returns a message for the client when the vereniging reads only, the key is too long or empty,
/// was used by another tool or with other arguments, or `work` was refused, as [`Caller::run`] does.
// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Tool annotations" (`idempotentHint`); ASVS 5.0 2.3.3: a
// key reused for other arguments is refused, never answered with the first call's result. The key
// is kept as its SHA-256 and the result holds ids only, so the row keeps no personal data.
pub async fn once<T, F, Fut>(caller: &Caller, key: String, tool: &'static str, work: F) -> Result<Json<T>, String>
where
    T: Serialize + DeserializeOwned + Send + 'static,
    F: FnOnce(Arc<User>) -> Fut + Send + 'static,
    Fut: Future<Output = laravel::Result<T>> + Send + 'static,
{
    let grant = caller.grant();
    let arguments = caller.arguments();
    caller
        .run(move |user| async move {
            // A 403 would read as the role's refusal; the client hears that the vereniging reads only.
            if let Some(refusal) = user.vereniging_id.read_only().await? {
                return Err(laravel::Error::new(http::StatusCode::CONFLICT, refusal));
            }
            if key.is_empty() || key.chars().count() > 100 {
                return Err(InvalidInput::new().with("idempotency_key", "length").into());
            }
            let arguments = arguments.or_abort(500)?;
            let key = digest(&SHA256, key.as_bytes()).as_ref().to_vec();
            db::transaction(async |_| {
                let fresh = db::query!(
                    "INSERT INTO mcp_writes (grant_id, key_hash, tool, arguments_hash)
                     VALUES ({grant}, {key}, {tool}, {arguments})
                     ON CONFLICT (grant_id, key_hash) DO NOTHING RETURNING id"
                )
                .select_as::<i64>()
                .await?;
                if fresh.is_empty() {
                    let (used_by, used_with, result) = db::query!(
                        "SELECT tool, arguments_hash, result FROM mcp_writes
                          WHERE grant_id = {grant} AND key_hash = {key}"
                    )
                    .select_as::<(String, Vec<u8>, Option<Value>)>()
                    .await?
                    .into_iter()
                    .next()
                    .or_abort(500)?;
                    if used_by != tool {
                        return Err(InvalidInput::new().with("idempotency_key", "usedByAnotherTool").into());
                    }
                    if used_with != arguments {
                        return Err(InvalidInput::new()
                            .with("idempotency_key", "usedWithOtherArguments")
                            .into());
                    }
                    return Ok(serde_json::from_value(result.or_abort(500)?)?);
                }
                let done = work(user).await?;
                let result = serde_json::to_value(&done)?;
                db::query!("UPDATE mcp_writes SET result = {result} WHERE grant_id = {grant} AND key_hash = {key}")
                    .statement()
                    .await?;
                Ok(done)
            })
            .await
            .map(Json)
        })
        .await
}

/// The SHA-256 of a tool call's arguments in a canonical form, without its idempotency key: object
/// members sorted by name and those that are `null` left out, as an absent optional argument is.
#[must_use]
pub fn arguments_hash(arguments: &JsonObject) -> Vec<u8> {
    let mut digest = Digest(Context::new(&SHA256));
    let members = arguments.iter().filter(|(name, _)| *name != "idempotency_key");
    // Writing into a digest cannot fail.
    let _ = canonical_object(members, &mut digest);
    digest.0.finish().as_ref().to_vec()
}

/// A SHA-256 being computed, written to as a stream.
struct Digest(Context);

impl io::Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Writes `value` with every object's members sorted by name and its `null` members left out.
fn canonical(value: &Value, out: &mut Digest) -> io::Result<()> {
    match value {
        Value::Object(members) => canonical_object(members.iter(), out),
        Value::Array(items) => {
            out.write_all(b"[")?;
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.write_all(b",")?;
                }
                canonical(item, out)?;
            }
            out.write_all(b"]")
        }
        leaf => serde_json::to_writer(out, leaf).map_err(io::Error::from),
    }
}

fn canonical_object<'a>(members: impl Iterator<Item = (&'a String, &'a Value)>, out: &mut Digest) -> io::Result<()> {
    let mut members: Vec<_> = members.filter(|(_, value)| !value.is_null()).collect();
    members.sort_unstable_by_key(|(name, _)| *name);
    out.write_all(b"{")?;
    for (at, (name, value)) in members.into_iter().enumerate() {
        if at > 0 {
            out.write_all(b",")?;
        }
        serde_json::to_writer(&mut *out, name)?;
        out.write_all(b":")?;
        canonical(value, out)?;
    }
    out.write_all(b"}")
}

/// Deletes the writes older than a grant lives, for every vereniging: no client can retry them.
///
/// # Errors
///
/// Returns the database's error.
pub async fn prune() -> laravel::Result<()> {
    let before = laravel::now().timestamp() - GRANT_LIFETIME;
    db::query!("SELECT prune_mcp_writes({before})").scalar::<i64>().await?;

    Ok(())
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
