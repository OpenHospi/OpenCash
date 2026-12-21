// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Sign-in by passkey through a vereniging's link or the e-mail page, with a software
//! authenticator that answers as WebAuthn Level 3 describes (sections 6.1, 6.5 and 7).

use std::cell::RefCell;

use app::mail::{InvitationMail, SendInvitation};
use app::models::{AuditAction, AuditRecord, Passkey, User, VerenigingId};
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::SystemRandom;
// pq-exempt: a test authenticator signs with ES256, the classical passkey algorithm ARCHITECTURE 4.2 allows until NIST's end date (#80).
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::log::capture;

/// User present (WebAuthn Level 3, 6.1).
pub(crate) const UP: u8 = 0x01;
/// User verified.
pub(crate) const UV: u8 = 0x04;
/// Attested credential data included.
const AT: u8 = 0x40;

/// A software passkey: one P-256 key, its credential id, the user handle it holds, its counter.
pub(crate) struct Authenticator {
    // pq-exempt: a test authenticator signs with ES256, the classical passkey algorithm ARCHITECTURE 4.2 allows until NIST's end date (#80).
    key: EcdsaKeyPair,
    id: Vec<u8>,
    handle: String,
    pub(crate) counter: u32,
    origin: String,
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Encodes a CBOR head (RFC 8949, 3.1).
fn cbor(major: u8, length: usize) -> Vec<u8> {
    let length = length as u64;
    match length {
        0..24 => vec![major << 5 | length as u8],
        24..256 => vec![major << 5 | 24, length as u8],
        _ => [&[major << 5 | 25][..], &(length as u16).to_be_bytes()].concat(),
    }
}

fn cbor_bytes(bytes: &[u8]) -> Vec<u8> {
    [cbor(2, bytes.len()), bytes.to_vec()].concat()
}

fn cbor_text(text: &str) -> Vec<u8> {
    [cbor(3, text.len()), text.as_bytes().to_vec()].concat()
}

pub(crate) fn app_url() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

fn rp_id_hash() -> Vec<u8> {
    let url = app_url();
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split([':', '/']).next())
        .expect("a host");

    digest(&SHA256, host.as_bytes()).as_ref().to_vec()
}

impl Authenticator {
    /// Returns the credential id in base64url, as the server's options carry it.
    pub(crate) fn credential_id(&self) -> String {
        b64(&self.id)
    }

    pub(crate) fn new() -> Self {
        Self {
            // pq-exempt: a test authenticator signs with ES256, the classical passkey algorithm ARCHITECTURE 4.2 allows until NIST's end date (#80).
            key: EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).expect("a key"),
            id: (0..32).map(|_| rand_byte()).collect(),
            handle: String::new(),
            counter: 1,
            origin: app_url(),
        }
    }

    fn client_data(&self, kind: &str, options: &Value) -> Vec<u8> {
        let challenge = options["publicKey"]["challenge"].as_str().expect("a challenge");
        serde_json::to_vec(&json!({
            "type": kind,
            "challenge": challenge,
            "origin": self.origin,
            "crossOrigin": false,
        }))
        .expect("JSON")
    }

    /// Answers `navigator.credentials.create()` with the options the page got.
    pub(crate) fn create(&mut self, options: &Value, flags: u8) -> Value {
        self.handle = options["publicKey"]["user"]["id"]
            .as_str()
            .expect("a user handle")
            .to_owned();
        let point = self.key.public_key().as_ref();
        // COSE_Key (RFC 9052, 7): kty EC2, alg ES256, crv P-256, x, y.
        let cose = [
            vec![0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21],
            cbor_bytes(&point[1..33]),
            vec![0x22],
            cbor_bytes(&point[33..65]),
        ]
        .concat();
        let auth_data = [
            rp_id_hash(),
            vec![flags | AT],
            self.counter.to_be_bytes().to_vec(),
            vec![0; 16],
            (self.id.len() as u16).to_be_bytes().to_vec(),
            self.id.clone(),
            cose,
        ]
        .concat();
        let attestation = [
            vec![0xa3],
            cbor_text("fmt"),
            cbor_text("none"),
            cbor_text("attStmt"),
            vec![0xa0],
            cbor_text("authData"),
            cbor_bytes(&auth_data),
        ]
        .concat();

        json!({
            "id": b64(&self.id),
            "rawId": b64(&self.id),
            "type": "public-key",
            "response": {
                "attestationObject": b64(&attestation),
                "clientDataJSON": b64(&self.client_data("webauthn.create", options)),
                "transports": ["internal"],
            },
            "clientExtensionResults": {},
        })
    }

    /// Answers `navigator.credentials.get()` with the options the page got.
    pub(crate) fn get(&self, options: &Value, flags: u8) -> Value {
        let auth_data = [rp_id_hash(), vec![flags], self.counter.to_be_bytes().to_vec()].concat();
        let client_data = self.client_data("webauthn.get", options);
        let signed = [auth_data.clone(), digest(&SHA256, &client_data).as_ref().to_vec()].concat();
        let signature = self.key.sign(&SystemRandom::new(), &signed).expect("a signature");

        json!({
            "id": b64(&self.id),
            "rawId": b64(&self.id),
            "type": "public-key",
            "response": {
                "authenticatorData": b64(&auth_data),
                "clientDataJSON": b64(&client_data),
                "signature": b64(signature.as_ref()),
                "userHandle": self.handle,
            },
            "clientExtensionResults": {},
        })
    }
}

fn rand_byte() -> u8 {
    let mut byte = [0];
    aws_lc_rs::rand::fill(&mut byte).expect("random");
    byte[0]
}

/// Creates a vereniging, runs its invitation job and returns the link the e-mail carries.
pub(crate) async fn invited(app: &Application, name: &str) -> laravel::Result<(VerenigingId, String)> {
    let queue = queue::fake();
    app.command_args(["vereniging:create", name, "Pen", "pen@example.test", "2026-09-01"])
        .await
        .assert_successful();
    let pushed = queue.pushed::<SendInvitation>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    let vereniging = job.vereniging;
    let payload = format!("{job:?}");
    assert!(
        !payload.contains("pen@example.test") && !payload.contains("Pen"),
        "{payload}"
    );

    let mail = mail::fake();
    app.job(SendInvitation { ..*job }).await.assert_succeeded();
    let link = RefCell::new(String::new());
    mail.assert_sent_where::<InvitationMail>(|sent| {
        let text = sent.text().unwrap_or_default();
        let enrol = sent.mailable().enrol();
        *link.borrow_mut() = enrol.trim_start_matches(&app_url()).to_owned();
        sent.has_to("pen@example.test")
            && enrol.contains("/invitations/")
            && text.contains(enrol)
            && text.contains(&format!("{}/sign-in", app_url()))
    });

    Ok((vereniging, link.into_inner()))
}

/// Enrols a passkey through an invitation link and returns the signed-in response.
pub(crate) async fn enrolled(app: &Application, link: &str) -> (TestResponse, Authenticator) {
    let page = app.get(link).await;
    let options = page
        .assert_inertia()
        .component("Auth/Enrol")
        .prop("options")
        .cloned()
        .expect("options");
    let mut passkey = Authenticator::new();
    let answer = passkey.create(&options, UP | UV);
    let response = app.post("/passkeys").with_cookies_from(&page).json(answer).await;

    (response, passkey)
}

/// Opens a passkey prompt and answers it.
pub(crate) async fn signed_in(app: &Application, prompt: &str, passkey: &Authenticator, flags: u8) -> TestResponse {
    let page = app.get(prompt).await;
    let options = page
        .assert_inertia()
        .component("Auth/Passkey")
        .prop("options")
        .cloned()
        .expect("options");

    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(passkey.get(&options, flags))
        .await
}

/// Follows a redirect with the response's cookies, as the browser does.
pub(crate) async fn follow(app: &Application, response: &TestResponse) -> TestResponse {
    response.assert_redirect();
    let location = response.header("location").expect("a location");
    let path = location.trim_start_matches(&app_url());

    app.get(path).with_cookies_from(response).await
}

fn assert_refused(response: &TestResponse) {
    response.assert_status(422).assert_guest();
}

#[laravel::test]
async fn the_invitation_carries_ids_only_and_links_to_enrolment_and_the_sign_in_link(
    app: Application,
) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;

    assert!(
        link.starts_with("/invitations/") && link.contains("vereniging="),
        "{link}"
    );
    assert!(link.contains("signature=") && link.contains("expires="), "{link}");

    Ok(())
}

#[laravel::test]
async fn an_invited_penningmeester_enrols_a_passkey_and_sees_recovery_codes_once(
    app: Application,
) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (response, _) = enrolled(&app, &link).await;

    response.assert_redirect_to("/recovery-codes").assert_authenticated();
    let codes = follow(&app, &response)
        .await
        .assert_inertia()
        .component("Auth/RecoveryCodes")
        .equals("vereniging", "Synthetica")
        .prop("codes")
        .and_then(Value::as_array)
        .cloned()
        .expect("codes");
    assert_eq!(codes.len(), 10);
    assert!(
        codes
            .iter()
            .all(|code| code.as_str().is_some_and(|code| code.len() == 30))
    );
    let again = app.get("/recovery-codes").with_cookies_from(&response).await;
    again.assert_redirect_to("/home");
    follow(&app, &again)
        .await
        .assert_inertia()
        .component("Home")
        .equals("shell.vereniging", "Synthetica");

    vereniging
        .scope(async || {
            assert_eq!(Passkey::query().count().await?, 1);
            assert_eq!(db::table("recovery_codes").count().await?, 10);
            let actions = AuditRecord::query()
                .filter(AuditRecord::action.is_in([AuditAction::PasskeyAdded, AuditAction::RecoveryCodesIssued]))
                .count()
                .await?;
            assert_eq!(actions, 2);

            Ok(())
        })
        .await
}

#[laravel::test]
async fn an_invitation_link_is_refused_when_altered_expired_or_used(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;

    app.get(link.replace("signature=", "signature=0"))
        .await
        .assert_forbidden();
    app.get(format!("{link}&utm_source=x")).await.assert_forbidden();
    app.travel(25.hours());
    app.get(&link).await.assert_forbidden();
    app.travel_back();

    let (response, _) = enrolled(&app, &link).await;
    response.assert_authenticated();
    app.get(&link).await.assert_status(410);

    Ok(())
}

#[laravel::test]
async fn a_second_enrolment_through_the_same_link_is_refused(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let first = app.get(&link).await;
    let second = app.get(&link).await;
    let options = |page: &TestResponse| page.assert_inertia().prop("options").cloned().expect("options");

    let mut passkey = Authenticator::new();
    let answer = passkey.create(&options(&first), UP | UV);
    app.post("/passkeys")
        .with_cookies_from(&first)
        .json(answer)
        .await
        .assert_redirect_to("/recovery-codes");
    let mut other = Authenticator::new();
    let answer = other.create(&options(&second), UP | UV);
    app.post("/passkeys")
        .with_cookies_from(&second)
        .json(answer)
        .await
        .assert_status(410)
        .assert_guest();

    vereniging
        .scope(async || {
            assert_eq!(Passkey::query().count().await?, 1);
            Ok(())
        })
        .await
}

#[laravel::test]
async fn enrolment_without_user_verification_is_refused(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let page = app.get(&link).await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    let answer = Authenticator::new().create(&options, UP);

    assert_refused(&app.post("/passkeys").with_cookies_from(&page).json(answer).await);
    vereniging
        .scope(async || {
            assert_eq!(Passkey::query().count().await?, 0);
            Ok(())
        })
        .await
}

#[laravel::test]
async fn enrolment_asks_a_discoverable_passkey_with_user_verification_and_es384_first(
    app: Application,
) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let page = app.get(&link).await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    let selection = &options["publicKey"]["authenticatorSelection"];

    assert_eq!(selection["residentKey"], "required");
    assert_eq!(selection["userVerification"], "required");
    let algorithms: Vec<i64> = options["publicKey"]["pubKeyCredParams"]
        .as_array()
        .expect("params")
        .iter()
        .filter_map(|param| param["alg"].as_i64())
        .collect();
    assert_eq!(algorithms.first(), Some(&-35), "{algorithms:?}");
    assert_eq!(algorithms.last(), Some(&-257), "{algorithms:?}");

    Ok(())
}

// NOTE: owner, 2026-12-19 (#812): after the e-mail page every address gets the passkey or the
// vereniging's own sign-in; a discoverable passkey with user verification signs in on its own.
#[laravel::test]
async fn a_passkey_signs_in_from_the_prompt_and_through_the_e_mail_page(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    let prompt = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    prompt.assert_redirect_to("/home").assert_authenticated();
    follow(&app, &prompt)
        .await
        .assert_inertia()
        .component("Home")
        .equals("shell.vereniging", "Synthetica");

    let email = follow(&app, &app.post("/sign-in").form([("email", "PEN@example.test")]).await).await;
    let options = email
        .assert_inertia()
        .component("Auth/SignInMethods")
        .prop("options")
        .cloned()
        .expect("options");
    passkey.counter = 3;
    app.post("/sign-in/passkey")
        .with_cookies_from(&email)
        .json(passkey.get(&options, UP | UV))
        .await
        .assert_redirect_to("/home")
        .assert_authenticated();

    vereniging
        .scope(async || {
            let signed_in = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SignedIn))
                .count()
                .await?;
            assert_eq!(signed_in, 2);
            Ok(())
        })
        .await
}

// NOTE: WebAuthn Level 3, 5.1.4.1: the e-mail page's challenge serves its autofill (conditional mediation).
#[laravel::test]
async fn a_passkey_signs_in_from_the_autofill_of_the_e_mail_page(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    let page = app.get("/sign-in").await;
    let options = page
        .assert_inertia()
        .component("Auth/SignIn")
        .prop("options")
        .cloned()
        .expect("options");
    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV))
        .await
        .assert_redirect_to("/home")
        .assert_authenticated();

    Ok(())
}

/// Posts an address on the e-mail page and returns the answer and the page the browser lands on.
async fn e_mail_step(app: &Application, email: &str) -> (TestResponse, TestResponse) {
    let posted = app.post("/sign-in").from("/sign-in").form([("email", email)]).await;
    let landed = follow(app, &posted).await;

    (posted, landed)
}

// NOTE: ASVS 5.0 6.3.8 (owner, 2026-12-19; #812): outside a verified domain the e-mail page answers an
// unknown address, an address at one vereniging and one at two alike, so it tells no one which.
#[laravel::test]
async fn the_e_mail_page_answers_every_address_outside_a_verified_domain_alike(
    app: Application,
) -> laravel::Result<()> {
    let (a, link) = invited(&app, "A").await?;
    enrolled(&app, &link).await.0.assert_authenticated();
    invited(&app, "B").await?;
    a.scope(async || User::register(a, "Een", "een@example.test").await.map(drop))
        .await?;

    let mut answers = Vec::new();
    for email in ["niemand@example.test", "een@example.test", "pen@example.test"] {
        let (posted, landed) = e_mail_step(&app, email).await;
        posted.assert_redirect_to("/sign-in/methods").assert_guest();
        let mut cookies: Vec<&str> = posted
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|value| value.to_str().ok()?.split('=').next())
            .collect();
        cookies.sort_unstable();
        let mut props = json!(
            landed
                .assert_inertia()
                .component("Auth/SignInMethods")
                .page()
                .props
                .clone()
        );
        // The passkey challenge and the CSP nonce are new on every page; the rest must not differ.
        let props_map = props.as_object_mut().expect("props");
        props_map.remove("options");
        props_map.remove("cspNonce");
        answers.push((
            posted.status(),
            posted.header("location").map(str::to_owned),
            cookies.join(","),
            props,
        ));
    }
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0], answers[2]);

    app.post("/sign-in")
        .from("/sign-in")
        .form([("email", "no address")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}

#[laravel::test]
async fn passkey_sign_in_refuses_a_bad_origin_or_missing_user_verification(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    assert_refused(&signed_in(&app, "/sign-in/passkey", &passkey, UP).await);
    passkey.origin = "https://phish.example.test".to_owned();
    passkey.counter = 3;
    assert_refused(&signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await);
    passkey.origin = app_url();
    passkey.counter = 4;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn passkey_sign_in_refuses_a_replayed_challenge_and_a_counter_that_did_not_grow(
    app: Application,
) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 5;
    let page = app.get("/sign-in/passkey").await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    let answer = passkey.get(&options, UP | UV);
    let first = app
        .post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(answer.clone())
        .await;
    first.assert_redirect_to("/home").assert_authenticated();
    // The challenge is used: the same answer again, and an answer to it after a new prompt.
    assert_refused(
        &app.post("/sign-in/passkey")
            .with_cookies_from(&page)
            .json(answer.clone())
            .await,
    );
    let fresh = app.get("/sign-in/passkey").await;
    assert_refused(
        &app.post("/sign-in/passkey")
            .with_cookies_from(&fresh)
            .json(answer)
            .await,
    );

    // NOTE: WebAuthn Level 3, 7.2 step 22: a counter at or below the stored one may be a clone.
    assert_refused(&signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await);
    passkey.counter = 4;
    assert_refused(&signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await);
    passkey.counter = 6;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();

    Ok(())
}

// NOTE: WebAuthn Level 3, 13.4.3 and 15.1: a challenge holds for the upper limit of the
// recommended ceremony timeout, 10 minutes.
#[laravel::test]
async fn a_challenge_older_than_ten_minutes_is_refused_as_expired(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let prompt = app.get(&link).await;
    let options = prompt.assert_inertia().prop("options").cloned().expect("options");
    app.travel(10.minutes());
    app.post("/passkeys")
        .with_cookies_from(&prompt)
        .json(Authenticator::new().create(&options, UP | UV))
        .await
        .assert_invalid_messages(&[("credential", "passkeyExpired")]);
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    let page = app.get("/sign-in/passkey").await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    app.travel(9.minutes());
    let answer = passkey.get(&options, UP | UV);
    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(answer)
        .await
        .assert_authenticated();

    passkey.counter = 3;
    let page = app.get("/sign-in/passkey").await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    app.travel(10.minutes());
    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV))
        .await
        .assert_invalid_messages(&[("credential", "passkeyExpired")])
        .assert_guest();

    Ok(())
}

// NOTE: ASVS 5.0 16.3.1: a refused sign-in is logged with the check that failed, never a value of
// the answer.
#[laravel::test]
async fn a_refused_passkey_logs_the_check_that_failed(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    let page = app.get("/sign-in/passkey").await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    let answer = passkey.get(&options, UP);
    let (written, response) = capture(
        app.post("/sign-in/passkey")
            .with_cookies_from(&page)
            .json(answer.clone()),
    )
    .await;
    response.assert_invalid_messages(&[("credential", "passkey")]);

    let line = written
        .lines()
        .find(|line| line.contains("WebAuthn refused a passkey answer"))
        .expect("the refusal is logged");
    assert!(line.contains("reason=The user verified bit is not set"), "{line}");
    let id = answer["id"].as_str().expect("a credential id");
    assert!(!line.contains(id) && !line.contains("pen@example.test"), "{line}");

    Ok(())
}

// NOTE: WebAuthn Level 3, 5.1.10.2: a credential id the relying party does not recognise is
// told to the browser, which signals it with signalUnknownCredential; a known passkey that fails
// keeps the plain refusal.
#[laravel::test]
async fn a_removed_passkey_is_refused_as_unknown(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    signed_in(&app, "/sign-in/passkey", &passkey, UP)
        .await
        .assert_invalid_messages(&[("credential", "passkey")]);
    vereniging.scope(async || Passkey::query().delete().await).await?;
    passkey.counter = 3;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_invalid_messages(&[("credential", "passkeyUnknown")])
        .assert_guest();

    Ok(())
}

// NOTE: owner, 2026-12-18 (#707): a vereniging has no sign-in page of its own.
#[laravel::test]
async fn a_vereniging_has_no_sign_in_page_and_a_forged_handle_is_refused(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "A").await?;
    let (b, _) = invited(&app, "B").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    app.get("/v/a").await.assert_not_found();
    app.get("/v/a/invitations/1").await.assert_not_found();

    // A forged user handle names the other vereniging; its passkeys do not hold this credential.
    passkey.counter = 2;
    let handle = passkey.handle.clone();
    let user = &URL_SAFE_NO_PAD.decode(&handle).expect("a handle")[8..];
    passkey.handle = b64(&[&i64::from(b).to_be_bytes()[..], user].concat());
    assert_refused(&signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await);
    passkey.handle = handle;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn a_session_of_one_vereniging_never_opens_another(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "A").await?;
    invited(&app, "B").await?;
    let (session, _) = enrolled(&app, &link).await;

    let page = app.get("/sign-in").with_cookies_from(&session).await;
    page.assert_redirect_to("/home");
    follow(&app, &page)
        .await
        .assert_inertia()
        .component("Home")
        .equals("shell.vereniging", "A");

    Ok(())
}

// NOTE: ASVS 5.0 7.2.4, 7.4.1: a new session id at sign-in; sign-out ends the session on the server.
#[laravel::test]
async fn sign_in_takes_a_new_session_and_sign_out_ends_it(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let cookie = laravel::config().session.cookie.clone();
    let page = app.get(&link).await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    let answer = Authenticator::new().create(&options, UP | UV);
    let session = app.post("/passkeys").with_cookies_from(&page).json(answer).await;

    assert_ne!(page.cookie(&cookie), session.cookie(&cookie));
    app.get("/home").with_cookies_from(&session).await.assert_ok();
    let out = app.delete("/sign-in").with_cookies_from(&session).await;
    out.assert_guest().assert_redirect_to("/sign-in");
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: ASVS 5.0 7.4.1: a user ends every own session, on every device.
#[laravel::test]
async fn a_user_ends_every_own_session(app: Application) -> laravel::Result<()> {
    let (vereniging, link) = invited(&app, "Synthetica").await?;
    let (phone, mut passkey) = enrolled(&app, &link).await;
    passkey.counter = 2;
    let laptop = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    laptop.assert_authenticated();

    app.travel(1.seconds());
    app.delete("/sessions")
        .with_cookies_from(&laptop)
        .await
        .assert_guest()
        .assert_redirect_to("/sign-in");
    app.get("/home")
        .with_cookies_from(&phone)
        .await
        .assert_redirect_to("/sign-in");

    passkey.counter = 3;
    signed_in(&app, "/sign-in/passkey", &passkey, UP | UV)
        .await
        .assert_authenticated();
    vereniging
        .scope(async || {
            let ended = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SessionsEnded))
                .count()
                .await?;
            assert_eq!(ended, 1);
            Ok(())
        })
        .await
}

// NOTE: ASVS 5.0 7.3.1, 7.3.2: 30 minutes idle and 8 hours in all end a session.
#[laravel::test]
async fn a_session_ends_after_the_idle_and_the_absolute_timeout(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (session, mut passkey) = enrolled(&app, &link).await;

    app.travel(29.minutes());
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .component("Home");
    app.travel(31.minutes());
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");

    passkey.counter = 2;
    // Each response renews the cookie, as a browser keeps it.
    let mut session = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    for _ in 0..16 {
        app.travel(29.minutes());
        session = app.get("/home").with_cookies_from(&session).await;
        session.assert_inertia().component("Home");
    }
    app.travel(29.minutes());
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: ASVS 5.0 7.3.1: asking whether the session holds is no activity, so it never renews it.
#[laravel::test]
async fn the_session_check_answers_without_data_and_never_renews_the_session(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (session, _) = enrolled(&app, &link).await;
    app.get("/session").await.assert_unauthorized();

    app.travel(29.minutes());
    let answer = app.get("/session").with_cookies_from(&session).await;
    answer.assert_no_content();
    app.travel(2.minutes());
    app.get("/session")
        .with_cookies_from(&answer)
        .await
        .assert_unauthorized()
        .assert_guest();
    app.get("/home")
        .with_cookies_from(&answer)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: ASVS 5.0 7.4.1: a page in a tab whose session another device ended learns it on focus.
#[laravel::test]
async fn the_session_check_sees_a_session_ended_on_another_device(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (phone, mut passkey) = enrolled(&app, &link).await;
    passkey.counter = 2;
    let laptop = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    app.get("/session").with_cookies_from(&phone).await.assert_no_content();

    app.travel(1.seconds());
    app.delete("/sessions").with_cookies_from(&laptop).await.assert_guest();
    app.get("/session")
        .with_cookies_from(&phone)
        .await
        .assert_unauthorized();
    app.get("/session")
        .with_cookies_from(&laptop)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn every_page_tells_the_browser_how_long_its_session_has_left(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (mut session, _) = enrolled(&app, &link).await;
    app.get("/sign-in")
        .await
        .assert_inertia()
        .equals("sessionEndsIn", Value::Null);

    // The idle timeout leads until the absolute one comes closer: 16 pages, 29 minutes apart, leave
    // 16 of the 480 minutes.
    for _ in 0..15 {
        app.travel(29.minutes());
        session = app.get("/home").with_cookies_from(&session).await;
        session.assert_inertia().equals("sessionEndsIn", 30 * 60);
    }
    app.travel(29.minutes());
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .equals("sessionEndsIn", 16 * 60);

    Ok(())
}

#[laravel::test]
async fn passkeys_and_recovery_codes_stay_in_their_vereniging(app: Application) -> laravel::Result<()> {
    let (a, link) = invited(&app, "A").await?;
    let (b, _) = invited(&app, "B").await?;
    enrolled(&app, &link).await.0.assert_authenticated();

    a.scope(async || {
        assert_eq!(Passkey::query().count().await?, 1);
        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(Passkey::query().count().await?, 0);
        assert_eq!(db::table("recovery_codes").count().await?, 0);
        assert!(User::query().first().await?.is_some());
        Ok(())
    })
    .await?;

    Ok(())
}

fn tight_limits() -> Application {
    app::testing::configure()
        .with_envs([("SIGN_IN_LIMIT_PER_SESSION", "2"), ("SIGN_IN_LIMIT_PER_ADDRESS", "3")])
        .create()
}

fn assert_throttled(response: &TestResponse) {
    response
        .assert_status(429)
        .assert_header_present("retry-after")
        .assert_error::<TooManyAttempts>()
        .assert_guest();
}

// NOTE: ASVS 5.0 2.4.1, 6.3.1: anti-automation on every sign-in route, per session and per address.
#[laravel::test(app = tight_limits)]
async fn sign_in_routes_are_limited_per_session(app: Application) -> laravel::Result<()> {
    for route in ["/sign-in", "/sign-in/passkey", "/passkeys"] {
        let page = app.get("/sign-in").with_ip([203, 0, 113, 1]).await;
        for _ in 0..2 {
            let response = app
                .post(route)
                .with_cookies_from(&page)
                .with_ip([203, 0, 113, 1])
                .json(json!({}))
                .await;
            assert_ne!(response.status(), 429, "{route}");
        }
        assert_throttled(
            &app.post(route)
                .with_cookies_from(&page)
                .with_ip([203, 0, 113, 1])
                .json(json!({}))
                .await,
        );
        app.travel(1.minutes());
    }

    Ok(())
}

#[laravel::test(app = tight_limits)]
async fn sign_in_routes_are_limited_per_address_without_a_session(app: Application) -> laravel::Result<()> {
    for _ in 0..3 {
        let response = app
            .post("/sign-in/passkey")
            .with_ip([203, 0, 113, 2])
            .json(json!({}))
            .await;
        assert_ne!(response.status(), 429);
    }
    assert_throttled(
        &app.post("/sign-in/passkey")
            .with_ip([203, 0, 113, 2])
            .json(json!({}))
            .await,
    );
    // Another address keeps its own count, and the limit refills.
    assert_ne!(
        app.post("/sign-in/passkey")
            .with_ip([203, 0, 113, 3])
            .json(json!({}))
            .await
            .status(),
        429
    );
    app.travel(1.minutes());
    assert_ne!(
        app.post("/sign-in/passkey")
            .with_ip([203, 0, 113, 2])
            .json(json!({}))
            .await
            .status(),
        429
    );

    Ok(())
}

const PROXY: [u8; 4] = [10, 0, 0, 5];

fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_envs([
            ("SIGN_IN_LIMIT_PER_SESSION", "2"),
            ("SIGN_IN_LIMIT_PER_ADDRESS", "3"),
            ("TRUSTED_PROXIES", "10.0.0.5"),
        ])
        .create()
}

async fn sign_in_from(app: &Application, socket: [u8; 4], forwarded_for: &str) -> TestResponse {
    app.post("/sign-in/passkey")
        .with_ip(socket)
        .header("x-forwarded-for", forwarded_for)
        .json(json!({}))
        .await
}

// NOTE: ASVS 5.0 2.4.1: behind the reverse proxy each client keeps its own limit (laravel-rust 0.4
// middleware.md, "Trusting proxies").
#[laravel::test(app = behind_a_proxy)]
async fn clients_behind_the_trusted_proxy_have_their_own_limits(app: Application) -> laravel::Result<()> {
    for _ in 0..3 {
        assert_ne!(sign_in_from(&app, PROXY, "203.0.113.10").await.status(), 429);
    }
    assert_throttled(&sign_in_from(&app, PROXY, "203.0.113.10").await);
    assert_ne!(sign_in_from(&app, PROXY, "203.0.113.11").await.status(), 429);

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn a_forwarded_address_from_an_untrusted_client_is_ignored(app: Application) -> laravel::Result<()> {
    let client = [203, 0, 113, 20];
    for spoofed in ["198.51.100.1", "198.51.100.2", "198.51.100.3"] {
        assert_ne!(sign_in_from(&app, client, spoofed).await.status(), 429);
    }
    assert_throttled(&sign_in_from(&app, client, "198.51.100.4").await);

    Ok(())
}

#[test]
#[should_panic(expected = "TRUSTED_PROXIES")]
fn trusting_every_proxy_is_refused_at_startup() {
    app::testing::configure().with_envs([("TRUSTED_PROXIES", "*")]).create();
}

#[laravel::test]
async fn a_normal_sign_in_stays_within_the_limits(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (enrolment, mut passkey) = enrolled(&app, &link).await;
    enrolment
        .assert_authenticated()
        .assert_header_present("x-ratelimit-remaining");

    passkey.counter = 2;
    let email = app.post("/sign-in").form([("email", "pen@example.test")]).await;
    email.assert_redirect_to("/sign-in/methods");
    let page = follow(&app, &email).await;
    let options = page.assert_inertia().prop("options").cloned().expect("options");
    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV))
        .await
        .assert_redirect_to("/home")
        .assert_authenticated();

    Ok(())
}

// NOTE: #162: a body that is no authenticator answer gets the refusal of a wrong passkey.
#[laravel::test]
async fn a_malformed_passkey_answer_is_refused_like_a_wrong_passkey(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;

    let enrol = app.get(&link).await;
    let wrong = Authenticator::new().create(&enrol.assert_inertia().prop("options").cloned().expect("options"), UP);
    let refusal = app.post("/passkeys").with_cookies_from(&enrol).json(wrong).await;
    assert_refused(&refusal);
    let refusal = refusal.json();

    for body in [
        r#"{"id": 1}"#,
        r#"{"type": "public-key", "response": {}}"#,
        "[]",
        "null",
    ] {
        for route in ["/passkeys", "/sign-in/passkey"] {
            let page = app
                .get(if route == "/passkeys" {
                    link.as_str()
                } else {
                    "/sign-in/passkey"
                })
                .await;
            let response = app
                .post(route)
                .with_cookies_from(&page)
                .header("content-type", "application/json")
                .header("accept", "application/json")
                .body(body)
                .await;
            assert_refused(&response);
            assert_eq!(response.json(), refusal, "{route} {body}");

            // The page posts through Inertia, which gets the redirect back with the message.
            let page = app
                .get(if route == "/passkeys" {
                    link.as_str()
                } else {
                    "/sign-in/passkey"
                })
                .await;
            app.post(route)
                .with_cookies_from(&page)
                .from("/sign-in/passkey")
                .header("x-inertia", "true")
                .header("content-type", "application/json")
                .body(body)
                .await
                .assert_redirect_back_with_errors(&["credential"])
                .assert_guest();
        }
    }

    // A body that is no JSON at all the framework refuses before the handler, as for every route.
    let page = app.get("/sign-in/passkey").await;
    app.post("/sign-in/passkey")
        .with_cookies_from(&page)
        .header("content-type", "application/json")
        .body("{not json")
        .await
        .assert_status(400)
        .assert_guest();

    Ok(())
}

#[test]
#[should_panic(expected = "SESSION_DRIVER must keep sessions on the server")]
fn a_cookie_session_driver_stops_the_server() {
    app::configure()
        .with_envs([
            ("SESSION_DRIVER", "cookie"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            (
                "DB_REKEY_URL",
                "postgres://opencash_rekey@db.example.test/opencash?sslrootcert=system",
            ),
            (
                "DB_ADMIN_URL",
                "postgres://opencash_admin@db.example.test/opencash?sslrootcert=system",
            ),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
        ])
        .create();
}

// NOTE: RFC 6177 section 3: a subscriber picks any address of a /64, so a guest counts per /64 and
// per whole IPv4 address.
#[laravel::test(app = tight_limits)]
async fn guests_are_limited_per_ipv6_64_and_per_ipv4_address(app: Application) -> laravel::Result<()> {
    let from = async |address: &str| {
        app.post("/sign-in/passkey")
            .with_ip(address.parse::<std::net::IpAddr>().expect("an address"))
            .json(json!({}))
            .await
    };
    for address in ["2001:db8:0:1::1", "2001:db8:0:1::2", "2001:db8:0:1:ffff::3"] {
        assert_ne!(from(address).await.status(), 429, "{address}");
    }
    assert_throttled(&from("2001:db8:0:1::4").await);
    assert_ne!(from("2001:db8:0:2::1").await.status(), 429);
    assert_ne!(from("203.0.113.9").await.status(), 429);
    assert_ne!(from("203.0.113.10").await.status(), 429);

    Ok(())
}

#[laravel::test]
async fn webauthn_rs_core_lines_stay_out_of_the_log(app: Application) -> laravel::Result<()> {
    assert!(app.config().logging.level.as_str().contains(",webauthn_rs_core=off"));

    Ok(())
}

fn rmcp_traced() -> Application {
    app::testing::configure()
        .with_envs([("LOG_LEVEL", "trace,rmcp=trace,rmcp::service=trace")])
        .create()
}

// NOTE: ASVS 5.0 16.2.5: rmcp's trace lines carry the tool arguments, whatever LOG_LEVEL asks.
#[laravel::test(app = rmcp_traced)]
async fn rmcp_logs_at_info_at_most_whatever_log_level_says(app: Application) -> laravel::Result<()> {
    assert_eq!(
        app.config().logging.level.as_str(),
        "trace,webauthn_rs_core=off,rmcp=info"
    );

    Ok(())
}

// NOTE: ASVS 5.0 14.3.1: the browser keeps every page encrypted in its history, and the sign-in
// page, where every ended session lands, throws the key away (#414).
#[laravel::test]
async fn the_history_is_encrypted_and_the_sign_in_page_clears_it(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (session, _) = enrolled(&app, &link).await;

    let home = app.get("/home").with_cookies_from(&session).await.assert_inertia();
    assert!(home.page().encrypt_history && !home.page().clear_history);
    let sign_in = app.get("/sign-in").await;
    assert!(sign_in.assert_inertia().page().clear_history);

    Ok(())
}

// NOTE: owner, 2026-12-18 (#707): a passkey with user verification is a full sign-in, so a role page
// opens without a prompt after it.
#[laravel::test]
async fn a_passkey_sign_in_opens_the_role_at_once(app: Application) -> laravel::Result<()> {
    let (_, link) = invited(&app, "Synthetica").await?;
    let (_, mut passkey) = enrolled(&app, &link).await;

    passkey.counter = 2;
    let session = signed_in(&app, "/sign-in/passkey", &passkey, UP | UV).await;
    session.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&session).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_index_command_finds_an_account_made_before_the_index(app: Application) -> laravel::Result<()> {
    let (vereniging, _) = invited(&app, "Synthetica").await?;
    vereniging
        .scope(async || update!(User::query() { sign_in_index: None }).await.map(drop))
        .await?;
    assert!(User::signing_in("pen@example.test").await?.is_empty());

    app.command_args(["users:index-sign-in", &i64::from(vereniging).to_string()])
        .await
        .assert_successful();
    let found = User::signing_in("pen@example.test").await?;
    assert_eq!(
        found.iter().map(|user| user.vereniging_id).collect::<Vec<_>>(),
        [vereniging]
    );

    Ok(())
}
