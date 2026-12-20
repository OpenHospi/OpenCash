// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! OpenCash's client ID metadata document at Recommand, whose own URL is the client id.

use laravel::prelude::*;
use laravel::url;
use serde_json::json;

use crate::config::site::Site;
use crate::http::handlers::recommand_authorizations;
use crate::models::recommand_client_id;

/// Returns the document: a public client without a secret, the authorization code and refresh
/// token grants, and the one redirect URI.
// NOTE: Recommand docs, "OAuth for apps", "A client ID metadata document": `client_id` is the URL
// it is served from, no secret, under 5 KB, served without a redirect, kept for its max-age.
pub async fn show() -> laravel::Result<Response> {
    let site = laravel::config().section::<Site>().url().map(str::to_owned);
    let document = json!({
        "client_id": recommand_client_id()?,
        "client_name": "OpenCash",
        "client_uri": site.unwrap_or_else(|| url::to("/")),
        "grant_types": ["authorization_code", "refresh_token"],
        "redirect_uris": [url::route(recommand_authorizations::show, ())?],
        "token_endpoint_auth_method": "none",
    });

    Ok(Json(document)
        .with_header("cache-control", "public, max-age=3600")
        .into_response())
}
