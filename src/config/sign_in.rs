// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many sign-in requests a client may send per minute (ARCHITECTURE 4.4).
#[derive(Clone, Section)]
pub struct SignInLimits {
    /// Per client address, which a household or a university network shares.
    #[env("SIGN_IN_LIMIT_PER_ADDRESS", default = 60)]
    pub per_address: u32,
    /// Per session, the browser that runs the sign-in.
    #[env("SIGN_IN_LIMIT_PER_SESSION", default = 10)]
    pub per_session: u32,
}
