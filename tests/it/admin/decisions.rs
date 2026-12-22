// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What support reads and what only the bestuur decides: suspending, lifting, rejecting, and a
//! bezwaar against a rejection.

use laravel::task;

use super::*;

#[laravel::test]
async fn support_reads_and_only_the_bestuur_decides(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_roles", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.get("/admin/aanmeldingen")
            .with_cookies_from(&support)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Admin/Aanmeldingen")
            .equals("pending.0.name", "V");
        let listed = app.get("/admin").with_cookies_from(&support).await;
        let listed = listed.assert_ok().assert_inertia();
        let verenigingen = listed.prop("rows").and_then(Value::as_array).expect("a list");
        assert!(
            verenigingen.iter().all(|vereniging| vereniging["status"] != "pending"),
            "a signup waiting for review stays on the Aanmeldingen page"
        );

        let show = app.get("/admin/verenigingen/1").with_cookies_from(&support).await;
        let page = show.assert_ok().assert_inertia();
        // Metadata only: name, link, status, counters, whether it leaves and its signup; no ledger
        // figure, document or key.
        let vereniging = page.prop("vereniging").cloned().expect("a vereniging");
        let mut keys: Vec<&str> = vereniging
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "about",
                "board_role",
                "btw_plichtig",
                "city",
                "documents",
                "duplicate_name",
                "duplicate_of",
                "duplicate_on",
                "email_domain",
                "fast_lane",
                "held",
                "id",
                "journal_entries",
                "kind",
                "kvk_check",
                "kvk_extract",
                "kvk_number",
                "leaving",
                "link",
                "name",
                "objection_received_on",
                "sign_in",
                "status",
                "submitted_at",
                "users"
            ]
        );
        assert_eq!(audited(AdminAction::VerenigingViewed).await?.len(), 1);

        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());

        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        // A suspension needs a reason, as a lift does.
        for reason in [json!({}), json!({ "reason": "" }), json!({ "reason": "x".repeat(501) })] {
            app.post("/admin/verenigingen/1/suspension")
                .with_cookies_from(&bestuur)
                .json(reason)
                .await
                .assert_invalid(&["reason"]);
        }
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbetaalde rekening" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        let status = one()
            .scope(async || Vereniging::query().first_or_fail().await)
            .await?
            .status;
        assert_eq!(status, VerenigingStatus::Suspended);
        let other = VerenigingId::from(2)
            .scope(async || Vereniging::query().first_or_fail().await)
            .await?
            .status;
        assert_eq!(other, VerenigingStatus::Pending, "another vereniging is untouched");
        // Suspending again records nothing new.
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Nogmaals" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(audited(AdminAction::VerenigingSuspended).await?.len(), 1);

        app.post("/admin/verenigingen/999/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbekend" }))
            .await
            .assert_not_found();

        Ok(())
    })
    .await
}

async fn status_of(vereniging: VerenigingId) -> laravel::Result<VerenigingStatus> {
    Ok(vereniging
        .scope(async || Vereniging::query().first_or_fail().await)
        .await?
        .status)
}

#[laravel::test]
async fn the_bestuur_lifts_a_suspension_to_the_status_before_it(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_lift", 4, &SIGN_IN, async |app| {
        let active = one();
        active
            .scope(async || {
                let mut row = Vereniging::find_or_fail(active).await?;
                update!(row {
                    status: VerenigingStatus::Active
                })
                .await
                .map(drop)
            })
            .await?;
        let pending = VerenigingId::from(2);
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        for id in [1, 2] {
            app.post(format!("/admin/verenigingen/{id}/suspension"))
                .with_cookies_from(&bestuur)
                .json(json!({ "reason": "Onbetaalde rekening" }))
                .await
                .assert_redirect_to(format!("/admin/verenigingen/{id}"));
        }
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);
        assert_eq!(status_of(pending).await?, VerenigingStatus::Suspended);

        // NOTE: docs/ARCHITECTURE.md 4.1 and 4.4: only the bestuur lifts a suspension.
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&support)
            .json(json!({ "reason": "Betaald" }))
            .await
            .assert_forbidden();
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);

        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "" }))
            .await
            .assert_invalid(&["reason"]);
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "x".repeat(501) }))
            .await
            .assert_invalid(&["reason"]);
        assert!(audited(AdminAction::SuspensionLifted).await?.is_empty());
        assert_eq!(status_of(active).await?, VerenigingStatus::Suspended);

        for id in [1, 2] {
            app.delete(format!("/admin/verenigingen/{id}/suspension"))
                .with_cookies_from(&bestuur)
                .json(json!({ "reason": "Het bestuur heeft de zaak opgehelderd." }))
                .await
                .assert_redirect_to(format!("/admin/verenigingen/{id}"));
        }
        assert_eq!(status_of(active).await?, VerenigingStatus::Active);
        assert_eq!(status_of(pending).await?, VerenigingStatus::Pending);
        let lifted = audited(AdminAction::SuspensionLifted).await?;
        assert_eq!(lifted.len(), 2);
        assert_eq!(lifted[0].actor, BOARD_MEMBER.sub);
        assert_eq!(lifted[0].role, AdminRole::Bestuur);
        assert_eq!(lifted[0].vereniging_id, Some(active));
        assert_eq!(
            reason_of(lifted[0].id).await?.as_deref(),
            Some("Het bestuur heeft de zaak opgehelderd.")
        );

        // Lifting what is not suspended records nothing; an unknown vereniging is not found.
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Nogmaals" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(audited(AdminAction::SuspensionLifted).await?.len(), 2);
        app.delete("/admin/verenigingen/999/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbekend" }))
            .await
            .assert_not_found();

        // A second suspension and lift start from the status the first lift restored.
        app.post("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Opnieuw onbetaald" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        app.delete("/admin/verenigingen/1/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Opnieuw opgehelderd" }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(status_of(active).await?, VerenigingStatus::Active);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_rejected_vereniging_is_not_suspended(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_rejected", 2, &SIGN_IN, async |app| {
        let rejected = VerenigingId::from(2);
        rejected
            .scope(async || {
                let mut row = Vereniging::find_or_fail(rejected).await?;
                update!(row {
                    status: VerenigingStatus::Rejected
                })
                .await
                .map(drop)
            })
            .await?;
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/verenigingen/2/suspension")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "Onbetaalde rekening" }))
            .await
            .assert_status(409);
        assert!(audited(AdminAction::VerenigingSuspended).await?.is_empty());

        // The database refuses it too, whoever writes the record.
        let refused = db::using_connection(ADMIN_CONNECTION, async {
            db::transaction(async |tx| {
                tx.query(
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id) VALUES ('x', 'bestuur', 'vereniging_suspended', 2);
                     INSERT INTO admin_audit_reasons (record_id, reason) VALUES (currval('admin_audit_records_id_seq'), 'r')",
                )
                .unprepared()
                .await
                .map(drop)
            })
            .await
        })
        .await
        .expect_err("refused");
        assert!(refused.to_string().contains("rejected"), "{refused}");
        assert_eq!(status_of(rejected).await?, VerenigingStatus::Rejected);

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.11 and 4.14: while a preservation order runs nothing of the
// vereniging is deleted; only the bestuur records the hold or lifts it, and nothing else.
#[laravel::test]
async fn only_the_bestuur_records_and_lifts_a_hold(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_holds", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        app.post("/admin/verenigingen/2/hold")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        assert!(audited(AdminAction::HoldStarted).await?.is_empty());

        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/verenigingen/2/hold")
            .with_cookies_from(&bestuur)
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        app.post("/admin/verenigingen/2/hold")
            .with_cookies_from(&bestuur)
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        let started = audited(AdminAction::HoldStarted).await?;
        assert_eq!(started.len(), 1, "a second hold records nothing new");
        assert_eq!(started[0].vereniging_id, Some(VerenigingId::from(2)));
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .equals("vereniging.held", true);
        app.get("/admin/verenigingen/1")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .equals("vereniging.held", false);

        app.delete("/admin/verenigingen/2/hold")
            .with_cookies_from(&support)
            .await
            .assert_forbidden();
        app.delete("/admin/verenigingen/2/hold")
            .with_cookies_from(&bestuur)
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        assert_eq!(audited(AdminAction::HoldLifted).await?.len(), 1);
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .equals("vereniging.held", false);

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.3 and verwerkersovereenkomst artikel 15 lid 6: only the bestuur
// records a bezwaar against a rejection, with the day it came in, and decides it.
#[laravel::test]
async fn only_the_bestuur_records_and_decides_a_bezwaar(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_objections", 4, &SIGN_IN, async |app| {
        let rejected = VerenigingId::from(2);
        rejected
            .scope(async || {
                let mut row = Vereniging::find_or_fail(rejected).await?;
                update!(row {
                    status: VerenigingStatus::Rejected
                })
                .await
                .map(drop)
            })
            .await?;
        let day = app::models::today()?;
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;

        app.post("/admin/verenigingen/2/objection")
            .with_cookies_from(&support)
            .json(json!({ "received_on": day }))
            .await
            .assert_forbidden();
        app.post("/admin/verenigingen/1/objection")
            .with_cookies_from(&bestuur)
            .json(json!({ "received_on": day }))
            .await
            .assert_status(409);
        for wrong in [
            json!({}),
            json!({ "received_on": "gisteren" }),
            json!({ "received_on": day.tomorrow()? }),
        ] {
            app.post("/admin/verenigingen/2/objection")
                .with_cookies_from(&bestuur)
                .json(wrong)
                .await
                .assert_invalid(&["received_on"]);
        }
        app.post("/admin/verenigingen/2/objection/decision")
            .with_cookies_from(&bestuur)
            .json(json!({ "outcome": "upheld" }))
            .await
            .assert_status(409);
        assert!(audited(AdminAction::ObjectionReceived).await?.is_empty());

        app.post("/admin/verenigingen/2/objection")
            .with_cookies_from(&bestuur)
            .json(json!({ "received_on": day }))
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        let received = audited(AdminAction::ObjectionReceived).await?;
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].received_on, Some(day));
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("vereniging.objection_received_on", json!(day));
        app.post("/admin/verenigingen/2/objection")
            .with_cookies_from(&bestuur)
            .json(json!({ "received_on": day }))
            .await
            .assert_status(409);

        app.post("/admin/verenigingen/2/objection/decision")
            .with_cookies_from(&support)
            .json(json!({ "outcome": "upheld" }))
            .await
            .assert_forbidden();
        app.post("/admin/verenigingen/2/objection/decision")
            .with_cookies_from(&bestuur)
            .json(json!({ "outcome": "granted" }))
            .await
            .assert_invalid(&["outcome"]);
        app.post("/admin/verenigingen/2/objection/decision")
            .with_cookies_from(&bestuur)
            .json(json!({ "outcome": "upheld" }))
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        assert_eq!(audited(AdminAction::ObjectionUpheld).await?.len(), 1);
        assert_eq!(status_of(rejected).await?, VerenigingStatus::Active);
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .equals("vereniging.objection_received_on", Value::Null);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_admin_page_counts_the_signups_waiting_for_each_role(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_pending_count", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        for person in [&SUPPORTER, &BOARD_MEMBER] {
            let session = signed_in(app, &google, person).await;
            let queue = app.get("/admin/aanmeldingen").with_cookies_from(&session).await;
            let queue = queue.assert_ok().assert_inertia();
            let waiting = queue.prop("pending").and_then(Value::as_array).expect("a queue").len();
            assert!(waiting > 0, "the seeded queue is not empty");
            queue.equals("pendingCount", waiting);
            for page in ["/admin", "/admin/verenigingen/1"] {
                app.get(page)
                    .with_cookies_from(&session)
                    .await
                    .assert_ok()
                    .assert_inertia()
                    .equals("pendingCount", waiting);
            }
        }
        Ok(())
    })
    .await
}

/// Writes one admin decision in its own transaction on the admin connection, then holds the
/// transaction open a moment so a second decision on the same vereniging overlaps it.
async fn decide_slowly(action: &str, vereniging: i64, reason: Option<&str>) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::transaction(async |_| {
            db::query!(
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                 VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging})"
            )
            .statement()
            .await?;
            if let Some(reason) = reason {
                db::query!(
                    "INSERT INTO admin_audit_reasons (record_id, reason)
                     VALUES (currval('admin_audit_records_id_seq'), {reason})"
                )
                .statement()
                .await?;
            }
            db::query!("SELECT pg_sleep(0.3)").statement().await.map(drop)
        })
        .await
    })
    .await
}

// NOTE: #1461: every admin decision trigger updates or locks the vereniging's row before its check,
// so two conflicting decisions that run at once never both pass.
#[laravel::test]
async fn two_conflicting_decisions_at_once_pass_once(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_decisions_at_once", 4, &[], async |_| {
        let (approved, rejected) = task::join!(
            decide_slowly("vereniging_approved", 1, None),
            decide_slowly("vereniging_rejected", 1, Some("abuse")),
        );
        assert!(
            approved.is_ok() != rejected.is_ok(),
            "one of an approval and a rejection passes: {approved:?} {rejected:?}"
        );
        let expected = if approved.is_ok() {
            VerenigingStatus::Active
        } else {
            VerenigingStatus::Rejected
        };
        assert_eq!(status_of(one()).await?, expected);

        let (suspended, rejected) = task::join!(
            decide_slowly("vereniging_suspended", 2, Some("Onbetaalde rekening")),
            decide_slowly("vereniging_rejected", 2, Some("abuse")),
        );
        assert!(
            suspended.is_ok() != rejected.is_ok(),
            "one of a suspension and a rejection passes: {suspended:?} {rejected:?}"
        );
        let expected = if suspended.is_ok() {
            VerenigingStatus::Suspended
        } else {
            VerenigingStatus::Rejected
        };
        assert_eq!(status_of(VerenigingId::from(2)).await?, expected);

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.14 (#1463): the hold trigger locks the vereniging's row and takes
// the record's id under it, so two bestuur members who start or lift a hold at once record it once.
#[laravel::test]
async fn a_hold_started_or_lifted_twice_at_once_is_recorded_once(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_holds_at_once", 4, &[], async |_| {
        let held = async || {
            db::query!("SELECT vereniging_held(2)")
                .scalar::<bool>()
                .await
                .map(|held| held == Some(true))
        };
        let (first, second) = task::join!(
            decide_slowly("hold_started", 2, None),
            decide_slowly("hold_started", 2, None),
        );
        assert!(
            first.is_ok() != second.is_ok(),
            "one start passes: {first:?} {second:?}"
        );
        assert_eq!(audited(AdminAction::HoldStarted).await?.len(), 1);
        assert!(held().await?);

        let (first, second) = task::join!(
            decide_slowly("hold_lifted", 2, None),
            decide_slowly("hold_lifted", 2, None),
        );
        assert!(first.is_ok() != second.is_ok(), "one lift passes: {first:?} {second:?}");
        assert_eq!(audited(AdminAction::HoldLifted).await?.len(), 1);
        assert!(!held().await?);

        let refused = decide_slowly("hold_lifted", 2, None).await.unwrap_err();
        assert!(db::is_check_violation(&refused), "{refused}");
        assert!(!held().await?, "a lift without a hold records nothing");

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.3 (#1465): a bezwaar record takes its id under the vereniging's
// lock, so the newest record by id, which `objection_received_on` reads, is the last committed.
#[laravel::test]
async fn a_bezwaar_received_while_another_is_decided_reads_as_running(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_objections_at_once", 4, &[], async |_| {
        decide_slowly("vereniging_rejected", 2, Some("abuse")).await?;
        receive_objection().await?;
        // The dismissal's transaction holds the vereniging's lock first; the second bezwaar comes
        // in while it waits and passes once the dismissal committed.
        let (dismissed, received) = task::join!(
            db::using_connection(ADMIN_CONNECTION, async {
                db::transaction(async |_| {
                    db::query!(
                        "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                         VALUES ('synthetic-sub', 'bestuur', 'hold_started', 2)"
                    )
                    .statement()
                    .await?;
                    db::query!("SELECT pg_sleep(0.3)").statement().await?;
                    db::query!(
                        "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                         VALUES ('synthetic-sub', 'bestuur', 'objection_dismissed', 2)"
                    )
                    .statement()
                    .await
                    .map(drop)
                })
                .await
            }),
            async {
                db::query!("SELECT pg_sleep(0.1)").statement().await?;
                receive_objection().await
            },
        );
        dismissed?;
        received?;
        let running = db::query!("SELECT objection_received_on(2) IS NOT NULL")
            .scalar::<bool>()
            .await?;
        assert_eq!(running, Some(true), "the bezwaar received last runs");

        Ok(())
    })
    .await
}

/// Records a bezwaar received today against vereniging 2 on the admin connection.
async fn receive_objection() -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id, received_on)
             VALUES ('synthetic-sub', 'bestuur', 'objection_received', 2,
                     (now() AT TIME ZONE 'Europe/Amsterdam')::date)"
        )
        .statement()
        .await
        .map(drop)
    })
    .await
}
