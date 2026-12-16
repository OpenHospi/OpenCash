// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only AND MIT

mod handle_inertia_requests;
mod sign_in_scope;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use sign_in_scope::{SignedIn, scope_to_vereniging};
