// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::audit_anchors::{self, AnchorError, Chain};
use app::config::database::{ADMIN_CONNECTION, MIGRATIONS_CONNECTION};
use app::config::services::OpenBao;
use app::encryption;
use app::models::{AuditAction, AuditRecord, Grant, Invitation, Role, TENANT_TABLES, UserId, Vereniging, VerenigingId};
use laravel::db;
use laravel::http::client;
use laravel::task;
use laravel::testing::prelude::*;
use serde_json::json;

use super::database::{unique_id, with_own_database};
use super::deletion::liquidated;
use super::encryption::{bao, periodic_token, server_policy};
use super::verenigingen::{give_role, member, vereniging};

async fn records() -> laravel::Result<Vec<(Option<UserId>, AuditAction, i64)>> {
    let records = AuditRecord::query().order_by(AuditRecord::id.asc()).get().await?;

    Ok(records
        .into_iter()
        .map(|r| (r.actor_id, r.action, r.subject_id))
        .collect())
}

#[laravel::test]
async fn every_role_change_writes_a_record(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let first = pen.role().await?.expect("a role").id;
        let (one, two) = (member("one").await?, member("two").await?);
        let role_one = give_role(&pen, one.id, Grant::Bestuur).await?.id;
        let role_two = give_role(&pen, two.id, Grant::Bestuur).await?.id;
        Role::set_may_book(&pen, one.id, true).await?;
        Role::set_may_book(&pen, one.id, false).await?;
        Role::propose_penningmeester(&two, one.id).await?;
        Role::confirm_penningmeester(&pen, one.id).await?;
        let penningmeester = one.role().await?.expect("a role").id;
        let aspirant = Role::change(&pen, two.id, Grant::AspirantPenningmeester).await?.id;
        Role::revoke(&pen, two.id).await?;
        let invitation = async |user: UserId| -> laravel::Result<i64> {
            let sent = Invitation::query()
                .filter(Invitation::user_id.eq(user))
                .first_or_fail()
                .await?;
            Ok(sent.id.into())
        };

        let by = |actor: &app::models::User| Some(actor.id);
        assert_eq!(
            records().await?,
            [
                (None, AuditAction::InvitationSent, invitation(pen.id).await?),
                (None, AuditAction::RoleGranted, first),
                (by(&pen), AuditAction::InvitationSent, invitation(one.id).await?),
                (by(&pen), AuditAction::RoleGranted, role_one),
                (by(&pen), AuditAction::InvitationSent, invitation(two.id).await?),
                (by(&pen), AuditAction::RoleGranted, role_two),
                (by(&pen), AuditAction::BookingAllowed, role_one),
                (by(&pen), AuditAction::BookingWithdrawn, role_one),
                (by(&two), AuditAction::PenningmeesterProposed, role_one),
                (by(&pen), AuditAction::SessionsEnded, one.id.into()),
                (by(&pen), AuditAction::PenningmeesterConfirmed, penningmeester),
                (by(&pen), AuditAction::SessionsEnded, two.id.into()),
                (by(&pen), AuditAction::RoleChanged, aspirant),
                (by(&pen), AuditAction::SessionsEnded, two.id.into()),
                (by(&pen), AuditAction::RoleRevoked, aspirant),
            ]
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_change_and_its_record_commit_or_roll_back_together(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let one = a.scope(async || member("one").await).await?;

    let rolled_back = a
        .scope(async || {
            give_role(&pen, one.id, Grant::Bestuur).await?;
            Err::<(), _>(laravel::abort(500))
        })
        .await;
    assert!(rolled_back.is_err());
    let refused = a.scope(async || Role::set_may_book(&one, one.id, true).await).await;
    assert_eq!(refused.unwrap_err().status(), 403);
    let missing = a.scope(async || Role::propose_penningmeester(&pen, one.id).await).await;
    assert_eq!(missing.unwrap_err().status(), 404);

    a.scope(async || {
        assert!(one.role().await?.is_none());
        assert_eq!(
            records().await?.len(),
            2,
            "only the records of the first penningmeester's role and invitation"
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_database_refuses_to_change_or_remove_a_record(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    // The app's user may not truncate at all; the trigger refuses its owner too.
    for (statement, refusal) in [
        ("UPDATE audit_records SET subject_id = 0", "append-only"),
        ("DELETE FROM audit_records", "append-only"),
        ("TRUNCATE audit_records", "permission denied"),
        ("SET LOCAL ROLE opencash_owner; TRUNCATE audit_records", "append-only"),
    ] {
        let refused = a.scope(async || run(statement).await).await;
        assert!(refused.unwrap_err().to_string().contains(refusal), "{statement}");
    }
    let forged = a
        .scope(async || {
            db::query!("INSERT INTO audit_records (seq, action, subject_id, hash) VALUES (1, 'role_granted', 1, '')")
                .insert()
                .await?;
            db::query!("SELECT seq, hash <> '' FROM audit_records ORDER BY seq")
                .select_as::<(i64, bool)>()
                .await
        })
        .await?;
    assert_eq!(
        forged,
        [(1, true), (2, true), (3, true)],
        "the trigger numbers and hashes every insert"
    );

    Ok(())
}

/// The records name people and rows by id, so erasing a person's data leaves the chain whole.
#[laravel::test]
async fn a_record_holds_ids_and_no_personal_data(_app: Application) -> laravel::Result<()> {
    let columns = db::query!(
        "SELECT column_name::text || ' ' || data_type::text FROM information_schema.columns
         WHERE table_name = 'audit_records' ORDER BY ordinal_position"
    )
    .select_as::<String>()
    .await?;

    assert_eq!(
        columns,
        [
            "id bigint",
            "vereniging_id bigint",
            "seq bigint",
            "at timestamp with time zone",
            "actor_id bigint",
            "action text",
            "subject_id bigint",
            "hash bytea",
            "source text",
            "mcp_grant_id bigint",
        ]
    );

    Ok(())
}

async fn run(sql: &'static str) -> laravel::Result<()> {
    db::transaction(async |tx| tx.query(sql).unprepared().await.map(drop)).await
}

/// Alters the chain as the owner of the tables would; the app's user cannot (`database.rs`).
async fn tamper(vereniging: VerenigingId, sql: &'static str) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            run("SET LOCAL ROLE opencash_owner").await?;
            run("ALTER TABLE audit_records DISABLE TRIGGER append_only").await?;
            run(sql).await?;
            run("ALTER TABLE audit_records ENABLE TRIGGER append_only").await?;
            run("SET LOCAL ROLE opencash").await
        })
        .await
}

#[laravel::test]
async fn the_check_reports_the_first_broken_link(app: Application) -> laravel::Result<()> {
    let superuser = db::query!("SELECT rolsuper FROM pg_roles WHERE rolname = current_user")
        .scalar::<bool>()
        .await?;
    assert_eq!(
        superuser,
        Some(false),
        "the owner of the tables alters them, no superuser"
    );

    let mut cases = Vec::new();
    for (name, sql, broken) in [
        (
            "altered",
            "UPDATE audit_records SET subject_id = subject_id + 1 WHERE seq = 2",
            2,
        ),
        (
            "altered and hashed again",
            "UPDATE audit_records SET subject_id = 0 WHERE seq = 2;
             UPDATE audit_records a SET hash = audit_hash((SELECT hash FROM audit_records WHERE seq = 1), a)
             WHERE seq = 2",
            3,
        ),
        ("removed", "DELETE FROM audit_records WHERE seq = 2", 3),
        ("moved", "UPDATE audit_records SET seq = 9 WHERE seq = 3", 4),
    ] {
        let (id, pen) = vereniging(&app, name).await?;
        id.scope(async || {
            for name in ["one", "two", "three"] {
                give_role(&pen, member(name).await?.id, Grant::Bestuur).await?;
            }

            Ok(())
        })
        .await?;
        cases.push((id, sql, broken));
    }
    let id = cases[0].0.to_string();
    app.command_args(["audit:verify", &id])
        .await
        .assert_successful()
        .assert_error_output_contains("holds 8 intact records");

    for (id, sql, broken) in cases {
        tamper(id, sql).await?;
        app.command_args(["audit:verify", &id.to_string()])
            .await
            .assert_failed()
            .assert_error_output_contains(&format!("breaks at record {broken}."));
    }

    Ok(())
}

/// Makes the next vereniging take a random id, as the anchors of every test share the run's OpenBao
/// and the ids repeat across the test database copies.
async fn random_vereniging_id() -> laravel::Result<()> {
    run("SET LOCAL ROLE opencash_owner").await?;
    run("SELECT setval('verenigingen_id_seq', 1000000 + floor(random() * 1e12)::bigint)").await?;
    run("SET LOCAL ROLE opencash").await
}

// NOTE: OWASP ASVS 5.0 16.4.2: the owner of the tables removes the newest records, or removes them
// and lets new ones take their numbers; the anchor in OpenBao shows both.
#[laravel::test]
async fn a_removed_tail_fails_against_its_anchor(app: Application) -> laravel::Result<()> {
    random_vereniging_id().await?;
    let (id, pen) = vereniging(&app, "Tail").await?;
    let grant = async |name: &str| {
        id.scope(async || give_role(&pen, member(name).await?.id, Grant::Bestuur).await.map(drop))
            .await
    };
    for name in ["one", "two", "three"] {
        grant(name).await?;
    }
    let anchored = audit_anchors::anchor(Chain::Vereniging(id)).await?;
    assert_eq!(
        (anchored.records, anchored.head_seq, anchored.broken),
        (8, Some(8), None)
    );
    app.command_args(["audit:verify", &id.to_string()])
        .await
        .assert_successful()
        .assert_error_output_contains("holds 8 intact records");

    tamper(id, "DELETE FROM audit_records WHERE seq > 6").await?;
    app.command_args(["audit:verify", &id.to_string()])
        .await
        .assert_failed()
        .assert_error_output_contains("breaks at record 8.");

    // The new record takes number 7, and the anchored record 8 is still missing.
    grant("four").await?;
    app.command_args(["audit:verify", &id.to_string()])
        .await
        .assert_failed()
        .assert_error_output_contains("breaks at record 8.");
    let refused = audit_anchors::anchor(Chain::Vereniging(id)).await.unwrap_err();
    assert!(
        matches!(refused.downcast_ref::<AnchorError>(), Some(AnchorError::Broken(_, 8))),
        "{refused:?}"
    );

    Ok(())
}

#[laravel::test]
async fn an_anchor_is_added_only_when_the_head_moved(app: Application) -> laravel::Result<()> {
    random_vereniging_id().await?;
    let (id, pen) = vereniging(&app, "Moved").await?;
    let chain = Chain::Vereniging(id);
    let first = audit_anchors::anchor(chain).await?;
    audit_anchors::anchor(chain).await?;
    id.scope(async || give_role(&pen, member("one").await?.id, Grant::Bestuur).await.map(drop))
        .await?;
    let second = audit_anchors::anchor(chain).await?;

    let listed = bao("GET", &format!("audit-anchors/{chain}/?list=true"), json!({})).await?;
    let keys = listed.json::<serde_json::Value>()?["data"]["keys"].clone();
    let expected = [&first, &second].map(|c| {
        format!(
            "{}-{}",
            c.head_seq.expect("a head"),
            c.head_hash.as_deref().expect("a head")
        )
    });
    assert_eq!(keys, json!(expected));

    Ok(())
}

/// Runs `sql` in one transaction as the owner of the tables, on its own connection.
async fn as_owner(sql: String) -> laravel::Result<()> {
    db::using_connection(MIGRATIONS_CONNECTION, async {
        db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql.as_str())).unprepared().await.map(drop)).await
    })
    .await
}

/// Appends a record to the admin chain, as the admin area does.
async fn admin_record(action: &str) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action)
             VALUES ('synthetic-sub', 'support', {action})"
        )
        .statement()
        .await
        .map(drop)
    })
    .await
}

// NOTE: OWASP ASVS 5.0 16.4.2: the admin chain is anchored the same way. The check runs as the
// admin's user, so the records it reads are committed in a database of the test's own.
#[laravel::test]
async fn a_removed_tail_of_the_admin_chain_fails_against_its_anchor(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_removed_tail_of_the_admin_chain", 4, &[], async |_| {
        for _ in 0..3 {
            admin_record("signed_in").await?;
        }
        let anchored = audit_anchors::anchor(Chain::Admin).await?;
        assert_eq!(anchored.broken, None);
        let head = anchored.head_seq.expect("a head");

        as_owner(
            "ALTER TABLE admin_audit_records NO FORCE ROW LEVEL SECURITY;
             ALTER TABLE admin_audit_records DISABLE TRIGGER append_only;
             DELETE FROM admin_audit_records WHERE seq = (SELECT max(seq) FROM admin_audit_records);
             ALTER TABLE admin_audit_records ENABLE TRIGGER append_only;
             ALTER TABLE admin_audit_records FORCE ROW LEVEL SECURITY"
                .to_owned(),
        )
        .await?;

        assert_eq!(audit_anchors::check(Chain::Admin).await?.broken, Some(head));

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 13.2.2 (#1435): only the admin's user lists the verenigingen and reads the
// admin chain; a tenant request runs as the app's user.
#[laravel::test]
async fn only_the_admin_user_runs_the_platform_wide_checks(_app: Application) -> laravel::Result<()> {
    for (function, sql) in [
        ("audited_verenigingen()", "SELECT audited_verenigingen()"),
        (
            "admin_audit_chain_check(jsonb)",
            "SELECT * FROM admin_audit_chain_check('[]')",
        ),
        (
            "departed_verenigingen(jsonb)",
            "SELECT * FROM departed_verenigingen('[]')",
        ),
    ] {
        let refused = db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql)).unprepared().await.map(drop))
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{sql}: {refused}");
        let admin = db::query!("SELECT has_function_privilege('opencash_admin', {function}, 'EXECUTE')")
            .scalar::<bool>()
            .await?;
        assert_eq!(admin, Some(true), "{function}");
    }

    Ok(())
}

// NOTE: OpenBao 2.7 policies: `create` writes a path that does not exist yet, and writing one that
// does needs `update`; the app's policy has neither `update` nor `delete` on an anchor.
#[laravel::test]
async fn the_apps_token_cannot_change_or_remove_an_anchor(_app: Application) -> laravel::Result<()> {
    server_policy("opencash-app").await?;
    let token = periodic_token(&["opencash-app"]).await?;
    let address = laravel::config().section::<OpenBao>().address.clone();
    let anchor = format!(
        "{address}/v1/audit-anchors/policy-test-{}/1-00",
        db::query!("SELECT floor(random() * 1e12)::bigint")
            .scalar::<i64>()
            .await?
            .expect("a number")
    );

    let status = |response: client::Response| response.status().as_u16();
    let created = client::post(&anchor).token(&token).json(json!({ "seq": 1 })).await?;
    assert_eq!(status(created), 204);
    let overwritten = client::post(&anchor).token(&token).json(json!({ "seq": 2 })).await?;
    assert_eq!(status(overwritten), 403);
    let deleted = client::delete(&anchor).token(&token).await?;
    assert_eq!(status(deleted), 403);
    let read = client::get(&anchor).token(&token).await?;
    assert_eq!(status(read), 403);
    // The hourly run lists the chains at the top of the engine (#1428).
    let chains = client::get(format!("{address}/v1/audit-anchors/?list=true"))
        .token(&token)
        .await?;
    assert_eq!(status(chains), 200);

    Ok(())
}

/// The other tests run in one open transaction; this one commits writers on four connections.
#[laravel::test]
async fn concurrent_writers_of_a_vereniging_make_one_chain(app: Application) -> laravel::Result<()> {
    let a: VerenigingId = "1".parse().expect("an id");

    with_own_database(
        &app,
        "concurrent_writers_of_a_vereniging_make_one_chain",
        4,
        &[],
        async |own| {
            let before = a.scope(async || db::table("audit_records").count().await).await?;
            // Each writer holds its transaction open, so the others insert while it runs.
            let write = async |subject| {
                a.scope(async || {
                    AuditRecord::write(None, AuditAction::RoleGranted, subject, None).await?;
                    db::query!("SELECT pg_sleep(0.2)").statement().await.map(drop)
                })
                .await
            };
            task::try_join!(write(1), write(2), write(3), write(4))?;

            let (count, last) = a
                .scope(async || {
                    let count = db::table("audit_records").count().await?;
                    let last = db::query!("SELECT max(seq) FROM audit_records")
                        .scalar::<Option<i64>>()
                        .await?;

                    Ok((count, last.flatten()))
                })
                .await?;
            assert_eq!(count, before + 4);
            assert_eq!(last, i64::try_from(count).ok());
            own.command_args(["audit:verify", "1"]).await.assert_successful();

            Ok(())
        },
    )
    .await
}

/// Removes every row of `vereniging` as the owner of the tables could, outside the exit flow.
async fn remove_directly(vereniging: VerenigingId) -> laravel::Result<()> {
    let tables: Vec<&str> = TENANT_TABLES.iter().copied().chain(["verenigingen"]).collect();
    let mut sql = String::new();
    for table in &tables {
        sql += &format!("ALTER TABLE {table} NO FORCE ROW LEVEL SECURITY; ALTER TABLE {table} DISABLE TRIGGER USER;");
    }
    for table in TENANT_TABLES {
        sql += &format!("DELETE FROM {table} WHERE vereniging_id = {vereniging};");
    }
    // The deferred checks of the deletes run before a table may change again.
    sql += &format!("DELETE FROM verenigingen WHERE id = {vereniging}; SET CONSTRAINTS ALL IMMEDIATE;");
    for table in &tables {
        sql += &format!("ALTER TABLE {table} ENABLE TRIGGER USER; ALTER TABLE {table} FORCE ROW LEVEL SECURITY;");
    }

    as_owner(sql).await
}

// NOTE: OWASP ASVS 5.0 16.4.2 (#1428, #1435): a vereniging leaves only through the exit or rejection
// deletion. One whose rows went another way fails the run, also when the owner of the tables adds a
// key_deleted record to the admin chain, as long as its Transit key is still in OpenBao.
#[laravel::test]
async fn an_anchored_vereniging_removed_outside_the_exit_flow_fails_the_run(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "an_anchored_vereniging_removed_outside", 4, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        own.command_args(["vereniging:create", "Weg", "Pen", "weg@example.test", "2026-09-01"])
            .await
            .assert_successful();
        let id: VerenigingId = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a vereniging");
        assert!(audit_anchors::anchor(Chain::Vereniging(id)).await?.records > 0);
        assert!(!audit_anchors::vanished().await?.contains(&id), "it still exists");

        remove_directly(id).await?;
        assert!(id.scope(async || Vereniging::find(id).await).await?.is_none());
        // The hourly run fails with AnchorError::Vanished for each id this lists; the run itself
        // would anchor every vereniging of the database, whose ids other tests share.
        assert!(audit_anchors::vanished().await?.contains(&id));

        // Only the exit deletion's definer function writes this record; the owner of the tables
        // can write the same, chained by the table's own trigger.
        as_owner(format!(
            "ALTER TABLE admin_audit_records NO FORCE ROW LEVEL SECURITY;
             INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
             VALUES ('exit.delete', 'schedule', 'key_deleted', {id});
             ALTER TABLE admin_audit_records FORCE ROW LEVEL SECURITY"
        ))
        .await?;
        assert!(
            audit_anchors::vanished().await?.contains(&id),
            "its key is still in OpenBao"
        );

        encryption::delete_key(id).await?;
        assert!(!audit_anchors::vanished().await?.contains(&id));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn an_anchored_vereniging_removed_by_the_exit_flow_passes(app: Application) -> laravel::Result<()> {
    with_own_database(
        &app,
        "an_anchored_vereniging_removed_by_the_exit_flow",
        4,
        &[],
        async |own| {
            let gone = liquidated(own).await?;
            let anchored = audit_anchors::anchor(Chain::Vereniging(gone)).await?;
            assert!(anchored.records > 0, "the chain has records to anchor");

            Vereniging::delete_departed().await?;

            assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_none());
            assert!(!audit_anchors::vanished().await?.contains(&gone));

            Ok(())
        },
    )
    .await
}
