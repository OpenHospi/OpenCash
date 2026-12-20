// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The admin database user, which reads metadata only, and its hash-chained log.

use super::*;

#[laravel::test]
async fn the_admin_user_reads_metadata_and_appends_to_its_log_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_database_user", 2, &[], async |_| {
        let as_admin = async |statement: &'static str| {
            db::using_connection(ADMIN_CONNECTION, async {
                db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await
            })
            .await
            .err()
            .map(|error| error.to_string())
        };
        // NOTE: tenant-isolation-and-encryption.md: the admin user reads no ledger, document, key or
        // person table, through any statement.
        for statement in [
            "SELECT * FROM verenigingen",
            "SELECT * FROM users",
            "SELECT * FROM data_keys",
            "SELECT * FROM journal_entries",
            "SELECT * FROM journal_lines",
            "SELECT * FROM accounts",
            "SELECT * FROM documents",
            "SELECT * FROM audit_records",
            "SELECT * FROM bank_lines",
            "SELECT * FROM sessions",
            "SELECT * FROM signups",
            "UPDATE verenigingen SET status = 'active'",
            "SET ROLE opencash",
            "UPDATE admin_audit_records SET actor = 'x'",
            "DELETE FROM admin_audit_records",
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id, seq, hash) VALUES ('x', 'bestuur', 'signed_in', NULL, 1, '')",
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(
                refused.contains("permission denied") || refused.contains("append-only"),
                "{statement}: {refused}"
            );
        }
        // A setting the app's policies read gives the admin user nothing either.
        assert!(as_admin("SELECT set_config('opencash.vereniging_id', '1', true); SELECT * FROM journal_entries").await.is_some());
        // The database refuses a decision of the bestuur by the support role.
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'support', 'vereniging_suspended', 1)",
        )
        .await
        .expect("refused");
        assert!(refused.contains("admin_audit_records_decision_check"), "{refused}");
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'support', 'suspension_lifted', 1)",
        )
        .await
        .expect("refused");
        assert!(refused.contains("admin_audit_records_decision_check"), "{refused}");
        // A suspension, a lift, a question and a rejection need a reason beside them when the
        // transaction commits, and no other action carries one.
        for (statement, why) in [
            (
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 1)",
                "needs a reason",
            ),
            (
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 1);
                 INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), '  ')",
                "admin_audit_reasons_reason_check",
            ),
            (
                "INSERT INTO admin_audit_records (actor, role, action) VALUES ('x', 'support', 'signed_in');
                 INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
                "only a suspension, its lift, a question or a rejection carries a reason",
            ),
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(refused.contains(why), "{statement}: {refused}");
        }
        // The database refuses to lift what is not suspended, such as a vereniging still pending.
        let refused = as_admin(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'suspension_lifted', 1);
             INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
        )
        .await
        .expect("refused");
        assert!(refused.contains("not suspended"), "{refused}");
        // The admin user never changes or erases a reason; nor reads or writes the app's user one.
        for statement in [
            "UPDATE admin_audit_reasons SET reason = 'x'",
            "DELETE FROM admin_audit_reasons",
        ] {
            let refused = as_admin(statement).await.unwrap_or_else(|| panic!("{statement} ran"));
            assert!(refused.contains("permission denied"), "{statement}: {refused}");
        }

        let (views, counts) = db::using_connection(ADMIN_CONNECTION, async {
            let views = db::query!("SELECT count(*) FROM admin_verenigingen").scalar::<i64>().await?;
            let counts = db::query!("SELECT users FROM admin_verenigingen WHERE id = 1").scalar::<i64>().await?;
            Ok::<_, laravel::Error>((views, counts))
        })
        .await?;
        assert_eq!(views, Some(2));
        let users = one()
            .scope(async || db::query!("SELECT count(*) FROM users").scalar::<i64>().await)
            .await?;
        assert_eq!(counts, users);

        // The app's own user cannot read or write the admin area.
        for statement in [
            "SET LOCAL ROLE opencash; SELECT * FROM admin_audit_records",
            "SET LOCAL ROLE opencash; SELECT * FROM admin_verenigingen",
            "SET LOCAL ROLE opencash; SELECT * FROM admin_audit_reasons",
            "SET LOCAL ROLE opencash; INSERT INTO admin_audit_records (actor, role, action) VALUES ('x', 'support', 'signed_in')",
        ] {
            let refused = db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop))
                .await
                .unwrap_err();
            assert!(refused.to_string().contains("permission denied"), "{statement}: {refused}");
        }

        Ok(())
    })
    .await
}

/// Counts the records of the admin log whose hash does not follow from the record before it.
pub(crate) async fn broken_links() -> laravel::Result<Option<i64>> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "SELECT count(*) FROM admin_audit_records r
             LEFT JOIN admin_audit_records p ON p.seq = r.seq - 1
             WHERE r.hash <> admin_audit_hash(p.hash, r)"
        )
        .scalar::<i64>()
        .await
    })
    .await
}

#[laravel::test]
async fn the_admin_log_is_a_chain(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_log_chain", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let session = signed_in(app, &google, &SUPPORTER).await;
        app.get("/admin/verenigingen/1")
            .with_cookies_from(&session)
            .await
            .assert_ok();
        assert_eq!(broken_links().await?, Some(0));
        let seqs = db::using_connection(ADMIN_CONNECTION, async {
            db::query!("SELECT seq FROM admin_audit_records ORDER BY seq")
                .select_as::<i64>()
                .await
        })
        .await?;
        assert_eq!(seqs, [1, 2]);

        Ok(())
    })
    .await
}

// NOTE: AVG art. 17 and reliability.md: a chained record holds ids only, so erasing the free-text
// reason beside it leaves every link of the chain whole.
#[laravel::test]
async fn a_reason_is_erased_and_the_chain_holds(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_reason_erased", 2, &SIGN_IN, async |app| {
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Synthetische reden met een naam" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        let suspended = audited(AdminAction::VerenigingSuspended).await?;
        assert_eq!(suspended.len(), 1);
        assert_eq!(
            reason_of(suspended[0].id).await?.as_deref(),
            Some("Synthetische reden met een naam")
        );
        // The chained record holds no column with the reason.
        let columns = db::query!(
            "SELECT column_name::text FROM information_schema.columns
             WHERE table_name = 'admin_audit_records' ORDER BY ordinal_position"
        )
        .select_as::<String>()
        .await?;
        assert_eq!(
            columns,
            [
                "id",
                "seq",
                "at",
                "actor",
                "role",
                "action",
                "vereniging_id",
                "received_on",
                "logo_id",
                "hash"
            ]
        );
        assert_eq!(broken_links().await?, Some(0));

        db::transaction(async |tx| {
            tx.query("SET LOCAL ROLE opencash_owner; DELETE FROM admin_audit_reasons")
                .unprepared()
                .await
                .map(drop)
        })
        .await?;
        assert_eq!(reason_of(suspended[0].id).await?, None);
        assert_eq!(audited(AdminAction::VerenigingSuspended).await?.len(), 1);
        assert_eq!(broken_links().await?, Some(0));

        Ok(())
    })
    .await
}

#[test]
#[should_panic(expected = "needs DB_ADMIN_URL outside APP_ENV=local or testing")]
fn a_server_needs_the_admin_users_own_url() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            (
                "DATABASE_URL",
                "postgres://opencash@db.example.test/opencash?sslmode=verify-full",
            ),
            (
                "DB_REKEY_URL",
                "postgres://opencash_rekey@db.example.test/opencash?sslmode=verify-full",
            ),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create();
}
