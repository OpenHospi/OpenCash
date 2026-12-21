// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Anchors the head of every audit chain in OpenBao, where the app's token can add an anchor but
//! never change or remove one. Neither the database's owner nor root on the app server can then
//! remove the newest records of a chain, or rewrite them, without a check failing on an anchor.
//!
//! An anchor is a key of OpenBao's KV engine at `audit-anchors/<chain>/<seq>-<hash>`; one list
//! request returns every anchor of a chain. Anchors stay after a vereniging leaves: they hold a
//! number and a hash of ids, and the token that may delete keys gets no right on them, so root on
//! the app server cannot wipe them either. An anchored vereniging that no longer exists must have
//! left through the exit or rejection deletion: the admin chain keeps its record, and its Transit
//! key is gone from OpenBao. Root on the app server holds the deletion token and can still delete
//! a key, but that deletion stays in the audit log of the OpenBao server, out of its reach.
//!
//! The platform-wide checks run as the admin's database user, so no tenant request can list the
//! verenigingen or read the admin chain.

use std::fmt;
use std::time::Duration;

use laravel::db;
use laravel::errors::Status;
use laravel::http::client;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::config::database::ADMIN_CONNECTION;
use crate::config::services::OpenBao;
use crate::encryption;
use crate::models::VerenigingId;
use crate::outbound::{self, Unanswered};

/// The KV version 1 engine of the anchors on the OpenBao server (`docs/operations/openbao.md`).
const MOUNT: &str = "audit-anchors";
/// The most a list of anchors may hold: about 90,000 anchors of one chain.
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// How long OpenCash waits for a whole answer of OpenBao.
const ANSWER_TIME: Duration = Duration::from_secs(10);

/// One hash chain of audit records.
#[derive(Clone, Copy, Debug)]
pub enum Chain {
    /// The `audit_records` of one vereniging.
    Vereniging(VerenigingId),
    /// The `admin_audit_records` of the platform.
    Admin,
}

impl fmt::Display for Chain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vereniging(id) => write!(f, "vereniging-{id}"),
            Self::Admin => f.write_str("admin"),
        }
    }
}

/// Why a chain could not be checked or anchored.
#[derive(Debug, thiserror::Error, Status)]
pub enum AnchorError {
    #[error("the audit chain {0} breaks at record {1}")]
    Broken(Chain, i64),
    #[error("the database answered no check of the audit chain {0}")]
    Unchecked(Chain),
    #[error("OpenBao cannot be reached for the audit anchors")]
    #[status(503)]
    Unreachable(#[from] Unanswered),
    #[error("OpenBao refused the audit anchors with status {0}")]
    Refused(u16),
    #[error("OpenBao listed an audit anchor that is no seq and hash: {0}")]
    Malformed(String),
    #[error("the audit chain {0} is anchored, but its vereniging is gone without an exit deletion")]
    Vanished(Chain),
}

/// What a check of a chain found.
#[derive(Debug, db::FromRow)]
pub struct Check {
    /// How many records the chain holds.
    pub records: i64,
    /// The seq of the newest record.
    pub head_seq: Option<i64>,
    /// The hash of the newest record, in hex.
    pub head_hash: Option<String>,
    /// The first record whose link to the one before, or whose anchor, does not hold.
    pub broken: Option<i64>,
}

/// An anchored vereniging that no longer exists.
#[derive(db::FromRow)]
struct Departed {
    id: VerenigingId,
    /// Whether the admin chain records the deletion of its key.
    key_deleted: bool,
}

#[derive(Deserialize)]
struct Listed {
    data: Keys,
}

#[derive(Deserialize)]
struct Keys {
    keys: Vec<String>,
}

/// Walks a chain and compares it with every anchor of it in OpenBao.
///
/// # Errors
///
/// Returns an [`AnchorError`] when OpenBao does not list the anchors, and the database's error.
pub async fn check(chain: Chain) -> laravel::Result<Check> {
    let anchors: serde_json::Value = anchors(chain)
        .await?
        .into_iter()
        .map(|(seq, hash)| json!({ "seq": seq, "hash": hash }))
        .collect();
    let check = match chain {
        Chain::Vereniging(id) => {
            id.scope(async || {
                db::query!("SELECT * FROM audit_chain_check({anchors})")
                    .select_one_as::<Check>()
                    .await
            })
            .await?
        }
        Chain::Admin => {
            db::using_connection(ADMIN_CONNECTION, async {
                db::query!("SELECT * FROM admin_audit_chain_check({anchors})")
                    .select_one_as::<Check>()
                    .await
            })
            .await?
        }
    };

    Ok(check.ok_or(AnchorError::Unchecked(chain))?)
}

/// Checks a chain and anchors its head when it moved since the newest anchor.
///
/// # Errors
///
/// Returns [`AnchorError::Broken`] for a chain that does not hold, which is then not anchored; an
/// [`AnchorError`] when OpenBao refuses or cannot be reached, and the database's error.
pub async fn anchor(chain: Chain) -> laravel::Result<Check> {
    let newest = anchors(chain).await?.into_iter().map(|(seq, _)| seq).max();
    let check = check(chain).await?;
    if let Some(seq) = check.broken {
        return Err(AnchorError::Broken(chain, seq).into());
    }
    if let (Some(seq), Some(hash)) = (check.head_seq, &check.head_hash)
        && newest.is_none_or(|newest| seq > newest)
    {
        let config = laravel::config();
        let bao = config.section::<OpenBao>();
        let request = client::post(format!("{}/v1/{MOUNT}/{chain}/{seq}-{hash}", bao.address))
            .token(&bao.token)
            .json(json!({ "seq": seq }));
        let response = outbound::read(request, MAX_BYTES, ANSWER_TIME)
            .await
            .map_err(AnchorError::from)?;
        if !response.successful() {
            return Err(AnchorError::Refused(response.status.as_u16()).into());
        }
    }

    Ok(check)
}

/// Checks and anchors the admin chain and the chain of every vereniging, hourly, and finds every
/// anchored vereniging that is gone without an exit deletion.
///
/// # Errors
///
/// Returns the first error after the other chains ran: a broken or vanished chain, or an OpenBao
/// that refuses or cannot be reached, fails the run, which mails the team.
pub async fn anchor_all() -> laravel::Result<()> {
    let verenigingen = db::using_connection(ADMIN_CONNECTION, async {
        db::query!("SELECT audited_verenigingen()")
            .select_as::<VerenigingId>()
            .await
    })
    .await?;
    let mut first = None;
    for chain in std::iter::once(Chain::Admin).chain(verenigingen.into_iter().map(Chain::Vereniging)) {
        if let Err(error) = anchor(chain).await {
            tracing::warn!(chain = %chain, error = %error, "the audit chain was not anchored");
            first.get_or_insert(error);
        }
    }
    match vanished().await {
        Ok(vanished) => {
            for chain in vanished.into_iter().map(Chain::Vereniging) {
                tracing::warn!(chain = %chain, "the audit chain is anchored, but its vereniging is gone");
                first.get_or_insert(AnchorError::Vanished(chain).into());
            }
        }
        Err(error) => {
            tracing::warn!(error = %error, "the anchored chains were not listed");
            first.get_or_insert(error);
        }
    }

    first.map_or(Ok(()), Err)
}

/// Returns every vereniging with anchors in OpenBao that no longer exists, and has no record of its
/// key's deletion in the admin chain or still has its Transit key: its rows went outside the exit
/// and rejection flow.
///
/// # Errors
///
/// Returns an [`AnchorError`] when OpenBao does not list the chains, a
/// [`crate::encryption::KeyError`] when it does not answer for a key, and the database's error.
pub async fn vanished() -> laravel::Result<Vec<VerenigingId>> {
    let anchored: Vec<i64> = list("")
        .await?
        .iter()
        .filter_map(|key| key.strip_prefix("vereniging-")?.strip_suffix('/')?.parse().ok())
        .collect();
    let anchored = json!(anchored);
    let departed = db::using_connection(ADMIN_CONNECTION, async {
        db::query!("SELECT * FROM departed_verenigingen({anchored})")
            .select_as::<Departed>()
            .await
    })
    .await?;
    let mut vanished = Vec::new();
    for gone in departed {
        if !gone.key_deleted || encryption::key_exists(gone.id).await? {
            vanished.push(gone.id);
        }
    }

    Ok(vanished)
}

/// Lists the anchors of a chain as seq and hash.
async fn anchors(chain: Chain) -> Result<Vec<(i64, String)>, AnchorError> {
    list(&format!("{chain}/"))
        .await?
        .into_iter()
        .map(|key| {
            key.split_once('-')
                .and_then(|(seq, hash)| Some((seq.parse().ok()?, hash.to_owned())))
                .ok_or(AnchorError::Malformed(key))
        })
        .collect()
}

/// Lists the keys under a prefix of the anchors: the chains at the top, the anchors in a chain.
// NOTE: OpenBao 2.7 KV version 1 API, LIST /:mount/:path: a prefix without keys answers 404 with an
// empty `errors`; a missing mount or a refused token answers with an error message, never as none.
async fn list(prefix: &str) -> Result<Vec<String>, AnchorError> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let request = client::get(format!("{}/v1/{MOUNT}/{prefix}?list=true", bao.address)).token(&bao.token);
    let response = outbound::read(request, MAX_BYTES, ANSWER_TIME).await?;
    if response.status == StatusCode::NOT_FOUND && response.text().replace(' ', "").contains("\"errors\":[]") {
        return Ok(Vec::new());
    }
    if !response.successful() {
        return Err(AnchorError::Refused(response.status.as_u16()));
    }
    let listed = response
        .json::<Listed>()
        .map_err(|_| AnchorError::Malformed(response.text().into_owned()))?;

    Ok(listed.data.keys)
}
