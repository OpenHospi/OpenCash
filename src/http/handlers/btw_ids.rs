// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw-id of the vereniging, which the btw overview and the XAF name.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, User, Vereniging};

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

/// Sets or removes the btw-id.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<BtwId>,
) -> laravel::Result<Redirect> {
    Vereniging::set_btw_id(&actor, input.btw_id.as_deref()).await?;

    Ok(redirect!(fiscal_status::show))
}
