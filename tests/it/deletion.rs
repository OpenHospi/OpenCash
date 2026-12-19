// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The deletion of a vereniging that left (docs/ARCHITECTURE.md 4.11): what it erases besides its
//! rows, the order it keeps with the exit, and a rerun after a step failed.

use std::collections::BTreeSet;

use app::config::database::ADMIN_CONNECTION;
use app::encryption::rotation::RotateTransitKey;
use app::http::handlers::language::Locale;
use app::models::{DeletionConfirmedMail, MollieConnection, Person, User, Vereniging, VerenigingId, today};
use app::mollie::{Organization, Tokens};
use laravel::db;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::database::{unique_id, with_own_database};
use super::verenigingen::accepted;

const TOKEN_QUESTION: &str = "The one-off OpenBao token that may delete this vereniging's key";

fn question(vereniging: VerenigingId) -> String {
    format!("Did you check that no order to preserve data runs for vereniging `{vereniging}`?")
}

/// Founds a vereniging whose vereffening ended 100 days ago, so its 90 days have passed, and
/// returns it.
async fn liquidated(own: &Application) -> laravel::Result<VerenigingId> {
    let start = unique_id();
    db::query!("SELECT setval('verenigingen_id_seq', {start})")
        .statement()
        .await?;
    own.command_args(["vereniging:create", "Weg", "Pen", "weg@example.test", "2026-09-01"])
        .await
        .assert_successful();
    let gone: VerenigingId = db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a vereniging");
    let ended = today()?.checked_sub(100.days())?;
    gone.scope(async || Vereniging::liquidated(gone, ended, "vereffenaar").await)
        .await?;

    Ok(gone)
}

/// Records that the stichting's bestuur started the deletion, on the admin user's connection.
async fn start_deletion(vereniging: VerenigingId) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
             VALUES ('synthetic-sub', 'bestuur', 'deletion_started', {vereniging})"
        )
        .statement()
        .await
    })
    .await
    .map(drop)
}

/// Returns the ids of the queued and the failed jobs.
async fn job_ids() -> laravel::Result<BTreeSet<(String, i64)>> {
    let mut ids = BTreeSet::new();
    for table in ["jobs", "failed_jobs"] {
        for id in db::table(table).select(["id"]).get::<(i64,)>().await? {
            ids.insert((table.to_owned(), id.0));
        }
    }

    Ok(ids)
}

// NOTE: OWASP ASVS 5.0 14.2.7 and AVG art. 17: a queued or failed job of the vereniging goes with
// it, whether it names the vereniging or one of its addresses; another vereniging's jobs stay.
#[laravel::test]
async fn the_deletion_erases_the_queued_and_failed_jobs_of_the_vereniging(app: Application) -> laravel::Result<()> {
    let envs = [("QUEUE_CONNECTION", "database"), ("MAIL_MAILER", "log")];
    with_own_database(&app, "the_deletion_erases_jobs", 4, &envs, async |own| {
        storage::fake("local")?;
        let kept: VerenigingId = 2.into();
        RotateTransitKey { vereniging: kept }.dispatch().await?;
        let other = Person {
            name: "Ander".to_owned(),
            email: "ander@example.test".to_owned(),
        };
        mail::to(&other)
            .queue(DeletionConfirmedMail::new(Locale::Nl, "Ander")?)
            .await?;
        let before = job_ids().await?;

        // The founding queues its invitation by id; a recovery code goes out as a sealed mail.
        let gone = liquidated(own).await?;
        let theirs = Person {
            name: "Weg".to_owned(),
            email: "WEG@example.test".to_owned(),
        };
        mail::to(&theirs)
            .queue(DeletionConfirmedMail::new(Locale::Nl, "Weg")?)
            .await?;
        RotateTransitKey { vereniging: gone }.dispatch().await?;
        db::query!(
            "INSERT INTO failed_jobs (job_id, connection, queue, payload, error, failed_at)
             SELECT gen_random_uuid()::text, 'database', queue, payload, 'synthetic', now() FROM jobs"
        )
        .statement()
        .await?;
        let failed_before: BTreeSet<(String, i64)> = job_ids()
            .await?
            .into_iter()
            .filter(|(table, _)| table == "failed_jobs")
            .collect();
        assert_eq!(failed_before.len(), 5, "every queued job failed once too");
        start_deletion(gone).await?;

        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        own.command_args(["vereniging:delete", &gone.to_string()])
            .expects_confirmation(question(gone), true)
            .expects_password(TOKEN_QUESTION, &bao.token)
            .await
            .assert_successful();

        let after = job_ids().await?;
        assert!(before.is_subset(&after), "the other vereniging's jobs stay");
        let payloads = db::query!("SELECT payload FROM jobs UNION ALL SELECT payload FROM failed_jobs")
            .select_as::<String>()
            .await?;
        let gone_id = gone.to_string();
        for payload in &payloads {
            let payload: Value = serde_json::from_str(payload)?;
            assert_ne!(
                payload["data"]["vereniging"].to_string(),
                gone_id,
                "no job names the vereniging"
            );
        }
        // Left: the two jobs of the other vereniging, their two failed copies, and the
        // confirmation of this deletion to its first penningmeester.
        assert_eq!(payloads.len(), 5, "{payloads:?}");
        assert_eq!(failed_before.intersection(&after).count(), 2);

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 2.3.1: the bestuur starts the deletion only of a vereniging that is leaving,
// and the command takes only a start recorded after the vereniging stopped working.
#[laravel::test]
async fn the_deletion_follows_the_exit_in_order(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_deletion_follows_the_exit", 4, &[], async |own| {
        let active: VerenigingId = 1.into();
        let refused = start_deletion(active).await;
        assert!(
            refused.as_ref().is_err_and(db::is_check_violation),
            "an active vereniging is not deleted: {refused:?}"
        );

        // The vereffening ends today, the start is recorded today, and the 90 days pass.
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        own.command_args(["vereniging:create", "Vroeg", "Pen", "vroeg@example.test", "2026-09-01"])
            .await
            .assert_successful();
        let early: VerenigingId = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a vereniging");
        early
            .scope(async || Vereniging::liquidated(early, today()?, "vereffenaar").await)
            .await?;
        start_deletion(early).await?;
        own.travel(92.days());
        own.command_args(["vereniging:delete", &early.to_string()])
            .await
            .assert_failed()
            .assert_error_output_contains("since it left");
        own.travel_back();
        assert!(early.scope(async || Vereniging::find(early).await).await?.is_some());

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 5.1 and Mollie docs "Revoke tokens": OpenCash's access to the
// vereniging's Mollie account ends with the vereniging, while its key can still decrypt the token.
#[laravel::test]
async fn the_deletion_revokes_the_mollie_connection_first(app: Application) -> laravel::Result<()> {
    let envs = [
        ("MOLLIE_CLIENT_ID", "app_SyntheticClient01"),
        ("MOLLIE_CLIENT_SECRET", "synthetic-client-secret"),
    ];
    with_own_database(&app, "the_deletion_revokes_mollie", 4, &envs, async |own| {
        let gone = liquidated(own).await?;
        let tokens: Tokens = serde_json::from_value(json!({
            "access_token": "access_SyntheticAccessToken01",
            "refresh_token": "refresh_SyntheticRefreshToken01",
            "scope": app::mollie::SCOPES,
        }))?;
        let organization: Organization =
            serde_json::from_value(json!({ "id": "org_12345678", "name": "Synthetische Studievereniging" }))?;
        gone.scope(async || {
            let pen = User::query().first_or_fail().await?;
            accepted(pen.id).await?;
            MollieConnection::connect(&pen, &tokens, &organization, "test").await
        })
        .await?;
        start_deletion(gone).await?;
        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        let http = client::fake()
            .allow_stray_requests([format!("{}/*", bao.address.trim_end_matches('/'))])
            .with("api.mollie.com/oauth2/tokens", 204);

        own.command_args(["vereniging:delete", &gone.to_string()])
            .expects_confirmation(question(gone), true)
            .expects_password(TOKEN_QUESTION, &bao.token)
            .await
            .assert_successful();

        http.assert_sent(|request: &Request| {
            request.method() == Method::DELETE
                && request.url() == "https://api.mollie.com/oauth2/tokens"
                && request.data()["token"] == "refresh_SyntheticRefreshToken01"
        });
        assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_none());

        Ok(())
    })
    .await
}

// The documents go after the rows; a rerun finishes them once the storage works again.
#[cfg(unix)]
#[laravel::test]
async fn a_rerun_finishes_the_documents_a_failed_run_left(app: Application) -> laravel::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    with_own_database(&app, "a_rerun_finishes_the_documents", 4, &[], async |own| {
        let disk = storage::fake("local")?;
        let gone = liquidated(own).await?;
        start_deletion(gone).await?;
        let file = format!("documents/{gone}/1/original");
        storage::put(&file, b"sealed".to_vec()).await?;
        let folder = storage::path(&format!("documents/{gone}/1"))?.expect("a fake disk has paths");
        let locked = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(&folder, locked)?;

        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        own.command_args(["vereniging:delete", &gone.to_string()])
            .expects_confirmation(question(gone), true)
            .expects_password(TOKEN_QUESTION, &bao.token)
            .await
            .assert_failed();
        assert!(gone.scope(async || Vereniging::find(gone).await).await?.is_none());
        disk.assert_exists(&file).await;

        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755))?;
        own.command_args(["vereniging:delete", &gone.to_string()])
            .await
            .assert_successful();
        disk.assert_missing(&file).await;

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 8.4.1 and 13.2.2: the admin user reaches the owner's rights only through
// the triggers of its own decisions, and may execute no definer function itself.
#[laravel::test]
async fn the_admin_user_reaches_only_the_definer_triggers_of_its_decisions(_app: Application) -> laravel::Result<()> {
    let reachable = db::query!(
        "SELECT DISTINCT p.proname::text FROM pg_trigger t
           JOIN pg_proc p ON p.oid = t.tgfoid
          WHERE p.prosecdef AND NOT t.tgisinternal
            AND (has_any_column_privilege('opencash_admin', t.tgrelid, 'INSERT')
              OR has_any_column_privilege('opencash_admin', t.tgrelid, 'UPDATE')
              OR has_table_privilege('opencash_admin', t.tgrelid, 'DELETE'))
          ORDER BY 1"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(
        reachable,
        [
            // Writes each decision to the vereniging's own notice and sets its status (#745, #556).
            "admin_audit_records_decide",
            "admin_audit_records_deletion_started",
            "admin_audit_records_lift",
            "admin_audit_records_suspend",
        ]
    );
    let executable = db::query!(
        "SELECT p.proname::text FROM pg_proc p
          WHERE p.prosecdef AND p.pronamespace = 'public'::regnamespace
            AND has_function_privilege('opencash_admin', p.oid, 'EXECUTE')"
    )
    .select_as::<String>()
    .await?;
    assert!(executable.is_empty(), "{executable:?}");

    Ok(())
}

// NOTE: PostgreSQL 18 documentation, 9.9.1: `isfinite`; a cutoff at infinity would expire every
// open proposal.
#[laravel::test]
async fn the_expiry_refuses_an_infinite_cutoff(_app: Application) -> laravel::Result<()> {
    for cutoff in ["infinity", "-infinity"] {
        let refused = db::query!("SELECT count(*) FROM verenigingen_with_open_passkey_resets({cutoff}::timestamptz)")
            .scalar::<i64>()
            .await;
        assert!(refused.is_err(), "{cutoff}");
    }

    Ok(())
}

#[laravel::test]
async fn failed_jobs_are_pruned_after_a_week(app: Application) {
    let listed = app.command("schedule:list -v").await;
    listed
        .assert_successful()
        .assert_output_contains("queue:flush --hours=168");
}
