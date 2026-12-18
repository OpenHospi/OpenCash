// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many invitations may be sent (ARCHITECTURE 4.4).
#[derive(Clone, Section)]
pub struct InvitationLimits {
    /// Per signed-in user, per hour.
    #[env("INVITATION_LIMIT_PER_USER", default = 20)]
    pub per_user: u32,
    /// Per vereniging, per day.
    #[env("INVITATION_LIMIT_PER_VERENIGING", default = 100)]
    pub per_vereniging: u32,
    /// Mails of invitations from the Congressus member list, per vereniging, per day.
    #[env("INVITATION_LIMIT_FROM_CONGRESSUS", default = 1000)]
    pub from_congressus: u32,
}
