// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, Throttle, ValidateSignature};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::{
    account_number_length, account_passkeys, account_recovery, account_recovery_code, account_recovery_passkey,
    accounts, asset_depreciations, asset_disposals, asset_settings, assets, bank_accounts, bank_line_bookings,
    bank_line_duplicates, bank_statements, beginbalans, begrotingen, betalingen_aan_personen, boekjaar_adoptions,
    boekjaar_closings, boekjaar_reopenings, boekjaren, booking_rights, btw_aangiften, btw_ids, btw_statuses,
    budget_warning, buffer_floor, chart_of_accounts, concepts, congressus_collections, congressus_invitations,
    congressus_invoice_bookings, congressus_invoice_skips, congressus_invoice_write_offs, congressus_keys,
    congressus_syncs, corrections, current_session, declaratie_approvals, declaratie_overview, declaratie_queue,
    declaratie_receipts, declaratie_rejections, declaratie_settings, declaraties, document_currents, document_details,
    document_files, document_pages, documents, entry_documents, exports, fiscal_status, hardware_key,
    herziening_ratios, home, iban_prefill, integrations, invitation_issuer, invitations, issuer_links,
    issuer_reauthentications, issuer_sign_in, journal_entries, kostenplaats_accounts, kostenplaatsen,
    kostenplaatsgroepen, kvk_extracts, language, leaving, mollie_authorizations, mollie_congressus_profiles,
    mollie_connections, mollie_days, mollie_invoices, mollie_movements, mollie_openings, mollie_settlements,
    mollie_starts, omzetbelastingnummers, ontvanger_gegevens, ontvangers, other_sessions, passkey_resets,
    passkey_sign_in, passkeys, penningmeester_proposals, penningmeesters, recovery_codes, recurring_bookings,
    recurring_skips, redactions, reports, review_answers, rgs_moves, roles, second_factor, sessions, sign_in,
    sign_in_choices, sign_in_domains, sign_in_settings, signup, site, skipped_start_items, subkostenplaatsen,
    subkostenplaatsen_layer, takeover, takeover_objections, te_verwerken, user_invitations, users,
    vrijwilligersregeling_jaren, xaf_import_confirmations, xaf_imports,
};
use crate::http::handlers::{payment_file_releases, payment_files};
use crate::http::middleware::{HandleInertiaRequests, scope_to_vereniging, throttle_sign_in};

pub fn routes(route: &mut Router) {
    route.put("/language", language::update);
    // An answer of no page: it renews no session and shares no props.
    route
        .get("/session", current_session::show)
        .without_middleware::<scope_to_vereniging>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>();
    route.get("/functies", site::features);
    route.get("/veiligheid", site::security);
    route.get("/over", site::about);
    route.get("/contact", site::contact);
    route.get("/juridisch/{document}", site::legal);
    // Plain text and XML for crawlers and researchers, outside the vereniging's scope.
    route
        .without_middleware::<scope_to_vereniging>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>()
        .group(|route| {
            route.get("/sitemap.xml", site::sitemap);
            route.get("/robots.txt", site::robots);
            route.get("/.well-known/security.txt", site::security_txt);
        });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/", site::home);
        route.get("/sign-in", sign_in::show);
        route.post("/sign-in", sign_in::store).middleware(throttle_sign_in);
        route.get("/sign-in/vereniging", sign_in_choices::show);
        route
            .post("/sign-in/vereniging", sign_in_choices::store)
            .middleware(throttle_sign_in);
        route.get("/sign-in/passkey", passkey_sign_in::show);
        route
            .post("/sign-in/passkey", passkey_sign_in::store)
            .middleware(throttle_sign_in);
        route.get("/recovery", account_recovery::show);
        route
            .post("/recovery", account_recovery::store)
            .middleware(throttle_sign_in);
        route.get("/recovery/code", account_recovery_code::show);
        route
            .post("/recovery/code", account_recovery_code::store)
            .middleware(throttle_sign_in);
        route.get("/recovery/passkey", account_recovery_passkey::show);
        route
            .post("/recovery/passkey", account_recovery_passkey::store)
            .middleware(throttle_sign_in);
        route.post("/passkeys", passkeys::store).middleware(throttle_sign_in);
        route.get("/aanmelden", signup::kvk::show);
        route
            .post("/aanmelden", signup::kvk::store)
            .middleware(throttle_sign_in);
        route
            .post("/aanmelden/zonder-kvk", signup::without_kvk::store)
            .middleware(throttle_sign_in);
        route.get("/aanmelden/in-gebruik", signup::in_use::show);
        route.get("/aanmelden/vereniging", signup::vereniging::show);
        route.post("/aanmelden/vereniging", signup::vereniging::store);
        route.get("/aanmelden/account", signup::account::show);
        route
            .post("/aanmelden/account", signup::account::store)
            .middleware(throttle_sign_in);
        route.get("/aanmelden/code", signup::code::show);
        route
            .post("/aanmelden/code", signup::code::store)
            .middleware(throttle_sign_in);
        route
            .put("/aanmelden/code", signup::code::update)
            .middleware(throttle_sign_in);
        route.get("/aanmelden/passkey", signup::passkey::show);
        route
            .post("/aanmelden/passkey", signup::passkey::store)
            .middleware(throttle_sign_in);
        route.get("/overname", takeover::applicant::show);
        route
            .post("/overname", takeover::applicant::store)
            .middleware(throttle_sign_in);
        route.get("/overname/code", takeover::code::show);
        route
            .post("/overname/code", takeover::code::store)
            .middleware(throttle_sign_in);
        route
            .put("/overname/code", takeover::code::update)
            .middleware(throttle_sign_in);
        route.get("/overname/uittreksel", takeover::extract::show);
        // One extract of at most 5 MB, with room for the form around it, three a minute per IP address.
        // NOTE: OWASP ASVS 5.0 2.4.1: each check reads a PDF and may fetch CRLs.
        route
            .post("/overname/uittreksel", takeover::extract::store)
            .middleware(throttle_sign_in)
            .middleware(LimitUploads::megabytes(6))
            .middleware(Throttle::per_minute(3).bucket("kvk-extract"));
        route.get("/overname/verstuurd", takeover::show);
    });

    // A signed-in user comes back here from a re-authentication at the issuer.
    route.get("/sign-in/issuer/callback", issuer_sign_in::show);

    // An account with a passkey may be signed in when it opens its invitation.
    route
        .get("/invitations/{user}", invitations::show)
        .middleware(ValidateSignature);
    route
        .post("/invitations/{user}", invitations::update)
        .middleware(ValidateSignature)
        .middleware(throttle_sign_in);
    route
        .post("/invitations/{user}/issuer", invitation_issuer::store)
        .middleware(ValidateSignature)
        .middleware(throttle_sign_in);

    route.middleware(Authenticate).group(|route| {
        route.get("/home", home::show);
        // One extract of at most 5 MB, with room for the form around it, three a minute per user.
        // NOTE: OWASP ASVS 5.0 2.4.1: each check reads a PDF and may fetch CRLs.
        route
            .post("/kvk-uittreksel", kvk_extracts::store)
            .middleware(LimitUploads::megabytes(6))
            .middleware(Throttle::per_minute(3).bucket("kvk-extract"));
        route.post("/overname/bezwaar", takeover_objections::store);
        route.get("/beginbalans", beginbalans::show);
        route.post("/beginbalans", beginbalans::store);
        // One audit file of at most 32 MB, with room for the form around it.
        route
            .post("/beginbalans/xaf", xaf_imports::store)
            .middleware(LimitUploads::megabytes(33));
        route.get("/beginbalans/xaf", xaf_imports::show);
        route.delete("/beginbalans/xaf", xaf_imports::destroy);
        route.post("/beginbalans/xaf/bevestiging", xaf_import_confirmations::store);
        route.get("/boekingen", journal_entries::index);
        route.get("/boekingen/nieuw", journal_entries::create);
        route.post("/boekingen", journal_entries::store);
        route.get("/boekingen/concepten", concepts::index);
        route.post("/boekingen/concepten", concepts::store);
        route.put("/boekingen/concepten/{concept}", concepts::update);
        route.delete("/boekingen/concepten/{concept}", concepts::destroy);
        route.get("/boekingen/terugkerend", recurring_bookings::index);
        route.post("/boekingen/terugkerend", recurring_bookings::store);
        route.delete("/boekingen/terugkerend/{recurring}", recurring_bookings::destroy);
        route.post("/boekingen/terugkerend/{recurring}/overslaan", recurring_skips::store);
        route.get("/boekingen/{entry}", journal_entries::show);
        route.get("/boekingen/{entry}/correctie", corrections::create);
        route.post("/boekingen/{entry}/documenten", entry_documents::store);
        // Five files of at most 10 MB each, with room for the form around them.
        route
            .post("/documenten", documents::store)
            .middleware(LimitUploads::megabytes(51));
        route.get("/documenten", documents::index);
        route.put("/documenten/{document}/gegevens", document_details::update);
        route.put("/documenten/{document}/actueel", document_currents::update);
        route.get("/documenten/{document}/bestand", document_files::show);
        route.get("/documenten/{document}/pagina/{page}", document_pages::show);
        route.post("/boekingen/{entry}/correctie", corrections::store);
        route.post("/boekingen/{entry}/verwijderingen", redactions::store);
        route.get("/declaraties", declaraties::index);
        // One receipt of at most 10 MB, with room for the form around it.
        route
            .post("/declaraties", declaraties::store)
            .middleware(LimitUploads::megabytes(11));
        route.get("/declaraties/beoordelen", declaratie_queue::index);
        route.get("/declaraties/alle", declaratie_overview::index);
        route.get("/declaraties/uitbetalen", payment_files::index);
        route.post("/declaraties/betaalbestanden", payment_files::store);
        route.get("/declaraties/betaalbestanden/{file}", payment_files::show);
        route.get("/declaraties/{declaratie}", declaraties::show);
        route.get("/declaraties/{declaratie}/bon/{page}", declaratie_receipts::show);
        route.post("/declaraties/{declaratie}/goedkeuring", declaratie_approvals::store);
        route.post("/declaraties/{declaratie}/afwijzing", declaratie_rejections::store);
        route.get("/vaste-activa", assets::index);
        route.post("/vaste-activa", assets::store);
        route.delete("/vaste-activa/{asset}", assets::destroy);
        route.post("/vaste-activa/{asset}/afvoering", asset_disposals::store);
        route.post("/vaste-activa/afschrijving", asset_depreciations::store);
        route.put("/settings/vaste-activa", asset_settings::update);
        route.post("/declaraties/{declaratie}/vrijgave", payment_file_releases::store);
        route.get("/betalingen-aan-personen", betalingen_aan_personen::index);
        route.post("/betalingen-aan-personen", betalingen_aan_personen::store);
        route.put("/betalingen-aan-personen/jaar", vrijwilligersregeling_jaren::update);
        route.delete("/betalingen-aan-personen/{betaling}", betalingen_aan_personen::destroy);
        route.get("/betalingen-aan-personen/personen/{ontvanger}", ontvangers::show);
        route.put("/betalingen-aan-personen/personen/{ontvanger}", ontvangers::update);
        route.put(
            "/betalingen-aan-personen/personen/{ontvanger}/gegevens",
            ontvanger_gegevens::update,
        );
        route.get("/te-verwerken", te_verwerken::index);
        route.post("/te-verwerken", bank_statements::store);
        route.post("/te-verwerken/{line}/boeking", bank_line_bookings::store);
        route.post("/te-verwerken/{line}/dubbel", bank_line_duplicates::store);
        route.post("/te-verwerken/mollie/{day}", mollie_days::store);
        route.post(
            "/te-verwerken/mollie-uitbetalingen/{settlement}",
            mollie_settlements::store,
        );
        route.post("/te-verwerken/{line}/incasso", congressus_collections::store);
        route.post("/te-verwerken/mollie-facturen/{invoice}", mollie_invoices::store);
        route.post("/te-verwerken/mollie-bewegingen/{movement}", mollie_movements::store);
        route.post("/te-verwerken/congressus/overslaan", congressus_invoice_skips::store);
        route.post(
            "/te-verwerken/congressus/{invoice}/boeking",
            congressus_invoice_bookings::store,
        );
        route.post(
            "/te-verwerken/congressus/{invoice}/afboeking",
            congressus_invoice_write_offs::store,
        );
        route.get("/recovery-codes", recovery_codes::show);
        route.get("/account/passkeys", account_passkeys::index);
        route
            .post("/account/passkeys", account_passkeys::store)
            .middleware(throttle_sign_in);
        route
            .post("/account/passkeys/issuer", issuer_reauthentications::store)
            .middleware(throttle_sign_in);
        route
            .post("/account/issuer", issuer_links::store)
            .middleware(throttle_sign_in);
        route.get("/sign-in/second-factor", second_factor::show);
        route
            .post("/sign-in/second-factor", second_factor::store)
            .middleware(throttle_sign_in);
        route.put("/account/passkeys/{passkey}", account_passkeys::update);
        route
            .delete("/account/passkeys/{passkey}", account_passkeys::destroy)
            .middleware(throttle_sign_in);
        route.delete("/sign-in", sign_in::destroy);
        route.delete("/sessions", sessions::destroy);
        route.delete("/sessions/others", other_sessions::destroy);
        route.get("/settings/users", users::index);
        route.post("/settings/users", users::store);
        route.get("/settings/users/congressus", congressus_invitations::index);
        route.post("/settings/users/congressus", congressus_invitations::store);
        route.put("/settings/users/hardware-key", hardware_key::update);
        route.post("/settings/users/{user}/invitation", user_invitations::store);
        route.put("/settings/users/{user}/role", roles::update);
        route.delete("/settings/users/{user}/role", roles::destroy);
        route.put("/settings/users/{user}/booking-right", booking_rights::update);
        route.post(
            "/settings/users/{user}/penningmeester-proposal",
            penningmeester_proposals::store,
        );
        route.post("/settings/users/{user}/penningmeester", penningmeesters::store);
        route.post("/settings/users/{user}/passkey-reset", passkey_resets::store);
        route.put("/settings/users/{user}/passkey-reset", passkey_resets::update);
        route.delete("/settings/users/{user}/passkey-reset", passkey_resets::destroy);
        route.get("/rapporten/grootboek", reports::grootboek::index);
        route.get("/rapporten/grootboek/{account}", reports::grootboek::show);
        route.get("/rapporten/saldibalans", reports::saldibalans::show);
        route.get("/rapporten/balans", reports::balans::show);
        route.get("/rapporten/btw", reports::btw::show);
        route.get("/rapporten/herziening", reports::herziening::show);
        route.put("/rapporten/herziening/verhouding", herziening_ratios::update);
        route.get(
            "/rapporten/staat-van-baten-en-lasten",
            reports::staat_van_baten_en_lasten::show,
        );
        route.get("/rapporten/kostenplaatsen", reports::kostenplaatsen::index);
        route.get(
            "/rapporten/kostenplaatsen/{kostenplaats}",
            reports::kostenplaatsen::show,
        );
        route.get("/settings/kostenplaatsen", kostenplaatsen::index);
        route.put("/settings/kostenplaatsgroepen", kostenplaatsgroepen::update);
        route.post("/kostenplaatsen", kostenplaatsen::store);
        route.patch("/kostenplaatsen/{kostenplaats}", kostenplaatsen::update);
        route.delete("/kostenplaatsen/{kostenplaats}", kostenplaatsen::destroy);
        route.put(
            "/kostenplaatsen/{kostenplaats}/rekeningen",
            kostenplaats_accounts::update,
        );
        route.put("/settings/subkostenplaatsen", subkostenplaatsen_layer::update);
        route.post("/subkostenplaatsen", subkostenplaatsen::store);
        route.patch("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::update);
        route.delete("/subkostenplaatsen/{subkostenplaats}", subkostenplaatsen::destroy);
        route.get("/settings/begroting", begrotingen::index);
        route.put("/settings/begroting/drempel", budget_warning::update);
        route.put("/settings/begroting/buffer", buffer_floor::update);
        route.get("/settings/declaraties", declaratie_settings::index);
        route.put("/settings/declaraties", declaratie_settings::update);
        route.post("/begrotingen", begrotingen::store);
        route.put("/begrotingen/{begroting}", begrotingen::update);
        route.put("/begrotingen/{begroting}/vaststelling", begrotingen::adopt);
        route.get("/settings/rekeningschema", chart_of_accounts::index);
        route.post("/settings/rekeningschema/overstap", rgs_moves::store);
        route.put("/settings/rekeningschema/nummerlengte", account_number_length::update);
        route.post("/accounts", accounts::store);
        route.patch("/accounts/{account}", accounts::update);
        route.get("/settings/bankrekeningen", bank_accounts::index);
        route.post("/settings/bankrekeningen", bank_accounts::store);
        route.put("/settings/bankrekeningen/{bank}", bank_accounts::update);
        route.get("/settings/btw", fiscal_status::show);
        route.put("/settings/btw", fiscal_status::update);
        route.post("/settings/btw/status", btw_statuses::store);
        route.put("/settings/btw/btw-id", btw_ids::update);
        route.put("/settings/btw/omzetbelastingnummer", omzetbelastingnummers::update);
        route.get("/settings/sign-in", sign_in_settings::index);
        route.put("/settings/sign-in/issuer", sign_in_settings::update);
        route.delete("/settings/sign-in/issuer", sign_in_settings::destroy);
        route.put("/settings/sign-in/iban-prefill", iban_prefill::update);
        route.post("/settings/sign-in/domains", sign_in_domains::store);
        route.put("/settings/sign-in/domains/{domain}", sign_in_domains::update);
        route.delete("/settings/sign-in/domains/{domain}", sign_in_domains::destroy);
        route.post("/aanmelding/vragen/{question}/antwoord", review_answers::store);
        route.post("/aan-de-slag/overgeslagen", skipped_start_items::store);
        route.delete("/aan-de-slag/overgeslagen", skipped_start_items::destroy);
        route.get("/settings/boekjaren", boekjaren::index);
        route.post("/settings/boekjaren", boekjaren::store);
        route.post("/settings/boekjaren/{boekjaar}/afsluiting", boekjaar_closings::store);
        route.post("/settings/boekjaren/{boekjaar}/heropening", boekjaar_reopenings::store);
        route.post("/settings/boekjaren/{boekjaar}/vaststelling", boekjaar_adoptions::store);
        route.get("/settings/koppelingen", integrations::index);
        route.post("/integrations/congressus", congressus_keys::store);
        route.delete("/integrations/congressus", congressus_keys::destroy);
        route.post("/integrations/congressus/sync", congressus_syncs::store);
        route.post("/integrations/mollie", mollie_connections::store);
        route.delete("/integrations/mollie", mollie_connections::destroy);
        route.get("/integrations/mollie/callback", mollie_authorizations::show);
        route.post("/integrations/mollie/start", mollie_starts::store);
        route.post("/integrations/mollie/congressus", mollie_congressus_profiles::store);
        route.post("/integrations/mollie/opening", mollie_openings::store);
        route.get("/settings/export", exports::index);
        route.get("/exports/{boekjaar}", exports::show);
        route.put("/settings/vertrek", leaving::update);
        route.delete("/settings/vertrek", leaving::destroy);
        route.post("/settings/btw/aangiften", btw_aangiften::store);
        route.delete("/settings/btw/aangiften/{aangifte}", btw_aangiften::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
