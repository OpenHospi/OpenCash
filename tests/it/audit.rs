// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{AuditAction, AuditRecord, Grant, Invitation, Role, UserId, VerenigingId};
use laravel::db;
use laravel::task;
use laravel::testing::prelude::*;

use super::database::with_own_database;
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

#[laravel::test]
async fn a_removed_tail_goes_unnoticed_by_the_chain_alone(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Tail").await?;
    id.scope(async || {
        for name in ["one", "two", "three"] {
            give_role(&pen, member(name).await?.id, Grant::Bestuur).await?;
        }

        Ok(())
    })
    .await?;

    tamper(id, "DELETE FROM audit_records WHERE seq > 6").await?;

    app.command_args(["audit:verify", &id.to_string()])
        .await
        .assert_successful()
        .assert_error_output_contains("holds 6 intact records");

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
