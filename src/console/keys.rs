// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::console::{Console, command};

use crate::encryption::rotation::{ReplaceDataKey, RotateTransitKey};
use crate::models::VerenigingId;

/// Rotate the Transit key of a vereniging and rewrap its data key, while the app keeps working.
#[command("keys:rotate")]
async fn rotate_transit_key(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<()> {
    RotateTransitKey { vereniging }.dispatch().await?;
    console.success(format!("The Transit key of vereniging `{vereniging}` rotates."));

    Ok(())
}

/// Replace the data key of a vereniging and re-encrypt every encrypted field and blind index under
/// the new one, in batches, while the app keeps working.
#[command("keys:replace")]
async fn replace_data_key(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<()> {
    ReplaceDataKey {
        vereniging,
        finish: false,
    }
    .dispatch()
    .await?;
    console.success(format!("The data key of vereniging `{vereniging}` is being replaced."));

    Ok(())
}
