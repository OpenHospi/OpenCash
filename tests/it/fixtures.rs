// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::testing::prelude::*;

// The fixture pages exist only for the browser journeys, which run the app as `local`.
#[laravel::test]
async fn the_fixture_pages_exist_only_locally(app: Application) {
    for page in [
        "components",
        "home",
        "boekingen",
        "boekingen/nieuw",
        "boekingen/concepten",
        "boekingen/2026-0021",
        "rekening",
        "te-verwerken",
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
    ] {
        app.get(format!("/_fixtures/{page}")).await.assert_not_found();
    }
}
