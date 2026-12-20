// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many requests an MCP client may send to `/mcp` per minute (docs/ARCHITECTURE.md 4.15).
#[derive(Clone, Section)]
pub struct McpLimits {
    /// Per client address. The hosted assistants call from a few shared addresses of their own, so
    /// this limit is wide and mainly keeps a guesser from spending token lookups without end.
    #[env("MCP_LIMIT_PER_ADDRESS", default = 600)]
    pub per_address: u32,
    /// Per grant: one user's connection of one client.
    #[env("MCP_LIMIT_PER_GRANT", default = 120)]
    pub per_grant: u32,
}
