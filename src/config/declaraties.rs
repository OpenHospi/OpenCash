// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many declaraties a member may submit (ARCHITECTURE 4.4).
#[derive(Clone, Section)]
pub struct DeclaratieLimits {
    /// Per signed-in user, per hour.
    #[env("DECLARATIE_LIMIT_PER_USER", default = 20)]
    pub per_user: u32,
}
