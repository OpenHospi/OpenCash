// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_the_version_of_opencash_and_nothing_else(app: Application) {
    let response = app.get("/api/version").await;

    response
        .assert_ok()
        .assert_exact_json(json!({ "version": env!("CARGO_PKG_VERSION") }));
    // The deploy workflow's verify-contains matches these bytes (.github/workflows/deploy.yml).
    assert_eq!(
        response.text(),
        format!(r#"{{"version":"{}"}}"#, env!("CARGO_PKG_VERSION"))
    );
}
