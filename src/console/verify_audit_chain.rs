// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::console::{Console, command};
use laravel::db;

use crate::models::VerenigingId;

/// Walk the audit chain of a vereniging and report its first broken link.
#[command("audit:verify")]
async fn verify_audit_chain(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    let (broken, count) = vereniging
        .scope(async || {
            let broken = db::query!(
                "SELECT seq FROM (
                     SELECT seq, hash, audit_hash(lag(hash) OVER w, a) AS expected,
                            seq - lag(seq, 1, 0::bigint) OVER w AS step
                     FROM audit_records a WINDOW w AS (ORDER BY seq)
                 ) links
                 WHERE hash IS DISTINCT FROM expected OR step <> 1
                 ORDER BY seq LIMIT 1"
            )
            .scalar::<i64>()
            .await?;
            let count = db::table("audit_records").count().await?;

            Ok((broken, count))
        })
        .await?;

    if let Some(seq) = broken {
        console.error(format!(
            "The audit chain of vereniging `{vereniging}` breaks at record {seq}."
        ));
        return Ok(1);
    }
    console.success(format!(
        "The audit chain of vereniging `{vereniging}` holds {count} intact records."
    ));

    Ok(0)
}
