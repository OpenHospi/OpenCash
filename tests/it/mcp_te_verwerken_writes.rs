// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The MCP write tools of the Te verwerken items beyond bank lines and Congressus invoices
//! (#1283): the Mollie items, the Congressus collection and write-off, lines in another currency
//! and the bank's changes. Each books through the model of the app's page, once per idempotency
//! key, names the grant on its entry and audit record, and reaches nothing of another vereniging.

use app::models::{
    AuditAction, AuditRecord, BankLine, CongressusInvoice, ForeignLine, JournalEntry, McpGrant, McpGrantId,
    MollieTransaction, MollieTransactionId, User, VerenigingId,
};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::bank_import::{Line, lines, number, register};
use crate::congressus_collections::{booked, import, statement_on};
use crate::congressus_proposals::id_of;
use crate::congressus_sync::invoice;
use crate::database::check_now;
use crate::mcp_read_tools::content;
use crate::mcp_server::{connect, scopes};
use crate::mcp_write_tools::{ALL, error, write};
use crate::mollie::with_mollie;
use crate::mollie_day::{account, movement, started};
use crate::mollie_invoice::{plichtig, waiting as invoice_waiting};
use crate::mollie_settlement::waiting as settlement_waiting;
use crate::ponto::with_ponto;
use crate::ponto_read::{corrected, dollars, linked, read_with};
use crate::roles::as_user;
use crate::verenigingen::vereniging;

/// Calls each tool twice with the same key, as a client retries, and returns what the first call
/// answered; the retry answers the same.
async fn twice(app: &Application, token: &str, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut answers = Vec::new();
    for (tool, arguments) in calls {
        let first = content(&write(app, token, tool, tool, arguments).await);
        let again = content(&write(app, token, tool, tool, arguments).await);
        assert_eq!(first, again, "{tool}");
        answers.push(first);
    }
    answers
}

/// Asserts that each call is refused, with nothing of the refused vereniging's text in it.
async fn refused_all(app: &Application, token: &str, calls: &[(&str, Value)]) {
    for (tool, arguments) in calls {
        let refusal = error(&write(app, token, tool, tool, arguments).await);
        assert!(
            refusal.starts_with("Refused") || refusal.starts_with("Invalid") || refusal.starts_with("This vereniging"),
            "{tool}: {refusal}"
        );
    }
}

/// The grant of `vereniging`'s one MCP connection.
async fn grant(vereniging: VerenigingId) -> laravel::Result<McpGrantId> {
    vereniging
        .scope(async || Ok(McpGrant::query().first_or_fail().await?.id))
        .await
}

/// The entries of `vereniging` a client posted, and whether each names `grant`.
async fn posted_by(vereniging: VerenigingId, grant: McpGrantId) -> laravel::Result<usize> {
    vereniging
        .scope(async || {
            check_now().await?;
            let via: Vec<JournalEntry> = JournalEntry::query()
                .filter(JournalEntry::mcp_grant_id.is_not_null())
                .get()
                .await?;
            assert!(via.iter().all(|entry| entry.mcp_grant_id == Some(grant)));
            Ok(via.len())
        })
        .await
}

/// How many audit records of `action` in `vereniging` name `grant`.
async fn audited(vereniging: VerenigingId, action: AuditAction, grant: McpGrantId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action) & AuditRecord::mcp_grant_id.eq(grant))
                .count()
                .await
        })
        .await
}

/// A second vereniging whose penningmeester connected a client with every scope.
async fn other(app: &Application) -> laravel::Result<(VerenigingId, User, String)> {
    let (b, pen) = vereniging(app, "B").await?;
    let (token, _) = connect(b, &pen, scopes(ALL)).await?;
    Ok((b, pen, token))
}

async fn handled(vereniging: VerenigingId, id: MollieTransactionId) -> laravel::Result<bool> {
    vereniging
        .scope(async || Ok(MollieTransaction::find_or_fail(id).await?.handled_at.is_some()))
        .await
}

// NOTE: decisions 1 and 2 on #1135 and docs/ARCHITECTURE.md 5.1: a client books the Mollie items
// as the penningmeester does on Te verwerken, once per key, never another vereniging's.
#[laravel::test(app = with_mollie)]
async fn the_mollie_items_book_once_and_only_in_their_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    plichtig(a, &pen).await?;
    started(&app, a, &pen).await?;
    let payment = movement(a, "payment", "tr_Synthetic01", 12_100, date(2026, 9, 15), Some(1)).await?;
    let topup = movement(a, "topup", "tr_Synthetic02", 5_000, date(2026, 9, 20), None).await?;
    let settlement = settlement_waiting(a).await?;
    let invoice = invoice_waiting(a).await?;
    let calls = async |v: VerenigingId| -> laravel::Result<Vec<(&'static str, Value)>> {
        let (bar, kosten) = (account(v, "8400").await?, account(v, "4610").await?);
        Ok(vec![
            (
                "book_mollie_day",
                json!({ "on": "2026-09-15", "booking": { "rows": [
                    { "transaction": payment, "account": bar, "btw": "hoog" },
                ] } }),
            ),
            (
                "book_mollie_settlement",
                json!({ "settlement": settlement, "booking": { "account": kosten } }),
            ),
            (
                "book_mollie_invoice",
                json!({ "invoice": invoice, "booking": { "account": kosten } }),
            ),
            ("mark_mollie_movement_handled", json!({ "movement": topup })),
        ])
    };
    let (b, pen_b, token_b) = other(&app).await?;
    started(&app, b, &pen_b).await?;

    refused_all(&app, &token_b, &calls(b).await?).await;
    assert!(!handled(a, topup).await?);
    a.scope(async || {
        assert_eq!(MollieTransaction::find_or_fail(payment).await?.journal_entry_id, None);
        Ok(())
    })
    .await?;

    let (token, _) = connect(a, &pen, scopes(ALL)).await?;
    let without = json!({ "on": "2026-09-15", "booking": { "rows": [{ "transaction": payment }] } });
    let missing = error(&write(&app, &token, "book_mollie_day", "zonder", &without).await);
    assert!(missing.contains("account"), "{missing}");
    let answers = twice(&app, &token, &calls(a).await?).await;

    assert_eq!(answers[1]["settlement"], json!(settlement));
    assert_eq!(answers[3], json!({ "movement": topup }));
    let grant = grant(a).await?;
    assert_eq!(
        posted_by(a, grant).await?,
        3,
        "the day, the settlement's costs and the invoice's btw"
    );
    assert!(handled(a, topup).await?);
    assert_eq!(audited(a, AuditAction::MollieMovementHandled, grant).await?, 1);
    // A new key finds each item booked.
    for (tool, arguments) in calls(a).await? {
        error(&write(&app, &token, tool, &format!("{tool}-opnieuw"), &arguments).await);
    }
    assert_eq!(posted_by(a, grant).await?, 3);
    Ok(())
}

// NOTE: #698 and decision 5 on #58: a client books a matched direct debit and writes off an
// uncollectible invoice on confirmation, as the penningmeester does, once per key.
#[laravel::test]
async fn a_collection_and_a_write_off_book_once_and_only_in_their_vereniging(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen, _http) = booked(
        &app,
        vec![
            invoice(301, json!({})),
            invoice(801, json!({ "invoice_status": "uncollectible" })),
        ],
    )
    .await?;
    let line = import(
        &app,
        a,
        &pen,
        statement_on(
            5,
            Line(1_210, "REF-0301", "Synthetisch Lid", 2, "Incasso SYN-301 contributie"),
        ),
    )
    .await?;
    let uncollectible = id_of(a, 801).await?;
    let calls = [
        ("book_congressus_collection", json!({ "line": line })),
        (
            "write_off_congressus_invoice",
            json!({ "invoice": uncollectible, "write_off": {} }),
        ),
    ];
    let (_, _, token_b) = other(&app).await?;
    let untouched = async || -> laravel::Result<bool> {
        a.scope(async || {
            Ok(BankLine::find_or_fail(line).await?.journal_entry_id.is_none()
                && CongressusInvoice::find_or_fail(uncollectible)
                    .await?
                    .write_off_entry_id
                    .is_none())
        })
        .await
    };

    refused_all(&app, &token_b, &calls).await;
    assert!(untouched().await?);

    let (token, _) = connect(a, &pen, scopes(ALL)).await?;
    twice(&app, &token, &calls).await;

    assert!(!untouched().await?);
    let grant = grant(a).await?;
    assert_eq!(posted_by(a, grant).await?, 2);
    assert_eq!(audited(a, AuditAction::CongressusInvoiceCollected, grant).await?, 1);
    assert_eq!(audited(a, AuditAction::CongressusInvoiceWrittenOff, grant).await?, 1);
    for (tool, arguments) in &calls {
        error(&write(&app, &token, tool, &format!("{tool}-opnieuw"), arguments).await);
    }
    assert_eq!(posted_by(a, grant).await?, 2);
    Ok(())
}

// NOTE: decision of 2026-12-20 on #1124 and of 2026-12-19 on #181: a client books a line in
// another currency at the euro amount it gives and marks the bank's changes seen, once per key.
#[laravel::test(app = with_ponto)]
async fn a_foreign_line_and_the_banks_changes_are_handled_once_and_only_in_their_vereniging(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = linked(&app, "A").await?;
    read_with(
        a,
        vec![
            corrected(true),
            dollars("00000000-0000-4000-8000-0000000071e1", "-12.50"),
        ],
    )
    .await?;
    let changed = lines(a).await?[0].id;
    as_user(
        app.post(format!("/te-verwerken/{changed}/boeking"))
            .json(json!({ "account": number(a, "8000").await?, "description": "Contributie lid" })),
        a,
        &pen,
    )
    .await
    .assert_redirect();
    read_with(
        a,
        vec![
            corrected(false),
            dollars("00000000-0000-4000-8000-0000000071e1", "-12.50"),
        ],
    )
    .await?;
    let foreign = a
        .scope(async || Ok(ForeignLine::query().first_or_fail().await?.id))
        .await?;
    let calls = async |v: VerenigingId| -> laravel::Result<Vec<(&'static str, Value)>> {
        Ok(vec![
            (
                "book_foreign_line",
                json!({ "line": foreign, "booking": {
                    "account": number(v, "4300").await?, "description": "Invoice 77", "cents": 1_137,
                } }),
            ),
            ("mark_bank_changes_seen", json!({ "line": changed })),
        ])
    };
    let (b, pen_b, token_b) = other(&app).await?;
    register(&app, b, &pen_b, 2).await.assert_redirect();
    let untouched = async || -> laravel::Result<bool> {
        a.scope(async || {
            Ok(ForeignLine::find_or_fail(foreign).await?.journal_entry_id.is_none()
                && !BankLine::find_or_fail(changed).await?.bank_changes_seen)
        })
        .await
    };

    refused_all(&app, &token_b, &calls(b).await?).await;
    assert!(untouched().await?);

    let (token, _) = connect(a, &pen, scopes(ALL)).await?;
    let mut zero = calls(a).await?[0].1.clone();
    zero["booking"]["cents"] = json!(0);
    let refused = error(&write(&app, &token, "book_foreign_line", "nul", &zero).await);
    assert!(refused.contains("cents"), "{refused}");
    let answers = twice(&app, &token, &calls(a).await?).await;

    assert_eq!(answers[1], json!({ "line": changed }));
    let grant = grant(a).await?;
    assert_eq!(posted_by(a, grant).await?, 1);
    assert_eq!(audited(a, AuditAction::BankForeignLineProcessed, grant).await?, 1);
    assert_eq!(audited(a, AuditAction::BankLineBankChangesSeen, grant).await?, 1);
    for (tool, arguments) in calls(a).await? {
        error(&write(&app, &token, tool, &format!("{tool}-opnieuw"), &arguments).await);
    }
    assert_eq!(posted_by(a, grant).await?, 1);
    Ok(())
}
