// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::testing::prelude::*;

// The fixture pages exist only for the browser journeys, which run the app as `local`.
#[laravel::test]
async fn the_fixture_pages_exist_only_locally(app: Application) {
    for page in ["components", "home", "sign-in"] {
        app.get(format!("/_fixtures/{page}")).await.assert_not_found();
    }
}
