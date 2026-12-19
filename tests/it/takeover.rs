// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The takeover of an administration by a new bestuur that reaches no role holder (#557,
//! docs/ARCHITECTURE.md 4.3): the request with a code and a signed KvK extract that names the
//! applicant, the 14 days in which every role holder may object, and the stichting's bestuur that
//! approves or refuses after them, while the app sends the normal invitation.

use app::config::database::ADMIN_CONNECTION;
use app::kvk::extract::{Extract, Outcome};
use app::mail::{TakeoverObjectedMail, TakeoverRequestedMail, TeamTakeoverMail};
use app::models::{
    AdminAction, AuditAction, AuditRecord, BoardRole, Invitation, NamingExtract, Person, RoleKind, TakeoverRequest,
    User, Vereniging, VerenigingId, VerenigingStatus,
};
use jiff::SignedDuration;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::admin::{BOARD_MEMBER, Google, SIGN_IN, SUPPORTER, audited, signed_in};
use crate::database::with_own_database;
use crate::kvk_extract::{app_with_a_test_anchor, extract, extract_of_another_bestuurder, network, test_anchor};
use crate::roles::{Cast, as_user};
use crate::seal::Seal;

const KVK: &str = "90000001";
const APPLICANT: &str = "nieuw@example.test";

/// A browser that walks the takeover request, carrying its cookies from one answer to the next.
struct Applicant<'a> {
    app: &'a Application,
    last: Option<TestResponse>,
}

impl<'a> Applicant<'a> {
    fn new(app: &'a Application) -> Self {
        Self { app, last: None }
    }

    async fn send(&mut self, request: laravel::testing::TestRequest) -> &TestResponse {
        let request = match &self.last {
            Some(last) => request.with_cookies_from(last),
            None => request,
        };
        self.last = Some(request.with_ip([203, 0, 113, 50]).await);
        self.last.as_ref().expect("a response")
    }

    async fn post(&mut self, path: &str, body: Value) -> &TestResponse {
        let request = self.app.post(path).from(path).json(body);
        self.send(request).await
    }

    /// Fills the first page for `kvk` and `email`, confirms the code and returns the last answer.
    async fn confirmed(&mut self, kvk: &str, email: &str) -> &TestResponse {
        let mail = mail::fake();
        self.post(
            "/overname",
            json!({ "kvk": kvk, "name": "Pen Voorbeeld", "email": email, "board_role": "voorzitter" }),
        )
        .await
        .assert_redirect_to("/overname/code");
        let code = mail.queued::<app::mail::SignupCodeMail>()[0]
            .mailable()
            .code()
            .to_owned();
        self.post("/overname/code", json!({ "code": code })).await
    }

    async fn upload(&mut self, seal: &Seal) -> &TestResponse {
        let request = self
            .app
            .post("/overname/uittreksel")
            .from("/overname/uittreksel")
            .attach("file", Attachment::from_data(seal.pdf(), "uittreksel.pdf"));
        self.send(request).await
    }
}

/// Gives the cast's vereniging the KvK number of the tests.
async fn registered(cast: &Cast) -> laravel::Result<()> {
    cast.id
        .scope(async || {
            let mut row = Vereniging::find_or_fail(cast.id).await?;
            update!(row {
                kvk_number: Some(KVK.to_owned())
            })
            .await
            .map(drop)
        })
        .await
}

async fn open(vereniging: VerenigingId) -> laravel::Result<Option<TakeoverRequest>> {
    vereniging.scope(async || TakeoverRequest::open(vereniging).await).await
}

async fn all(vereniging: VerenigingId) -> laravel::Result<Vec<TakeoverRequest>> {
    vereniging
        .scope(async || TakeoverRequest::query().order_by(TakeoverRequest::id).get().await)
        .await
}

async fn email_of(cast: &Cast, user: &User) -> laravel::Result<String> {
    cast.id.scope(async || Ok(user.person().await?.email)).await
}

// NOTE: decision on #557 (owner, 2026-12-18): a request carries a signed extract naming the
// applicant, and every role holder hears of it at once.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_request_with_a_naming_extract_reaches_every_role_holder(app: Application) -> laravel::Result<()> {
    let _network = network();
    let cast = Cast::new(&app, "A").await?;
    registered(&cast).await?;
    let mut applicant = Applicant::new(&app);
    applicant
        .confirmed(KVK, APPLICANT)
        .await
        .assert_redirect_to("/overname/uittreksel");
    let mail = mail::fake();
    applicant
        .upload(&extract(KVK))
        .await
        .assert_redirect_to("/overname/verstuurd");

    let request = open(cast.id).await?.expect("an open request");
    assert_eq!(request.board_role, BoardRole::Voorzitter);
    let person = cast
        .id
        .scope(async || request.applicant().await)
        .await?
        .expect("the applicant");
    assert_eq!(
        (person.name.as_str(), person.email.as_str()),
        ("Pen Voorbeeld", APPLICANT)
    );
    let sent = mail.sent::<TakeoverRequestedMail>();
    for holder in [&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        let email = email_of(&cast, holder).await?;
        assert!(sent.iter().any(|mail| mail.has_to(&email)), "{email} hears of it");
    }
    let lid = email_of(&cast, &cast.lid).await?;
    assert!(
        sent.iter().all(|mail| !mail.has_to(&lid)),
        "a member without a role hears nothing"
    );
    let audited = cast
        .id
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::TakeoverRequested))
                .count()
                .await
        })
        .await?;
    assert_eq!(audited, 1);

    // NOTE: decision on #557: one open request per vereniging at a time.
    let mut second = Applicant::new(&app);
    second
        .confirmed(KVK, "ander@example.test")
        .await
        .assert_redirect_to("/overname/uittreksel");
    second
        .upload(&extract(KVK))
        .await
        .assert_invalid_messages(&[("file", "takeoverOpen")]);
    assert_eq!(all(cast.id).await?.len(), 1);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: only an extract that passed and names the applicant files a
// request; every other answer files nothing.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_request_without_a_naming_extract_or_from_a_role_holder_is_refused(app: Application) -> laravel::Result<()> {
    let _network = network();
    let cast = Cast::new(&app, "A").await?;
    registered(&cast).await?;

    let mut unknown = Applicant::new(&app);
    unknown
        .post(
            "/overname",
            json!({ "kvk": "90000002", "name": "Pen Voorbeeld", "email": APPLICANT, "board_role": "voorzitter" }),
        )
        .await
        .assert_invalid_messages(&[("kvk", "takeoverUnknown")]);

    let mut applicant = Applicant::new(&app);
    applicant
        .confirmed(KVK, APPLICANT)
        .await
        .assert_redirect_to("/overname/uittreksel");
    applicant
        .upload(&extract_of_another_bestuurder(KVK))
        .await
        .assert_invalid_messages(&[("file", "takeoverExtract|not_bestuurder")]);
    applicant
        .upload(&extract("90000003"))
        .await
        .assert_invalid_messages(&[("file", "takeoverExtract|other_kvk_number")]);

    let holder = email_of(&cast, &cast.bestuurslid).await?;
    let mut role_holder = Applicant::new(&app);
    role_holder
        .confirmed(KVK, &holder)
        .await
        .assert_redirect_to("/overname/uittreksel");
    role_holder
        .upload(&extract(KVK))
        .await
        .assert_invalid_messages(&[("file", "takeoverRoleHolder")]);
    assert!(all(cast.id).await?.is_empty());

    // The extract page waits for a confirmed code.
    Applicant::new(&app)
        .send(app.get("/overname/uittreksel"))
        .await
        .assert_redirect_to("/overname");

    Ok(())
}

// NOTE: decision on #557: a suspended, rejected or leaving vereniging is taken over by nobody.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_suspended_vereniging_takes_no_request(app: Application) -> laravel::Result<()> {
    let _network = network();
    let cast = Cast::new(&app, "A").await?;
    registered(&cast).await?;
    cast.id
        .scope(async || {
            let mut row = Vereniging::find_or_fail(cast.id).await?;
            update!(row {
                status: VerenigingStatus::Suspended
            })
            .await
            .map(drop)
        })
        .await?;
    let mut applicant = Applicant::new(&app);
    applicant
        .confirmed(KVK, APPLICANT)
        .await
        .assert_redirect_to("/overname/uittreksel");
    applicant
        .upload(&extract(KVK))
        .await
        .assert_invalid_messages(&[("file", "takeoverClosed")]);
    assert!(all(cast.id).await?.is_empty());

    Ok(())
}

/// Files a request for `vereniging` in the name of "Pen Voorbeeld", as the extract page does.
async fn filed(vereniging: VerenigingId) -> laravel::Result<TakeoverRequest> {
    let checked = Extract {
        outcome: Outcome::Passed,
        kvk_number: Some(KVK.to_owned()),
        name: None,
        rechtsvorm: None,
        signed_at: Some(laravel::now().timestamp()),
        signer_serial: None,
        signer_issuer: None,
        uploader_is_bestuurder: Some(true),
    };
    let naming = NamingExtract::of(&checked, "ab".repeat(32)).expect("a naming extract");
    let applicant = Person {
        name: "Pen Voorbeeld".to_owned(),
        email: APPLICANT.to_owned(),
    };
    TakeoverRequest::file(vereniging, &applicant, BoardRole::Secretaris, naming, "test").await
}

// NOTE: decision on #557: every role holder may object in OpenCash during the 14 days; it stops
// the request, tells the applicant and clears the applicant's data.
#[laravel::test]
async fn every_role_holder_and_nobody_else_objects_within_the_days(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    let _mail = mail::fake();
    filed(cast.id).await?;

    for holder in [&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        as_user(app.get("/home"), cast.id, holder)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("overname.name", "Pen Voorbeeld")
            .equals("overname.boardRole", "secretaris");
    }
    as_user(app.get("/home"), cast.id, &cast.lid)
        .await
        .assert_inertia()
        .equals("overname", Value::Null);
    as_user(app.get("/home"), other.id, &other.pen)
        .await
        .assert_inertia()
        .equals("overname", Value::Null);

    as_user(app.post("/overname/bezwaar"), cast.id, &cast.lid)
        .await
        .assert_forbidden();
    as_user(app.post("/overname/bezwaar"), other.id, &other.pen)
        .await
        .assert_not_found();
    assert!(open(cast.id).await?.is_some(), "neither refusal stops the request");

    let mail = mail::fake();
    as_user(app.post("/overname/bezwaar"), cast.id, &cast.kascommissie)
        .await
        .assert_redirect_to("/home");
    let queued = mail.queued::<TakeoverObjectedMail>();
    assert_eq!(queued.len(), 1);
    assert!(queued[0].has_to(APPLICANT));
    assert!(open(cast.id).await?.is_none());
    let ended = all(cast.id).await?.remove(0);
    assert!(ended.objected_at.is_some());
    assert_eq!(ended.objected_by, Some(cast.kascommissie.id));
    assert!(ended.applicant_name.is_none() && ended.applicant_email.is_none());

    Ok(())
}

// NOTE: decision on #557: the 14 days end the objections; the request then waits for the team.
#[laravel::test]
async fn an_objection_after_the_days_is_too_late(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let _mail = mail::fake();
    filed(cast.id).await?;

    app.travel(SignedDuration::from_hours(14 * 24 - 1));
    as_user(app.get("/home"), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .equals("overname.name", "Pen Voorbeeld");
    app.travel(SignedDuration::from_hours(1));
    as_user(app.get("/home"), cast.id, &cast.pen)
        .await
        .assert_inertia()
        .equals("overname", Value::Null);
    as_user(app.post("/overname/bezwaar").from("/home"), cast.id, &cast.pen)
        .await
        .assert_invalid_messages(&[("takeover", "takeoverLate")]);
    assert!(open(cast.id).await?.is_some());

    Ok(())
}

/// Moves the request of `vereniging` back by `days`, as if it was filed that long ago.
async fn filed_ago(vereniging: VerenigingId, days: i64) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut request = TakeoverRequest::open(vereniging).await?.expect("an open request");
            let at = request
                .requested_at
                .checked_sub(SignedDuration::from_hours(days * 24))?;
            update!(request { requested_at: at }).await.map(drop)
        })
        .await
}

async fn takeover_prop(app: &Application, admin: &TestResponse) -> Value {
    app.get("/admin/verenigingen/1")
        .with_cookies_from(admin)
        .await
        .assert_inertia()
        .prop("takeover")
        .cloned()
        .unwrap_or(Value::Null)
}

// NOTE: decision on #557: only the stichting's bestuur decides, after the 14 days; approval sends
// the applicant the normal invitation as penningmeester and grants no role.
#[laravel::test]
async fn the_bestuur_approves_after_the_days_and_the_app_invites(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_takeover", 4, &SIGN_IN, async |app| {
        let one = VerenigingId::from(1);
        let _mail = mail::fake();
        filed(one).await?;
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;

        // The admin view shows the request without the applicant's name or address.
        let shown = takeover_prop(app, &support).await;
        let mut keys: Vec<&str> = shown
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "approved_at",
                "board_role",
                "extract_signed_at",
                "id",
                "invited_at",
                "objected_at",
                "objections_end",
                "refused_at",
                "requested_at",
                "vereniging_id"
            ]
        );

        app.post("/admin/verenigingen/1/takeover")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        app.post("/admin/verenigingen/1/takeover")
            .with_cookies_from(&bestuur)
            .await
            .assert_status(409);
        app.post("/admin/verenigingen/2/takeover")
            .with_cookies_from(&bestuur)
            .await
            .assert_status(409);
        assert!(audited(AdminAction::TakeoverApproved).await?.is_empty());

        filed_ago(one, 14).await?;
        app.post("/admin/verenigingen/1/takeover")
            .with_cookies_from(&bestuur)
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(audited(AdminAction::TakeoverApproved).await?.len(), 1);
        assert!(takeover_prop(app, &bestuur).await["approved_at"].is_string());

        // The admin connection itself writes nothing of the vereniging.
        let written = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("UPDATE takeover_requests SET invited_at = now()")
                .statement()
                .await
        })
        .await;
        assert!(written.is_err(), "the admin user holds no right on the request table");

        TakeoverRequest::invite_approved().await?;
        let (request, invitation) = one
            .scope(async || {
                let request = TakeoverRequest::query().first_or_fail().await?;
                let user = request.user_id.expect("the invited user");
                let invitation = Invitation::query()
                    .filter(Invitation::user_id.eq(user))
                    .order_by(Invitation::id.desc())
                    .first_or_fail()
                    .await?;
                Ok((request, invitation))
            })
            .await?;
        assert!(request.invited_at.is_some());
        assert!(request.applicant_name.is_none() && request.applicant_email.is_none());
        assert_eq!(invitation.kind, Some(RoleKind::Penningmeester));
        let invited_user = request.user_id.expect("a user");
        let roles = one
            .scope(async || Ok(User::find_or_fail(invited_user).await?.role().await?))
            .await?;
        assert!(roles.is_none(), "the invitation grants nothing until it is accepted");

        // A second run invites nobody twice.
        TakeoverRequest::invite_approved().await?;
        let invitations = one
            .scope(async || {
                Invitation::query()
                    .filter(Invitation::user_id.eq(invited_user))
                    .count()
                    .await
            })
            .await?;
        assert_eq!(invitations, 1);

        Ok(())
    })
    .await
}

// NOTE: decision on #557: the bestuur may refuse an open request at any time; it ends and the
// applicant's data goes.
#[laravel::test]
async fn the_bestuur_refuses_a_request(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_takeover_refused", 4, &SIGN_IN, async |app| {
        let one = VerenigingId::from(1);
        let _mail = mail::fake();
        filed(one).await?;
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.delete("/admin/verenigingen/1/takeover")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.delete("/admin/verenigingen/1/takeover")
            .with_cookies_from(&bestuur)
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        app.delete("/admin/verenigingen/1/takeover")
            .with_cookies_from(&bestuur)
            .await
            .assert_status(409);
        assert_eq!(audited(AdminAction::TakeoverRefused).await?.len(), 1);
        let request = one
            .scope(async || TakeoverRequest::query().first_or_fail().await)
            .await?;
        assert!(request.refused_at.is_some());
        assert!(request.applicant_name.is_none() && request.applicant_email.is_none());
        TakeoverRequest::invite_approved().await?;
        let refused = one
            .scope(async || TakeoverRequest::query().first_or_fail().await)
            .await?;
        assert!(refused.invited_at.is_none());

        Ok(())
    })
    .await
}

/// The app that also tells the OpenCash team of a new request.
fn notifying() -> Application {
    app::testing::configure()
        .with_envs([
            ("KVK_TRUSTED_LIST", test_anchor()),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
        ])
        .create()
}

// NOTE: decision on #557: the team checks the extract during the 14 days, so it hears of the
// request with the admin dashboard's metadata only.
#[laravel::test(app = notifying)]
async fn the_team_hears_of_a_request_without_the_applicant(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let mail = mail::fake();
    filed(cast.id).await?;
    let sent = mail.sent::<TeamTakeoverMail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to("team@example.test"));
    let html = sent[0].html().unwrap_or_default();
    assert!(!html.contains("Pen Voorbeeld") && !html.contains(APPLICANT), "{html}");

    Ok(())
}
