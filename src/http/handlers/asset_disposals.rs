// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The disposal or sale of a fixed asset, booked with its gain or loss.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::http::handlers::language::Locale;
use crate::models::{AccountId, Asset, AssetError, AssetId, Disposal, PostingError, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewDisposal {
    #[validate(required.message("required"))]
    date: Date,
    #[validate(min_value(0).message("assetAmount"))]
    proceeds: i64,
    account: Option<AccountId>,
    #[serde(default)]
    sale_taxed: bool,
}

/// Books the disposal or sale of an asset on its date.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AssetId>,
    session: Session,
    Valid(input): Valid<NewDisposal>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Disposal of a fixed asset",
        Locale::Nl => "Afvoeren vast activum",
    };
    let disposal = Disposal {
        on: input.date,
        proceeds: input.proceeds,
        account: input.account,
        sale_taxed: input.sale_taxed,
    };
    match Asset::dispose(
        &user,
        "POST /vaste-activa/afvoering",
        id,
        disposal,
        description.to_owned(),
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match (error.downcast_ref::<AssetError>(), error.downcast_ref::<PostingError>()) {
            (Some(AssetError::TooEarly), _) => invalid!(date => "assetTooEarly"),
            (Some(AssetError::NoProceedsAccount), _) => invalid!(account => "assetProceedsAccount"),
            (Some(AssetError::NoAccount(code)), _) => invalid!(date => format!("assetNoAccount|{code}")),
            (_, Some(PostingError::NoOpenBoekjaar(_))) => invalid!(date => "assetNoOpenBoekjaar"),
            _ => Err(error),
        },
    }
}
