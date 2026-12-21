// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The scheduled deletion of a vereniging that left (docs/ARCHITECTURE.md 4.11): what it erases
//! besides its rows, the days it waits, its daily cap, and a rerun after a step failed.

use std::collections::BTreeSet;

use app::config::database::ADMIN_CONNECTION;
use app::encryption::rotation::RotateTransitKey;
use app::mail::DeletionConfirmedMail;
use app::models::Locale;
use app::models::{
    AdminAction, AdminAuditRecord, ExitError, MollieConnection, Person, PontoConnection, User, Vereniging,
    VerenigingId, today,
};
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

/// Founds a vereniging whose vereffening ended 100 days ago, so its 90 days have passed, and
/// returns it.
pub(crate) async fn liquidated(own: &Application) -> laravel::Result<VerenigingId> {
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
    gone.scope(async || {
        Vereniging::liquidated(gone, ended, "vereffenaar").await?;
        // Recorded on the day it ended, so the 90 days count from then.
        db::query!("UPDATE verenigingen SET liquidation_recorded_on = liquidation_ended_on WHERE id = {gone}")
            .statement()
            .await
            .map(drop)
    })
    .await?;

    Ok(gone)
}

/// Tells whether `vereniging` still exists.
async fn exists(vereniging: VerenigingId) -> laravel::Result<bool> {
    Ok(vereniging
        .scope(async || Vereniging::find(vereniging).await)
        .await?
        .is_some())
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

        Vereniging::delete_departed().await?;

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

// NOTE: OWASP ASVS 5.0 2.3.1 and docs/ARCHITECTURE.md 4.11: the schedule deletes a vereniging only
// after its 90 days of export, and never one that stays.
#[laravel::test]
async fn the_deletion_waits_for_the_last_day_of_the_export(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_deletion_waits_for_the_export", 4, &[], async |own| {
        storage::fake("local")?;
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

        own.travel(90.days());
        Vereniging::delete_departed().await?;
        assert!(exists(early).await?, "the 90th day still downloads the export");
        own.travel(1.days());
        Vereniging::delete_departed().await?;
        own.travel_back();
        assert!(!exists(early).await?);
        assert!(exists(1.into()).await?, "a vereniging that stays is never deleted");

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
        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        let http = client::fake()
            .allow_stray_requests([format!("{}/*", bao.address.trim_end_matches('/'))])
            .with("api.mollie.com/oauth2/tokens", 204);

        Vereniging::delete_departed().await?;

        http.assert_sent(|request: &Request| {
            request.method() == Method::DELETE
                && request.url() == "https://api.mollie.com/oauth2/tokens"
                && request.data()["token"] == "refresh_SyntheticRefreshToken01"
        });
        assert!(!exists(gone).await?);

        Ok(())
    })
    .await
}

// NOTE: Ponto Connect v2 services, "Billing", and FAQ "How can I revoke an integration if my refresh
// token is expired?": the exit deletion ends the integration at Ponto by its organisation id.
#[laravel::test]
async fn the_deletion_ends_the_ponto_integration_first(app: Application) -> laravel::Result<()> {
    let settings = crate::ponto::ponto_settings();
    let envs: Vec<(&str, &str)> = settings.iter().map(|(name, value)| (*name, value.as_str())).collect();
    with_own_database(&app, "the_deletion_ends_ponto", 4, &envs, async |own| {
        let gone = liquidated(own).await?;
        let tokens: app::ponto::Tokens = serde_json::from_value(crate::ponto::tokens(app::ponto::SCOPES))?;
        let organization: app::ponto::UserInfo = serde_json::from_value(
            json!({ "sub": crate::ponto::ORGANIZATION, "name": "Synthetische Studievereniging", "onboardingComplete": true }),
        )?;
        let ponto = laravel::resolve::<app::ponto::PontoClient>().await?;
        gone.scope(async || {
            let pen = User::query().first_or_fail().await?;
            accepted(pen.id).await?;
            PontoConnection::connect(&pen, &ponto, &tokens, &organization, &[], "test").await
        })
        .await?;
        let http = crate::ponto::ponto(crate::ponto::tokens(app::ponto::SCOPES), crate::ponto::ORGANIZATION, vec![]);

        Vereniging::delete_departed().await?;

        http.assert_sent(|request: &Request| {
            request.method() == Method::DELETE
                && request.url()
                    == format!(
                        "https://{}/organizations/{}/integration",
                        crate::ponto::API,
                        crate::ponto::ORGANIZATION
                    )
        });
        assert!(!exists(gone).await?);

        Ok(())
    })
    .await
}

// NOTE: Mollie docs "Authentication (via OAuth)": a revoked token is refused on a second revoke.
// A key OpenBao keeps rolls the run back after the revoke; the next run ends the connection anyway.
#[laravel::test]
async fn a_key_openbao_keeps_leaves_a_run_that_the_next_one_finishes(app: Application) -> laravel::Result<()> {
    let envs = [
        ("MOLLIE_CLIENT_ID", "app_SyntheticClient01"),
        ("MOLLIE_CLIENT_SECRET", "synthetic-client-secret"),
    ];
    with_own_database(&app, "a_key_openbao_keeps", 4, &envs, async |own| {
        let gone = liquidated(own).await?;
        let tokens: Tokens = serde_json::from_value(json!({
            "access_token": "access_SyntheticAccessToken02",
            "refresh_token": "refresh_SyntheticRefreshToken02",
            "scope": app::mollie::SCOPES,
        }))?;
        let organization: Organization =
            serde_json::from_value(json!({ "id": "org_12345679", "name": "Synthetische Dispuut" }))?;
        gone.scope(async || {
            let pen = User::query().first_or_fail().await?;
            accepted(pen.id).await?;
            MollieConnection::connect(&pen, &tokens, &organization, "test").await
        })
        .await?;
        let bao = own.config().section::<app::config::services::OpenBao>().clone();
        let live = format!("{}/*", bao.address.trim_end_matches('/'));
        let key = format!("/v1/transit/keys/vereniging-{gone}");
        let connected = async || gone.scope(async || MollieConnection::of(gone).await).await;
        let recorded = async || {
            db::using_connection(ADMIN_CONNECTION, async {
                AdminAuditRecord::query()
                    .filter(AdminAuditRecord::action.eq(AdminAction::KeyDeleted))
                    .get()
                    .await
            })
            .await
        };

        {
            let _http = client::fake()
                .with(
                    key.as_str(),
                    |request: &Request| {
                        if request.method() == Method::DELETE { 500 } else { 204 }
                    },
                )
                .with("api.mollie.com/oauth2/tokens", 204)
                .allow_stray_requests([live.as_str()]);
            assert!(Vereniging::delete_departed().await.is_err());
        }
        assert!(exists(gone).await?, "a kept key keeps the vereniging");
        assert!(connected().await?.is_some(), "the rollback keeps the connection row");
        assert!(recorded().await?.is_empty(), "a kept key leaves no record");

        let http = client::fake()
            .with(
                "api.mollie.com/oauth2/tokens",
                client::response()
                    .status(401)
                    .json(json!({ "status": 401, "title": "Unauthorized Request" })),
            )
            .allow_stray_requests([live.as_str()]);
        Vereniging::delete_departed().await?;

        http.assert_sent(|request: &Request| {
            request.method() == Method::DELETE && request.url() == "https://api.mollie.com/oauth2/tokens"
        });
        assert!(!exists(gone).await?);
        assert_eq!(recorded().await?.len(), 1);

        Ok(())
    })
    .await
}

// The documents go before the rows; the next run finds the key gone and finishes the rest.
#[cfg(unix)]
#[laravel::test]
async fn a_rerun_finishes_the_documents_a_failed_run_left(app: Application) -> laravel::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    with_own_database(&app, "a_rerun_finishes_the_documents", 4, &[], async |own| {
        let disk = storage::fake("local")?;
        let gone = liquidated(own).await?;
        let file = format!("documents/{gone}/1/original");
        storage::put(&file, b"sealed".to_vec()).await?;
        let folder = storage::path(&format!("documents/{gone}/1"))?.expect("a fake disk has paths");
        let locked = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(&folder, locked)?;

        assert!(Vereniging::delete_departed().await.is_err());
        assert!(exists(gone).await?, "the rows wait for the documents");
        let foreign = gone
            .scope(async || {
                db::query!("SELECT erase_vereniging(ARRAY['admin_audit_reasons'])")
                    .statement()
                    .await
            })
            .await;
        assert!(foreign.is_err(), "the erase takes only the tables of a vereniging");
        disk.assert_exists(&file).await;

        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755))?;
        Vereniging::delete_departed().await?;
        disk.assert_missing(&file).await;
        assert!(!exists(gone).await?);
        let deleted = db::using_connection(ADMIN_CONNECTION, async {
            AdminAuditRecord::query()
                .filter(AdminAuditRecord::action.eq(AdminAction::KeyDeleted))
                .get()
                .await
        })
        .await?;
        assert_eq!(deleted.len(), 1, "the rerun records the key once");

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
            // Writes the decision on a KvK number asked for later, the number and the notice (#1205).
            "admin_audit_records_kvk_number",
            "admin_audit_records_lift",
            // Writes the decision on a logo, and a rejection to the vereniging's notice (#992).
            "admin_audit_records_logo",
            // Records a bezwaar against a rejection and decides it (#840).
            "admin_audit_records_object",
            // Opens or closes the signup (#1159).
            "admin_audit_records_signups",
            "admin_audit_records_suspend",
            "admin_audit_records_takeover",
        ]
    );
    let executable = db::query!(
        "SELECT p.proname::text FROM pg_proc p
          WHERE p.prosecdef AND p.pronamespace = 'public'::regnamespace
            AND has_function_privilege('opencash_admin', p.oid, 'EXECUTE')"
    )
    .select_as::<String>()
    .await?;
    // The hourly audit-anchors run lists the verenigingen and reads the admin chain as this user,
    // so no tenant request can (#1435); each only reads.
    assert_eq!(
        executable,
        [
            "admin_audit_chain_check",
            "audited_verenigingen",
            "departed_verenigingen"
        ]
    );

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

// NOTE: #809: the app's scheduler holds no token that deletes a key, so the exit deletion runs only
// from key-deletion.service, as its own user.
#[laravel::test]
async fn the_app_scheduler_never_runs_the_exit_deletion(app: Application) {
    app.command("schedule:list -v")
        .await
        .assert_successful()
        .assert_output_missing("exit-deletion")
        .assert_output_missing("delete-departed");
}

// NOTE: docs/ARCHITECTURE.md 4.14 and #809: a hold takes the exit deletion's lock, so it waits for a
// deletion that runs and one that starts after it sees the hold.
#[laravel::test]
async fn a_hold_takes_the_lock_of_the_exit_deletion(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_hold_takes_the_exit_lock", 2, &[], async |_own| {
        let (before, after) = db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |tx| {
                let before = db::query!(
                    tx,
                    "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = pg_backend_pid()
                     AND (classid::bigint << 32 | objid::bigint) = hashtextextended('exit_deletion', 0)"
                )
                .scalar::<i64>()
                .await?;
                db::query!(
                    tx,
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                     VALUES ('synthetic-sub', 'bestuur', 'hold_started', 1)"
                )
                .statement()
                .await?;
                let after = db::query!(
                    tx,
                    "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = pg_backend_pid()
                     AND (classid::bigint << 32 | objid::bigint) = hashtextextended('exit_deletion', 0)"
                )
                .scalar::<i64>()
                .await?;
                Ok((before, after))
            })
            .await
        })
        .await?;
        assert_eq!(before, Some(0));
        assert_eq!(
            after,
            Some(1),
            "the hold holds the exit deletion's lock until it commits"
        );

        Ok(())
    })
    .await
}

// NOTE: decision on #760 (2026-12-19): at most three keys a day, so an app that runs amok cannot
// delete every vereniging in one go; the rest waits and the run fails, which alerts the team.
#[laravel::test]
async fn the_schedule_deletes_at_most_three_keys_a_day(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_schedule_caps_deletions", 4, &[], async |own| {
        storage::fake("local")?;
        let mut gone = Vec::new();
        for _ in 0..4 {
            gone.push(liquidated(own).await?);
        }

        let capped = Vereniging::delete_departed().await.expect_err("one waits");
        assert!(matches!(capped.downcast_ref(), Some(ExitError::Capped(1))), "{capped}");
        let mut left = Vec::new();
        for &vereniging in &gone {
            if exists(vereniging).await? {
                left.push(vereniging);
            }
        }
        assert_eq!(left.len(), 1, "three go and one waits: {left:?}");
        let deleted = db::using_connection(ADMIN_CONNECTION, async {
            AdminAuditRecord::query()
                .filter(AdminAuditRecord::action.eq(AdminAction::KeyDeleted))
                .get()
                .await
        })
        .await?;
        assert_eq!(deleted.len(), 3);
        assert_eq!(
            super::admin::database_user::broken_links().await?,
            Some(0),
            "the chain stays whole"
        );

        Ok(())
    })
    .await
}

// NOTE: OWASP ASVS 5.0 8.4.1: the app reaches the owner's rights only for a vereniging whose key the
// schedule deleted, and only on its own tables; the admin user cannot write the schedule's record.
#[laravel::test]
async fn the_database_erases_only_a_vereniging_whose_key_went(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_database_erases_only_after_the_key", 2, &[], async |_own| {
        let one = VerenigingId::from(1);
        let refused = one
            .scope(async || {
                db::query!("SELECT erase_vereniging(ARRAY['journal_entries'])")
                    .statement()
                    .await
            })
            .await;
        assert!(refused.as_ref().is_err_and(db::is_check_violation), "{refused:?}");
        let today = today()?;
        let outcome = one
            .scope(async || {
                db::query!("SELECT start_exit_deletion({today})")
                    .scalar::<String>()
                    .await
            })
            .await?;
        assert_eq!(
            outcome.as_deref(),
            Some("not_due"),
            "a vereniging that stays keeps its key"
        );

        let forged = db::using_connection(ADMIN_CONNECTION, async {
            db::query!(
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                 VALUES ('exit.delete', 'schedule', 'key_deleted', 1)"
            )
            .statement()
            .await
        })
        .await;
        assert!(forged.is_err(), "the admin user writes no record of the schedule");

        Ok(())
    })
    .await
}
