// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The people with a role and the audit log.

use laravel::db;

use super::Archive;
use crate::models::{User, VerenigingId};

#[derive(db::FromRow)]
struct RoleRow {
    user_id: i64,
    kind: String,
    appointed_on: Option<String>,
    ended_at: Option<String>,
}

/// Writes every user of the vereniging with name and e-mail address, and every role, the ended ones
/// too, so the ids in the other tables and the audit log name a person.
pub(super) async fn people(archive: &mut Archive, vereniging: VerenigingId) -> laravel::Result<()> {
    let users = User::query()
        .filter(User::vereniging_id.eq(vereniging))
        .order_by(User::id)
        .get()
        .await?;
    let mut table = Vec::with_capacity(users.len());
    for user in users {
        let person = user.person().await?;
        table.push(vec![user.id.to_string(), person.name, person.email]);
    }
    archive
        .csv("gebruikers.csv", &["id", "naam", "e-mailadres"], &table)
        .await?;

    let roles = db::query!(
        "SELECT user_id, kind::text AS kind, appointed_on::text AS appointed_on,
                to_char(ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS ended_at
           FROM roles WHERE vereniging_id = {vereniging} ORDER BY id"
    )
    .select_as::<RoleRow>()
    .await?;
    let table: Vec<_> = roles
        .into_iter()
        .map(|row| {
            vec![
                row.user_id.to_string(),
                row.kind,
                row.appointed_on.unwrap_or_default(),
                row.ended_at.unwrap_or_default(),
            ]
        })
        .collect();

    archive
        .csv(
            "rollen.csv",
            &["gebruiker", "rol", "benoemd_op", "beeindigd_op"],
            &table,
        )
        .await
}

#[derive(db::FromRow)]
struct AuditRow {
    seq: i64,
    at: String,
    actor_id: Option<i64>,
    action: String,
    subject_id: i64,
    source: Option<String>,
    hash: String,
}

/// Writes the whole audit chain of the vereniging, so every link can be checked again.
pub(super) async fn audit_log(archive: &mut Archive, vereniging: VerenigingId) -> laravel::Result<()> {
    let rows = db::query!(
        "SELECT seq, to_char(at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at, actor_id, action,
                subject_id, source, encode(hash, 'hex') AS hash
           FROM audit_records WHERE vereniging_id = {vereniging} ORDER BY seq"
    )
    .select_as::<AuditRow>()
    .await?;
    let table: Vec<_> = rows
        .into_iter()
        .map(|row| {
            vec![
                row.seq.to_string(),
                row.at,
                row.actor_id.map(|id| id.to_string()).unwrap_or_default(),
                row.action,
                row.subject_id.to_string(),
                row.source.unwrap_or_default(),
                row.hash,
            ]
        })
        .collect();

    archive
        .csv(
            "auditlog.csv",
            &[
                "volgnummer",
                "tijdstip",
                "gebruiker",
                "actie",
                "onderwerp",
                "bron",
                "hash",
            ],
            &table,
        )
        .await
}
