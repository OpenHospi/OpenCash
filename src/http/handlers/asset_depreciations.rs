// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's confirmation of the year's depreciation of every fixed asset.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::language::Locale;
use crate::models::{Asset, AssetError, BoekjaarId, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(required.message("required"))]
    boekjaar: BoekjaarId,
}

/// Books the proposed depreciation of the boekjaar as one entry on its last day.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Depreciation of the fixed assets",
        Locale::Nl => "Afschrijving vaste activa",
    };
    match Asset::depreciate(
        &user,
        "POST /vaste-activa/afschrijving",
        input.boekjaar,
        description.to_owned(),
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match error.downcast_ref::<AssetError>() {
            Some(AssetError::NoAccount(code)) => invalid!(boekjaar => format!("assetNoAccount|{code}")),
            _ if error.status() == 422 => invalid!(boekjaar => "assetNothingToDepreciate"),
            _ => Err(error),
        },
    }
}
