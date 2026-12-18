// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup of a new vereniging: the e-mailed code, the passkey that founds a pending
//! administration, the KvK check against recorded synthetic answers of free.bedrijfsdata.nl, claims
//! of a number in use, and the signup limits (docs/ARCHITECTURE.md 4.3 and 4.4).

use app::kvk::KvkCheck;
use app::models::{
    BoardRole, Role, RoleKind, Signup, SignupCodeMail, SignupSignIn, User, Vereniging, VerenigingStatus, fast_lane,
    names_another_legal_form,
};
use laravel::http::client;
use laravel::mail;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use std::net::IpAddr;

use crate::sign_in::{Authenticator, UP, UV, follow};

const KVK: &str = "90000001";

/// The answer of free.bedrijfsdata.nl for an active legal entity with `KVK`.
pub(crate) fn found() -> Value {
    json!({ "status": "ok", "found": 1, "kvk": [
        { "id": 1, "coc": KVK, "vestiging": "000000000001", "name": "Synthetica", "city": "Utrecht", "type": "Rechtspersoon", "active": 1 }
    ] })
}

/// Answers the KvK source with `answer`, and lets the calls to the run's OpenBao through.
pub(crate) fn kvk_answers(answer: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = std::env::var("OPENBAO_ADDR").expect("the run's OpenBao");
    client::fake()
        .allow_stray_requests([format!("{}/*", openbao.trim_end_matches('/'))])
        .with("free.bedrijfsdata.nl/*", answer)
}

/// A browser that walks the signup, carrying its cookies from one answer to the next.
struct Applicant<'a> {
    app: &'a Application,
    last: Option<TestResponse>,
    ip: IpAddr,
}

impl<'a> Applicant<'a> {
    fn new(app: &'a Application) -> Self {
        Self {
            app,
            last: None,
            ip: IpAddr::from([203, 0, 113, 10]),
        }
    }

    fn at(app: &'a Application, ip: impl Into<IpAddr>) -> Self {
        Self {
            app,
            last: None,
            ip: ip.into(),
        }
    }

    async fn get(&mut self, path: &str) -> &TestResponse {
        let request = self.app.get(path).with_ip(self.ip);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.await);
        self.last.as_ref().expect("a response")
    }

    async fn post(&mut self, path: &str, body: Value) -> &TestResponse {
        let request = self.app.post(path).with_ip(self.ip).from(path);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.json(body).await);
        self.last.as_ref().expect("a response")
    }

    async fn put(&mut self, path: &str) -> &TestResponse {
        let request = self.app.put(path).with_ip(self.ip).from(path);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.json(json!({})).await);
        self.last.as_ref().expect("a response")
    }

    /// Starts the signup with `email` and returns the code the e-mail carried.
    async fn start(&mut self, email: &str) -> String {
        let mail = mail::fake();
        self.get("/aanmelden")
            .await
            .assert_inertia()
            .component("Auth/Signup")
            .equals("step", 1);
        self.post("/aanmelden", json!({ "name": "Pen", "email": email }))
            .await
            .assert_redirect_to("/aanmelden/code");
        let queued = mail.queued::<SignupCodeMail>();
        assert_eq!(queued.len(), 1);
        assert!(queued[0].has_to(&email.to_lowercase()));
        queued[0].mailable().code().to_owned()
    }

    /// Walks every step after the code with a vereniging named `name` and `vereniging`'s fields,
    /// and returns the answer to the passkey.
    async fn finish(&mut self, name: &str, vereniging: Value) -> TestResponse {
        let mut body = json!({ "name": name, "city": "Utrecht", "board_role": "secretaris" });
        body.as_object_mut()
            .expect("an object")
            .extend(vereniging.as_object().expect("an object").clone());
        self.post("/aanmelden/vereniging", body)
            .await
            .assert_redirect_to("/aanmelden/boekjaar");
        self.post(
            "/aanmelden/boekjaar",
            json!({ "year_start": "2026-09-01", "role_address": "Bestuur@Example.test" }),
        )
        .await
        .assert_redirect_to("/aanmelden/passkey");
        let options = self
            .get("/aanmelden/passkey")
            .await
            .assert_inertia()
            .component("Auth/Signup")
            .prop("options")
            .cloned()
            .expect("options");
        let answer = Authenticator::new().create(&options, UP | UV);
        self.post("/aanmelden/passkey", answer).await;
        self.last.take().expect("a response")
    }
}

/// Signs up `name` with a KvK number, the KvK source answering `answer`, and returns the answer to
/// the passkey.
pub(crate) async fn signed_up(app: &Application, name: &str, email: &str, ip: [u8; 4]) -> TestResponse {
    let mut applicant = Applicant::at(app, ip);
    let code = applicant.start(email).await;
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    applicant.finish(name, json!({ "no_kvk": false, "kvk": KVK })).await
}

/// Reads the vereniging of `slug` with its signup.
async fn founded(slug: &str) -> laravel::Result<(Vereniging, Signup)> {
    let vereniging = Vereniging::by_slug(slug).await?;
    let signup = vereniging
        .id
        .scope(async || Signup::find_or_fail(vereniging.id).await)
        .await?;

    Ok((vereniging, signup))
}

// NOTE: docs/ARCHITECTURE.md 4.3 and 4.4: the applicant confirms the address with a code, enrols a
// passkey and gets recovery codes; the vereniging starts pending with the applicant as penningmeester.
#[laravel::test]
async fn a_signup_founds_a_pending_vereniging_with_its_penningmeester(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let response = signed_up(&app, "Synthetica", "Pen@Example.test", [203, 0, 113, 10]).await;
    response.assert_redirect_to("/recovery-codes").assert_authenticated();
    let codes = follow(&app, &response).await;
    codes
        .assert_inertia()
        .component("Auth/RecoveryCodes")
        .has_count("codes", 10);

    let (vereniging, signup) = founded("synthetica").await?;
    assert_eq!(vereniging.status, VerenigingStatus::Pending);
    assert_eq!(vereniging.kvk_number.as_deref(), Some(KVK));
    assert_eq!(signup.kvk_check, KvkCheck::Passed);
    assert_eq!(signup.city, "Utrecht");
    assert_eq!(signup.sign_in, SignupSignIn::Passkey);
    assert_eq!(signup.email_domain, "example.test");
    assert_eq!(signup.board_role, BoardRole::Secretaris);
    assert!(signup.applicant.is_none(), "only a claim keeps the applicant's name");
    assert!(!signup.fast_lane, "a passkey signup never takes the fast lane");
    vereniging
        .id
        .scope(async || {
            assert_eq!(
                vereniging.decrypt_role_address().await?.as_deref(),
                Some("bestuur@example.test")
            );
            let user = User::query()
                .filter(User::vereniging_id.eq(vereniging.id))
                .first_or_fail()
                .await?;
            assert_eq!(user.person().await?.email, "pen@example.test");
            let role = Role::query().filter(Role::user_id.eq(user.id)).first_or_fail().await?;
            assert_eq!(role.kind, RoleKind::Penningmeester);
            Ok(())
        })
        .await?;

    // The app tells the applicant what waits on the review.
    app.get("/home")
        .with_cookies_from(&codes)
        .await
        .assert_inertia()
        .equals("shell.banner.kind", "pending");

    Ok(())
}

// NOTE: decision on #494 (2026-12-18): the confirmation of the deletion goes to the role address the
// signup gave, in place of the first penningmeester's address.
#[laravel::test]
async fn the_deletion_confirmation_goes_to_the_role_address(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    signed_up(&app, "Synthetica", "pen@example.test", [203, 0, 113, 10])
        .await
        .assert_redirect_to("/recovery-codes");
    let (vereniging, _) = founded("synthetica").await?;
    let recipients = vereniging
        .id
        .scope(async || vereniging.deletion_recipients().await)
        .await?;
    let addresses: Vec<&str> = recipients.iter().map(|(person, _)| person.email.as_str()).collect();
    assert_eq!(addresses, ["bestuur@example.test"]);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-16), ASVS 5.0 6.3.6: the code confirms the address
// and signs nobody in.
#[laravel::test]
async fn the_code_confirms_the_address_and_signs_nobody_in(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("pen@example.test").await;
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_redirect_to("/aanmelden/vereniging")
        .assert_guest();
    // The same code again goes on, and confirms nothing new.
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_redirect_to("/aanmelden/vereniging")
        .assert_guest();
    app.get("/home").await.assert_redirect();

    Ok(())
}

// NOTE: ASVS 5.0 6.6.2: the code works only in the session that asked for it.
#[laravel::test]
async fn the_code_works_only_in_its_own_session(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("pen@example.test").await;
    let mut other = Applicant::new(&app);
    other.get("/aanmelden").await;
    other
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_redirect_to("/aanmelden");
    other
        .get("/aanmelden/vereniging")
        .await
        .assert_redirect_to("/aanmelden");

    Ok(())
}

// NOTE: ASVS 5.0 6.6.3: 5 attempts per code, then a new code.
#[laravel::test]
async fn a_code_takes_five_attempts(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("pen@example.test").await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for left in (1..5).rev() {
        applicant
            .post("/aanmelden/code", json!({ "code": wrong }))
            .await
            .assert_invalid_messages(&[("code", format!("signupCodeWrong|{left}").as_str())]);
    }
    applicant
        .post("/aanmelden/code", json!({ "code": wrong }))
        .await
        .assert_invalid_messages(&[("code", "signupCodeBlocked")]);
    // The right code no longer works.
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_invalid_messages(&[("code", "signupCodeBlocked")]);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-16): a code works 15 minutes.
#[laravel::test]
async fn a_code_expires_after_fifteen_minutes(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("pen@example.test").await;
    app.travel(15.minutes());
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_invalid_messages(&[("code", "signupCodeExpired")]);

    Ok(())
}

// NOTE: ASVS 5.0 6.6.3: a new code waits a minute after the last, and an address gets a few an hour.
#[laravel::test(app = tight_limits)]
async fn new_codes_wait_a_minute_and_are_limited_per_hour(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut applicant = Applicant::new(&app);
    applicant
        .post("/aanmelden", json!({ "name": "Pen", "email": "pen@example.test" }))
        .await;
    applicant
        .put("/aanmelden/code")
        .await
        .assert_invalid_messages(&[("code", "signupCodeWait")]);
    app.travel(1.minutes());
    applicant
        .put("/aanmelden/code")
        .await
        .assert_redirect_to("/aanmelden/code");
    app.travel(1.minutes());
    applicant
        .put("/aanmelden/code")
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();
    assert_eq!(mail.queued::<SignupCodeMail>().len(), 2);
    // The new code replaces the old one.
    let codes: Vec<String> = mail
        .queued::<SignupCodeMail>()
        .iter()
        .map(|queued| queued.mailable().code().to_owned())
        .collect();
    if codes[0] != codes[1] {
        applicant
            .post("/aanmelden/code", json!({ "code": codes[0] }))
            .await
            .assert_invalid_messages(&[("code", "signupCodeWrong|4")]);
    }
    applicant
        .post("/aanmelden/code", json!({ "code": codes[1] }))
        .await
        .assert_redirect_to("/aanmelden/vereniging");

    Ok(())
}

#[laravel::test]
async fn a_step_is_reached_only_after_the_steps_before_it(app: Application) -> laravel::Result<()> {
    for path in [
        "/aanmelden/code",
        "/aanmelden/vereniging",
        "/aanmelden/boekjaar",
        "/aanmelden/passkey",
    ] {
        app.get(path).await.assert_redirect_to("/aanmelden");
    }
    let mut applicant = Applicant::new(&app);
    applicant.start("pen@example.test").await;
    for path in ["/aanmelden/vereniging", "/aanmelden/boekjaar", "/aanmelden/passkey"] {
        applicant.get(path).await.assert_redirect_to("/aanmelden/code");
    }
    applicant
        .post("/aanmelden/passkey", json!({}))
        .await
        .assert_redirect_to("/aanmelden/code");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: a vereniging without KvK registration gives a description and a
// public link; with one, the number has eight digits.
#[laravel::test]
async fn the_vereniging_step_refuses_what_the_review_cannot_use(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("pen@example.test").await;
    applicant.post("/aanmelden/code", json!({ "code": code })).await;
    let base = json!({ "name": "Synthetica", "city": "Utrecht", "board_role": "voorzitter" });
    let with = |extra: Value| {
        let mut body = base.clone();
        body.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        body
    };
    for (body, field) in [
        (with(json!({ "no_kvk": false })), "kvk"),
        (with(json!({ "no_kvk": false, "kvk": "1234567" })), "kvk"),
        (with(json!({ "no_kvk": false, "kvk": "1234567a" })), "kvk"),
        (with(json!({ "no_kvk": true, "link": "https://example.org" })), "about"),
        (
            with(json!({ "no_kvk": true, "about": "Dispuut", "link": "http://example.org" })),
            "link",
        ),
        (with(json!({ "no_kvk": true, "about": "Dispuut" })), "link"),
        (
            with(json!({ "no_kvk": false, "kvk": KVK, "board_role": "koning" })),
            "board_role",
        ),
        (with(json!({ "no_kvk": false, "kvk": KVK, "city": null })), "city"),
    ] {
        applicant
            .post("/aanmelden/vereniging", body)
            .await
            .assert_invalid(&[field]);
    }
    applicant
        .get("/aanmelden/boekjaar")
        .await
        .assert_redirect_to("/aanmelden/vereniging");

    Ok(())
}

#[laravel::test]
async fn a_vereniging_without_kvk_number_signs_up_without_the_check(app: Application) -> laravel::Result<()> {
    let kvk = kvk_answers(404_u16);
    let mut applicant = Applicant::new(&app);
    let code = applicant.start("lid@example.org").await;
    applicant.post("/aanmelden/code", json!({ "code": code })).await;
    applicant
        .finish(
            "Dispuut Synthetica",
            json!({ "no_kvk": true, "about": "Dispuut van 24 leden.", "link": "https://dispuut.example.org" }),
        )
        .await
        .assert_redirect_to("/recovery-codes");
    kvk.assert_not_sent(|request| request.url().contains("bedrijfsdata"));
    let (vereniging, signup) = founded("dispuut-synthetica").await?;
    assert_eq!(vereniging.kvk_number, None);
    assert_eq!(signup.kvk_check, KvkCheck::None);
    assert_eq!(signup.about.as_deref(), Some("Dispuut van 24 leden."));
    assert_eq!(signup.link.as_deref(), Some("https://dispuut.example.org"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: every answer the check does not know, and every outage, goes to the
// review; none stops the signup and none passes.
#[laravel::test]
async fn every_kvk_answer_is_recorded_for_the_review(app: Application) -> laravel::Result<()> {
    let item = |kind: &str, active: u8| json!({ "status": "ok", "found": 1, "kvk": [{ "id": 1, "coc": KVK, "vestiging": "1", "name": "S", "city": "U", "type": kind, "active": active }] });
    let cases: [(client::FakeHandler, KvkCheck); 8] = [
        (found().into(), KvkCheck::Passed),
        (
            json!({ "status": "ok", "found": 0, "kvk": [] }).into(),
            KvkCheck::NotFound,
        ),
        (item("Rechtspersoon", 0).into(), KvkCheck::Inactive),
        (item("Eenmanszaak", 1).into(), KvkCheck::OtherType),
        (json!({ "results": [] }).into(), KvkCheck::Unexpected),
        ("<html>".into(), KvkCheck::Unexpected),
        (client::failed_connection(), KvkCheck::Unavailable),
        (503_u16.into(), KvkCheck::Unavailable),
    ];
    for (index, (answer, check)) in cases.into_iter().enumerate() {
        let _kvk = kvk_answers(answer);
        let name = format!("Synthetica {index}");
        let address = u8::try_from(index).expect("a small index");
        let response = signed_up(
            &app,
            &name,
            &format!("pen{index}@example.test"),
            [198, 51, 100, address],
        )
        .await;
        response.assert_redirect_to("/recovery-codes");
        let (vereniging, signup) = founded(&format!("synthetica-{index}")).await?;
        assert_eq!(signup.kvk_check, check, "case {index}");
        assert_eq!(vereniging.status, VerenigingStatus::Pending);
        // The number is the vereniging's whatever the source said; each case frees it again.
        vereniging
            .id
            .scope(async || {
                laravel::db::query!("UPDATE verenigingen SET kvk_number = NULL WHERE id = {vereniging.id}")
                    .statement()
                    .await
                    .map(drop)
            })
            .await?;
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3, ASVS 5.0 6.3.8: one administration per KvK number; a second
// signup is a claim for the review, and the applicant sees what every signup sees.
#[laravel::test]
async fn a_second_signup_with_a_number_in_use_is_a_claim(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    signed_up(&app, "Synthetica", "pen@example.test", [203, 0, 113, 10])
        .await
        .assert_redirect_to("/recovery-codes");
    let claim = signed_up(&app, "Synthetica Nieuw", "nieuw@example.test", [203, 0, 113, 11]).await;
    claim.assert_redirect_to("/recovery-codes").assert_authenticated();

    let (original, _) = founded("synthetica").await?;
    assert_eq!(original.kvk_number.as_deref(), Some(KVK));
    let (vereniging, signup) = founded("synthetica-nieuw").await?;
    assert_eq!(vereniging.kvk_number, None);
    assert_eq!(signup.kvk_check, KvkCheck::InUse);
    assert_eq!(signup.kvk_number.as_deref(), Some(KVK));
    assert_eq!(signup.applicant.as_deref().map(String::as_str), Some("Pen"));
    assert!(!signup.fast_lane);

    // The database holds the number once, whatever the application does.
    let twice = vereniging
        .id
        .scope(async || {
            laravel::db::query!("UPDATE verenigingen SET kvk_number = {KVK} WHERE id = {vereniging.id}")
                .statement()
                .await
                .map(drop)
        })
        .await;
    assert!(twice.is_err_and(|error| laravel::db::is_unique_violation(&error)));

    Ok(())
}

fn tight_limits() -> Application {
    app::testing::configure()
        .with_envs([
            ("SIGNUP_LIMIT_PER_ADDRESS", "1"),
            ("SIGNUP_LIMIT_PER_DAY", "2"),
            ("SIGNUP_CODES_PER_HOUR", "2"),
        ])
        .create()
}

// NOTE: docs/ARCHITECTURE.md 4.3 (owner, 2026-12-15); ASVS 5.0 2.1.3, 2.3.2, 2.4.1: new
// administrations per client address in 24 hours, and per day in total.
#[laravel::test(app = tight_limits)]
async fn signups_are_limited_per_address_and_per_day(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(503_u16);
    let mut first = Applicant::at(&app, [203, 0, 113, 20]);
    let code = first.start("a@example.test").await;
    first.post("/aanmelden/code", json!({ "code": code })).await;
    first
        .finish(
            "Synthetica A",
            json!({ "no_kvk": true, "about": "A", "link": "https://a.example.org" }),
        )
        .await
        .assert_redirect_to("/recovery-codes");

    // The same address may start no second signup in 24 hours.
    let mut again = Applicant::at(&app, [203, 0, 113, 20]);
    again.get("/aanmelden").await;
    again
        .post("/aanmelden", json!({ "name": "Pen", "email": "b@example.test" }))
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();

    // A second address may, until the day's total is reached.
    let mut second = Applicant::at(&app, [203, 0, 113, 21]);
    let code = second.start("c@example.test").await;
    second.post("/aanmelden/code", json!({ "code": code })).await;
    second
        .finish(
            "Synthetica C",
            json!({ "no_kvk": true, "about": "C", "link": "https://c.example.org" }),
        )
        .await
        .assert_redirect_to("/recovery-codes");
    let mut third = Applicant::at(&app, [203, 0, 113, 22]);
    third.get("/aanmelden").await;
    third
        .post("/aanmelden", json!({ "name": "Pen", "email": "d@example.test" }))
        .await
        .assert_status(429);

    app.travel(1.days());
    let mut later = Applicant::at(&app, [203, 0, 113, 20]);
    later.start("e@example.test").await;

    Ok(())
}

// NOTE: RFC 6177 section 3: an IPv6 client counts as its /64.
#[laravel::test(app = tight_limits)]
async fn an_ipv6_client_counts_as_its_64(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(404_u16);
    let address = |text: &str| text.parse::<IpAddr>().expect("an address");
    let mut first = Applicant::at(&app, address("2001:db8:0:1::1"));
    let code = first.start("a@example.test").await;
    first.post("/aanmelden/code", json!({ "code": code })).await;
    first
        .finish(
            "Synthetica A",
            json!({ "no_kvk": true, "about": "A", "link": "https://a.example.org" }),
        )
        .await
        .assert_redirect_to("/recovery-codes");
    let mut neighbour = Applicant::at(&app, address("2001:db8:0:1:ffff::3"));
    neighbour
        .post("/aanmelden", json!({ "name": "Pen", "email": "b@example.test" }))
        .await
        .assert_status(429);
    let mut other = Applicant::at(&app, address("2001:db8:0:2::1"));
    other.start("c@example.test").await;

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 (owner, 2026-12-15): the fast lane needs a passed check, no other
// legal form in the name and a sign-in through the vereniging's Congressus issuer.
#[test]
fn the_fast_lane_needs_every_condition() {
    assert!(fast_lane(
        KvkCheck::Passed,
        "Studievereniging Synthetica",
        SignupSignIn::Congressus
    ));
    assert!(!fast_lane(
        KvkCheck::Passed,
        "Studievereniging Synthetica",
        SignupSignIn::Passkey
    ));
    assert!(!fast_lane(
        KvkCheck::Passed,
        "Stichting Synthetica",
        SignupSignIn::Congressus
    ));
    for check in [
        KvkCheck::NotFound,
        KvkCheck::Inactive,
        KvkCheck::OtherType,
        KvkCheck::Unexpected,
        KvkCheck::Unavailable,
        KvkCheck::InUse,
        KvkCheck::None,
    ] {
        assert!(
            !fast_lane(check, "Studievereniging Synthetica", SignupSignIn::Congressus),
            "{check:?}"
        );
    }
}

#[test]
fn a_name_with_another_legal_form_is_seen() {
    for name in [
        "Stichting Synthetica",
        "Synthetica B.V.",
        "Synthetica BV",
        "Synthetica N.V.",
        "Coöperatie Synthetica",
        "Synthetica (Stichting)",
    ] {
        assert!(names_another_legal_form(name), "{name}");
    }
    for name in [
        "Studievereniging Synthetica",
        "S.V. Bevers",
        "NVSV Synthetica",
        "Stichtse Vereniging",
    ] {
        assert!(!names_another_legal_form(name), "{name}");
    }
}
