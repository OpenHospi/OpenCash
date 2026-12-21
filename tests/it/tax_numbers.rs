// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The VIES check of the btw-id, which warns and never blocks, and the omzetbelastingnummer with
//! its elfproef (docs/ARCHITECTURE.md 4.7).

use std::net::TcpListener;
use std::time::{Duration, Instant};

use app::config::services::OpenBao;
use app::models::{
    AuditAction, AuditRecord, BtwPlicht, BtwStatus, NotAnOmzetbelastingnummer, Omzetbelastingnummer, User, Vereniging,
    VerenigingId,
};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};

const BTW: &str = "/settings/btw";
/// One form holds both numbers; an empty field removes its number.
const NUMBERS: &str = "/settings/btw/nummers";
const VIES: &str = "ec.europa.eu/taxation_customs/vies/rest-api/check-vat-number";

/// Fakes VIES with `answer`; the key service runs for real.
pub(crate) fn vies(answer: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with(VIES, answer)
}

/// The answer of VIES for a btw-id it knows, or not, in the shape of `CheckVatResponse`.
pub(crate) fn known(valid: bool) -> Value {
    json!({
        "countryCode": "NL",
        "vatNumber": "123456789B01",
        "requestDate": "2027-01-04T10:00:00.000Z",
        "valid": valid,
        "requestIdentifier": "",
        "name": "---",
        "address": "---",
    })
}

/// Saves `btw_id` as `user` and returns what the page then says of VIES.
async fn save(app: &Application, a: VerenigingId, user: &User, btw_id: &str) -> Value {
    let back = as_user(
        app.put(NUMBERS)
            .form([("btw_id", btw_id), ("omzetbelastingnummer", "")]),
        a,
        user,
    )
    .await;
    back.assert_redirect_to(BTW);
    let page = as_user(app.get(BTW).with_cookies_from(&back), a, user).await;
    page.assert_inertia().page().flash["vies"].clone()
}

async fn btw_plichtig(cast: &Cast) -> laravel::Result<()> {
    cast.id
        .scope(async || BtwStatus::set(&cast.pen, date(2027, 1, 1), BtwPlicht::BtwPlichtig).await)
        .await
}

async fn stored(vereniging: VerenigingId) -> laravel::Result<Vereniging> {
    vereniging
        .scope(async || Vereniging::find_or_fail(vereniging).await)
        .await
}

// NOTE: VIES "Vies on-the-Web Endpoint" 1.0.0, `POST /check-vat-number`; docs/ARCHITECTURE.md 4.7
// (owner, 2026-12-14): the check warns and never blocks.
#[laravel::test]
async fn vies_is_asked_and_an_unknown_btw_id_is_kept_with_a_warning(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    btw_plichtig(&a).await?;

    let http = vies(known(true));
    assert_eq!(save(&app, a.id, &a.pen, "NL123456789B01").await, "valid");
    http.assert_sent(|request: &Request| {
        request.method() == Method::POST
            && request.url() == format!("https://{VIES}")
            && request.data()["countryCode"] == "NL"
            && request.data()["vatNumber"] == "123456789B01"
    });
    drop(http);

    let _http = vies(known(false));
    assert_eq!(save(&app, a.id, &a.pen, "NL123456789B01").await, "invalid");
    assert_eq!(
        stored(a.id).await?.decrypt_btw_id().await?.as_deref(),
        Some("NL123456789B01"),
        "kept all the same"
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.7: no answer or an error is "VIES is niet bereikbaar", never
// "ongeldig"; MS_UNAVAILABLE is the member state's register not answering.
#[laravel::test]
async fn an_outage_says_vies_is_unreachable_and_keeps_the_btw_id(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    btw_plichtig(&a).await?;
    let unavailable = client::response()
        .status(500)
        .json(json!({ "actionSucceed": false, "errorWrappers": [{ "error": "MS_UNAVAILABLE" }] }));
    let concurrent = client::response()
        .status(200)
        .json(json!({ "actionSucceed": false, "errorWrappers": [{ "error": "MS_MAX_CONCURRENT_REQ" }] }));

    for answer in [
        client::FakeHandler::from(unavailable),
        concurrent.into(),
        client::failed_connection(),
        client::response().status(200).body("<html>maintenance</html>").into(),
        // A valid answer over the cap is unread (ASVS 5.0 15.2.2).
        client::response()
            .status(200)
            .body(format!("{}{}", " ".repeat(65 * 1024), known(true)))
            .into(),
    ] {
        let _http = vies(answer);
        assert_eq!(save(&app, a.id, &a.pen, "NL123456789B01").await, "unreachable");
        assert!(stored(a.id).await?.btw_id.is_some());
    }

    // Removing the btw-id asks nothing.
    let http = vies(known(true));
    let back = as_user(
        app.put(NUMBERS).form([("btw_id", ""), ("omzetbelastingnummer", "")]),
        a.id,
        &a.pen,
    )
    .await;
    back.assert_redirect_to(BTW);
    http.assert_not_sent(|request: &Request| request.url().contains(VIES));

    Ok(())
}

/// A VIES that accepts the connection and never answers.
fn with_silent_vies() -> Application {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("a bound port");
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    app::testing::configure()
        .with_env("VIES_URL", format!("http://{address}"))
        .create()
}

// NOTE: reliability.md, "Every external call has a timeout": VIES gets 10 seconds.
#[laravel::test(app = with_silent_vies)]
async fn a_vies_that_does_not_answer_in_time_is_unreachable(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    btw_plichtig(&a).await?;

    let started = Instant::now();
    assert_eq!(save(&app, a.id, &a.pen, "NL123456789B01").await, "unreachable");
    assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());

    Ok(())
}

// NOTE: Belastingdienst ODB, Omzetbelasting Aangifte 2027 NT21, element 621088, rules 2082151 to
// 2082155 and 1029324; 123456782 passes the elfproef (9×1 + 8×2 + … + 2×8 = 156, 156 mod 11 = 2).
#[test]
fn the_omzetbelastingnummer_follows_the_rules_of_the_aangifte() {
    assert_eq!(Omzetbelastingnummer::check("123456782B01"), Ok(()));
    assert_eq!(Omzetbelastingnummer::check("111111110B99"), Ok(()));
    for (text, reason) in [
        ("123456782", NotAnOmzetbelastingnummer::Format),
        ("12345678B01", NotAnOmzetbelastingnummer::Format),
        ("1234567820B01", NotAnOmzetbelastingnummer::Format),
        ("123456782b01", NotAnOmzetbelastingnummer::Format),
        ("123456782X01", NotAnOmzetbelastingnummer::Format),
        ("12345678AB01", NotAnOmzetbelastingnummer::Format),
        ("123456782B1", NotAnOmzetbelastingnummer::Format),
        ("123456782B0A", NotAnOmzetbelastingnummer::Format),
        ("NL123456782B01", NotAnOmzetbelastingnummer::Format),
        (" 123456782B01", NotAnOmzetbelastingnummer::Format),
        ("000000000B01", NotAnOmzetbelastingnummer::Zeros),
        ("123456782B00", NotAnOmzetbelastingnummer::Subnummer),
        ("123456789B01", NotAnOmzetbelastingnummer::Elfproef),
        ("100000005B01", NotAnOmzetbelastingnummer::Elfproef),
        // 9×1 + 2×6 = 21, and 21 mod 11 = 10 matches no digit.
        ("100000060B01", NotAnOmzetbelastingnummer::Elfproef),
    ] {
        assert_eq!(Omzetbelastingnummer::check(text), Err(reason), "{text}");
    }
}

async fn enter(app: &Application, a: VerenigingId, user: &User, number: &str) -> TestResponse {
    as_user(
        app.put(NUMBERS)
            .form([("btw_id", ""), ("omzetbelastingnummer", number)]),
        a,
        user,
    )
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.7 (owner, 2026-12-15): the omzetbelastingnummer is optional and
// encrypted under the vereniging's key (4.1); every refusal names its rule.
#[laravel::test]
async fn the_penningmeester_enters_an_omzetbelastingnummer_and_a_wrong_one_is_refused(
    app: Application,
) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    btw_plichtig(&a).await?;

    for (wrong, key) in [
        ("12345678B01", "omzetbelastingnummer"),
        ("000000000B01", "omzetbelastingnummerZeros"),
        ("123456782B00", "omzetbelastingnummerSubnummer"),
        ("123456789B01", "omzetbelastingnummerElfproef"),
    ] {
        enter(&app, a.id, &a.pen, wrong)
            .await
            .assert_invalid_messages(&[("omzetbelastingnummer", key)]);
    }
    assert_eq!(stored(a.id).await?.omzetbelastingnummer, None);

    enter(&app, a.id, &a.pen, "123456782B01").await.assert_redirect_to(BTW);
    let sealed = stored(a.id).await?.omzetbelastingnummer.expect("stored");
    assert!(!sealed.windows(9).any(|part| part == b"123456782"), "stored encrypted");
    as_user(app.get(BTW), a.id, &a.pen)
        .await
        .assert_inertia()
        .equals("omzetbelastingnummer", "123456782B01");

    enter(&app, a.id, &a.pen, "").await.assert_redirect_to(BTW);
    assert_eq!(stored(a.id).await?.omzetbelastingnummer, None);
    let changes =
        a.id.scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::OmzetbelastingnummerChanged))
                .count()
                .await
        })
        .await?;
    assert_eq!(changes, 2);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_sets_the_numbers_of_their_own_vereniging(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    btw_plichtig(&a).await?;
    btw_plichtig(&b).await?;
    let http = vies(known(true));

    for holder in [&a.bestuurslid, &a.kascommissie, &a.aspirant, &a.lid] {
        enter(&app, a.id, holder, "123456782B01").await.assert_forbidden();
        as_user(
            app.put(NUMBERS)
                .form([("btw_id", "NL123456789B01"), ("omzetbelastingnummer", "")]),
            a.id,
            holder,
        )
        .await
        .assert_forbidden();
    }
    app.put(NUMBERS)
        .form([("btw_id", ""), ("omzetbelastingnummer", "123456782B01")])
        .await
        .assert_redirect_to("/sign-in");
    http.assert_nothing_sent();
    assert_eq!(stored(a.id).await?.omzetbelastingnummer, None);

    // Another vereniging's penningmeester sets only that vereniging's number.
    enter(&app, b.id, &b.pen, "111111110B99").await.assert_redirect_to(BTW);
    assert_eq!(stored(a.id).await?.omzetbelastingnummer, None);
    assert_eq!(
        stored(b.id).await?.decrypt_omzetbelastingnummer().await?.as_deref(),
        Some("111111110B99")
    );
    as_user(app.get(BTW), a.id, &a.pen)
        .await
        .assert_inertia()
        .equals("omzetbelastingnummer", json!(null));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.7: the form saves both numbers at once; a number that did not
// change leaves no audit record.
#[laravel::test]
async fn one_save_sets_both_numbers_and_an_unchanged_one_is_left_alone(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    btw_plichtig(&a).await?;
    let both = [("btw_id", "NL123456789B01"), ("omzetbelastingnummer", "123456782B01")];
    let changes = |action: AuditAction| {
        a.id.scope(async move || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
    };

    let _http = vies(known(true));
    as_user(app.put(NUMBERS).form(both), a.id, &a.pen)
        .await
        .assert_redirect_to(BTW);
    let vereniging = stored(a.id).await?;
    assert_eq!(vereniging.decrypt_btw_id().await?.as_deref(), Some("NL123456789B01"));
    assert_eq!(
        vereniging.decrypt_omzetbelastingnummer().await?.as_deref(),
        Some("123456782B01")
    );

    as_user(app.put(NUMBERS).form(both), a.id, &a.pen)
        .await
        .assert_redirect_to(BTW);
    assert_eq!(changes(AuditAction::BtwIdChanged).await?, 1);
    assert_eq!(changes(AuditAction::OmzetbelastingnummerChanged).await?, 1);

    Ok(())
}
