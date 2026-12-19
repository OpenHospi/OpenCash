// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's activeringsgrens and afschrijvingstermijn.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use opencash_money::Cents;

use crate::models::{Asset, AssetSettings, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    /// In cents; none clears it.
    #[validate(min_value(1).message("assetAmount"))]
    activeringsgrens: Option<i64>,
    #[validate(min_value(1).message("assetLife"), max_value(50).message("assetLife"))]
    afschrijvingstermijn: Option<i16>,
}

/// Sets or clears the activeringsgrens and the afschrijvingstermijn.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Settings>,
) -> laravel::Result<Redirect> {
    Asset::set_settings(
        &user,
        AssetSettings {
            activeringsgrens: input.activeringsgrens.map(Cents::new).transpose()?,
            afschrijvingstermijn: input.afschrijvingstermijn,
        },
    )
    .await?;

    Ok(Redirect::back())
}
