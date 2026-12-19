// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The record of a vereffening that ended (docs/ARCHITECTURE.md 4.11): a person of the OpenCash
//! team runs it when the vereffenaar reports the end or the handelsregister shows it.

use laravel::console::{Console, command};
use laravel::time::civil::Date;

use crate::models::{Vereniging, VerenigingId};

/// Record the day the vereffening of a dissolved vereniging ended; the 90 days of its export start
/// the day after.
#[command("vereniging:liquidated")]
async fn liquidated(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    /// The day the vereffenaar reported the vereffening ended, or the handelsregister shows the
    /// vereniging no longer exists (for example 2027-03-31).
    ended_on: Date,
    console: &mut Console,
) -> laravel::Result<()> {
    vereniging
        .scope(async || Vereniging::liquidated(vereniging, ended_on, "vereniging:liquidated").await)
        .await?;
    console.success(format!(
        "The vereffening of vereniging `{vereniging}` ended on {ended_on}; it reads only from the day after."
    ));

    Ok(())
}
