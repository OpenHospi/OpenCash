// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::testing::prelude::*;

// The fixture pages exist only for the browser journeys and the design preview, which run the app
// as `local`. `refresh_database` runs only under `testing`, so this app has no database of its own.
fn local() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "local"),
            ("CACHE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("SESSION_DRIVER", "memory"),
        ])
        .create()
}

#[laravel::test(app = local)]
async fn the_fixture_routes_exist_locally(app: Application) {
    app.command("route:list --path=_fixtures")
        .await
        .assert_successful()
        .assert_output_contains("_fixtures/home");
    app.get("/_fixtures/mail/code?lang=en").await.assert_ok();
    app.get("/_fixtures/mail/aanmelding").await.assert_ok();
}

#[laravel::test]
async fn no_fixture_route_is_registered_outside_local(app: Application) {
    app.command("route:list")
        .await
        .assert_successful()
        .assert_output_missing("_fixtures");
}

#[laravel::test]
async fn the_fixture_pages_exist_only_locally(app: Application) {
    for page in [
        "components",
        "home",
        "boekingen",
        "boekingen/nieuw",
        "boekingen/concepten",
        "boekingen/terugkerend",
        "boekingen/2026-0021",
        "rekening",
        "te-verwerken",
        "te-verwerken/mollie",
        "declaraties",
        "declaraties/beoordelen",
        "declaraties/19",
        "kostenplaatsen/3",
        "kostenplaatsen/7",
        "rapporten/balans",
        "rapporten/grootboek",
        "rapporten/saldibalans",
        "instellingen",
        "instellingen/gebruikers",
        "instellingen/begroting",
        "instellingen/mollie",
        "instellingen/koppelingen",
        "instellingen/ponto",
        "instellingen/congressus",
        "rekeningschema",
        "account",
        "account/passkeys",
        "documenten",
        "kas",
        "vaste-activa",
        "rapporten/reserves",
        "boekingen/2026-0026",
        "betalingen-aan-personen",
        "beginbalans",
        "jaarafsluiting",
        "aanmelden",
        "overnemen",
        "admin",
        "mail/uitnodiging",
        "mail/boekjaar-heropend",
        "mail/code?lang=en",
        "mail/aanmelding",
    ] {
        app.get(format!("/_fixtures/{page}")).await.assert_not_found();
    }
}
