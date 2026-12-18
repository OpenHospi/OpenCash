// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::console::{Console, command};

use crate::models::{Declaratie, VerenigingId};

/// Remove the receipt and IBAN of each declaratie of a vereniging rejected 12 months ago or longer.
// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14: a person starts every deletion and first checks that
// no order to preserve data runs (Sv 126ni).
#[command("declaraties:clear")]
async fn clear_declaraties(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    let checked = console
        .confirm(format!(
            "Did you check that no order to preserve data runs for vereniging `{vereniging}`?"
        ))
        .default(false)
        .await?;
    if !checked {
        console.error(format!("Nothing of vereniging `{vereniging}` was removed."));
        return Ok(1);
    }
    let cleared = Declaratie::clear_rejected(vereniging, "declaraties:clear").await?;
    console.success(format!(
        "Removed the receipt and IBAN of {cleared} rejected declaraties of vereniging `{vereniging}`."
    ));

    Ok(0)
}
