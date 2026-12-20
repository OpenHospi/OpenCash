// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod admin_area;
mod content_security_policy;
mod handle_inertia_requests;
mod mcp_gate;
mod sign_in_scope;
mod sign_in_throttle;
mod signup_gate;
mod upload_reading;

pub use admin_area::{admin, keep_admin_apart, on_admin_connection};
pub use content_security_policy::ContentSecurityPolicy;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use mcp_gate::{throttle_mcp_address, throttle_mcp_grant};
pub(crate) use sign_in_scope::IDLE;
pub use sign_in_scope::{SignedIn, scope_to_vereniging, session_ends_in, session_holds};
pub use sign_in_throttle::{network, throttle_sign_in};
pub use signup_gate::signups_open;
pub use upload_reading::read_uploads;
