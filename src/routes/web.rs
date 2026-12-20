// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The routes of the web group. Each area registers its own routes, so a feature touches its own file;
//! this file keeps the middleware groups they run in.

mod account;
mod assets;
mod beginbalans;
mod begroting;
mod betalingen_aan_personen;
mod boekjaren;
mod bookings;
mod btw;
mod chart_of_accounts;
mod declaraties;
mod documents;
mod integrations;
mod kostenplaatsen;
mod links;
mod oauth;
mod relaties;
mod reports;
mod sign_in;
mod sign_in_settings;
mod signup;
mod site;
mod takeover;
mod te_verwerken;
mod users;
mod vereniging;

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

/// Registers every route of the web group.
pub fn routes(route: &mut Router) {
    site::routes(route);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        site::landing(route);
        sign_in::routes(route);
        signup::routes(route);
        takeover::routes(route);
    });

    links::routes(route);

    route.middleware(Authenticate).group(|route| {
        vereniging::routes(route);
        beginbalans::routes(route);
        bookings::routes(route);
        documents::routes(route);
        declaraties::routes(route);
        assets::routes(route);
        relaties::routes(route);
        betalingen_aan_personen::routes(route);
        te_verwerken::routes(route);
        account::routes(route);
        users::routes(route);
        reports::routes(route);
        kostenplaatsen::routes(route);
        begroting::routes(route);
        chart_of_accounts::routes(route);
        btw::routes(route);
        sign_in_settings::routes(route);
        boekjaren::routes(route);
        integrations::routes(route);
        oauth::routes(route);
    });

    route.fallback(async || laravel::abort(404));
}
