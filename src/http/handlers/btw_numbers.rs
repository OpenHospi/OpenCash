// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The btw-id of the vereniging, which the btw overview and the XAF name, checked at VIES, and its
//! optional omzetbelastingnummer.

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::config::services::Vies;
use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, Omzetbelastingnummer, User, Vereniging};
use crate::vies;

/// The btw-id and the omzetbelastingnummer; none removes one.
// NOTE: Belastingdienst, "Btw-identificatienummer en omzetbelastingnummer"
// (docs/specs/belastingdienst/pages/btw-id.html): landcode NL, 9 cijfers, de letter B and 2 cijfers.
// No source gives a checksum for the btw-id (#81), so only the format is checked.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Numbers {
    #[validate(regex(r"\ANL[0-9]{9}B[0-9]{2}\z").message("btwId"))]
    btw_id: Option<String>,
    #[validate(Omzetbelastingnummer)]
    omzetbelastingnummer: Option<String>,
}

/// Sets or removes what changed of the two, and tells the page what VIES says of the btw-id.
// NOTE: docs/ARCHITECTURE.md 4.7 (owner, 2026-12-14): the VIES check warns and never blocks.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    inertia: Inertia,
    vies: Section<Vies>,
    Valid(input): Valid<Numbers>,
) -> laravel::Result<Redirect> {
    let vereniging = Vereniging::find_or_fail(actor.vereniging_id).await?;
    if vereniging.decrypt_btw_id().await? != input.btw_id {
        Vereniging::set_btw_id(&actor, input.btw_id.as_deref()).await?;
    }
    if let Some(btw_id) = &input.btw_id {
        inertia.flash("vies", vies::check(&vies, btw_id).await);
    }
    if vereniging.decrypt_omzetbelastingnummer().await? != input.omzetbelastingnummer {
        Vereniging::set_omzetbelastingnummer(&actor, input.omzetbelastingnummer.as_deref()).await?;
    }

    Ok(redirect!(fiscal_status::show))
}
