// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging that reads only (past its end date, rejected or suspended) takes no write over MCP
//! and no new token while suspended, and the database refuses its new rows whatever path writes them.

use app::mcp::client::McpClient;
use app::models::{Declaratie, JournalEntry, McpGrant, OAuthError, Redemption, Refresh, VerenigingId, today};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::db::{self, DatabaseError};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::bank_import::iban;
use crate::declaraties::{account, last, photo, submit};
use crate::log::capture;
use crate::mcp_read_tools::{book, content, use_tool};
use crate::mcp_server::{CLIENT, REDIRECT, VERIFIER, connect, scopes};
use crate::mcp_write_tools::{ALL, error, write};
use crate::roles::Cast;

/// The ways a vereniging comes to read only.
#[derive(Clone, Copy, Debug)]
enum State {
    Left,
    Rejected,
    Suspended,
}

/// Puts `a` in `state`, as the end date, the rejection or the suspension leaves its row.
async fn put(a: VerenigingId, state: State) -> laravel::Result<()> {
    let yesterday = today()?.checked_sub(1.day())?;
    a.scope(async || {
        match state {
            State::Left => db::query!("UPDATE verenigingen SET leaves_on = {yesterday} WHERE id = {a}"),
            State::Rejected => {
                db::query!("UPDATE verenigingen SET status = 'rejected', leaves_on = {yesterday} WHERE id = {a}")
            }
            State::Suspended => {
                db::query!("UPDATE verenigingen SET status = 'suspended', suspended_from = status WHERE id = {a}")
            }
        }
        .statement()
        .await
        .map(drop)
    })
    .await
}

/// How many entries and declaraties `a` holds.
async fn counts(a: VerenigingId) -> laravel::Result<(u64, u64)> {
    a.scope(async || Ok((JournalEntry::query().count().await?, Declaratie::query().count().await?)))
        .await
}

// NOTE: verwerkersovereenkomst art. 15 lid 4 and lid 8, art. 17 lid 3: everything stays readable,
// nothing changes; ASVS 5.0 8.3.2: the MCP path keeps the rule the pages keep.
#[laravel::test]
async fn a_vereniging_that_reads_only_takes_no_write_over_mcp(app: Application) -> laravel::Result<()> {
    for state in [State::Left, State::Rejected, State::Suspended] {
        let cast = Cast::new(&app, "A").await?;
        let a = cast.id;
        book(&app, a, &cast.pen, "Borrel", 1_500).await?;
        submit(&app, a, &cast.lid, 3_495, 7).await.assert_redirect();
        let declaratie = last(a).await?.id;
        let (pen, _) = connect(a, &cast.pen, scopes(ALL)).await?;
        let (lid, _) = connect(a, &cast.lid, scopes("declaraties")).await?;
        let (bank, food) = (account(a, "1100").await?, account(a, "4010").await?);
        put(a, state).await?;
        let before = counts(a).await?;

        let booking = json!({ "booking": {
            "kind": "memoriaal", "date": "2026-10-05", "description": "Via de client",
            "lines": [{ "account": food, "debit": 1_000 }, { "account": bank, "credit": 1_000 }],
        } });
        let handed_in = json!({
            "declaratie": {
                "date": "2026-10-05", "cents": 1_200, "description": "Boodschappen", "iban": iban(8),
                "holder": "Synthetisch Lid", "late_reason": "Bon pas later gevonden",
            },
            "receipt": { "name": "bon.png", "content": STANDARD.encode(photo()) },
        });
        let approval = json!({ "declaratie": declaratie, "approval": { "account": food, "kind": "aankoop" } });
        for (token, tool, arguments) in [
            (&pen, "post_booking", booking),
            (&lid, "submit_declaratie", handed_in),
            (&pen, "approve_declaratie", approval),
        ] {
            let refusal = error(&write(&app, token, tool, tool, &arguments).await);
            assert!(refusal.contains("reads only"), "{state:?} {tool}: {refusal}");
        }

        assert_eq!(counts(a).await?, before, "{state:?}");
        let entries = content(&use_tool(&app, &pen, "list_journal_entries", json!({})).await);
        assert!(!entries.to_string().is_empty(), "{state:?}");
        content(&use_tool(&app, &lid, "list_own_declaraties", json!({})).await);
    }
    Ok(())
}

// NOTE: verwerkersovereenkomst art. 15 lid 8: a suspended vereniging gets no new token; a token
// given earlier still reads until it expires.
#[laravel::test]
async fn a_suspended_vereniging_redeems_no_code_and_refreshes_no_token(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (_, refresh_token) = connect(a, &cast.pen, scopes(ALL)).await?;
    let client = McpClient {
        id: CLIENT.to_owned(),
        name: "Synthetische client".to_owned(),
        redirect_uris: vec![REDIRECT.to_owned()],
    };
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, VERIFIER.as_bytes()));
    let code = a
        .scope(async || McpGrant::start(&cast.pen, &client, REDIRECT, &challenge, scopes(ALL), "test").await)
        .await?;
    put(a, State::Suspended).await?;

    let redeemed = McpGrant::redeem(
        Redemption {
            code: &code,
            client_id: CLIENT,
            code_verifier: VERIFIER,
            redirect_uri: Some(REDIRECT),
            resource: None,
        },
        "test",
    )
    .await?;
    assert!(matches!(redeemed, Err(OAuthError::InvalidGrant)));
    let refreshed = McpGrant::rotate(
        Refresh {
            refresh_token: &refresh_token,
            client_id: CLIENT,
            scope: None,
            resource: None,
        },
        "test",
    )
    .await?;
    assert!(matches!(refreshed, Err(OAuthError::InvalidGrant)));
    Ok(())
}

/// The constraint a refused write names.
fn constraint(error: &laravel::Error) -> Option<&str> {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
}

// NOTE: reliability.md tier 2: the database refuses a new entry or declaratie of a vereniging that
// reads only, whatever path writes it, and still takes one while the vereniging is open.
#[laravel::test]
async fn the_database_refuses_a_new_row_of_a_vereniging_that_reads_only(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    connect(a, &cast.pen, scopes(ALL)).await?;
    let grant = a
        .scope(async || Ok(McpGrant::query().first_or_fail().await?.id))
        .await?;
    let posted_by = cast.pen.id;
    let insert = async |key: &str| {
        a.scope(async || {
            db::query!(
                "INSERT INTO mcp_writes (grant_id, key_hash, tool, arguments_hash)
                 VALUES ({grant}, sha256(convert_to({key}, 'UTF8')), 'post_booking', sha256('x'::bytea))"
            )
            .statement()
            .await
        })
        .await
    };
    insert("open").await?;

    for state in [State::Left, State::Suspended] {
        put(a, state).await?;
        let refused = insert("dicht")
            .await
            .expect_err("a write of a vereniging that reads only");
        assert_eq!(
            constraint(&refused),
            Some("vereniging_reads_only"),
            "{state:?} {refused}"
        );
        let entry = a
            .scope(async || {
                db::query!(
                    "INSERT INTO journal_entries (booked_on, description, posted_by, line_count)
                     VALUES ('2026-10-05', '\\x00', {posted_by}, 2)"
                )
                .statement()
                .await
            })
            .await
            .expect_err("an entry of a vereniging that reads only");
        assert_eq!(constraint(&entry), Some("vereniging_reads_only"), "{state:?} {entry}");
        let declaratie = a
            .scope(async || {
                db::query!(
                    "INSERT INTO declaraties (submitted_by, spent_on, cents, description, new_iban)
                     VALUES ({posted_by}, '2026-10-05', 1200, '\\x00', false)"
                )
                .statement()
                .await
            })
            .await
            .expect_err("a declaratie of a vereniging that reads only");
        assert_eq!(
            constraint(&declaratie),
            Some("vereniging_reads_only"),
            "{state:?} {declaratie}"
        );
        let document = a
            .scope(async || {
                db::query!(
                    "INSERT INTO documents (uploaded_by, name, pages, file_pages, stored_bytes)
                     VALUES ({posted_by}, '\\x00', 1, 1, 1)"
                )
                .statement()
                .await
            })
            .await
            .expect_err("a document of a vereniging that reads only");
        assert_eq!(
            constraint(&document),
            Some("vereniging_reads_only"),
            "{state:?} {document}"
        );
        a.scope(async || {
            db::query!(
                "UPDATE verenigingen SET status = 'active', suspended_from = NULL, leaves_on = NULL WHERE id = {a}"
            )
            .statement()
            .await
            .map(drop)
        })
        .await?;
    }
    Ok(())
}

// NOTE: row-level security hides another vereniging's row from the guard, so a write it cannot see
// open is refused (#1349); before, the guard let it through to the policy.
#[laravel::test]
async fn the_database_refuses_a_row_whose_vereniging_the_guard_cannot_see(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    connect(a, &cast.pen, scopes(ALL)).await?;
    let grant = a
        .scope(async || Ok(McpGrant::query().first_or_fail().await?.id))
        .await?;

    let refused = db::query!(
        "INSERT INTO mcp_writes (vereniging_id, grant_id, key_hash, tool, arguments_hash)
         VALUES ({a}, {grant}, sha256('buiten'::bytea), 'post_booking', sha256('x'::bytea))"
    )
    .statement()
    .await
    .expect_err("a write outside the vereniging's scope");
    assert_eq!(constraint(&refused), Some("vereniging_reads_only"), "{refused}");

    Ok(())
}

// NOTE: ASVS 5.0 16.3.2 and reliability.md, "Observability": a tool call the role refuses leaves one
// warning with the grant and the tool, and nothing the client wrote.
#[laravel::test]
async fn a_refused_tool_call_logs_the_grant_and_tool_and_no_client_text(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    // A lid's token that holds the writing scope still meets the lid's role.
    let (lid, _) = connect(a, &cast.lid, scopes(ALL)).await?;
    let grant = a
        .scope(async || Ok(McpGrant::query().first_or_fail().await?.id))
        .await?;
    let (bank, food) = (account(a, "1100").await?, account(a, "4010").await?);
    let booking = json!({ "booking": {
        "kind": "memoriaal", "date": "2026-10-05", "description": "Geheime omschrijving van de client",
        "lines": [{ "account": food, "debit": 1_000 }, { "account": bank, "credit": 1_000 }],
    } });

    let (log, response) = capture(write(&app, &lid, "post_booking", "sleutel-van-de-client", &booking)).await;

    error(&response);
    let refusals: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("an MCP tool call was refused"))
        .collect();
    assert_eq!(refusals.len(), 1, "{log}");
    assert!(refusals[0].contains("WARN"), "{log}");
    assert!(refusals[0].contains(&format!("grant={grant}")), "{log}");
    assert!(refusals[0].contains("tool=post_booking"), "{log}");
    // NOTE: LOG_LEVEL=info in .env.example: rmcp's own trace of a request is below what is kept.
    for line in log
        .lines()
        .filter(|line| !line.contains(" TRACE ") && !line.contains(" DEBUG "))
    {
        for client_text in ["Geheime omschrijving", "sleutel-van-de-client"] {
            assert!(!line.contains(client_text), "{client_text}: {line}");
        }
    }

    Ok(())
}
