// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::console::{Console, command};

use crate::audit_anchors::{self, Chain};
use crate::models::VerenigingId;

/// Walk the audit chain of a vereniging, compare it with its anchors in OpenBao and report its
/// first broken link.
#[command("audit:verify")]
async fn verify_audit_chain(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    let check = audit_anchors::check(Chain::Vereniging(vereniging)).await?;

    if let Some(seq) = check.broken {
        console.error(format!(
            "The audit chain of vereniging `{vereniging}` breaks at record {seq}."
        ));
        return Ok(1);
    }
    console.success(format!(
        "The audit chain of vereniging `{vereniging}` holds {} intact records.",
        check.records
    ));

    Ok(0)
}
