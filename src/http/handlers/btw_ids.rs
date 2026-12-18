// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw-id of the vereniging, which the btw overview and the XAF name, checked at VIES.

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::config::services::Vies;
use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, User, Vereniging};
use crate::vies;

/// The btw-id, or none to remove it.
// NOTE: Belastingdienst, "Btw-identificatienummer en omzetbelastingnummer"
// (docs/specs/belastingdienst/pages/btw-id.html): landcode NL, 9 cijfers, de letter B and 2 cijfers.
// No source gives a checksum for the btw-id (#81), so only the format is checked.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct BtwId {
    #[validate(regex(r"\ANL[0-9]{9}B[0-9]{2}\z").message("btwId"))]
    btw_id: Option<String>,
}

/// Sets or removes the btw-id, and tells the page what VIES said of a new one.
// NOTE: docs/ARCHITECTURE.md 4.7 (owner, 2026-12-14): the VIES check warns and never blocks.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    inertia: Inertia,
    vies: Section<Vies>,
    Valid(input): Valid<BtwId>,
) -> laravel::Result<Redirect> {
    Vereniging::set_btw_id(&actor, input.btw_id.as_deref()).await?;
    if let Some(btw_id) = &input.btw_id {
        inertia.flash("vies", vies::check(&vies, btw_id).await);
    }

    Ok(redirect!(fiscal_status::show))
}
