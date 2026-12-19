// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The recovery of an account with a recovery code and an e-mailed code (#442).

use app::config::services::OpenBao;
use app::mail::{PasskeyNotice, RecoveryCodeMail};
use app::models::{AuditAction, AuditRecord, PasskeyChange, VerenigingId};
use laravel::http::client;
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::sign_in::{Authenticator, UP, UV, enrolled, follow, invited, signed_in};

const START: &str = "/recovery";
const CODE: &str = "/recovery/code";
const PASSKEY: &str = "/recovery/passkey";

/// Enrols the penningmeester of a new vereniging and returns the recovery codes and the passkey.
async fn enrolled_with_codes(app: &Application) -> laravel::Result<(VerenigingId, Vec<String>, Authenticator)> {
    let (vereniging, link) = invited(app, "Synthetica").await?;
    let (response, passkey) = enrolled(app, &link).await;
    let codes = follow(app, &response)
        .await
        .assert_inertia()
        .prop("codes")
        .and_then(Value::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(|code| code.as_str().map(str::to_owned))
                .collect()
        })
        .expect("codes");

    Ok((vereniging, codes, passkey))
}

/// Starts a recovery as a guest in a browser of its own and returns the response.
async fn start(app: &Application, email: &str, code: &str) -> TestResponse {
    let page = app.get(START).await;
    page.assert_inertia().component("Auth/Recover");

    app.post(START)
        .with_cookies_from(&page)
        .form([("email", email), ("code", code)])
        .await
}

/// Returns the codes the recovery e-mails queued, in order.
fn emailed(mail: &mail::MailFake) -> Vec<String> {
    mail.queued::<RecoveryCodeMail>()
        .iter()
        .map(|queued| queued.mailable().code().to_owned())
        .collect()
}

/// Posts an e-mailed code from the session of `response`.
async fn enter(app: &Application, response: &TestResponse, code: &str) -> TestResponse {
    app.post(CODE)
        .with_cookies_from(response)
        .from(CODE)
        .form([("code", code)])
        .await
}

// NOTE: NIST SP 800-63B-4 §4.2.2.2, ASVS 5.0 6.4.4: an own recovery code and an e-mailed code give
// a new passkey; the code is used once, recorded, and announced (6.3.7).
#[laravel::test]
async fn a_recovery_code_and_the_e_mailed_code_give_a_new_passkey(app: Application) -> laravel::Result<()> {
    let (vereniging, codes, _) = enrolled_with_codes(&app).await?;
    let mail = mail::fake();
    let queue = queue::fake();

    // The code as a person may type it: upper case, in groups.
    let typed = codes[0]
        .to_uppercase()
        .as_bytes()
        .chunks(5)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join("-");
    let started = start(&app, "Pen@Example.test", &typed).await;
    started.assert_redirect_to(CODE).assert_guest();
    mail.assert_queued_to::<RecoveryCodeMail>("pen@example.test");
    let sent = emailed(&mail);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].len() == 6 && sent[0].chars().all(|char| char.is_ascii_digit()));
    follow(&app, &started)
        .await
        .assert_inertia()
        .component("Auth/RecoveryCode");

    let passed = enter(&app, &started, &sent[0]).await;
    passed.assert_redirect_to(PASSKEY).assert_guest();
    let page = follow(&app, &passed).await;
    let options = page
        .assert_inertia()
        .component("Auth/RecoveryPasskey")
        .prop("options")
        .cloned()
        .expect("options");
    let mut passkey = Authenticator::new();
    let recovered = app
        .post(PASSKEY)
        .with_cookies_from(&page)
        .json(passkey.create(&options, UP | UV))
        .await;
    recovered.assert_redirect_to("/account/passkeys").assert_authenticated();
    follow(&app, &recovered)
        .await
        .assert_inertia()
        .component("Account/Passkeys")
        .has_count("passkeys", 2)
        .flash("changed", true);

    let notices = queue.pushed::<PasskeyNotice>();
    assert_eq!(notices.len(), 1, "the penningmeester is the only one to tell");
    assert_eq!(notices[0].job().change, PasskeyChange::Recovered);
    vereniging
        .scope(async || {
            let used = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::RecoveryCodeUsed))
                .count()
                .await?;
            assert_eq!(used, 1);
            Ok(())
        })
        .await?;

    // The new passkey signs in; the used code starts no second recovery.
    passkey.counter = 2;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();
    start(&app, "pen@example.test", &codes[0])
        .await
        .assert_redirect_to(CODE);
    assert_eq!(emailed(&mail).len(), 1);

    Ok(())
}

// NOTE: ASVS 5.0 6.3.8: recovery tells nobody which addresses have an account. An unknown address,
// a wrong recovery code and a right one get the same answer and the same code page; only a matching
// pair mails a code.
#[laravel::test]
async fn recovery_answers_a_known_and_an_unknown_address_alike(app: Application) -> laravel::Result<()> {
    let (_, codes, _) = enrolled_with_codes(&app).await?;
    let mail = mail::fake();

    start(&app, "pen@example.test", "").await.assert_invalid(&["code"]);
    let unknown = start(&app, "nobody@example.test", codes[0].as_str()).await;
    let wrong = start(&app, "pen@example.test", "000000000000000000000000000000").await;
    for started in [&unknown, &wrong] {
        started.assert_redirect_to(CODE).assert_guest();
        follow(&app, started)
            .await
            .assert_inertia()
            .component("Auth/RecoveryCode")
            .missing("vereniging");
        enter(&app, started, "123456")
            .await
            .assert_redirect_to(CODE)
            .assert_invalid(&["code"]);
    }
    assert!(emailed(&mail).is_empty(), "a wrong pair mails nothing");

    let right = start(&app, "pen@example.test", codes[0].as_str()).await;
    right.assert_redirect_to(CODE).assert_guest();
    follow(&app, &right)
        .await
        .assert_inertia()
        .component("Auth/RecoveryCode")
        .missing("vereniging");
    assert_eq!(emailed(&mail).len(), 1, "only the right pair mails a code");

    Ok(())
}

// NOTE: ASVS 5.0 6.3.8, 6.6.3: a recovery of an unknown address refuses every code and ends after
// the same 5 attempts as any other.
#[laravel::test]
async fn a_recovery_of_an_unknown_address_ends_after_five_codes(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let started = start(&app, "nobody@example.test", "abcde-fghij-klmno").await;
    started.assert_redirect_to(CODE);
    for _ in 0..4 {
        enter(&app, &started, "123456")
            .await
            .assert_invalid_messages(&[("code", "emailedCode")]);
    }
    enter(&app, &started, "123456")
        .await
        .assert_invalid_messages(&[("code", "recoveryOver")]);
    assert!(emailed(&mail).is_empty());

    Ok(())
}

// NOTE: owner, 2026-12-18 (#707): the address has accounts at two verenigingen; the recovery code
// finds the one it belongs to, and mails that account alone.
#[laravel::test]
async fn the_recovery_code_finds_its_vereniging(app: Application) -> laravel::Result<()> {
    let (_, codes, _) = enrolled_with_codes(&app).await?;
    let (_, other) = invited(&app, "Andere").await?;
    enrolled(&app, &other).await;
    let mail = mail::fake();

    let started = start(&app, "pen@example.test", codes[0].as_str()).await;
    started.assert_redirect_to(CODE);
    assert_eq!(emailed(&mail).len(), 1);
    let passed = enter(&app, &started, &emailed(&mail)[0]).await;
    passed.assert_redirect_to(PASSKEY);
    follow(&app, &passed)
        .await
        .assert_inertia()
        .component("Auth/RecoveryPasskey")
        .equals("vereniging", "Synthetica");

    Ok(())
}

// NOTE: ASVS 5.0 6.5.5, 6.6.2, 6.6.3: the e-mailed code lives 10 minutes, works only in the session
// that asked for it, and takes 5 attempts.
#[laravel::test]
async fn the_e_mailed_code_expires_stays_in_its_session_and_takes_five_attempts(
    app: Application,
) -> laravel::Result<()> {
    let (_, codes, _) = enrolled_with_codes(&app).await?;
    let mail = mail::fake();

    let first = start(&app, "pen@example.test", &codes[0]).await;
    let right = emailed(&mail)[0].clone();
    let wrong = if right == "000000" { "111111" } else { "000000" };
    for _ in 0..4 {
        enter(&app, &first, wrong).await.assert_invalid(&["code"]);
    }
    enter(&app, &first, wrong).await.assert_invalid(&["code"]);
    let after = enter(&app, &first, &right).await;
    after.assert_invalid(&["code"]);
    assert!(
        after
            .header("location")
            .is_none_or(|location| !location.ends_with(PASSKEY))
    );

    // A code typed in another browser opens nothing.
    let second = start(&app, "pen@example.test", &codes[1]).await;
    let right = emailed(&mail)[1].clone();
    let elsewhere = app.get(START).await;
    enter(&app, &elsewhere, &right).await.assert_invalid(&["code"]);

    // Eleven minutes later the code is over.
    app.travel(11.minutes());
    enter(&app, &second, &right).await.assert_invalid(&["code"]);

    // The passkey page opens only after both codes passed.
    app.get(PASSKEY)
        .with_cookies_from(&second)
        .await
        .assert_redirect_to(START);

    Ok(())
}

#[laravel::test]
async fn the_recovery_pages_are_for_guests_only(app: Application) -> laravel::Result<()> {
    let (_, _, passkey) = enrolled_with_codes(&app).await?;
    let mut passkey = passkey;
    passkey.counter = 2;
    let session = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;

    for path in [START, CODE, PASSKEY] {
        app.get(path)
            .with_cookies_from(&session)
            .await
            .assert_redirect_to("/home");
    }

    Ok(())
}

/// Returns the OpenBao calls `http` recorded after the first `from`, by method and path.
fn bao_calls(http: &client::HttpFake, from: usize) -> Vec<String> {
    http.sent()
        .iter()
        .skip(from)
        .map(|request| {
            let url = request.url();
            let path = url.find("/v1/").map_or(url, |at| &url[at..]);
            format!("{} {path}", request.method())
        })
        .collect()
}

// NOTE: ASVS 5.0 6.3.8: "different response times" must not tell which users exist. A known
// address with a wrong code and an unknown address make the same OpenBao calls and the same query,
// so they do the same work; only the right pair goes on to the account.
#[laravel::test]
async fn a_known_and_an_unknown_address_do_the_same_work(app: Application) -> laravel::Result<()> {
    let (_, codes, _) = enrolled_with_codes(&app).await?;
    let _mail = mail::fake();
    let bao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    let http = client::fake().allow_stray_requests([format!("{bao}/*")]);

    let before = http.sent().len();
    start(&app, "nobody@example.test", codes[0].as_str())
        .await
        .assert_redirect_to(CODE);
    let unknown = bao_calls(&http, before);
    let before = http.sent().len();
    start(&app, "pen@example.test", "000000000000000000000000000000")
        .await
        .assert_redirect_to(CODE);
    let known = bao_calls(&http, before);

    assert!(!unknown.is_empty(), "the address is looked up through OpenBao");
    assert_eq!(known, unknown, "no vereniging key is touched for a known address");

    Ok(())
}
