// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The users of the vereniging and their roles.

use laravel::prelude::*;

use crate::http::handlers::{
    bestuurswissels, booking_rights, congressus_invitations, congressus_role_syncs, congressus_roles, hardware_key,
    passkey_resets, penningmeester_proposals, penningmeesters, role_proposal_batches, role_proposal_confirmations,
    role_proposal_dismissals, roles, user_invitations, users,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/users", users::index);
    route.post("/settings/users", users::store);
    route.get("/settings/users/congressus", congressus_invitations::index);
    route.post("/settings/users/congressus", congressus_invitations::store);
    route.get("/settings/users/congressus-roles", congressus_roles::index);
    route.post("/settings/users/congressus-roles", congressus_roles::store);
    route.post("/settings/users/congressus-roles/sync", congressus_role_syncs::store);
    route.put("/settings/users/congressus-roles/{mapping}", congressus_roles::update);
    route.delete("/settings/users/congressus-roles/{mapping}", congressus_roles::destroy);
    route.post(
        "/settings/users/role-proposals/confirmation",
        role_proposal_batches::store,
    );
    route.post(
        "/settings/users/role-proposals/{proposal}/confirmation",
        role_proposal_confirmations::store,
    );
    route.post(
        "/settings/users/role-proposals/{proposal}/dismissal",
        role_proposal_dismissals::store,
    );
    route.put("/settings/users/hardware-key", hardware_key::update);
    route.post("/settings/bestuurswissel", bestuurswissels::store);
    route.post("/settings/users/{user}/invitation", user_invitations::store);
    route.put("/settings/users/{user}/role", roles::update);
    route.delete("/settings/users/{user}/role", roles::destroy);
    route.put("/settings/users/{user}/booking-right", booking_rights::update);
    route.post(
        "/settings/users/{user}/penningmeester-proposal",
        penningmeester_proposals::store,
    );
    route.post("/settings/users/{user}/penningmeester", penningmeesters::store);
    route.post("/settings/users/{user}/passkey-reset", passkey_resets::store);
    route.put("/settings/users/{user}/passkey-reset", passkey_resets::update);
    route.delete("/settings/users/{user}/passkey-reset", passkey_resets::destroy);
}
