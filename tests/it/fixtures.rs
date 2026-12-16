// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::testing::prelude::*;

// The page of components is built only for the browser journeys, which run the app as `local`.
#[laravel::test]
async fn the_page_of_components_exists_only_locally(app: Application) {
    app.get("/_fixtures/components").await.assert_not_found();
}
