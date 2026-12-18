// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ending the sessions of a member the issuer no longer admits: the refresh token kept at the
//! sign-in, the scheduled check against the fake issuer, and what a check leaves alone.

use app::models::{AuditAction, AuditRecord, IssuerGrant, User, VerenigingId};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::issuer_sign_in::{ISSUER, Idp, connect, discovery, sign_in};
use crate::roles::as_user;
use crate::verenigingen::vereniging;

async fn grants(vereniging: VerenigingId) -> laravel::Result<Vec<IssuerGrant>> {
    vereniging.scope(async || IssuerGrant::query().get().await).await
}

/// Makes every grant of the vereniging due, as if its last check was `seconds` ago.
async fn age(vereniging: VerenigingId, seconds: i64) -> laravel::Result<()> {
    let at = laravel::now().minus(seconds.seconds()).timestamp();
    vereniging
        .scope(async || {
            update!(IssuerGrant::query() { checked_at: at, created_at: at })
                .await
                .map(drop)
        })
        .await
}

async fn audited(vereniging: VerenigingId) -> laravel::Result<bool> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::IssuerRevoked))
                .exists()
                .await
        })
        .await
}

/// Connects the fake issuer for a new vereniging and signs a member in through it.
async fn signed_in_member(app: &Application, idp: &Idp) -> laravel::Result<(VerenigingId, User, TestResponse)> {
    let (a, pen) = vereniging(app, "A").await?;
    connect(app, a, &pen).await;
    let session = sign_in(app, idp, "1234", "lid@example.test").await;
    session.assert_redirect_to("/home");

    Ok((a, pen, session))
}

// NOTE: RFC 6749 section 5.1: the refresh token is a credential, so it is kept only encrypted.
#[laravel::test]
async fn a_sign_in_keeps_its_refresh_token_encrypted(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, _, _) = signed_in_member(&app, &idp).await?;

    let kept = grants(a).await?;
    assert_eq!(kept.len(), 1);
    assert!(
        !kept[0]
            .refresh_token
            .windows(b"synthetic-refresh".len())
            .any(|part| part == b"synthetic-refresh")
    );

    Ok(())
}

// NOTE: RFC 6749 section 5.2 and Congressus kennisbank 2743284: `invalid_grant` once the member is no
// longer active ends every session of the member (ARCHITECTURE 4.4, "Uitloggen en intrekken").
#[laravel::test]
async fn a_member_the_issuer_no_longer_admits_loses_every_session(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen, session) = signed_in_member(&app, &idp).await?;
    let (b, other) = vereniging(&app, "B").await?;
    app.get("/home").with_cookies_from(&session).await.assert_ok();

    idp.answer_refresh(400, json!({ "error": "invalid_grant" }));
    age(a, 241).await?;
    IssuerGrant::check_due().await?;

    http.assert_sent(|request| {
        request.url() == format!("{ISSUER}/oauth/token")
            && request.data()["grant_type"] == "refresh_token"
            && request.data()["refresh_token"] == "synthetic-refresh"
    });
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");
    assert!(grants(a).await?.is_empty());
    assert!(audited(a).await?);
    // Nobody else's session ends: not the penningmeester's, not another vereniging's.
    as_user(app.get("/home"), a, &pen).await.assert_ok();
    as_user(app.get("/home"), b, &other).await.assert_ok();
    assert!(!audited(b).await?);

    Ok(())
}

#[laravel::test]
async fn an_admitted_member_keeps_the_session_and_is_asked_about_again_later(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, _, session) = signed_in_member(&app, &idp).await?;

    // Not due yet: the issuer is not asked.
    IssuerGrant::check_due().await?;
    http.assert_not_sent(|request| request.data()["grant_type"] == "refresh_token");

    age(a, 241).await?;
    IssuerGrant::check_due().await?;
    http.assert_sent(|request| request.data()["grant_type"] == "refresh_token");
    let kept = grants(a).await?;
    assert_eq!(kept.len(), 1);
    assert!(laravel::now().timestamp().duration_since(kept[0].checked_at).as_secs() < 60);
    app.get("/home").with_cookies_from(&session).await.assert_ok();
    assert!(!audited(a).await?);

    Ok(())
}

// NOTE: an issuer that does not answer, or answers anything but `invalid_grant`, says nothing about
// the member, so the grant is asked about again at the next run.
#[laravel::test]
async fn an_issuer_that_does_not_answer_ends_no_session(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, _, session) = signed_in_member(&app, &idp).await?;

    for (status, body) in [
        (503, json!({})),
        (400, json!({ "error": "invalid_request" })),
        (500, json!({ "error": "invalid_grant" })),
    ] {
        idp.answer_refresh(status, body);
        age(a, 241).await?;
        let aged = grants(a).await?[0].checked_at;
        IssuerGrant::check_due().await?;
        let kept = grants(a).await?;
        assert_eq!(kept.len(), 1, "{status}");
        // The check leaves the time of the last answer as it was, however long the run took.
        assert_eq!(kept[0].checked_at, aged, "{status}");
    }
    app.get("/home").with_cookies_from(&session).await.assert_ok();
    assert!(!audited(a).await?);

    Ok(())
}

// NOTE: ASVS 5.0 7.3.2: a sign-in ends after 8 hours, so its grant goes then without asking the issuer.
#[laravel::test]
async fn a_grant_past_the_absolute_session_time_goes_without_asking(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, _, _) = signed_in_member(&app, &idp).await?;

    age(a, 8 * 3600).await?;
    IssuerGrant::check_due().await?;

    assert!(grants(a).await?.is_empty());
    http.assert_not_sent(|request| request.data()["grant_type"] == "refresh_token");
    assert!(!audited(a).await?);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_sees_a_grant(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, _, _) = signed_in_member(&app, &idp).await?;
    let (b, _) = vereniging(&app, "B").await?;

    assert_eq!(grants(a).await?.len(), 1);
    // NOTE: row-level security as the second lock: B's scope sees none of A's grants, even unfiltered.
    assert!(grants(b).await?.is_empty());

    Ok(())
}

// NOTE: ASVS 5.0 7.4.1: a user who ended every own session leaves no grant to ask about.
#[laravel::test]
async fn a_grant_of_a_user_who_ended_their_sessions_goes_without_asking(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, _, session) = signed_in_member(&app, &idp).await?;
    age(a, 241).await?;

    app.delete("/sessions").with_cookies_from(&session).await;
    IssuerGrant::check_due().await?;

    assert!(grants(a).await?.is_empty());
    http.assert_not_sent(|request| request.data()["grant_type"] == "refresh_token");

    Ok(())
}
