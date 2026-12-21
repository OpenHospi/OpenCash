// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup wizard of a new vereniging: the KvK number of step 1 against recorded synthetic
//! answers of free.bedrijfsdata.nl, the vereniging of step 2, and the account of step 3 with its
//! e-mailed code and the passkey that founds a pending administration; a number in use, and the
//! signup limits (docs/ARCHITECTURE.md 4.3 and 4.4).

use app::kvk::KvkCheck;
use app::mail::AgreementMail;
use app::mail::{SignupCodeMail, TeamSignupMail};
use app::models::agreement::{is_concept, version_of};
use app::models::{
    AgreementAcceptance, Asset, AuditAction, AuditRecord, BoardRole, BtwStatus, LegalText, Role, RoleKind, Signup,
    SignupSignIn, User, Vereniging, VerenigingKind, VerenigingStatus,
};
use laravel::db;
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

/// The answers of step 2 for a vereniging named `name`, with `extra` on top.
fn vereniging(name: &str, extra: Value) -> Value {
    let mut body = json!({
        "name": name,
        "kind": "studievereniging",
        "city": "Utrecht",
        "year_start": "2026-09-01",
        "btw_plichtig": false,
        "role_address": "Bestuur@Example.test",
    });
    body.as_object_mut()
        .expect("an object")
        .extend(extra.as_object().expect("an object").clone());
    body
}

/// The answers of step 2 for a vereniging without KvK number.
fn without_kvk(name: &str) -> Value {
    vereniging(
        name,
        json!({ "about": "Dispuut van 24 leden.", "link": "https://dispuut.example.org" }),
    )
}

/// A browser that walks the signup, carrying its cookies from one answer to the next.
struct Applicant<'a> {
    app: &'a Application,
    last: Option<TestResponse>,
    ip: IpAddr,
}

impl<'a> Applicant<'a> {
    fn new(app: &'a Application) -> Self {
        Self::at(app, [203, 0, 113, 10])
    }

    /// Opens the signup before the first request, as the team does on the admin dashboard; a test
    /// on a database of its own opens it there.
    async fn open(&self) {
        if self.last.is_some() || Signup::are_open().await.expect("the settings row") {
            return;
        }
        db::query!(
            "SET LOCAL ROLE opencash_owner;
             UPDATE platform_settings SET signups_open = true;
             SET LOCAL ROLE opencash"
        )
        .unprepared()
        .await
        .expect("signups open");
    }

    fn at(app: &'a Application, ip: impl Into<IpAddr>) -> Self {
        Self {
            app,
            last: None,
            ip: ip.into(),
        }
    }

    async fn get(&mut self, path: &str) -> &TestResponse {
        self.open().await;
        let request = self.app.get(path).with_ip(self.ip);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.await);
        self.last.as_ref().expect("a response")
    }

    async fn post(&mut self, path: &str, body: Value) -> &TestResponse {
        self.open().await;
        let request = self.app.post(path).with_ip(self.ip).from(path);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.json(body).await);
        self.last.as_ref().expect("a response")
    }

    async fn put(&mut self, path: &str) -> &TestResponse {
        self.open().await;
        let request = self.app.put(path).with_ip(self.ip).from(path);
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.json(json!({})).await);
        self.last.as_ref().expect("a response")
    }

    /// Looks up `kvk` in step 1.
    async fn look_up(&mut self, kvk: &str) -> &TestResponse {
        self.get("/aanmelden")
            .await
            .assert_inertia()
            .component("Auth/Signup")
            .equals("page", "kvk")
            .equals("step", 1);
        self.post("/aanmelden", json!({ "kvk": kvk })).await
    }

    /// Fills step 2 with `body`.
    async fn describe(&mut self, body: Value) {
        self.post("/aanmelden/vereniging", body)
            .await
            .assert_redirect_to("/aanmelden/account");
    }

    /// Fills step 3 with `email` and returns the code the e-mail carried.
    async fn account(&mut self, email: &str) -> String {
        let mail = mail::fake();
        self.post(
            "/aanmelden/account",
            json!({ "name": "Pen", "email": email, "board_role": "secretaris", "accepted": true }),
        )
        .await
        .assert_redirect_to("/aanmelden/code");
        let queued = mail.queued::<SignupCodeMail>();
        assert_eq!(queued.len(), 1);
        assert!(queued[0].has_to(&email.to_lowercase()));
        queued[0].mailable().code().to_owned()
    }

    /// Walks step 1 without KvK number and step 2, fills step 3 with `email` and returns the code.
    async fn start(&mut self, email: &str) -> String {
        self.post("/aanmelden/zonder-kvk", json!({}))
            .await
            .assert_redirect_to("/aanmelden/vereniging");
        self.describe(without_kvk("Dispuut Synthetica")).await;
        self.account(email).await
    }

    /// Confirms the address with `code`.
    async fn confirm(&mut self, code: &str) {
        self.post("/aanmelden/code", json!({ "code": code }))
            .await
            .assert_redirect_to("/aanmelden/passkey");
    }

    /// Enrols a passkey and returns the answer.
    async fn enrol(&mut self) -> TestResponse {
        let options = self
            .get("/aanmelden/passkey")
            .await
            .assert_inertia()
            .component("Auth/Signup")
            .equals("step", 3)
            .prop("options")
            .cloned()
            .expect("options");
        let answer = Authenticator::new().create(&options, UP | UV);
        self.post("/aanmelden/passkey", answer).await;
        self.last.take().expect("a response")
    }
}

/// Signs up `name` with the KvK number `KVK`, and returns the answer to the passkey.
pub(crate) async fn signed_up(app: &Application, name: &str, email: &str, ip: [u8; 4]) -> TestResponse {
    let mut applicant = Applicant::at(app, ip);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(vereniging(name, json!({}))).await;
    let code = applicant.account(email).await;
    applicant.confirm(&code).await;
    applicant.enrol().await
}

/// Signs up `name` without KvK number, and returns the answer to the passkey.
async fn signed_up_without_kvk(app: &Application, name: &str, email: &str, ip: impl Into<IpAddr>) -> TestResponse {
    let mut applicant = Applicant::at(app, ip);
    applicant
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(without_kvk(name)).await;
    let code = applicant.account(email).await;
    applicant.confirm(&code).await;
    applicant.enrol().await
}

/// Signs up `name` in `city` with the bestuur's `role_address`, with the KvK number `KVK` when
/// `kvk`, and returns the answer to the passkey.
pub(crate) async fn signed_up_as(
    app: &Application,
    kvk: bool,
    (name, city, role_address): (&str, &str, &str),
    email: &str,
    ip: [u8; 4],
) -> TestResponse {
    let mut applicant = Applicant::at(app, ip);
    let place = json!({ "city": city, "role_address": role_address });
    if kvk {
        applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
        applicant.describe(vereniging(name, place)).await;
    } else {
        applicant
            .post("/aanmelden/zonder-kvk", json!({}))
            .await
            .assert_redirect_to("/aanmelden/vereniging");
        let mut body = without_kvk(name);
        body.as_object_mut()
            .expect("an object")
            .extend(place.as_object().expect("an object").clone());
        applicant.describe(body).await;
    }
    let code = applicant.account(email).await;
    applicant.confirm(&code).await;
    applicant.enrol().await
}

/// Reads the vereniging the signup signed its applicant in to, with its signup.
pub(crate) async fn founded(response: &TestResponse) -> laravel::Result<(Vereniging, Signup)> {
    let id = response
        .session("signed_in")
        .and_then(|signed_in| signed_in["vereniging"].as_i64())
        .expect("a signed-in applicant");
    let id = app::models::VerenigingId::from(id);
    id.scope(async || Ok((Vereniging::find_or_fail(id).await?, Signup::find_or_fail(id).await?)))
        .await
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

    let (vereniging, signup) = founded(&response).await?;
    assert_eq!(vereniging.status, VerenigingStatus::Pending);
    assert_eq!(vereniging.kvk_number.as_deref(), Some(KVK));
    assert_eq!(signup.kvk_check, KvkCheck::Passed);
    assert_eq!(signup.city, "Utrecht");
    assert_eq!(signup.sign_in, SignupSignIn::Passkey);
    assert_eq!(signup.email_domain, "example.test");
    assert_eq!(signup.board_role, BoardRole::Secretaris);
    assert_eq!(signup.kind, Some(VerenigingKind::Studievereniging));
    assert_eq!(signup.btw_plichtig, Some(false));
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

// NOTE: #573 (owner, 2026-12-18): btw-plichtig at signup sets the default btw status from the first
// boekjaar on; a no leaves the vereniging without a row, which reads as niet btw-plichtig.
#[laravel::test]
async fn a_btw_plichtig_signup_sets_the_btw_status(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::at(&app, [203, 0, 113, 31]);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant
        .describe(vereniging("Synthetica", json!({ "btw_plichtig": true })))
        .await;
    let code = applicant.account("pen@example.test").await;
    applicant.confirm(&code).await;
    let synthetica = applicant.enrol().await;
    synthetica.assert_redirect_to("/recovery-codes");
    let dispuut = signed_up_without_kvk(&app, "Dispuut Synthetica", "lid@example.org", [203, 0, 113, 32]).await;
    dispuut.assert_redirect_to("/recovery-codes");

    let start = laravel::time::civil::date(2026, 9, 1);
    for (name, response, plichtig) in [("synthetica", &synthetica, true), ("dispuut", &dispuut, false)] {
        let (vereniging, signup) = founded(response).await?;
        assert_eq!(signup.btw_plichtig, Some(plichtig));
        let status = vereniging
            .id
            .scope(async || {
                let before = BtwStatus::plichtig_on(vereniging.id, start.yesterday()?).await?;
                Ok((before, BtwStatus::plichtig_on(vereniging.id, start).await?))
            })
            .await?;
        assert_eq!(status, (false, plichtig), "{name}");
    }

    Ok(())
}

// NOTE: BW 2:362 lid 1 leaves the activeringsgrens to the vereniging, so signup asks it once and
// keeps no value of its own when the applicant leaves it empty.
#[laravel::test]
async fn a_signup_keeps_the_activeringsgrens_it_was_given(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::at(&app, [203, 0, 113, 41]);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    for wrong in [json!(0), json!(-100), json!("vierhonderd")] {
        applicant
            .post(
                "/aanmelden/vereniging",
                vereniging("Synthetica", json!({ "activeringsgrens": wrong })),
            )
            .await
            .assert_invalid(&["activeringsgrens"]);
    }
    applicant
        .describe(vereniging("Synthetica", json!({ "activeringsgrens": 50_000 })))
        .await;
    applicant
        .get("/aanmelden/vereniging")
        .await
        .assert_inertia()
        .equals("vereniging.activeringsgrens", 50_000);
    let code = applicant.account("pen@example.test").await;
    applicant.confirm(&code).await;
    let synthetica = applicant.enrol().await;
    synthetica.assert_redirect_to("/recovery-codes");
    let dispuut = signed_up_without_kvk(&app, "Dispuut Synthetica", "lid@example.org", [203, 0, 113, 42]).await;
    dispuut.assert_redirect_to("/recovery-codes");

    for (response, grens) in [(&synthetica, Some(50_000)), (&dispuut, None)] {
        let (vereniging, _) = founded(response).await?;
        let settings = vereniging
            .id
            .scope(async || Asset::settings(vereniging.id).await)
            .await?;
        assert_eq!(settings.activeringsgrens.map(|cents| cents.get()), grens);
        assert_eq!(settings.afschrijvingstermijn, None);
    }

    Ok(())
}

// NOTE: decision on #494 (2026-12-18): the confirmation of the deletion goes to the role address the
// signup gave, in place of the first penningmeester's address.
#[laravel::test]
async fn the_deletion_confirmation_goes_to_the_role_address(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let response = signed_up(&app, "Synthetica", "pen@example.test", [203, 0, 113, 10]).await;
    response.assert_redirect_to("/recovery-codes");
    let (vereniging, _) = founded(&response).await?;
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
        .assert_redirect_to("/aanmelden/passkey")
        .assert_guest();
    // The same code again goes on, and confirms nothing new.
    applicant
        .post("/aanmelden/code", json!({ "code": code }))
        .await
        .assert_redirect_to("/aanmelden/passkey")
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
    other.get("/aanmelden/passkey").await.assert_redirect_to("/aanmelden");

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
    let mut applicant = Applicant::new(&app);
    let first = applicant.start("pen@example.test").await;
    let mail = mail::fake();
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
    let queued = mail.queued::<SignupCodeMail>();
    assert_eq!(queued.len(), 1);
    // The new code replaces the old one.
    let new = queued[0].mailable().code().to_owned();
    if new != first {
        applicant
            .post("/aanmelden/code", json!({ "code": first }))
            .await
            .assert_invalid_messages(&[("code", "signupCodeWrong|4")]);
    }
    applicant.confirm(&new).await;

    Ok(())
}

#[laravel::test]
async fn a_step_is_reached_only_after_the_steps_before_it(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    applicant.open().await;
    for path in [
        "/aanmelden/vereniging",
        "/aanmelden/account",
        "/aanmelden/code",
        "/aanmelden/passkey",
    ] {
        app.get(path).await.assert_redirect_to("/aanmelden");
    }
    applicant
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    for path in ["/aanmelden/account", "/aanmelden/code", "/aanmelden/passkey"] {
        applicant.get(path).await.assert_redirect_to("/aanmelden/vereniging");
    }
    applicant
        .post(
            "/aanmelden/account",
            json!({ "name": "Pen", "email": "pen@example.test", "board_role": "voorzitter", "accepted": true }),
        )
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(without_kvk("Dispuut Synthetica")).await;
    for path in ["/aanmelden/code", "/aanmelden/passkey"] {
        applicant.get(path).await.assert_redirect_to("/aanmelden/account");
    }
    applicant.account("pen@example.test").await;
    applicant
        .post("/aanmelden/passkey", json!({}))
        .await
        .assert_redirect_to("/aanmelden/code");
    // Every step before stays open, filled with what was given.
    applicant
        .get("/aanmelden/vereniging")
        .await
        .assert_inertia()
        .equals("step", 2)
        .equals("vereniging.name", "Dispuut Synthetica")
        .equals("found", Value::Null);
    applicant
        .get("/aanmelden/account")
        .await
        .assert_inertia()
        .equals("step", 3)
        .equals("account.email", "pen@example.test")
        .equals("account.board_role", "secretaris");

    Ok(())
}

// NOTE: #573: step 1 takes a KvK number of eight digits.
#[laravel::test]
async fn step_one_refuses_what_is_no_kvk_number(app: Application) -> laravel::Result<()> {
    let kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    for body in [
        json!({}),
        json!({ "kvk": "1234567" }),
        json!({ "kvk": "123456789" }),
        json!({ "kvk": "1234567a" }),
    ] {
        applicant.post("/aanmelden", body).await.assert_invalid(&["kvk"]);
    }
    kvk.assert_not_sent(|request| request.url().contains("bedrijfsdata"));
    applicant
        .get("/aanmelden/vereniging")
        .await
        .assert_redirect_to("/aanmelden");

    Ok(())
}

// NOTE: #573: a number found in step 1 fills the name and the place of step 2.
#[laravel::test]
async fn a_kvk_number_fills_the_vereniging(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant
        .get("/aanmelden/vereniging")
        .await
        .assert_inertia()
        .equals("page", "vereniging")
        .equals("step", 2)
        .equals("found.number", KVK)
        .equals("found.name", "Synthetica")
        .equals("found.city", "Utrecht")
        .equals("vereniging", Value::Null);
    applicant.get("/aanmelden").await.assert_inertia().equals("kvk", KVK);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 and 4.9: the vereniging names its kind, its place, the first day of
// its boekjaar without a default, its btw answer and an address of the bestuur; one without KvK
// number gives a description and a public link.
#[laravel::test]
async fn the_vereniging_step_refuses_what_the_review_cannot_use(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    applicant.post("/aanmelden/zonder-kvk", json!({})).await;
    let without = |field: &str| {
        let mut body = without_kvk("Synthetica");
        body.as_object_mut().expect("an object").remove(field);
        body
    };
    let with = |extra: Value| vereniging("Synthetica", extra);
    for (body, field) in [
        (without("name"), "name"),
        (without("kind"), "kind"),
        (without("city"), "city"),
        (without("year_start"), "year_start"),
        (without("btw_plichtig"), "btw_plichtig"),
        (without("role_address"), "role_address"),
        (without("about"), "about"),
        (without("link"), "link"),
        (
            with(json!({ "kind": "stichting", "about": "A", "link": "https://a.example.org" })),
            "kind",
        ),
        (
            with(json!({ "year_start": "1 september", "about": "A", "link": "https://a.example.org" })),
            "year_start",
        ),
        (
            with(json!({ "role_address": "bestuur", "about": "A", "link": "https://a.example.org" })),
            "role_address",
        ),
        (with(json!({ "about": "A", "link": "http://example.org" })), "link"),
        (with(json!({ "about": " ", "link": "https://a.example.org" })), "about"),
        (
            with(json!({ "name": "x".repeat(201), "about": "A", "link": "https://a.example.org" })),
            "name",
        ),
    ] {
        applicant
            .post("/aanmelden/vereniging", body)
            .await
            .assert_invalid(&[field]);
    }
    applicant
        .get("/aanmelden/account")
        .await
        .assert_redirect_to("/aanmelden/vereniging");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: the review compares the applicant's place in the bestuur with the
// handelsregister.
#[laravel::test]
async fn the_account_step_refuses_what_is_missing(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    applicant.post("/aanmelden/zonder-kvk", json!({})).await;
    applicant.describe(without_kvk("Synthetica")).await;
    for (body, field) in [
        (
            json!({ "email": "pen@example.test", "board_role": "voorzitter" }),
            "name",
        ),
        (json!({ "name": "Pen", "board_role": "voorzitter" }), "email"),
        (
            json!({ "name": "Pen", "email": "pen", "board_role": "voorzitter" }),
            "email",
        ),
        (json!({ "name": "Pen", "email": "pen@example.test" }), "board_role"),
        (
            json!({ "name": "Pen", "email": "pen@example.test", "board_role": "koning" }),
            "board_role",
        ),
    ] {
        applicant
            .post("/aanmelden/account", body)
            .await
            .assert_invalid(&[field]);
    }
    applicant
        .get("/aanmelden/code")
        .await
        .assert_redirect_to("/aanmelden/account");

    Ok(())
}

// NOTE: #573: without KvK number, step 1 goes straight to step 2 and asks the source nothing.
#[laravel::test]
async fn without_kvk_number_step_one_goes_to_step_two(app: Application) -> laravel::Result<()> {
    let kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    applicant
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    applicant
        .get("/aanmelden/vereniging")
        .await
        .assert_inertia()
        .equals("page", "vereniging")
        .equals("step", 2)
        .equals("found", Value::Null);
    kvk.assert_not_sent(|request| request.url().contains("bedrijfsdata"));

    Ok(())
}

#[laravel::test]
async fn a_vereniging_without_kvk_number_signs_up_without_the_check(app: Application) -> laravel::Result<()> {
    let kvk = kvk_answers(404_u16);
    let response = signed_up_without_kvk(&app, "Dispuut Synthetica", "lid@example.org", [203, 0, 113, 10]).await;
    response.assert_redirect_to("/recovery-codes");
    kvk.assert_not_sent(|request| request.url().contains("bedrijfsdata"));
    let (vereniging, signup) = founded(&response).await?;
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
    // An answer over the cap is unread, however valid its JSON (ASVS 5.0 15.2.2).
    let oversized = format!("{}{}", " ".repeat(65 * 1024), found());
    let cases: [(client::FakeHandler, KvkCheck); 9] = [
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
        (client::response().body(oversized).into(), KvkCheck::Unavailable),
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
        let (vereniging, signup) = founded(&response).await?;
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

// NOTE: docs/ARCHITECTURE.md 4.3 and #573 (owner, 2026-12-18): one administration per KvK number; a
// number in use shows that the vereniging uses OpenCash already, and makes nothing.
#[laravel::test]
async fn a_number_in_use_says_so_and_makes_nothing(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let first = signed_up(&app, "Synthetica", "pen@example.test", [203, 0, 113, 10]).await;
    first.assert_redirect_to("/recovery-codes");
    let mut second = Applicant::at(&app, [203, 0, 113, 11]);
    second.look_up(KVK).await.assert_redirect_to("/aanmelden/in-gebruik");
    second
        .get("/aanmelden/in-gebruik")
        .await
        .assert_ok()
        .assert_guest()
        .assert_inertia()
        .component("Auth/Signup")
        .equals("page", "inUse");
    // Nothing of a signup is kept to go on with.
    second
        .get("/aanmelden/vereniging")
        .await
        .assert_redirect_to("/aanmelden");

    // The database holds the number once, whatever the application does.
    let (vereniging, _) = founded(&first).await?;
    let other = signed_up_without_kvk(&app, "Dispuut Synthetica", "lid@example.org", [203, 0, 113, 12]).await;
    other.assert_redirect_to("/recovery-codes");
    let (dispuut, _) = founded(&other).await?;
    let twice = dispuut
        .id
        .scope(async || {
            laravel::db::query!("UPDATE verenigingen SET kvk_number = {KVK} WHERE id = {dispuut.id}")
                .statement()
                .await
                .map(drop)
        })
        .await;
    assert!(twice.is_err_and(|error| laravel::db::is_unique_violation(&error)));
    assert_eq!(vereniging.kvk_number.as_deref(), Some(KVK));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: a number another signup took between step 1 and the passkey ends
// on the same page, and the second signup makes nothing.
#[laravel::test]
async fn a_number_taken_during_the_signup_makes_nothing(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut late = Applicant::at(&app, [203, 0, 113, 11]);
    late.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    late.describe(vereniging("Synthetica Nieuw", json!({}))).await;
    let code = late.account("nieuw@example.test").await;
    late.confirm(&code).await;

    signed_up(&app, "Synthetica", "pen@example.test", [203, 0, 113, 10])
        .await
        .assert_redirect_to("/recovery-codes");
    let refused = late.enrol().await;
    refused.assert_redirect_to("/aanmelden/in-gebruik").assert_guest();
    assert!(refused.session("signed_in").is_none());

    Ok(())
}

/// The app with the team's address that hears of every signup.
fn notifying() -> Application {
    app::testing::configure()
        .with_envs([("ADMIN_NOTIFY_ADDRESS", "team@example.test")])
        .create()
}

// NOTE: #722 (owner, 2026-12-18): one mail per signup to the team's address with the metadata of
// the admin dashboard only: no applicant, no address, no board role.
#[laravel::test(app = notifying)]
async fn a_signup_mails_the_team_its_metadata_only(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(vereniging("Synthetica <b>", json!({}))).await;
    let code = applicant.account("Pen@Example.test").await;
    applicant.confirm(&code).await;
    let mail = mail::fake();
    let response = applicant.enrol().await;
    response.assert_redirect_to("/recovery-codes");

    let (vereniging, _) = founded(&response).await?;
    mail.assert_sent_times::<TeamSignupMail>(1);
    let sent = mail.sent::<TeamSignupMail>();
    let email = &sent[0];
    assert!(email.has_to("team@example.test"));
    assert_eq!(email.subject(), "Nieuwe aanmelding: Synthetica <b>");
    let link = format!("http://localhost/admin/verenigingen/{}", vereniging.id);
    let html = email.html().unwrap_or_default();
    let text = email.text().unwrap_or_default();
    assert!(
        html.contains("Synthetica &lt;b&gt;") && !html.contains("Synthetica <b>"),
        "{html}"
    );
    for part in [html, text] {
        for needle in ["Utrecht", "Studievereniging", "Rechtspersoon, actief", link.as_str()] {
            assert!(part.contains(needle), "lacks {needle}: {part}");
        }
        for personal in [
            "Pen ",
            "pen@",
            "example.test",
            "bestuur@",
            "Secretaris",
            "secretaris",
            KVK,
            // A signup alone never moves up the queue (docs/ARCHITECTURE.md 4.3).
            "Snelle route",
        ] {
            assert!(!part.contains(personal), "holds {personal}: {part}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn without_the_team_address_a_signup_mails_no_team(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(503_u16);
    let mut applicant = Applicant::new(&app);
    applicant
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(without_kvk("Dispuut Synthetica")).await;
    let code = applicant.account("pen@example.test").await;
    applicant.confirm(&code).await;
    let mail = mail::fake();
    applicant.enrol().await.assert_redirect_to("/recovery-codes");

    mail.assert_not_sent::<TeamSignupMail>();

    Ok(())
}

/// Starts production with every other required setting and `notify` as the team's address.
fn production_with(notify: Option<&str>) {
    let url = "postgres://opencash@db.example.test/opencash?sslmode=verify-full";
    let mut envs = vec![
        ("APP_ENV", "production"),
        ("DATABASE_URL", url),
        ("DB_REKEY_URL", url),
        ("DB_ADMIN_URL", url),
        ("ADMIN_HOST", "admin.example.test"),
        ("SITE_URL", "https://example.test"),
        ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
        ("OPENBAO_TOKEN", "t"),
    ];
    envs.extend(notify.map(|address| ("ADMIN_NOTIFY_ADDRESS", address)));
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(envs)
        .create();
}

#[test]
#[should_panic(expected = "ADMIN_NOTIFY_ADDRESS must name the team's address under APP_ENV=production")]
fn production_refuses_to_start_without_the_team_address() {
    production_with(None);
}

#[test]
#[should_panic(expected = "ADMIN_NOTIFY_ADDRESS must name the team's address under APP_ENV=production")]
fn production_refuses_a_team_address_that_is_no_address() {
    production_with(Some("ops at opencash"));
}

#[test]
fn production_starts_with_the_team_address() {
    production_with(Some("ops@example.test"));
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
    signed_up_without_kvk(&app, "Synthetica A", "a@example.test", [203, 0, 113, 20])
        .await
        .assert_redirect_to("/recovery-codes");

    // The same address may start no second signup in 24 hours, with or without KvK number.
    let mut again = Applicant::at(&app, [203, 0, 113, 20]);
    again
        .post("/aanmelden", json!({ "kvk": KVK }))
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();
    again
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();

    // A second address may, until the day's total is reached.
    signed_up_without_kvk(&app, "Synthetica C", "c@example.test", [203, 0, 113, 21])
        .await
        .assert_redirect_to("/recovery-codes");
    let mut third = Applicant::at(&app, [203, 0, 113, 22]);
    third.post("/aanmelden/zonder-kvk", json!({})).await.assert_status(429);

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
    signed_up_without_kvk(&app, "Synthetica A", "a@example.test", address("2001:db8:0:1::1"))
        .await
        .assert_redirect_to("/recovery-codes");
    let mut neighbour = Applicant::at(&app, address("2001:db8:0:1:ffff::3"));
    neighbour
        .post("/aanmelden/zonder-kvk", json!({}))
        .await
        .assert_status(429);
    let mut other = Applicant::at(&app, address("2001:db8:0:2::1"));
    other.start("c@example.test").await;

    Ok(())
}

// NOTE: #759 decision 2, AVG art. 28 lid 9, BW 2:45 and 6:227c: the applicant accepts both texts
// for the vereniging; each acceptance keeps the version and the hash, and the confirmation with
// both texts goes to the applicant and the role address.
#[laravel::test]
async fn the_signup_records_the_acceptance_of_both_texts_and_mails_them(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(vereniging("Synthetica", json!({}))).await;
    applicant
        .get("/aanmelden/account")
        .await
        .assert_inertia()
        .equals("accepting", true);
    let code = applicant.account("pen@example.test").await;
    applicant.confirm(&code).await;
    let mail = mail::fake();
    let enrolled = applicant.enrol().await;
    enrolled.assert_redirect_to("/recovery-codes");

    let (vereniging, _) = founded(&enrolled).await?;
    let (acceptances, audited, pen) = vereniging
        .id
        .scope(async || {
            let acceptances = AgreementAcceptance::query()
                .order_by(AgreementAcceptance::id.asc())
                .get()
                .await?;
            let audited = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AgreementAccepted))
                .count()
                .await?;
            Ok((acceptances, audited, User::query().first_or_fail().await?))
        })
        .await?;
    assert_eq!(acceptances.len(), 2);
    for (acceptance, text) in acceptances.iter().zip(LegalText::ALL) {
        assert_eq!(acceptance.document, text);
        assert_eq!(acceptance.version, text.version().expect("a version").label);
        assert_eq!(acceptance.sha256, text.sha256());
        assert_eq!(acceptance.function, BoardRole::Secretaris);
        assert_eq!(acceptance.user_id, pen.id);
    }
    assert_eq!(audited, 2);

    mail.assert_sent_times::<AgreementMail>(2);
    let names: Vec<String> = [
        ("verwerkersovereenkomst", LegalText::Verwerkersovereenkomst),
        ("gebruiksvoorwaarden", LegalText::Gebruiksvoorwaarden),
    ]
    .into_iter()
    .map(|(name, text)| format!("{name}-{}.pdf", text.version().expect("a version").label))
    .collect();
    for address in ["pen@example.test", "bestuur@example.test"] {
        mail.assert_sent_where::<AgreementMail>(|sent| {
            sent.has_to(address)
                && sent
                    .attachments()
                    .iter()
                    .map(|attachment| (attachment.file_name(), attachment.mime_type()))
                    .eq(names.iter().map(|name| (name.as_str(), "application/pdf")))
                && sent
                    .text()
                    .is_some_and(|text| text.contains("Pen") && text.contains("secretaris"))
        });
    }

    Ok(())
}

#[laravel::test]
async fn the_account_step_refuses_without_the_acceptance(app: Application) -> laravel::Result<()> {
    let mut applicant = Applicant::new(&app);
    applicant.post("/aanmelden/zonder-kvk", json!({})).await;
    applicant.describe(without_kvk("Synthetica")).await;
    for accepted in [json!(false), json!(null)] {
        applicant
            .post(
                "/aanmelden/account",
                json!({ "name": "Pen", "email": "pen@example.test", "board_role": "voorzitter", "accepted": accepted }),
            )
            .await
            .assert_invalid(&["accepted"]);
    }
    applicant
        .get("/aanmelden/code")
        .await
        .assert_redirect_to("/aanmelden/account");

    Ok(())
}

// NOTE: verwerkersovereenkomst and gebruiksvoorwaarden 1.0: both texts are adopted, so the signup
// asks to accept them without the configuration switch; a text with the concept line never is.
#[laravel::test]
async fn the_adopted_texts_are_asked_and_a_concept_never_is(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let mut applicant = Applicant::new(&app);
    applicant.look_up(KVK).await.assert_redirect_to("/aanmelden/vereniging");
    applicant.describe(vereniging("Synthetica", json!({}))).await;
    applicant
        .get("/aanmelden/account")
        .await
        .assert_inertia()
        .equals("accepting", true);

    for text in LegalText::ALL {
        assert!(!is_concept(text.text()), "{text:?}");
        assert_eq!(text.version().expect("a version").label, "1.0", "{text:?}");
    }
    assert!(is_concept(
        "> **Concept, nog niet vastgesteld.** Versie van 18 december 2026. Geen jurist."
    ));

    Ok(())
}

#[test]
fn the_version_comes_from_the_version_line() {
    let read = |text: &str| version_of(text).map(|version| (version.label, version.day.to_string()));
    assert_eq!(
        read("> **Concept.** Versie van 18 december 2026. Geen jurist."),
        Some(("2026-12-18".to_owned(), "2026-12-18".to_owned()))
    );
    assert_eq!(
        read("Versie 1.0 van 3 maart 2027."),
        Some(("1.0".to_owned(), "2027-03-03".to_owned()))
    );
    for text in [
        "Versie van 31 februari 2027.",
        "Versie 1.0 op 3 maart 2027.",
        "Versie van 3 march 2027.",
        "Geen versie.",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
    for text in LegalText::ALL {
        assert!(text.version().is_ok(), "{text:?}");
    }
}

// NOTE: owner, 2026-12-20 (#1159): signups start closed; the page says "Binnenkort", every other
// request is refused, and sign-in keeps working.
#[laravel::test]
async fn signups_are_closed_on_a_fresh_database(app: Application) -> laravel::Result<()> {
    assert!(!Signup::are_open().await?);
    app.get("/")
        .await
        .assert_inertia()
        .component("Site/Home")
        .equals("signupsOpen", false);
    for page in ["/functies", "/prijzen", "/juridisch/verwerkersovereenkomst"] {
        app.get(page).await.assert_inertia().equals("signupsOpen", false);
    }
    for page in [
        "/aanmelden",
        "/aanmelden/vereniging",
        "/aanmelden/account",
        "/aanmelden/passkey",
    ] {
        app.get(page)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Site/SignupSoon");
    }
    let refused = [
        app.post("/aanmelden").json(json!({ "kvk": KVK })).await,
        app.post("/aanmelden/zonder-kvk").json(json!({})).await,
        app.post("/aanmelden/vereniging")
            .json(vereniging("Synthetica", json!({})))
            .await,
        app.put("/aanmelden/code").json(json!({})).await,
    ];
    for response in refused {
        response.assert_status(403);
    }
    app.get("/sign-in").await.assert_ok();
    assert!(!Signup::are_open().await?, "a refused request opens nothing");

    Ok(())
}
