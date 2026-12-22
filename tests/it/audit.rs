// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::config::database::ADMIN_CONNECTION;
use app::models::{AuditAction, AuditRecord, Grant, Invitation, Role, UserId};
use laravel::db;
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

// NOTE: OWASP ASVS 5.0 16.4.2: the app's user holds no UPDATE, DELETE or TRUNCATE on the log, and
// the trigger refuses the owner of the tables too.
#[laravel::test]
async fn the_database_refuses_to_change_or_remove_a_record(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;

    for (statement, refusal) in [
        ("UPDATE audit_records SET subject_id = 0", "permission denied"),
        ("DELETE FROM audit_records", "permission denied"),
        ("TRUNCATE audit_records", "permission denied"),
        (
            "SET LOCAL ROLE opencash_owner; UPDATE audit_records SET subject_id = 0",
            "append-only",
        ),
        (
            "SET LOCAL ROLE opencash_owner; DELETE FROM audit_records",
            "append-only",
        ),
        ("SET LOCAL ROLE opencash_owner; TRUNCATE audit_records", "append-only"),
    ] {
        let refused = a.scope(async || run(statement).await).await;
        assert!(refused.unwrap_err().to_string().contains(refusal), "{statement}");
    }

    Ok(())
}

// NOTE: OWASP ASVS 5.0 16.4.2: the admin's user changes and removes no record of either log. It
// connects to a database of the test's own.
#[laravel::test]
async fn the_admin_user_cannot_change_or_remove_a_record(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_cannot_change_a_record", 2, &[], async |_| {
        for statement in [
            "UPDATE admin_audit_records SET actor = 'x'",
            "DELETE FROM admin_audit_records",
            "TRUNCATE admin_audit_records",
            "UPDATE audit_records SET subject_id = 0",
            "DELETE FROM audit_records",
        ] {
            let refused = db::using_connection(ADMIN_CONNECTION, async { run(statement).await })
                .await
                .unwrap_err();
            assert!(
                refused.to_string().contains("permission denied"),
                "{statement}: {refused}"
            );
        }

        Ok(())
    })
    .await
}

/// The records name people and rows by id, so erasing a person's data leaves every record whole.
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
            "at timestamp with time zone",
            "actor_id bigint",
            "action text",
            "subject_id bigint",
            "source text",
            "mcp_grant_id bigint",
        ]
    );

    Ok(())
}

async fn run(sql: &'static str) -> laravel::Result<()> {
    db::transaction(async |tx| tx.query(sql).unprepared().await.map(drop)).await
}
