// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The size cap on the answers of the lookups OpenCash makes without a vereniging's key.

use app::config::services::Vies;
use app::kvk::{self, KvkCheck, KvkNumber};
use app::vies::{self, ViesAnswer};
use laravel::http::client;
use laravel::testing::prelude::*;

// NOTE: OWASP ASVS 5.0 15.2.2: an answer of another server is read within a size cap, so one past
// it is no answer, which sends a signup to the review.
#[laravel::test]
async fn a_kvk_answer_past_the_size_cap_is_no_answer(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("free.bedrijfsdata.nl/*", client::response().body(" ".repeat(65 * 1024)))
        .prevent_stray_requests();
    let number = KvkNumber::try_from("12345678".to_owned()).expect("eight digits");

    assert_eq!(kvk::lookup(&number).await.check, KvkCheck::Unavailable);

    Ok(())
}

// NOTE: OWASP ASVS 5.0 15.2.2; docs/ARCHITECTURE.md 4.7: an answer past the cap is an outage,
// never "ongeldig".
#[laravel::test]
async fn a_vies_answer_past_the_size_cap_is_no_answer(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "ec.europa.eu/taxation_customs/vies/rest-api/check-vat-number",
            client::response().body(" ".repeat(65 * 1024)),
        )
        .prevent_stray_requests();
    let config = laravel::config();

    assert_eq!(
        vies::check(config.section::<Vies>(), "NL123456789B01").await,
        ViesAnswer::Unreachable
    );

    Ok(())
}
