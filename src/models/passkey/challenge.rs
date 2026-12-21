// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The state of a passkey ceremony, kept with the moment its challenge was made.

use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

/// How long a ceremony's challenge may be answered.
// NOTE: WebAuthn Level 3, 13.4.3 and 15.1: a challenge is valid for about the upper limit of the
// recommended ceremony timeout, 600000 milliseconds.
pub const CHALLENGE_LIFETIME: SignedDuration = SignedDuration::from_mins(10);

/// A ceremony's state with the moment its challenge was made.
#[derive(Serialize, Deserialize)]
pub struct Challenge<T> {
    state: T,
    issued: Timestamp,
}

impl<T> Challenge<T> {
    /// Keeps `state` from now.
    pub fn new(state: T) -> Self {
        Self {
            state,
            issued: laravel::now().timestamp(),
        }
    }

    /// Returns the state while its challenge may still be answered.
    ///
    /// # Errors
    ///
    /// Returns a validation error `passkeyExpired` on `credential` once [`CHALLENGE_LIFETIME`] passed.
    pub fn fresh(self) -> laravel::Result<T> {
        if laravel::now().timestamp().duration_since(self.issued) >= CHALLENGE_LIFETIME {
            laravel::validation::invalid!(credential => "passkeyExpired");
        }

        Ok(self.state)
    }
}
