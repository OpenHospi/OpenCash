// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;

use crate::http::handlers::fixtures;

/// The pages with synthetic data for the browser journeys and the design preview; `src/app.rs`
/// registers them only in the `local` environment.
pub fn routes(route: &mut Router) {
    route.get("/_fixtures/components", fixtures::components);
    route.get("/_fixtures/home", fixtures::home);
    route.get("/_fixtures/boekingen", fixtures::boekingen::index);
    route.get("/_fixtures/boekingen/nieuw", fixtures::boekingen::create);
    route.get("/_fixtures/boekingen/concepten", fixtures::boekingen::concepts);
    route.get("/_fixtures/boekingen/terugkerend", fixtures::boekingen::recurring);
    route.get("/_fixtures/boekingen/{number}", fixtures::boekingen::show);
    route.get("/_fixtures/rekening", fixtures::boekingen::account);
    route.get("/_fixtures/te-verwerken", fixtures::declaraties::te_verwerken);
    route.get("/_fixtures/te-verwerken/mollie", fixtures::declaraties::mollie);
    route.get("/_fixtures/declaraties", fixtures::declaraties::index);
    route.get("/_fixtures/declaraties/beoordelen", fixtures::declaraties::beoordelen);
    route.get("/_fixtures/declaraties/alle", fixtures::declaraties::alle);
    route.get("/_fixtures/declaraties/{id}", fixtures::declaraties::show);
    route.get("/_fixtures/bon/{name}", fixtures::receipt);
    route.get("/_fixtures/rapporten/reserves", fixtures::rapporten::reserves);
    route.get("/_fixtures/rapporten/{report}", fixtures::rapporten::show);
    route.get("/_fixtures/kostenplaatsen/{id}", fixtures::kostenplaatsen::show);
    route.get("/_fixtures/rekeningschema", fixtures::instellingen::rekeningschema);
    route.get(
        "/_fixtures/instellingen/inloggen-mislukt",
        fixtures::instellingen::inloggen_mislukt,
    );
    route.get("/_fixtures/instellingen/{section?}", fixtures::instellingen::vereniging);
    route.get(
        "/_fixtures/lid-inloggen/{page}",
        fixtures::instellingen::aanmelden_als_lid,
    );
    route.get("/_fixtures/account/{section?}", fixtures::instellingen::account);
    route.get("/_fixtures/documenten", fixtures::werk::documenten);
    route.get("/_fixtures/kas", fixtures::werk::kas);
    route.get("/_fixtures/vaste-activa", fixtures::werk::vaste_activa);
    route.get("/_fixtures/betalingen-aan-personen", fixtures::werk::personen);
    route.get("/_fixtures/relaties", fixtures::relaties::index);
    route.get("/_fixtures/relaties/{id}", fixtures::relaties::show);
    route.get("/_fixtures/beginbalans", fixtures::werk::beginbalans);
    route.get("/_fixtures/jaarafsluiting", fixtures::werk::jaarafsluiting);
    route.get("/_fixtures/aanmelden", fixtures::publiek::aanmelden);
    route.get("/_fixtures/overnemen", fixtures::publiek::overnemen);
    route.get("/_fixtures/koppelen", fixtures::publiek::koppelen);
    route.get("/_fixtures/inloggen/geweigerd", fixtures::publiek::geweigerd);
    route.get("/_fixtures/beheer", fixtures::beheer::index);
    route.get("/_fixtures/beheer/aanmeldingen", fixtures::beheer::aanmeldingen);
    route.get("/_fixtures/beheer/vereniging", fixtures::beheer::show);
    route.get("/_fixtures/beheer/logos", fixtures::beheer::logos);
    route.get("/_fixtures/beheer/opslag", fixtures::beheer::opslag);
    route.get("/_fixtures/beheer/logos/{logo}", fixtures::beheer::logo);
    route.get("/_fixtures/mail/{name}", fixtures::publiek::mail);
}
