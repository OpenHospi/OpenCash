// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP server at `/mcp` (docs/ARCHITECTURE.md 4.15): the resource metadata, the bearer guard,
//! the request metadata headers, the methods and the tools, per role and per vereniging.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use app::mcp::Scopes;
use app::mcp::client::McpClient;
use app::models::{McpGrant, Redemption, User, VerenigingId};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::ToSpan;
use sentry::SentryFutureExt;
use serde_json::{Value, json};

use crate::declaraties::submit;
use crate::roles::Cast;

/// The one MCP revision the server serves.
const VERSION: &str = "2026-07-28";
/// What every MCP client accepts (MCP 2026-07-28 `basic/transports/streamable-http.mdx`, "Sending Messages").
const ACCEPT: &str = "application/json, text/event-stream";
pub(crate) const CLIENT: &str = "https://client.example.test/oauth/metadata.json";
pub(crate) const REDIRECT: &str = "https://client.example.test/callback";
pub(crate) const VERIFIER: &str = "synthetic-verifier-0123456789-abcdefghijklmnopqrstuvwxyz";

/// Returns an address of its own for each call, since the allowance per address is shared by the
/// tests running at once.
fn address() -> Ipv4Addr {
    static NEXT: AtomicU32 = AtomicU32::new(0x0a40_0001);
    Ipv4Addr::from(NEXT.fetch_add(1, Ordering::Relaxed))
}

async fn switch(id: VerenigingId, on: bool) -> laravel::Result<()> {
    id.scope(async || {
        db::query!("UPDATE verenigingen SET mcp_enabled = {on} WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await
}

/// Connects the synthetic client for `user` with `scopes`, as the consent page and the token
/// endpoint do, and returns the access token and the refresh token.
pub(crate) async fn connect(id: VerenigingId, user: &User, scopes: Scopes) -> laravel::Result<(String, String)> {
    switch(id, true).await?;
    let client = McpClient {
        id: CLIENT.to_owned(),
        name: "Synthetische client".to_owned(),
        redirect_uris: vec![REDIRECT.to_owned()],
    };
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, VERIFIER.as_bytes()));
    let code = id
        .scope(async || McpGrant::start(user, &client, REDIRECT, &challenge, scopes, "test").await)
        .await?;
    let redemption = Redemption {
        code: &code,
        client_id: CLIENT,
        code_verifier: VERIFIER,
        redirect_uri: Some(REDIRECT),
        resource: None,
    };
    let issued = McpGrant::redeem(redemption, "test").await?.expect("the code redeems");

    Ok((issued.access_token, issued.refresh_token))
}

pub(crate) fn scopes(text: &str) -> Scopes {
    Scopes::parse(text).expect("known scopes")
}

/// A request to `/mcp` with the token and every metadata header a client sends.
pub(crate) fn rpc(app: &Application, token: &str, method: &str, params: Value) -> TestRequest {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientInfo": { "name": "Synthetische client", "version": "1.0.0" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let mut request = app
        .post("/mcp")
        .with_ip(address())
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", VERSION)
        .header("mcp-method", method);
    if let Some(name) = params.get("name").and_then(Value::as_str) {
        request = request.header("mcp-name", name);
    }
    request
        .json(json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }))
        .header("accept", ACCEPT)
}

pub(crate) async fn tools(app: &Application, token: &str) -> Vec<String> {
    let response = rpc(app, token, "tools/list", json!({})).await;
    response.assert_ok();
    response.json()["result"]["tools"]
        .as_array()
        .expect("a list of tools")
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name").to_owned())
        .collect()
}

pub(crate) async fn call(app: &Application, token: &str, tool: &str) -> TestResponse {
    rpc(app, token, "tools/call", json!({ "name": tool, "arguments": {} })).await
}

fn challenge(response: &TestResponse) -> String {
    response.header("www-authenticate").expect("a challenge").to_owned()
}

#[laravel::test]
async fn the_resource_metadata_points_at_opencash(app: Application) {
    for path in [
        "/.well-known/oauth-protected-resource/mcp",
        "/.well-known/oauth-protected-resource",
    ] {
        let response = app.get(path).await;
        response.assert_ok();
        let body = response.json();
        assert_eq!(body["resource"], json!(app::mcp::resource()));
        assert_eq!(body["authorization_servers"], json!([app::mcp::issuer()]));
        assert_eq!(body["scopes_supported"], json!(["declaraties", "boekhouding:lezen"]));
        assert_eq!(body["bearer_methods_supported"], json!(["header"]));
    }
}

// NOTE: RFC 6750 section 3.1 and RFC 9728 section 5.1.
#[laravel::test]
async fn a_request_without_a_token_is_challenged(app: Application) {
    let response = app.post("/mcp").with_ip(address()).json(json!({})).await;

    response.assert_status(401);
    let challenge = challenge(&response);
    assert!(challenge.contains(r#"resource_metadata="http"#), "{challenge}");
    assert!(
        challenge.contains("/.well-known/oauth-protected-resource/mcp\""),
        "{challenge}"
    );
    assert!(
        challenge.contains(r#"scope="declaraties boekhouding:lezen""#),
        "{challenge}"
    );
    assert!(!challenge.contains("error="), "{challenge}");
}

#[laravel::test]
async fn an_unknown_token_is_refused(app: Application) {
    let response = rpc(&app, "synthetic-unknown-token", "tools/list", json!({})).await;

    response.assert_status(401);
    assert!(challenge(&response).contains(r#"error="invalid_token""#));
}

#[laravel::test]
async fn a_refresh_token_is_no_access_token(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (_, refresh) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;

    rpc(&app, &refresh, "tools/list", json!({})).await.assert_status(401);
    Ok(())
}

// NOTE: draft-ietf-oauth-v2-1-13 5.2: an expired token is refused.
#[laravel::test]
async fn an_expired_token_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    rpc(&app, &token, "tools/list", json!({})).await.assert_ok();

    app.travel(11.minutes());

    rpc(&app, &token, "tools/list", json!({})).await.assert_status(401);
    Ok(())
}

#[laravel::test]
async fn a_revoked_token_and_an_ended_grant_are_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, refresh) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    McpGrant::revoke(&token, CLIENT, "test").await?.expect("revoked");
    rpc(&app, &token, "tools/list", json!({})).await.assert_status(401);

    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    McpGrant::revoke(&refresh, CLIENT, "test").await?.expect("revoked");
    rpc(&app, &token, "tools/list", json!({})).await.assert_ok();
    let (token, refresh) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    McpGrant::revoke(&refresh, CLIENT, "test").await?.expect("revoked");
    rpc(&app, &token, "tools/list", json!({})).await.assert_status(401);
    Ok(())
}

#[laravel::test]
async fn a_switched_off_vereniging_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;

    switch(cast.id, false).await?;

    rpc(&app, &token, "tools/list", json!({})).await.assert_status(401);
    Ok(())
}

// NOTE: RFC 8707 section 2; MCP 2026-07-28 `basic/authorization/index.mdx`, "Token Handling". The
// authorization server only issues tokens for `/mcp`, so the test moves a grant to another resource.
#[laravel::test]
async fn a_token_for_another_resource_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    cast.id
        .scope(async || {
            db::query!("UPDATE mcp_grants SET resource = 'https://elsewhere.example.test/mcp'")
                .statement()
                .await
                .map(drop)
        })
        .await?;

    rpc(&app, &token, "tools/list", json!({})).await.assert_status(401);
    Ok(())
}

// NOTE: MCP 2026-07-28 `basic/transports/streamable-http.mdx`, "Security & Endpoint".
#[laravel::test]
async fn another_origin_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;

    rpc(&app, &token, "tools/list", json!({}))
        .header("origin", "https://evil.example.test")
        .await
        .assert_status(403);
    let own = laravel::config().app.url.trim_end_matches('/').to_owned();
    rpc(&app, &token, "tools/list", json!({}))
        .header("origin", own)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn discovery_names_the_revision_and_the_tools_capability(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.lid, scopes("declaraties")).await?;

    let response = rpc(&app, &token, "server/discover", json!({})).await;

    response.assert_ok().assert_header("content-type", "application/json");
    let body = response.json();
    assert_eq!(body["id"], json!(7));
    assert_eq!(body["result"]["resultType"], json!("complete"));
    assert_eq!(body["result"]["supportedVersions"], json!([VERSION]));
    assert_eq!(body["result"]["capabilities"], json!({ "tools": {} }));
    assert_eq!(
        body["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        json!("OpenCash")
    );
    Ok(())
}

// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Capabilities": only what the token's scopes and the
// user's role allow, in a fixed order; owner, 2026-12-20 (#1135, decision 2).
#[laravel::test]
async fn the_tool_list_follows_the_scopes_and_the_role(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let ledger = [
        "get_journal_entry",
        "get_report",
        "list_accounts",
        "list_boekjaren",
        "list_declaraties",
        "list_journal_entries",
        "list_kostenplaatsen",
        "list_relaties",
        "list_te_verwerken",
    ];
    // The chart of accounts is not the kascommissie's, the members' declaraties not a bestuurslid's.
    let without = |tool: &str| ledger.iter().copied().filter(|name| *name != tool).collect::<Vec<_>>();
    for (user, reads) in [
        (&cast.pen, ledger.to_vec()),
        (&cast.aspirant, ledger.to_vec()),
        (&cast.bestuurslid, without("list_declaraties")),
        (&cast.kascommissie, without("list_accounts")),
    ] {
        let (token, _) = connect(cast.id, user, Scopes::DEFAULT).await?;
        let mut both = reads.clone();
        both.extend(OWN);
        both.sort_unstable();
        assert_eq!(tools(&app, &token).await, both);
        let (token, _) = connect(cast.id, user, scopes("declaraties")).await?;
        assert_eq!(tools(&app, &token).await, OWN);
        let (token, _) = connect(cast.id, user, scopes("boekhouding:lezen")).await?;
        assert_eq!(tools(&app, &token).await, reads);
    }
    // A member without a role gets no ledger tool, whatever the token says.
    let (token, _) = connect(cast.id, &cast.lid, Scopes::DEFAULT).await?;
    assert_eq!(tools(&app, &token).await, OWN);
    Ok(())
}

/// The tools of the `declaraties` scope, which every member may call.
const OWN: [&str; 2] = ["list_own_declaraties", "submit_declaratie"];

// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Tool annotations": the default scopes read, but for the
// own declaratie a member hands in.
#[laravel::test]
async fn every_listed_tool_says_whether_it_writes_and_has_an_output_schema(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;

    let response = rpc(&app, &token, "tools/list", json!({})).await;

    let result = &response.json()["result"];
    assert_eq!(result["cacheScope"], json!("private"));
    for tool in result["tools"].as_array().expect("tools") {
        let writes = tool["name"] == json!("submit_declaratie");
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(!writes), "{tool}");
        assert_eq!(tool["outputSchema"]["type"], json!("object"), "{tool}");
        assert_eq!(tool["inputSchema"]["type"], json!("object"), "{tool}");
    }
    Ok(())
}

// NOTE: RFC 6750 section 3.1; MCP 2026-07-28 `basic/authorization/index.mdx`, "Runtime
// Insufficient Scope Errors"; ASVS 5.0 10.3.2.
#[laravel::test]
async fn a_tool_outside_the_scopes_asks_for_its_scope(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, scopes("declaraties")).await?;

    let response = call(&app, &token, "list_boekjaren").await;

    response.assert_status(403);
    let challenge = challenge(&response);
    assert!(challenge.contains(r#"error="insufficient_scope""#), "{challenge}");
    assert!(challenge.contains(r#"scope="boekhouding:lezen""#), "{challenge}");
    assert!(challenge.contains("resource_metadata="), "{challenge}");
    Ok(())
}

// NOTE: ASVS 5.0 10.3.2 and decision 2 on #1135: the role at the time of the call decides.
#[laravel::test]
async fn a_tool_the_role_refuses_is_a_tool_error(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.lid, Scopes::DEFAULT).await?;

    let response = call(&app, &token, "list_boekjaren").await;

    response.assert_ok();
    assert_eq!(response.json()["result"]["isError"], json!(true));
    assert!(response.json()["result"].get("structuredContent").is_none());
    Ok(())
}

#[laravel::test]
async fn the_boekjaren_are_the_verenigings_own(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    let (token, _) = connect(a.id, &a.kascommissie, Scopes::DEFAULT).await?;
    let own = a.id.scope(async || app::models::Boekjaren::all(a.id).await).await?;

    let response = call(&app, &token, "list_boekjaren").await;

    response.assert_ok();
    let result = &response.json()["result"];
    assert_eq!(result["isError"], json!(false));
    let ids: Vec<Value> = result["structuredContent"]["boekjaren"]
        .as_array()
        .expect("boekjaren")
        .iter()
        .map(|boekjaar| boekjaar["id"].clone())
        .collect();
    assert_eq!(ids, own.iter().map(|boekjaar| json!(boekjaar.id)).collect::<Vec<_>>());
    assert_eq!(result["structuredContent"]["boekjaren"][0]["state"], json!("open"));
    assert_eq!(
        result["structuredContent"]["boekjaren"][0]["startsOn"],
        json!("2026-09-01")
    );
    let text = result["content"][0]["text"].as_str().expect("a text block");
    assert_eq!(serde_json::from_str::<Value>(text)?, result["structuredContent"]);
    let (token_b, _) = connect(b.id, &b.pen, Scopes::DEFAULT).await?;
    let other = call(&app, &token_b, "list_boekjaren").await;
    assert_ne!(other.json()["result"]["structuredContent"], result["structuredContent"]);
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: a member reads only the own declaraties, in no other vereniging.
#[laravel::test]
async fn own_declaraties_are_the_users_alone(app: Application) -> laravel::Result<()> {
    let a = Cast::new(&app, "A").await?;
    let b = Cast::new(&app, "B").await?;
    submit(&app, a.id, &a.lid, 1250, 1).await.assert_redirect();
    submit(&app, a.id, &a.bestuurslid, 990, 2).await.assert_redirect();
    submit(&app, b.id, &b.lid, 4200, 3).await.assert_redirect();
    let (token, _) = connect(a.id, &a.lid, scopes("declaraties")).await?;

    let response = call(&app, &token, "list_own_declaraties").await;

    response.assert_ok();
    let declaraties = response.json()["result"]["structuredContent"]["declaraties"].clone();
    assert_eq!(declaraties.as_array().map(Vec::len), Some(1));
    assert_eq!(declaraties[0]["cents"], json!(1250));
    assert_eq!(declaraties[0]["spentOn"], json!("2026-10-05"));
    assert_eq!(declaraties[0]["status"], json!("ingediend"));
    assert_eq!(declaraties[0]["description"], json!("Boodschappen borrel"));
    // The penningmeester's token reads the own declaraties only, none of the members'.
    let (token, _) = connect(a.id, &a.pen, scopes("declaraties")).await?;
    let response = call(&app, &token, "list_own_declaraties").await;
    assert_eq!(response.json()["result"]["structuredContent"]["declaraties"], json!([]));
    Ok(())
}

#[laravel::test]
async fn a_tool_with_arguments_it_does_not_take_is_a_tool_error(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;

    let response = rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "list_boekjaren", "arguments": { "zoek": "x" } }),
    )
    .await;

    response.assert_ok();
    assert_eq!(response.json()["result"]["isError"], json!(true));
    Ok(())
}

// NOTE: MCP 2026-07-28 `basic/transports/streamable-http.mdx`, "Protocol Version Header" and
// "Server Validation"; `basic/index.mdx`, "_meta"; `basic/versioning.mdx`.
#[laravel::test]
async fn the_request_metadata_must_match(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    let code = |response: &TestResponse| response.json()["error"]["code"].clone();

    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": { "_meta": {
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    }}});
    let missing = app
        .post("/mcp")
        .with_ip(address())
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-method", "tools/list")
        .json(&body)
        .header("accept", ACCEPT)
        .await;
    missing.assert_status(400);
    assert_eq!(code(&missing), json!(-32020));

    let mismatch = rpc(&app, &token, "tools/list", json!({}))
        .header("mcp-protocol-version", "2025-11-25")
        .await;
    mismatch.assert_status(400);
    assert_eq!(code(&mismatch), json!(-32020));
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": { "_meta": {
        "io.modelcontextprotocol/protocolVersion": "2025-11-25",
        "io.modelcontextprotocol/clientCapabilities": {},
    }}});
    let old = app
        .post("/mcp")
        .with_ip(address())
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", "2025-11-25")
        .header("mcp-method", "tools/list")
        .json(&body)
        .header("accept", ACCEPT)
        .await;
    old.assert_status(400);
    assert_eq!(code(&old), json!(-32022), "{}", old.text());
    assert_eq!(old.json()["error"]["data"]["supported"], json!([VERSION]));

    let method = rpc(&app, &token, "tools/list", json!({}))
        .header("mcp-method", "server/discover")
        .await;
    method.assert_status(400);
    assert_eq!(code(&method), json!(-32020));

    let name = call(&app, &token, "list_boekjaren").await;
    name.assert_ok();
    let wrong_name = rpc(&app, &token, "tools/call", json!({ "name": "list_boekjaren" }))
        .header("mcp-name", "list_own_declaraties")
        .await;
    wrong_name.assert_status(400);
    assert_eq!(code(&wrong_name), json!(-32020));
    let encoded = format!("=?base64?{}?=", STANDARD.encode("list_boekjaren"));
    rpc(&app, &token, "tools/call", json!({ "name": "list_boekjaren" }))
        .header("mcp-name", encoded)
        .await
        .assert_ok();

    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
    let no_meta = app
        .post("/mcp")
        .with_ip(address())
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", VERSION)
        .header("mcp-method", "tools/list")
        .json(body)
        .header("accept", ACCEPT)
        .await;
    no_meta.assert_status(400);
    assert_eq!(code(&no_meta), json!(-32602));
    Ok(())
}

#[laravel::test]
async fn other_messages_get_their_json_rpc_answer(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    let send = |body: &str| {
        app.post("/mcp")
            .with_ip(address())
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .header("mcp-protocol-version", VERSION)
            .body(body.to_owned())
            .header("accept", ACCEPT)
    };

    let unknown = rpc(&app, &token, "resources/list", json!({})).await;
    unknown.assert_status(404);
    assert_eq!(unknown.json()["error"]["code"], json!(-32601));
    send("{not json").await.assert_status(400);
    send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
        .header("mcp-method", "notifications/initialized")
        .await
        .assert_status(202);
    let unknown_tool = rpc(&app, &token, "tools/call", json!({ "name": "delete_everything" })).await;
    // NOTE: MCP 2026-07-28 `schema.mdx`, `InvalidParamsError`: an unknown tool is `-32602`; only
    // malformed request metadata must also be `400` (`basic/index.mdx`, "_meta").
    unknown_tool.assert_ok();
    assert_eq!(unknown_tool.json()["error"]["code"], json!(-32602));
    // NOTE: `streamable-http.mdx`, "Earlier Streamable HTTP Revisions": no GET stream any more.
    app.get("/mcp")
        .with_ip(address())
        .header("authorization", format!("Bearer {token}"))
        .header("accept", ACCEPT)
        .await
        .assert_status(405);
    Ok(())
}

// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Security Considerations"; laravel-rust 0.4
// rate-limiting.md, "Responses".
#[laravel::test]
async fn a_grant_is_limited_per_minute(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, scopes("declaraties")).await?;
    let limit = laravel::config().section::<app::config::mcp::McpLimits>().per_grant;
    // The limit is a token bucket that refills while the requests run, so the clock stands still.
    app.freeze_time();
    for _ in 0..limit {
        rpc(&app, &token, "server/discover", json!({})).await.assert_ok();
    }

    let refused = rpc(&app, &token, "server/discover", json!({})).await;

    refused.assert_status(429);
    assert!(refused.header("retry-after").is_some());
    app.travel(2.minutes());
    let (token, _) = connect(cast.id, &cast.pen, scopes("declaraties")).await?;
    rpc(&app, &token, "server/discover", json!({})).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn a_client_address_is_limited_per_minute(app: Application) {
    let limit = laravel::config().section::<app::config::mcp::McpLimits>().per_address;
    let from = address();
    app.freeze_time();
    for _ in 0..limit {
        app.post("/mcp").with_ip(from).await.assert_status(401);
    }

    let refused = app.post("/mcp").with_ip(from).await;

    refused.assert_status(429);
    assert!(refused.header("retry-after").is_some());
}

// NOTE: docs/ARCHITECTURE.md 4.15 ("Logging") and ASVS 5.0 16.2.5: a failing call sends no token,
// argument, client text or ledger text to Sentry.
#[laravel::test]
async fn a_failing_call_reaches_sentry_without_its_data(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    submit(&app, cast.id, &cast.lid, 1250, 1).await.assert_redirect();
    let (token, _) = connect(cast.id, &cast.lid, scopes("declaraties")).await?;
    // A data key the key service cannot unwrap makes the tool fail on the server's side.
    cast.id
        .scope(async || {
            db::query!("UPDATE data_keys SET wrapped = 'vault:v1:synthetic'")
                .statement()
                .await
                .map(drop)
        })
        .await?;
    let transport = sentry::test::TestTransport::new();
    let options = sentry::ClientOptions::new()
        .dsn("https://public@sentry.example.test/1")
        .transport(transport.clone());
    let hub = Arc::new(sentry::Hub::new(Some(Arc::new(options.into())), Arc::default()));

    let response = async {
        rpc(
            &app,
            &token,
            "tools/call",
            json!({ "name": "list_own_declaraties", "secret": "Synthetisch Geheim" }),
        )
        .await
    }
    .bind_hub(hub)
    .await;

    response.assert_status(500);
    let events = transport.fetch_and_clear_events();
    assert_eq!(events.len(), 1);
    let sent = serde_json::to_string(&events[0])?;
    for kept_out in [
        token.as_str(),
        "Synthetisch Geheim",
        "Synthetische client",
        // The tool's name as a value; the stack trace names the code that runs it.
        "\"list_own_declaraties\"",
        "Boodschappen",
        "1250",
    ] {
        assert!(!sent.contains(kept_out), "the event holds {kept_out}: {sent}");
    }
    Ok(())
}
