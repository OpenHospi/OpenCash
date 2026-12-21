// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many documents a user may upload, on the web and over MCP together.
// NOTE: ASVS 5.0 2.4.1: anti-automation against a flood of 10 MB files kept for years.
#[derive(Clone, Section)]
pub struct DocumentLimits {
    /// Per user, per hour.
    #[env("DOCUMENT_UPLOAD_LIMIT_PER_USER", default = 200)]
    pub per_user: u32,
}
