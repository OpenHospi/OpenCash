// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The notice that tells people a passkey of a user was added or removed.

use serde::{Deserialize, Serialize};

/// What changed in a user's passkeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasskeyChange {
    Added,
    Removed,
    /// A recovery code and an e-mailed code gave the account a new passkey.
    Recovered,
    /// A bestuurslid proposed to reset the passkeys of the penningmeester.
    ResetProposed,
    /// Every passkey of the account was revoked, and a new invitation is on its way.
    Reset,
    /// The account signs in through the vereniging's issuer as well.
    IssuerLinked,
    /// The user made a new set of recovery codes; the old ones no longer work.
    RecoveryCodesRenewed,
    /// The user's e-mail address changed; the old address hears of it.
    EmailChanged,
}

impl PasskeyChange {
    pub(crate) fn strings(self) -> &'static str {
        match self {
            Self::Added => "passkey_added",
            Self::Removed => "passkey_removed",
            Self::Recovered => "passkey_recovered",
            Self::ResetProposed => "passkey_reset_proposed",
            Self::Reset => "passkey_reset",
            Self::IssuerLinked => "issuer_linked",
            Self::RecoveryCodesRenewed => "recovery_codes_renewed",
            Self::EmailChanged => "email_changed",
        }
    }

    /// Tells whether the bestuur hears of the change whoever the user is: a reset is never the
    /// user's own doing.
    pub(super) fn tells_the_bestuur(self) -> bool {
        match self {
            Self::ResetProposed | Self::Reset => true,
            Self::Added
            | Self::Removed
            | Self::Recovered
            | Self::IssuerLinked
            | Self::RecoveryCodesRenewed
            | Self::EmailChanged => false,
        }
    }
}
