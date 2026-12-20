// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP-koppeling switch of a vereniging and the lists of connected clients
//! (docs/ARCHITECTURE.md 4.15): who switches, what off ends, who sees and ends a connection, and
//! what else ends one.

use app::mail::{McpSwitchNotice, McpSwitchedMail};
use app::mcp::Scopes;
use app::mcp::client::McpClient;
use app::models::{
    AuditAction, AuditRecord, McpGrant, McpGrantId, McpToken, OAuthError, Redemption, Refresh, User, Vereniging,
    VerenigingId, VerenigingStatus,
};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::passkey_resets::{with_passkey, with_passkeys};
use crate::roles::{Cast, as_user};
use crate::sign_in::{UP, UV};

const SWITCH: &str = "/integrations/mcp";
const PAGE: &str = "/settings/koppelingen/mcp";
const MINE: &str = "/account/apps";
const REDIRECT: &str = "https://client.example.test/callback";
const VERIFIER: &str = "synthetic-verifier-0123456789-abcdefghijklmnopqrstuvwxyz";

/// A connection made through the token endpoint's own model calls: the grant and its refresh token.
struct Connected {
    grant: McpGrantId,
    client: String,
    refresh_token: String,
}

/// Connects a synthetic client named `name` for `user`, as the consent page and the token endpoint
/// do.
async fn connect(id: VerenigingId, user: &User, name: &str) -> laravel::Result<Connected> {
    let client = McpClient {
        id: format!("https://{name}.example.test/metadata.json"),
        name: format!("Client {name}"),
        redirect_uris: vec![REDIRECT.to_owned()],
    };
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, VERIFIER.as_bytes()));
    let code = id
        .scope(async || McpGrant::start(user, &client, REDIRECT, &challenge, Scopes::DEFAULT, "test").await)
        .await?;
    let issued = McpGrant::redeem(
        Redemption {
            code: &code,
            client_id: &client.id,
            code_verifier: VERIFIER,
            redirect_uri: Some(REDIRECT),
            resource: None,
        },
        "test",
    )
    .await?
    .expect("tokens");
    let grant = id
        .scope(async || {
            Ok(McpGrant::query()
                .order_by(McpGrant::id.desc())
                .first_or_fail()
                .await?
                .id)
        })
        .await?;

    Ok(Connected {
        grant,
        client: client.id,
        refresh_token: issued.refresh_token,
    })
}

async fn refresh(connected: &Connected) -> laravel::Result<Result<(), OAuthError>> {
    Ok(McpGrant::rotate(
        Refresh {
            refresh_token: &connected.refresh_token,
            client_id: &connected.client,
            scope: None,
            resource: None,
        },
        "test",
    )
    .await?
    .map(drop))
}

async fn switch(app: &Application, cast: &Cast, user: &User, on: bool) -> TestResponse {
    let request = if on { app.post(SWITCH) } else { app.delete(SWITCH) };
    as_user(request, cast.id, user).await
}

async fn enabled(id: VerenigingId) -> laravel::Result<bool> {
    id.scope(async || Ok(Vereniging::find_or_fail(id).await?.mcp_enabled))
        .await
}

/// Tells for each grant whether it ended, with every token issued under it.
async fn ended(id: VerenigingId, grants: &[McpGrantId]) -> laravel::Result<Vec<bool>> {
    id.scope(async || {
        let mut ended = Vec::with_capacity(grants.len());
        for grant in grants {
            let row = McpGrant::find(*grant).await?.expect("the grant");
            let open = McpToken::query()
                .filter(McpToken::grant_id.eq(*grant) & McpToken::revoked_at.is_null())
                .count()
                .await?;
            ended.push(row.revoked_at.is_some() && open == 0);
        }
        Ok(ended)
    })
    .await
}

async fn actions(id: VerenigingId) -> laravel::Result<Vec<(Option<app::models::UserId>, AuditAction)>> {
    id.scope(async || {
        Ok(AuditRecord::query()
            .order_by(AuditRecord::id)
            .get()
            .await?
            .into_iter()
            .map(|record| (record.actor_id, record.action))
            .collect())
    })
    .await
}

fn connections(response: &TestResponse, prop: &str) -> Vec<Value> {
    response
        .assert_inertia()
        .prop(prop)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

// NOTE: owner decision 3 on #1135: only the penningmeester switches the MCP-koppeling.
#[laravel::test]
async fn only_the_penningmeester_switches_the_mcp_koppeling(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    let queue = queue::fake();

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        switch(&app, &cast, user, true).await.assert_forbidden();
    }
    assert!(!enabled(cast.id).await?);
    assert!(queue.pushed::<McpSwitchNotice>().is_empty());

    switch(&app, &cast, &cast.pen, true).await.assert_redirect_to(PAGE);
    assert!(enabled(cast.id).await?);
    assert!(!enabled(other.id).await?);
    switch(&app, &cast, &cast.pen, true).await.assert_redirect_to(PAGE);
    let pushed = queue.pushed::<McpSwitchNotice>();
    assert_eq!(pushed.len(), 1, "a switch to where it stands sends nothing");
    assert!(pushed[0].job().on);
    assert!(
        actions(cast.id)
            .await?
            .contains(&(Some(cast.pen.id), AuditAction::McpSwitchedOn))
    );

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        switch(&app, &cast, user, false).await.assert_forbidden();
    }
    assert!(enabled(cast.id).await?);

    Ok(())
}

#[laravel::test]
async fn off_ends_every_grant_and_token_of_the_vereniging_alone(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    let queue = queue::fake();
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    switch(&app, &other, &other.pen, true).await.assert_redirect();
    let pen = connect(cast.id, &cast.pen, "pen").await?;
    let lid = connect(cast.id, &cast.lid, "lid").await?;
    let elsewhere = connect(other.id, &other.pen, "elders").await?;

    switch(&app, &cast, &cast.pen, false).await.assert_redirect_to(PAGE);

    assert!(!enabled(cast.id).await?);
    assert_eq!(ended(cast.id, &[pen.grant, lid.grant]).await?, [true, true]);
    assert_eq!(refresh(&pen).await?, Err(OAuthError::InvalidGrant));
    assert_eq!(ended(other.id, &[elsewhere.grant]).await?, [false]);
    assert_eq!(refresh(&elsewhere).await?, Ok(()));
    assert!(
        actions(cast.id)
            .await?
            .contains(&(Some(cast.pen.id), AuditAction::McpSwitchedOff))
    );
    let notices = queue.pushed::<McpSwitchNotice>();
    assert!(
        notices
            .iter()
            .any(|notice| notice.job().vereniging == cast.id && !notice.job().on)
    );

    Ok(())
}

// NOTE: owner decisions 3 and 8 on #1135: the bestuur hears of each change of the switch, not of a
// new connection.
#[laravel::test]
async fn the_bestuur_hears_of_the_switch_and_not_of_a_connection(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let queue = queue::fake();
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    let on = queue.pushed::<McpSwitchNotice>();
    assert_eq!(on.len(), 1);

    connect(cast.id, &cast.lid, "lid").await?;
    assert_eq!(queue.pushed::<McpSwitchNotice>().len(), 1);

    let mail = mail::fake();
    app.job(McpSwitchNotice { ..*on[0].job() }).await.assert_succeeded();
    mail.assert_sent_times::<McpSwitchedMail>(2);

    Ok(())
}

#[laravel::test]
async fn the_notice_says_who_switched_it_which_way_and_links_to_the_page(_app: Application) {
    for (locale, on, subject, line) in [
        (
            app::models::Locale::Nl,
            true,
            "De MCP-koppeling van Studievereniging Voorbeeld staat aan",
            "Sam heeft de MCP-koppeling van Studievereniging Voorbeeld aangezet.",
        ),
        (
            app::models::Locale::En,
            false,
            "The MCP connection of Studievereniging Voorbeeld is off",
            "Sam switched the MCP connection of Studievereniging Voorbeeld off.",
        ),
    ] {
        let email =
            mail::render(McpSwitchedMail::new(locale, "Studievereniging Voorbeeld", "Sam", on).unwrap()).unwrap();
        assert_eq!(email.subject(), subject);
        let html = email.html().unwrap_or_default();
        assert!(html.contains(line), "{html}");
        assert!(html.contains("/settings/koppelingen/mcp\""), "{html}");
    }
}

#[laravel::test]
async fn each_user_sees_the_own_connections_and_the_penningmeester_every_one(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    connect(cast.id, &cast.pen, "pen").await?;
    connect(cast.id, &cast.lid, "lid").await?;

    let mine = as_user(app.get(MINE), cast.id, &cast.lid).await;
    mine.assert_ok().assert_inertia().component("Account/Apps");
    let own = connections(&mine, "connections");
    assert_eq!(own.len(), 1);
    assert_eq!(own[0]["client"], "Client lid");
    assert_eq!(own[0]["host"], "lid.example.test");
    assert_eq!(own[0]["scopes"], json!(["declaraties", "boekhouding:lezen"]));
    assert_eq!(own[0]["user"], Value::Null);
    assert!(own[0]["connectedAt"].is_string() && own[0]["lastUsedAt"].is_string());
    let none = as_user(app.get(MINE), cast.id, &cast.bestuurslid).await;
    assert!(connections(&none, "connections").is_empty());

    let page = as_user(app.get(PAGE), cast.id, &cast.pen).await;
    page.assert_ok().assert_inertia().component("Settings/Koppelingen/Mcp");
    let every = connections(&page, "details.connections");
    let users: Vec<_> = every.iter().map(|connection| connection["user"].clone()).collect();
    assert_eq!(users, [json!("lid"), json!("Pen")]);
    assert_eq!(page.assert_inertia().prop("details.canRevoke"), Some(&json!(true)));
    // NOTE: #1223: the aspirant-penningmeester reads what the penningmeester reads, and ends nothing.
    let aspirant = as_user(app.get(PAGE), cast.id, &cast.aspirant).await;
    assert_eq!(connections(&aspirant, "details.connections").len(), 2);
    assert_eq!(aspirant.assert_inertia().prop("details.canRevoke"), Some(&json!(false)));
    assert_eq!(aspirant.assert_inertia().prop("canEdit"), Some(&json!(false)));
    for viewer in [&cast.bestuurslid] {
        let shown = as_user(app.get(PAGE), cast.id, viewer).await;
        assert_eq!(shown.assert_inertia().prop("details"), Some(&Value::Null));
        assert_eq!(shown.assert_inertia().prop("canEdit"), Some(&json!(false)));
    }

    Ok(())
}

#[laravel::test]
async fn a_user_ends_the_own_connection_and_the_penningmeester_any(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    let pen = connect(cast.id, &cast.pen, "pen").await?;
    let lid = connect(cast.id, &cast.lid, "lid").await?;
    let bestuurslid = connect(cast.id, &cast.bestuurslid, "bestuur").await?;
    let end = |grant: McpGrantId| format!("/mcp-grants/{grant}");

    for user in [&cast.lid, &cast.bestuurslid, &cast.aspirant, &cast.kascommissie] {
        as_user(app.delete(end(pen.grant)), cast.id, user)
            .await
            .assert_forbidden();
    }
    as_user(app.delete(end(pen.grant)), other.id, &other.pen)
        .await
        .assert_not_found();
    assert_eq!(ended(cast.id, &[pen.grant]).await?, [false]);

    as_user(app.delete(end(lid.grant)), cast.id, &cast.lid)
        .await
        .assert_redirect();
    as_user(app.delete(end(bestuurslid.grant)), cast.id, &cast.pen)
        .await
        .assert_redirect();

    assert_eq!(
        ended(cast.id, &[pen.grant, lid.grant, bestuurslid.grant]).await?,
        [false, true, true]
    );
    assert_eq!(refresh(&lid).await?, Err(OAuthError::InvalidGrant));
    as_user(app.delete(end(lid.grant)), cast.id, &cast.lid)
        .await
        .assert_not_found();
    let revoked = actions(cast.id).await?;
    assert!(revoked.contains(&(Some(cast.lid.id), AuditAction::McpGrantRevoked)));
    assert!(revoked.contains(&(Some(cast.pen.id), AuditAction::McpGrantRevoked)));
    let mine = as_user(app.get(MINE), cast.id, &cast.lid).await;
    assert!(connections(&mine, "connections").is_empty());

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.15 and #414: what ends a user's sessions ends the user's grants in the
// same transaction.
#[laravel::test]
async fn a_role_change_a_revoked_role_a_passkey_reset_and_signing_out_everywhere_end_the_grants(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    with_passkeys(cast.id, &[&cast.aspirant]).await?;
    let pen = connect(cast.id, &cast.pen, "pen").await?;
    let bestuurslid = connect(cast.id, &cast.bestuurslid, "bestuur").await?;
    let kascommissie = connect(cast.id, &cast.kascommissie, "kas").await?;
    let aspirant = connect(cast.id, &cast.aspirant, "aspirant").await?;
    let lid = connect(cast.id, &cast.lid, "lid").await?;
    let role_of = |user: &User| format!("/settings/users/{}/role", user.id);

    as_user(
        app.put(role_of(&cast.bestuurslid))
            .form([("kind", "kascommissie"), ("appointed_on", "2026-10-01")]),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect();
    assert_eq!(ended(cast.id, &[bestuurslid.grant, pen.grant]).await?, [true, false]);

    as_user(app.delete(role_of(&cast.kascommissie)), cast.id, &cast.pen)
        .await
        .assert_redirect();
    assert_eq!(ended(cast.id, &[kascommissie.grant, pen.grant]).await?, [true, false]);

    as_user(
        app.post(format!("/settings/users/{}/passkey-reset", cast.aspirant.id)),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_redirect();
    assert_eq!(ended(cast.id, &[aspirant.grant, pen.grant]).await?, [true, false]);

    as_user(app.delete("/sessions"), cast.id, &cast.lid)
        .await
        .assert_redirect();
    assert_eq!(ended(cast.id, &[lid.grant, pen.grant]).await?, [true, false]);
    assert_eq!(refresh(&lid).await?, Err(OAuthError::InvalidGrant));

    // NOTE: #1223: "Andere sessies beëindigen" is the button for when something is wrong; ASVS 5.0
    // 7.5.2: it asks a fresh sign-in first.
    let mut passkey = with_passkey(cast.id, &cast.pen).await?;
    let page = as_user(app.get("/account/sessies"), cast.id, &cast.pen).await;
    let confirm = page.assert_inertia().prop("confirm").cloned().expect("confirm");
    passkey.counter += 1;
    app.delete("/sessions/others")
        .acting_as(&cast.pen)
        .with_cookies_from(&page)
        .json(json!({ "confirmation": passkey.get(&confirm, UP | UV) }))
        .await
        .assert_redirect();
    assert_eq!(ended(cast.id, &[pen.grant]).await?, [true]);

    Ok(())
}

async fn suspend(id: VerenigingId) -> laravel::Result<()> {
    id.scope(async || {
        let mut row = Vereniging::find_or_fail(id).await?;
        update!(row {
            status: VerenigingStatus::Suspended
        })
        .await
        .map(drop)
    })
    .await
}

// NOTE: #1223: reducing access is never refused, also in a vereniging that reads only; switching on
// stays refused there.
#[laravel::test]
async fn a_read_only_vereniging_still_ends_connections_and_switches_off(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    switch(&app, &cast, &cast.pen, true).await.assert_redirect();
    let lid = connect(cast.id, &cast.lid, "lid").await?;
    let bestuurslid = connect(cast.id, &cast.bestuurslid, "bestuur").await?;
    suspend(cast.id).await?;

    as_user(app.delete(format!("/mcp-grants/{}", lid.grant)), cast.id, &cast.lid)
        .await
        .assert_redirect();
    assert_eq!(ended(cast.id, &[lid.grant, bestuurslid.grant]).await?, [true, false]);
    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        switch(&app, &cast, user, false).await.assert_forbidden();
    }
    switch(&app, &cast, &cast.pen, false).await.assert_redirect_to(PAGE);
    assert!(!enabled(cast.id).await?);
    assert_eq!(ended(cast.id, &[bestuurslid.grant]).await?, [true]);

    switch(&app, &cast, &cast.pen, true).await.assert_forbidden();
    assert!(!enabled(cast.id).await?);

    Ok(())
}
