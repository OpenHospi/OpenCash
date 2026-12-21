// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ending the sessions of a member the issuer no longer admits: the refresh token kept at the
//! sign-in, the scheduled check against the fake issuer, and what a check leaves alone.

use std::net::Ipv4Addr;

use app::models::{AuditAction, AuditRecord, IssuerGrant, User, VerenigingId};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::issuer_sign_in::{
    CLIENT_ID, ISSUER, Idp, SECRET, accept_through_issuer, authorization, callback, claims, connect, discovery, info,
    invite, join, sign_in,
};
use crate::mcp_server::{CLIENT as MCP_CLIENT, connect as connect_mcp, rpc, scopes, tools};
use crate::passkey_resets::with_passkey;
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
    let session = join(app, idp, a, "1234", "lid@example.test").await;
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

/// Connects the fake issuer as a generic one, with `scopes` as the discovery's `scopes_supported`.
async fn connect_generic(app: &Application, vereniging: VerenigingId, pen: &User) {
    as_user(
        app.put("/settings/sign-in/issuer").form([
            ("provider", "generic"),
            ("address", "leden.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        vereniging,
        pen,
    )
    .await
    .assert_redirect_to("/settings/sign-in");
}

// NOTE: OIDC Core 1.0 section 11 and OIDC Discovery 1.0 section 3: a generic issuer that lists
// `offline_access` is asked it; one that does not (Google) and Congressus are not.
#[laravel::test]
async fn a_generic_issuer_is_asked_offline_access_when_it_lists_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (_, link) = invite(&app, a, "lid@example.test").await?;
    // NOTE: only a Congressus website lists `bank` (Congressus kennisbank 2637210).
    let mut listed = discovery();
    listed["scopes_supported"] = json!(["openid", "profile", "email", "offline_access"]);
    let mut unlisted = discovery();
    unlisted["scopes_supported"] = json!(["openid", "profile", "email"]);
    let mut congressus = discovery();
    congressus["scopes_supported"] = json!(["openid", "profile", "email", "bank", "offline_access"]);
    for (document, kind, scope) in [
        (&listed, "generic", "openid email profile offline_access"),
        (&unlisted, "generic", "openid email profile"),
        (&congressus, "congressus", "openid email profile"),
    ] {
        let idp = Idp::new();
        let _http = idp.fake(document.clone());
        if kind == "generic" {
            connect_generic(&app, a, &pen).await;
        } else {
            connect(&app, a, &pen).await;
        }
        assert_eq!(
            authorization(&accept_through_issuer(&app, &link).await)["scope"],
            scope,
            "{kind}"
        );
    }

    Ok(())
}

/// The issuer settings' `refreshTokens`, as the penningmeester sees it.
async fn refresh_tokens(app: &Application, vereniging: VerenigingId, pen: &User) -> serde_json::Value {
    let page = as_user(app.get("/settings/sign-in"), vereniging, pen).await;
    page.assert_inertia().page().props["issuer"]["refreshTokens"].clone()
}

// NOTE: owner, 2026-12-18 (#477): without a refresh token OpenCash cannot see a revocation, so the
// issuer settings say so; the next sign-in that gives one clears the warning.
#[laravel::test]
async fn the_settings_show_whether_the_last_sign_in_gave_a_refresh_token(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    assert_eq!(refresh_tokens(&app, a, &pen).await, json!(null));

    let (_, link) = invite(&app, a, "lid@example.test").await?;
    let start = accept_through_issuer(&app, &link).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("1234", &request["nonce"])),
        info("1234", "lid@example.test"),
    );
    idp.withhold_refresh_token();
    crate::issuer_sign_in::callback(&app, &start, &format!("code=c1&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    assert_eq!(refresh_tokens(&app, a, &pen).await, json!(false));
    assert!(grants(a).await?.is_empty());

    sign_in(&app, &idp, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    assert_eq!(refresh_tokens(&app, a, &pen).await, json!(true));

    Ok(())
}

/// Connects an MCP client for the vereniging's member and returns the member with the access and
/// refresh tokens.
async fn connected_member(vereniging: VerenigingId, pen: &User) -> laravel::Result<(User, String, String)> {
    let member = vereniging
        .scope(async || User::query().filter(User::id.ne(pen.id)).first().await)
        .await?
        .expect("the member");
    let (access, refresh) = connect_mcp(vereniging, &member, scopes("declaraties")).await?;

    Ok((member, access, refresh))
}

async fn refresh_mcp(app: &Application, refresh_token: &str) -> TestResponse {
    app.post("/oauth/token")
        .with_ip(Ipv4Addr::new(10, 200, 0, 1))
        .form([
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", MCP_CLIENT),
        ])
        .await
}

// NOTE: ASVS 5.0 7.4.2: an MCP grant keeps the issuer asked past the 8-hour session, so a member the
// issuer disables later loses the client's access too.
#[laravel::test]
async fn an_issuer_refusal_after_the_session_time_ends_the_mcp_grant(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, access, refresh) = connected_member(a, &pen).await?;
    assert!(!tools(&app, &access).await.is_empty());

    age(a, 9 * 3600).await?;
    idp.answer_refresh(400, json!({ "error": "invalid_grant" }));
    IssuerGrant::check_due().await?;

    let refused = refresh_mcp(&app, &refresh).await;
    refused.assert_status(400);
    assert_eq!(refused.json()["error"], "invalid_grant");
    rpc(&app, &access, "tools/list", json!({})).await.assert_status(401);
    assert!(grants(a).await?.is_empty());
    assert!(audited(a).await?);

    Ok(())
}

// NOTE: RFC 6749 section 6: a refresh token the issuer rotated replaces the kept one.
#[laravel::test]
async fn an_admitting_issuer_keeps_the_mcp_grant_past_the_session_time(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, access, refresh) = connected_member(a, &pen).await?;

    age(a, 9 * 3600).await?;
    idp.answer_refresh(
        200,
        json!({ "access_token": "synthetic-access-3", "token_type": "bearer", "refresh_token": "synthetic-refresh-2" }),
    );
    IssuerGrant::check_due().await?;
    let kept = grants(a).await?;
    assert_eq!(kept.len(), 1);
    assert!(laravel::now().timestamp().duration_since(kept[0].checked_at).as_secs() < 60);

    age(a, 9 * 3600).await?;
    IssuerGrant::check_due().await?;
    http.assert_sent(|request| request.data()["refresh_token"] == "synthetic-refresh-2");
    assert_eq!(grants(a).await?.len(), 1);
    assert!(!tools(&app, &access).await.is_empty());
    refresh_mcp(&app, &refresh).await.assert_ok();
    assert!(!audited(a).await?);

    Ok(())
}

// NOTE: ASVS 5.0 7.4.2: past the session time an issuer that cannot vouch for the member ends the
// MCP grant, and so does removing the issuer.
#[laravel::test]
async fn an_mcp_grant_the_issuer_cannot_vouch_for_ends(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, access, _) = connected_member(a, &pen).await?;

    // Within the session time an issuer that does not answer ends nothing.
    age(a, 241).await?;
    idp.answer_refresh(503, json!({}));
    IssuerGrant::check_due().await?;
    assert!(!tools(&app, &access).await.is_empty());

    age(a, 9 * 3600).await?;
    IssuerGrant::check_due().await?;
    rpc(&app, &access, "tools/list", json!({})).await.assert_status(401);
    assert!(grants(a).await?.is_empty());

    let (b, other, _) = signed_in_member(&app, &idp).await?;
    let (_, access, _) = connected_member(b, &other).await?;
    as_user(app.delete("/settings/sign-in/issuer"), b, &other)
        .await
        .assert_redirect_to("/settings/sign-in");
    age(b, 241).await?;
    IssuerGrant::check_due().await?;
    rpc(&app, &access, "tools/list", json!({})).await.assert_status(401);

    Ok(())
}

// NOTE: without an MCP grant, or for an older sign-in of the same member, the grant goes at the
// session time as before.
#[laravel::test]
async fn only_the_newest_grant_stays_for_an_mcp_grant(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, access, _) = connected_member(a, &pen).await?;
    age(a, 9 * 3600).await?;
    sign_in(&app, &idp, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    assert_eq!(grants(a).await?.len(), 2);

    IssuerGrant::check_due().await?;

    assert_eq!(grants(a).await?.len(), 1);
    assert!(!tools(&app, &access).await.is_empty());

    Ok(())
}

/// Connects the fake issuer as a generic one that does not list `offline_access`, and signs a member
/// in through it, the issuer giving no refresh token; returns the member's session too.
async fn member_without_refresh_token(
    app: &Application,
    idp: &Idp,
) -> laravel::Result<(VerenigingId, User, TestResponse)> {
    let (a, pen) = vereniging(app, "A").await?;
    connect_generic(app, a, &pen).await;
    let (_, link) = invite(app, a, "lid@example.test").await?;
    let start = accept_through_issuer(app, &link).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("1234", &request["nonce"])),
        info("1234", "lid@example.test"),
    );
    idp.withhold_refresh_token();
    let session = callback(app, &start, &format!("code=c1&state={}", request["state"])).await;
    session.assert_redirect_to("/home");
    assert!(grants(a).await?.is_empty());

    Ok((a, pen, session))
}

// NOTE: ASVS 5.0 7.4.2 (ARCHITECTURE 4.15, #1348): without a refresh token OpenCash never learns that
// the issuer disabled the member, so the client's grant ends with the 8-hour sign-in it came from.
#[laravel::test]
async fn an_mcp_grant_without_a_refresh_token_ends_with_the_sign_in(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let mut plain = discovery();
    plain["scopes_supported"] = json!(["openid", "profile", "email"]);
    let _http = idp.fake(plain);
    let (a, pen, _) = member_without_refresh_token(&app, &idp).await?;
    let (_, _, refresh) = connected_member(a, &pen).await?;

    app.travel((7 * 3600).seconds());
    let rotated = refresh_mcp(&app, &refresh).await;
    rotated.assert_ok();
    let access = rotated.json()["access_token"]
        .as_str()
        .expect("an access token")
        .to_owned();
    let refresh = rotated.json()["refresh_token"]
        .as_str()
        .expect("a refresh token")
        .to_owned();
    assert!(!tools(&app, &access).await.is_empty());

    app.travel((2 * 3600).seconds());
    let refused = refresh_mcp(&app, &refresh).await;
    refused.assert_status(400);
    assert_eq!(refused.json()["error"], "invalid_grant");
    rpc(&app, &access, "tools/list", json!({})).await.assert_status(401);
    let ended = a
        .scope(async || app::models::McpGrant::query().first().await)
        .await?
        .expect("the grant");
    assert!(ended.revoked_at.is_some());

    Ok(())
}

/// Signs the member of `session` in again at the issuer from the page `back` names, the issuer giving
/// a refresh token, and checks that the answer goes back `to`.
async fn signed_in_again(app: &Application, idp: &Idp, session: &TestResponse, back: &str, to: &str) {
    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(session)
        .json(json!({ "back": back }))
        .await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("1234", &request["nonce"])),
        info("1234", "lid@example.test"),
    );
    callback(app, &start, &format!("code=c9&state={}", request["state"]))
        .await
        .assert_redirect_to(to);
}

// NOTE: ASVS 5.0 7.4.2 (ARCHITECTURE 4.15, #1357): the fresh sign-in an MCP consent asks keeps the
// issuer's refresh token, so the issuer vouches for the member past the session; another
// re-authentication keeps none.
#[laravel::test]
async fn the_sign_in_again_for_an_mcp_consent_keeps_the_refresh_token(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let mut plain = discovery();
    plain["scopes_supported"] = json!(["openid", "profile", "email"]);
    let _http = idp.fake(plain);
    let (a, _, session) = member_without_refresh_token(&app, &idp).await?;

    signed_in_again(&app, &idp, &session, "profiel", "/account/profiel").await;
    assert!(grants(a).await?.is_empty());

    signed_in_again(&app, &idp, &session, "toestemming", "/home").await;
    assert_eq!(grants(a).await?.len(), 1);

    Ok(())
}

// NOTE: a member with a passkey signs in without the issuer, so the issuer does not bound the grant.
#[laravel::test]
async fn an_mcp_grant_of_a_member_with_a_passkey_outlasts_the_sign_in(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let mut plain = discovery();
    plain["scopes_supported"] = json!(["openid", "profile", "email"]);
    let _http = idp.fake(plain);
    let (a, pen, _) = member_without_refresh_token(&app, &idp).await?;
    let (member, _, refresh) = connected_member(a, &pen).await?;
    with_passkey(a, &member).await?;

    app.travel((9 * 3600).seconds());
    let rotated = refresh_mcp(&app, &refresh).await;
    rotated.assert_ok();
    let access = rotated.json()["access_token"]
        .as_str()
        .expect("an access token")
        .to_owned();
    assert!(!tools(&app, &access).await.is_empty());

    Ok(())
}

// NOTE: ASVS 5.0 7.4.2 (ARCHITECTURE 4.15): past the session time a grant of a member without a
// passkey rotates only while the issuer confirmed the member within one session time.
#[laravel::test]
async fn an_mcp_grant_past_the_session_time_rotates_once_the_issuer_admits(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, _, refresh) = connected_member(a, &pen).await?;

    app.travel((9 * 3600).seconds());
    IssuerGrant::check_due().await?;

    refresh_mcp(&app, &refresh).await.assert_ok();
    assert!(!audited(a).await?);

    Ok(())
}

#[laravel::test]
async fn an_mcp_grant_past_the_session_time_without_a_recent_issuer_answer_ends(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, _) = signed_in_member(&app, &idp).await?;
    let (_, _, refresh) = connected_member(a, &pen).await?;

    // The issuer grant is still there, its last answer 9 hours old: the check has not run yet.
    app.travel((9 * 3600).seconds());
    assert_eq!(grants(a).await?.len(), 1);
    let refused = refresh_mcp(&app, &refresh).await;
    refused.assert_status(400);
    assert_eq!(refused.json()["error"], "invalid_grant");
    let ended = a
        .scope(async || app::models::McpGrant::query().first().await)
        .await?
        .expect("the grant");
    assert!(ended.revoked_at.is_some());

    Ok(())
}

// NOTE: reliability.md, "Fail loud, never guess": one grant that cannot be checked stops no other
// check; the run still reports the error.
#[laravel::test]
async fn a_grant_that_cannot_be_checked_stops_no_other(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, _, _) = signed_in_member(&app, &idp).await?;
    join(&app, &idp, a, "5678", "twee@example.test")
        .await
        .assert_redirect_to("/home");
    let mut kept = grants(a).await?;
    kept.sort_by_key(|grant| grant.id);
    let (broken, sound) = (kept[0].id, kept[1].id);
    a.scope(async || {
        update!(IssuerGrant::query().filter(IssuerGrant::id.eq(broken)) {
            refresh_token: b"not a ciphertext of this key".to_vec(),
        })
        .await
        .map(drop)
    })
    .await?;
    age(a, 241).await?;

    assert!(IssuerGrant::check_due().await.is_err());

    let after = grants(a).await?;
    let checked = |id: i64| {
        after
            .iter()
            .find(|grant| grant.id == id)
            .is_some_and(|grant| laravel::now().timestamp().duration_since(grant.checked_at).as_secs() < 60)
    };
    assert!(checked(sound));
    assert!(!checked(broken));

    Ok(())
}
