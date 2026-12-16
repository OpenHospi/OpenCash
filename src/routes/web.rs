// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{
    booking_rights, fixtures, home, invitations, language, passkey_sign_in, passkeys, penningmeester_proposals,
    penningmeesters, recovery_codes, roles, sessions, sign_in, users, vereniging_sign_in, welcome,
};
use crate::http::middleware::throttle_sign_in;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.put("/language", language::update);
    route.get("/_fixtures/components", fixtures::components);
    route.get("/_fixtures/home", fixtures::home);
    route.get("/_fixtures/boekingen", fixtures::boekingen::index);
    route.get("/_fixtures/boekingen/nieuw", fixtures::boekingen::create);
    route.get("/_fixtures/boekingen/concepten", fixtures::boekingen::concepts);
    route.get("/_fixtures/boekingen/{number}", fixtures::boekingen::show);
    route.get("/_fixtures/rekening", fixtures::boekingen::account);
    route.get("/_fixtures/te-verwerken", fixtures::declaraties::te_verwerken);
    route.get("/_fixtures/declaraties", fixtures::declaraties::index);
    route.get("/_fixtures/declaraties/beoordelen", fixtures::declaraties::beoordelen);
    route.get("/_fixtures/declaraties/{id}", fixtures::declaraties::show);
    route.get("/_fixtures/rapporten/reserves", fixtures::rapporten::reserves);
    route.get("/_fixtures/rapporten/{report}", fixtures::rapporten::show);
    route.get("/_fixtures/kostenplaatsen/{id}", fixtures::kostenplaatsen::show);
    route.get("/_fixtures/instellingen/{section?}", fixtures::instellingen::vereniging);
    route.get("/_fixtures/account/{section?}", fixtures::instellingen::account);
    route.get("/_fixtures/documenten", fixtures::werk::documenten);
    route.get("/_fixtures/kas", fixtures::werk::kas);
    route.get("/_fixtures/vaste-activa", fixtures::werk::vaste_activa);
    route.get("/_fixtures/betalingen-aan-personen", fixtures::werk::personen);
    route.get("/_fixtures/beginbalans", fixtures::werk::beginbalans);
    route.get("/_fixtures/jaarafsluiting", fixtures::werk::jaarafsluiting);
    route.get("/_fixtures/aanmelden", fixtures::publiek::aanmelden);
    route.get("/_fixtures/overnemen", fixtures::publiek::overnemen);
    route.get("/_fixtures/admin", fixtures::publiek::admin);
    route.get("/_fixtures/mail/{name}", fixtures::publiek::mail);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-in", sign_in::show);
        route.post("/sign-in", sign_in::store).middleware(throttle_sign_in);
        route.get("/sign-in/passkey", passkey_sign_in::show);
        route
            .post("/sign-in/passkey", passkey_sign_in::store)
            .middleware(throttle_sign_in);
        route.get("/v/{slug}", vereniging_sign_in::show);
        route
            .get("/v/{slug}/invitations/{user}", invitations::show)
            .middleware(ValidateSignature);
        route.post("/passkeys", passkeys::store).middleware(throttle_sign_in);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/home", home::show);
        route.get("/recovery-codes", recovery_codes::show);
        route.delete("/sign-in", sign_in::destroy);
        route.delete("/sessions", sessions::destroy);
        route.get("/settings/users", users::index);
        route.put("/settings/users/{user}/role", roles::update);
        route.delete("/settings/users/{user}/role", roles::destroy);
        route.put("/settings/users/{user}/booking-right", booking_rights::update);
        route.post(
            "/settings/users/{user}/penningmeester-proposal",
            penningmeester_proposals::store,
        );
        route.post("/settings/users/{user}/penningmeester", penningmeesters::store);
    });

    route.fallback(async || laravel::abort(404));
}
