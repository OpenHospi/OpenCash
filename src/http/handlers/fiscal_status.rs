// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Btw en vpb: the btw status with its ingangsdatum, the btw-id, and the
//! switches that show the vpb, voorraad and boekverkoop accounts.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::home;
use crate::models::{BoekjaarPolicy, BtwAangifte, BtwStatus, FiscalSwitches, RolePolicy, User, Vereniging, today};

#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Switches {
    vpb_plichtig: bool,
    voorraad: bool,
    boekverkoop: bool,
}

/// Shows the btw status, newest first, the btw tijdvakken with their aangegeven mark, the btw-id and
/// the omzetbelastingnummer of a vereniging that is or was an ondernemer for the btw, and the
/// switches.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let statuses = BtwStatus::query()
        .filter(BtwStatus::vereniging_id.eq(user.vereniging_id))
        .order_by(BtwStatus::ingangsdatum.desc())
        .get()
        .await?
        .into_iter()
        .map(|row| json!({ "ingangsdatum": row.ingangsdatum, "status": row.status }))
        .collect::<Vec<_>>();
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let tijdvakken = BtwAangifte::tijdvakken(user.vereniging_id, today()?)
        .await?
        .into_iter()
        .map(|tijdvak| {
            json!({
                "from": tijdvak.starts_on,
                "to": tijdvak.ends_on,
                "aangifte": tijdvak.aangifte.map(|id| {
                    json!({ "id": id, "on": tijdvak.aangegeven_on, "elsewhere": tijdvak.elsewhere })
                }),
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "Settings/Btw",
        props! {
            shell => home::shell(&user).await?,
            statuses,
            tijdvakken,
            switches => json!({
                "vpbPlichtig": vereniging.vpb_plichtig,
                "voorraad": vereniging.voorraad,
                "boekverkoop": vereniging.boekverkoop,
            }),
            btwId => vereniging.decrypt_btw_id().await?,
            omzetbelastingnummer => vereniging.decrypt_omzetbelastingnummer().await?,
            ondernemer => BtwStatus::ever_ondernemer(user.vereniging_id).await?,
            canEdit => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    ))
}

/// Sets the vpb, voorraad and boekverkoop switches.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<Switches>,
) -> laravel::Result<Redirect> {
    Vereniging::set_switches(
        &actor,
        FiscalSwitches {
            vpb_plichtig: input.vpb_plichtig,
            voorraad: input.voorraad,
            boekverkoop: input.boekverkoop,
        },
    )
    .await?;

    Ok(redirect!(show))
}
