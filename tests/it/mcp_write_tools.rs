// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The write tools of the MCP server (#1140; owner, 2026-12-20, decisions 1 and 2 on #1135): each
//! writes through the action of the app's page, within the user's role and vereniging, once per
//! idempotency key, and names the client on the entry and its grant on the audit record.

use std::collections::HashMap;

use app::mcp::Scopes;
use app::mcp::tools::writes;
use app::models::{
    AuditAction, AuditRecord, BankLine, Begroting, Boekjaar, BtwPlicht, BtwStatus, Concept, Declaratie,
    DeclaratieStatus, Document, JournalEntry, JournalEntryId, Kostenplaats, McpGrant, Relatie, RelatieId,
    Subkostenplaats, User, Vereniging, VerenigingId,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Amount;
use serde_json::{Value, json};

use crate::bank_duplicates::with_possible_duplicates;
use crate::bank_import::{imported, lines, number};
use crate::database::check_now;
use crate::declaraties::{account, last, photo, submit};
use crate::documents::session;
use crate::mcp_read_tools::{book, content, last_entry, refused, use_tool};
use crate::mcp_server::{connect, rpc, scopes};
use crate::relaties::add;
use crate::roles::Cast;

pub(crate) const ALL: &str = "declaraties boekhouding:lezen boekhouding:schrijven";

/// A memoriaal of 2026-10-05 from the bank (1100) to account 4010, as the booking form posts it.
async fn memoriaal(a: VerenigingId, description: &str, cents: i64) -> laravel::Result<Value> {
    let (bank, food) = (account(a, "1100").await?, account(a, "4010").await?);
    Ok(json!({
        "kind": "memoriaal",
        "date": "2026-10-05",
        "description": description,
        "lines": [
            { "account": food, "debit": cents },
            { "account": bank, "credit": cents },
        ],
    }))
}

/// Each write tool with arguments it can take in vereniging `a`, whose last entry is `entry`.
async fn writes(a: VerenigingId, entry: &Value) -> laravel::Result<Vec<(&'static str, Value)>> {
    let booking = memoriaal(a, "Via de client", 1_000).await?;
    let algemeen = a
        .scope(async || Ok(Kostenplaats::query().first_or_fail().await?.id))
        .await?;
    let relatie = json!({ "name": "Synthetische Sponsor", "kind": "sponsor", "iban": null });
    let cost = account(a, "4610").await?;
    Ok(vec![
        (
            "save_concept",
            json!({ "concept": { "kind": "memoriaal", "description": "Later" } }),
        ),
        ("post_booking", json!({ "booking": booking })),
        (
            "correct_entry",
            json!({ "entry": entry, "correction": {
                "reason": "Verkeerde rekening", "date": "2026-10-05", "description": "Correctie",
                "lines": booking["lines"],
            } }),
        ),
        (
            "create_subkostenplaats",
            json!({ "subkostenplaats": { "kostenplaats_id": algemeen, "name": "Lustrum" } }),
        ),
        ("create_relatie", json!({ "relatie": relatie })),
        ("update_relatie", json!({ "id": 1, "relatie": relatie })),
        (
            "book_bank_line",
            json!({ "line": 1, "booking": { "account": account(a, "8000").await?, "description": "Contributie" } }),
        ),
        ("decide_duplicate", json!({ "line": 1, "decision": "kept" })),
        (
            "approve_declaratie",
            json!({ "declaratie": 1, "approval": { "account": account(a, "4010").await?, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(a).await? } }),
        ),
        (
            "reject_declaratie",
            json!({ "declaratie": 1, "rejection": { "reason": "Geen bon" } }),
        ),
        ("book_congressus_invoice", json!({ "invoice": 1, "booking": {} })),
        ("skip_congressus_invoices", json!({ "skipping": { "invoices": [1] } })),
        (
            "upload_document",
            json!({ "file": sent("bon.png", &photo()), "entry": entry }),
        ),
        ("link_document", json!({ "document": 1, "entry": entry })),
        (
            "book_foreign_line",
            json!({ "line": 1, "booking": { "account": cost, "description": "Invoice 77", "cents": 1_137 } }),
        ),
        ("mark_bank_changes_seen", json!({ "line": 1 })),
        ("book_congressus_collection", json!({ "line": 1 })),
        ("write_off_congressus_invoice", json!({ "invoice": 1, "write_off": {} })),
        (
            "book_mollie_day",
            json!({ "on": "2026-09-15", "booking": { "rows": [{ "transaction": 1, "account": cost }] } }),
        ),
        (
            "book_mollie_settlement",
            json!({ "settlement": 1, "booking": { "account": cost } }),
        ),
        (
            "book_mollie_invoice",
            json!({ "invoice": 1, "booking": { "account": cost } }),
        ),
        ("mark_mollie_movement_handled", json!({ "movement": 1 })),
    ])
}

/// A file as a client sends it.
fn sent(name: &str, bytes: &[u8]) -> Value {
    json!({ "name": name, "content": STANDARD.encode(bytes) })
}

/// Calls `tool` once with its own idempotency key.
pub(crate) async fn write(app: &Application, token: &str, tool: &str, key: &str, arguments: &Value) -> TestResponse {
    let mut arguments = arguments.clone();
    arguments["idempotency_key"] = json!(key);
    use_tool(app, token, tool, arguments).await
}

/// The text of a tool error.
pub(crate) fn error(response: &TestResponse) -> String {
    refused(response);
    response.json()["result"]["content"][0]["text"]
        .as_str()
        .expect("an error text")
        .to_owned()
}

/// How many rows each written table holds in `a`.
async fn counts(a: VerenigingId) -> laravel::Result<[u64; 4]> {
    a.scope(async || {
        Ok([
            JournalEntry::query().count().await?,
            Concept::query().count().await?,
            Relatie::query().count().await?,
            Subkostenplaats::query().count().await?,
        ])
    })
    .await
}

// NOTE: ASVS 5.0 8.2.1 and decision 2 on #1135: a write tool allows what the policy of its page
// allows the role at the time of the call, whatever the token's scopes say.
#[laravel::test]
async fn each_write_tool_refuses_the_roles_its_page_refuses(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    book(&app, cast.id, &cast.pen, "Borrel", 1500).await?;
    let entry = json!(last_entry(cast.id).await?.id);
    let before = counts(cast.id).await?;

    for user in [&cast.aspirant, &cast.bestuurslid, &cast.kascommissie, &cast.lid] {
        let (token, _) = connect(cast.id, user, scopes(ALL)).await?;
        for (tool, arguments) in writes(cast.id, &entry).await? {
            let refusal = error(&write(&app, &token, tool, tool, &arguments).await);
            assert_eq!(
                refusal, "The user's role in this vereniging does not allow this.",
                "{tool}"
            );
        }
    }

    assert_eq!(counts(cast.id).await?, before);
    Ok(())
}

#[laravel::test]
async fn the_tool_list_offers_the_writes_of_the_role(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let listed = async |user: &User| -> laravel::Result<Vec<String>> {
        let (token, _) = connect(cast.id, user, scopes("boekhouding:schrijven")).await?;
        let response = rpc(&app, &token, "tools/list", json!({})).await;
        Ok(response.json()["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name").to_owned())
            .collect())
    };

    let mut every: Vec<_> = writes(cast.id, &json!(1))
        .await?
        .into_iter()
        .map(|(tool, _)| tool.to_owned())
        .collect();
    every.sort_unstable();
    assert_eq!(listed(&cast.pen).await?, every);
    for user in [&cast.aspirant, &cast.bestuurslid, &cast.kascommissie, &cast.lid] {
        assert!(listed(user).await?.is_empty());
    }
    Ok(())
}

// NOTE: MCP 2026-07-28 `server/tools.mdx`, "Tool annotations": a write tool changes the books, so
// it is not read-only; the idempotency key makes a repeated call harmless.
#[laravel::test]
async fn every_write_tool_says_what_it_changes(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, scopes("boekhouding:schrijven")).await?;

    let response = rpc(&app, &token, "tools/list", json!({})).await;

    let destructive = [
        "approve_declaratie",
        "skip_congressus_invoices",
        "decide_duplicate",
        "reject_declaratie",
        "update_relatie",
        "mark_bank_changes_seen",
        "mark_mollie_movement_handled",
    ];
    for tool in response.json()["result"]["tools"].as_array().expect("tools") {
        let name = tool["name"].as_str().expect("a name");
        let annotations = &tool["annotations"];
        assert_eq!(annotations["readOnlyHint"], json!(false), "{tool}");
        assert_eq!(annotations["idempotentHint"], json!(true), "{tool}");
        assert_eq!(annotations["openWorldHint"], json!(false), "{tool}");
        assert_eq!(
            annotations["destructiveHint"],
            json!(destructive.contains(&name)),
            "{tool}"
        );
        assert!(
            tool["inputSchema"]["required"]
                .as_array()
                .expect("required arguments")
                .contains(&json!("idempotency_key")),
            "{tool}"
        );
    }
    Ok(())
}

// NOTE: RFC 6750 section 3.1: a write needs the token's write scope, also for the penningmeester.
#[laravel::test]
async fn a_write_tool_asks_for_the_write_scope(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (token, _) = connect(cast.id, &cast.pen, Scopes::DEFAULT).await?;
    let booking = memoriaal(cast.id, "Zonder scope", 1_000).await?;

    let response = write(&app, &token, "post_booking", "zonder", &json!({ "booking": booking })).await;

    response.assert_status(403);
    let challenge = response.header("www-authenticate").expect("a challenge").to_owned();
    assert!(challenge.contains(r#"scope="boekhouding:schrijven""#), "{challenge}");
    assert_eq!(counts(cast.id).await?[0], 0);
    Ok(())
}

// NOTE: decision 1 on #1135: the entry shows "via <client>" and the audit record the grant; MCP
// 2026-07-28 `server/tools.mdx` lets a client retry, and a retried key posts once.
#[laravel::test]
async fn a_posted_booking_names_the_client_and_its_grant_and_posts_once(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let arguments = json!({ "booking": memoriaal(a, "Via de client", 1_250).await? });

    let first = content(&write(&app, &token, "post_booking", "boeking-1", &arguments).await);
    let again = content(&write(&app, &token, "post_booking", "boeking-1", &arguments).await);

    assert_eq!(first, again);
    let entry = last_entry(a).await?;
    assert_eq!(
        first,
        json!({ "id": entry.id, "number": entry.number, "link": format!("/boekingen/{}", entry.id) })
    );
    let grant = a
        .scope(async || {
            check_now().await?;
            assert_eq!(JournalEntry::query().count().await?, 1, "a retried key posts once");
            Ok(McpGrant::query().first_or_fail().await?.id)
        })
        .await?;
    assert_eq!(entry.mcp_grant_id, Some(grant));
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::JournalEntryPosted))
                .filter(AuditRecord::subject_id.eq(i64::from(entry.id)))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(audited.mcp_grant_id, Some(grant));
    app.get(format!("/boekingen/{}", entry.id))
        .acting_as(&cast.pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("entry.via", "Synthetische client");

    // An entry posted on the page names no client.
    book(&app, a, &cast.pen, "Op de pagina", 500).await?;
    let own = last_entry(a).await?;
    assert_eq!(own.mcp_grant_id, None);
    app.get(format!("/boekingen/{}", own.id))
        .acting_as(&cast.pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("entry.via", Value::Null);

    // A key belongs to the tool that used it first.
    let reused = error(
        &write(
            &app,
            &token,
            "save_concept",
            "boeking-1",
            &json!({ "concept": { "kind": "memoriaal" } }),
        )
        .await,
    );
    assert!(reused.contains("usedByAnotherTool"), "{reused}");
    let empty = error(&write(&app, &token, "post_booking", "", &arguments).await);
    assert!(empty.contains("idempotency_key"), "{empty}");
    Ok(())
}

// NOTE: ASVS 5.0 2.3.3: a key reused for other arguments is refused and books nothing, never
// answered with the first call's result; the same arguments in another order answer it.
#[laravel::test]
async fn a_key_reused_with_other_arguments_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let booking = memoriaal(a, "Via de client", 1_250).await?;
    let first = content(
        &write(
            &app,
            &token,
            "post_booking",
            "boeking-1",
            &json!({ "booking": booking }),
        )
        .await,
    );
    let before = counts(a).await?;

    let mut other = booking.clone();
    other["lines"][0]["debit"] = json!(2_500);
    other["lines"][1]["credit"] = json!(2_500);
    let refused = error(&write(&app, &token, "post_booking", "boeking-1", &json!({ "booking": other })).await);
    assert!(refused.contains("usedWithOtherArguments"), "{refused}");
    assert_eq!(counts(a).await?, before);

    // The same arguments, their members in another order and an absent option sent as null.
    let reordered: serde_json::Map<String, Value> = booking
        .as_object()
        .expect("an object")
        .iter()
        .rev()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let again = content(
        &write(
            &app,
            &token,
            "post_booking",
            "boeking-1",
            &json!({ "override_reason": null, "booking": reordered }),
        )
        .await,
    );
    assert_eq!(again, first);
    assert_eq!(counts(a).await?, before);

    // The key itself is kept as its SHA-256 only.
    let stored = a
        .scope(async || {
            db::query!("SELECT key_hash FROM mcp_writes")
                .select_as::<Vec<u8>>()
                .await
        })
        .await?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].len(), 32);
    assert_ne!(stored[0], b"boeking-1".to_vec());
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.15: a grant lives 90 days at most, so a write older than that can
// no longer be retried and goes.
#[laravel::test]
async fn writes_older_than_a_grant_lives_are_pruned(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let booking = json!({ "booking": memoriaal(a, "Via de client", 1_250).await? });
    content(&write(&app, &token, "post_booking", "oud", &booking).await);
    content(&write(&app, &token, "post_booking", "nieuw", &booking).await);
    a.scope(async || {
        db::query!(
            "UPDATE mcp_writes SET created_at = now() - interval '91 days' WHERE id = (SELECT min(id) FROM mcp_writes)"
        )
        .statement()
        .await
    })
    .await?;

    writes::prune().await?;

    let left = a
        .scope(async || db::query!("SELECT count(*) FROM mcp_writes").scalar::<i64>().await)
        .await?;
    assert_eq!(left, Some(1));
    app.command("schedule:list -v")
        .await
        .assert_successful()
        .assert_output_contains("mcp-writes-prune");
    Ok(())
}

// NOTE: people decide, OpenCash reminds (the owner's answer on #391; #1140): a client confirms a
// budget warning with a reason, which the entry keeps.
#[laravel::test]
async fn a_booking_past_the_begroting_waits_for_a_reason(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let borrel = a
        .scope(async || {
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
            let boekjaar = Boekjaar::query().first_or_fail().await?.id;
            let mut begroting = Begroting::add(&cast.pen, boekjaar, "Begroting", None).await?;
            let zero = Amount::new(0).expect("an amount");
            let lasten = Amount::new(10_000).expect("an amount");
            begroting
                .set(
                    &cast.pen,
                    &HashMap::from([(borrel, (zero, lasten))]),
                    &HashMap::new(),
                    zero,
                )
                .await?;
            Ok(borrel)
        })
        .await?;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let mut booking = memoriaal(a, "Borrel", 9_000).await?;
    booking["lines"][0]["kostenplaats"] = json!(borrel);

    let warned = error(&write(&app, &token, "post_booking", "borrel", &json!({ "booking": booking })).await);

    assert!(warned.contains("override_reason"), "{warned}");
    assert!(warned.contains("210"), "{warned}");
    assert_eq!(counts(a).await?[0], 0, "nothing is posted");
    let blank = json!({ "booking": booking, "override_reason": "  " });
    error(&write(&app, &token, "post_booking", "borrel", &blank).await);

    let confirmed = json!({ "booking": booking, "override_reason": "Lustrumborrel, besloten door het bestuur" });
    content(&write(&app, &token, "post_booking", "borrel", &confirmed).await);
    let entry = last_entry(a).await?;
    let reason = a.scope(async || entry.decrypt_reason().await).await?;
    assert_eq!(reason.as_deref(), Some("Lustrumborrel, besloten door het bestuur"));
    Ok(())
}

// NOTE: ASVS 5.0 8.4.1: an id of another vereniging finds nothing, and nothing of it changes.
#[laravel::test]
async fn the_write_tools_change_nothing_of_another_vereniging(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let a = Cast::new(&app, "A").await?;
    let (b, b_pen) = imported(&app, "B", 1).await?;
    book(&app, b, &b_pen, "Geheim van B", 77_731).await?;
    let b_entry = last_entry(b).await?.id;
    let b_relatie = add(&app, &b_pen, b, "Relatie van B").await?;
    let b_line = lines(b).await?[0].id;
    let b_member = b.scope(async || crate::verenigingen::member("lidb").await).await?;
    submit(&app, b, &b_member, 42_017, 3).await.assert_redirect();
    let b_declaratie = last(b).await?.id;
    let b_document = last(b).await?.document_id;
    let b_kostenplaats = b
        .scope(async || Ok(Kostenplaats::query().first_or_fail().await?.id))
        .await?;
    let before = counts(b).await?;
    let (token, _) = connect(a.id, &a.pen, scopes(ALL)).await?;

    for (tool, arguments) in writes(a.id, &json!(b_entry)).await? {
        let mut arguments = arguments;
        match tool {
            "update_relatie" => arguments["id"] = json!(b_relatie),
            "book_bank_line" | "decide_duplicate" => arguments["line"] = json!(b_line),
            "approve_declaratie" | "reject_declaratie" => arguments["declaratie"] = json!(b_declaratie),
            "create_subkostenplaats" => arguments["subkostenplaats"]["kostenplaats_id"] = json!(b_kostenplaats),
            "link_document" => arguments["document"] = json!(b_document),
            "correct_entry" | "upload_document" => {}
            _ => continue,
        }
        let refusal = error(&write(&app, &token, tool, tool, &arguments).await);
        assert!(!refusal.contains("van B"), "{tool}: {refusal}");
    }

    assert_eq!(counts(b).await?, before);
    b.scope(async || {
        assert_eq!(
            Declaratie::find_or_fail(b_declaratie).await?.status,
            DeclaratieStatus::Ingediend
        );
        assert!(BankLine::find_or_fail(b_line).await?.journal_entry_id.is_none());
        assert_eq!(
            Document::query().count().await?,
            1,
            "only the receipt of B's declaratie"
        );
        assert_eq!(
            Relatie::find_or_fail(b_relatie).await?.decrypt_name().await?,
            "Relatie van B"
        );
        Ok(())
    })
    .await
}

// NOTE: decision 2 on #1135: a client approves or rejects declaraties for the penningmeester, never
// one of the penningmeester's own.
#[laravel::test]
async fn the_penningmeester_decides_declaraties_but_never_their_own(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let cost = account(a, "4010").await?;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let (bar, gala) = a
        .scope(async || {
            BtwStatus::set(&cast.pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Vereniging::set_subkostenplaatsen(&cast.pen, true).await?;
            let bar = Kostenplaats::seed(a, 230, "Bar").await?.id;
            let gala = Subkostenplaats::add(&cast.pen, bar, "Gala").await?.id;
            Ok((bar, gala))
        })
        .await?;
    let approval = json!({ "account": cost, "kind": "aankoop", "kostenplaats": bar, "subkostenplaats": gala,
                           "btw": "geen" });

    submit(&app, a, &cast.lid, 3_495, 7).await.assert_redirect();
    let approved = last(a).await?.id;
    // NOTE: owner, 2026-12-20 (#1287): nothing stands in for a kostenplaats, subkostenplaats or btw
    // the penningmeester did not choose.
    for (field, key) in [
        ("kostenplaats", "zonder-kp"),
        ("subkostenplaats", "zonder-sub"),
        ("btw", "zonder-btw"),
    ] {
        let mut unchosen = approval.clone();
        unchosen.as_object_mut().expect("an object").remove(field);
        let arguments = json!({ "declaratie": approved, "approval": unchosen });
        let invalid = error(&write(&app, &token, "approve_declaratie", key, &arguments).await);
        assert!(invalid.contains(field), "{field}: {invalid}");
    }
    let decided = content(
        &write(
            &app,
            &token,
            "approve_declaratie",
            "goedkeuren",
            &json!({ "declaratie": approved, "approval": approval }),
        )
        .await,
    );
    let entry = last_entry(a).await?;
    assert_eq!(
        decided,
        json!({ "id": approved, "status": "goedgekeurd", "entry": entry.id })
    );
    assert!(entry.mcp_grant_id.is_some());

    submit(&app, a, &cast.lid, 1_200, 8).await.assert_redirect();
    let rejected = last(a).await?.id;
    let arguments = json!({ "declaratie": rejected, "rejection": { "reason": "Geen bon" } });
    content(&write(&app, &token, "reject_declaratie", "afwijzen", &arguments).await);

    submit(&app, a, &cast.pen, 2_000, 9).await.assert_redirect();
    let own = last(a).await?.id;
    for (tool, arguments) in [
        ("approve_declaratie", json!({ "declaratie": own, "approval": approval })),
        (
            "reject_declaratie",
            json!({ "declaratie": own, "rejection": { "reason": "Eigen" } }),
        ),
    ] {
        let refusal = error(&write(&app, &token, tool, tool, &arguments).await);
        assert!(refusal.contains("own declaratie"), "{tool}: {refusal}");
    }

    a.scope(async || {
        let status = async |id| Ok::<_, laravel::Error>(Declaratie::find_or_fail(id).await?.status);
        assert_eq!(status(approved).await?, DeclaratieStatus::Goedgekeurd);
        assert_eq!(status(rejected).await?, DeclaratieStatus::Afgewezen);
        assert_eq!(status(own).await?, DeclaratieStatus::Ingediend);
        let approvals = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::DeclaratieApproved))
            .filter(AuditRecord::mcp_grant_id.is_not_null())
            .count()
            .await?;
        assert_eq!(approvals, 1);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_penningmeester_keeps_relaties_concepts_subkostenplaatsen_and_corrections(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    book(&app, a, &cast.pen, "Borrel", 1_500).await?;
    let entry = json!(last_entry(a).await?.id);
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;
    let calls = writes(a, &entry).await?;
    let arguments = |tool: &str| calls.iter().find(|(name, _)| *name == tool).expect("a tool").1.clone();

    let concept = content(&write(&app, &token, "save_concept", "concept", &arguments("save_concept")).await);
    let relatie = content(&write(&app, &token, "create_relatie", "relatie", &arguments("create_relatie")).await);
    let mut change = arguments("update_relatie");
    change["id"] = relatie["id"].clone();
    change["relatie"]["name"] = json!("Synthetische Sponsor BV");
    content(&write(&app, &token, "update_relatie", "wijzigen", &change).await);
    let sub = content(
        &write(
            &app,
            &token,
            "create_subkostenplaats",
            "sub",
            &arguments("create_subkostenplaats"),
        )
        .await,
    );
    let corrected = content(&write(&app, &token, "correct_entry", "correctie", &arguments("correct_entry")).await);
    let invalid = error(
        &write(
            &app,
            &token,
            "create_relatie",
            "leeg",
            &json!({ "relatie": { "name": "", "kind": "sponsor" } }),
        )
        .await,
    );

    assert!(invalid.contains("required"), "{invalid}");
    assert_eq!(
        concept["link"],
        json!(format!("/boekingen/nieuw?concept={}", concept["id"]))
    );
    assert_eq!(sub["number"], json!(1));
    a.scope(async || {
        check_now().await?;
        let id: RelatieId = serde_json::from_value(relatie["id"].clone())?;
        assert_eq!(
            Relatie::find_or_fail(id).await?.decrypt_name().await?,
            "Synthetische Sponsor BV"
        );
        let corrected =
            JournalEntry::find_or_fail(serde_json::from_value::<JournalEntryId>(corrected["id"].clone())?).await?;
        assert_eq!(corrected.corrects, Some(serde_json::from_value(entry.clone())?));
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 6: a bank line of Te verwerken books once; a possible duplicate is the
// penningmeester's decision (#564).
#[laravel::test]
async fn the_penningmeester_books_and_decides_bank_lines(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let line = lines(a).await?[0].id;
    let (token, _) = connect(a, &pen, scopes(ALL)).await?;
    let arguments = json!({
        "line": line,
        "booking": { "account": number(a, "8000").await?, "description": "Contributie lid" },
    });

    let booked = content(&write(&app, &token, "book_bank_line", "lijn", &arguments).await);
    let again = error(&write(&app, &token, "book_bank_line", "lijn-opnieuw", &arguments).await);

    assert_eq!(again, "Refused: the bank line has its entry already.");
    let stored = a
        .scope(async || BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await)
        .await?;
    assert_eq!(json!(stored.journal_entry_id), booked["id"]);

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_decides_a_possible_duplicate(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (b, b_pen, [first, _]) = with_possible_duplicates(&app).await?;
    let (token, _) = connect(b, &b_pen, scopes(ALL)).await?;
    let decided = content(
        &write(
            &app,
            &token,
            "decide_duplicate",
            "dubbel",
            &json!({ "line": first, "decision": "confirmed" }),
        )
        .await,
    );
    assert_eq!(decided, json!({ "line": first, "decision": "confirmed" }));
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: every member hands in a declaratie with its receipt, which the
// form reads as it reads an upload; a retried key hands it in once.
#[laravel::test]
async fn a_member_hands_in_a_declaratie_with_its_receipt(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (token, _) = connect(a, &cast.lid, scopes("declaraties")).await?;
    let declaratie = json!({
        "date": "2026-10-05",
        "cents": 3_495,
        "description": "Boodschappen borrel",
        "iban": crate::bank_import::iban(7),
        "holder": "Synthetisch Lid",
        "late_reason": "Bon pas later gevonden",
    });
    let arguments = json!({ "declaratie": declaratie, "receipt": sent("bon.png", &photo()) });

    let first = content(&write(&app, &token, "submit_declaratie", "bon", &arguments).await);
    let again = content(&write(&app, &token, "submit_declaratie", "bon", &arguments).await);

    assert_eq!(first, again);
    let handed_in = last(a).await?;
    assert_eq!(
        first,
        json!({ "id": handed_in.id, "status": "ingediend", "link": format!("/declaraties/{}", handed_in.id) })
    );
    assert_eq!((handed_in.submitted_by, handed_in.cents.get()), (cast.lid.id, 3_495));
    assert!(handed_in.document_id.is_some());
    a.scope(async || {
        assert_eq!(Declaratie::query().count().await?, 1, "a retried key hands in once");
        Ok(())
    })
    .await?;

    for (receipt, refusal) in [
        (
            json!({ "name": "bon.xml", "content": STANDARD.encode("<?xml version=\"1.0\"?><a/>") }),
            "documentKind",
        ),
        (json!({ "name": "bon.png", "content": "geen base64!" }), "base64"),
        (sent("bon.png", &vec![0; 10 * 1024 * 1024 + 1]), "documentSize"),
    ] {
        let arguments = json!({ "declaratie": declaratie, "receipt": receipt });
        let error = error(&write(&app, &token, "submit_declaratie", refusal, &arguments).await);
        assert!(error.contains(refusal), "{error}");
    }
    let mut without = declaratie.clone();
    without["iban"] = json!("NL00 FOUT");
    let error = error(
        &write(
            &app,
            &token,
            "submit_declaratie",
            "iban",
            &json!({ "declaratie": without, "receipt": sent("bon.png", &photo()) }),
        )
        .await,
    );
    assert!(error.contains("iban"), "{error}");
    a.scope(async || {
        assert_eq!(Declaratie::query().count().await?, 1);
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.7: a document is kept with an entry or waits in Te koppelen until
// someone who books links it; the booking right decides both.
#[laravel::test]
async fn the_penningmeester_uploads_and_links_documents(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    book(&app, a, &cast.pen, "Borrel", 1_500).await?;
    let entry = last_entry(a).await?.id;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;

    let waiting = content(
        &write(
            &app,
            &token,
            "upload_document",
            "los",
            &json!({ "file": sent("factuur.png", &photo()) }),
        )
        .await,
    );
    let linked = content(
        &write(
            &app,
            &token,
            "link_document",
            "koppelen",
            &json!({ "document": waiting["id"], "entry": entry }),
        )
        .await,
    );
    let attached = content(
        &write(
            &app,
            &token,
            "upload_document",
            "bij-boeking",
            &json!({ "file": sent("bon.png", &photo()), "entry": entry }),
        )
        .await,
    );
    let again = error(
        &write(
            &app,
            &token,
            "link_document",
            "nog-eens",
            &json!({ "document": waiting["id"], "entry": entry }),
        )
        .await,
    );
    let unread = error(
        &write(
            &app,
            &token,
            "upload_document",
            "tekst",
            &json!({ "file": sent("notitie.txt", b"geen document") }),
        )
        .await,
    );

    assert_eq!(linked, json!({ "id": waiting["id"], "entry": entry }));
    assert_eq!(attached["entry"], json!(entry));
    assert!(again.contains("Refused"), "{again}");
    assert!(unread.contains("documentKind"), "{unread}");
    a.scope(async || {
        let linked = Document::query()
            .filter(Document::journal_entry_id.eq(entry))
            .count()
            .await?;
        assert_eq!(linked, 2);
        Ok(())
    })
    .await
}

fn tight_upload_limit() -> Application {
    app::testing::configure()
        .with_envs([("DOCUMENT_UPLOAD_LIMIT_PER_USER", "3")])
        .create()
}

// NOTE: ASVS 5.0 2.4.1: one hourly limit per user covers uploads on the web and over MCP.
#[laravel::test(app = tight_upload_limit)]
async fn uploads_on_the_web_and_over_mcp_share_one_hourly_limit(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (token, _) = connect(a, &cast.pen, scopes(ALL)).await?;

    app.post("/documenten")
        .acting_as(&cast.pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(photo(), "een.png"))
        .attach("files[]", Attachment::from_data(photo(), "twee.png"))
        .await
        .assert_redirect();
    content(
        &write(
            &app,
            &token,
            "upload_document",
            "drie",
            &json!({ "file": sent("drie.png", &photo()) }),
        )
        .await,
    );
    error(
        &write(
            &app,
            &token,
            "upload_document",
            "vier",
            &json!({ "file": sent("vier.png", &photo()) }),
        )
        .await,
    );
    app.post("/documenten")
        .acting_as(&cast.pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(photo(), "vijf.png"))
        .await
        .assert_status(429);
    assert_eq!(a.scope(async || Document::query().count().await).await?, 3);

    Ok(())
}
