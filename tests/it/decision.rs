// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The decisions of the OpenCash team as the vereniging meets them: a suspension it reads and
//! exports through, with the reason at once and again at the lift (verwerkersovereenkomst
//! artikel 15 lid 8; docs/ARCHITECTURE.md 4.1), and the approval, question or rejection of its
//! signup (docs/ARCHITECTURE.md 4.3).

use app::config::database::ADMIN_CONNECTION;
use app::encryption;
use app::mail::{DecisionMail, DecisionMailing, TeamAnswerMail, TeamAnswerNotice};
use app::models::decision;
use app::models::{AdminAuditReason, AdminQuestion, Boekjaar, User, Vereniging, VerenigingId, VerenigingStatus, today};
use laravel::db;
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;

use crate::database::{unique_id, with_own_database};
use crate::declaraties::submit;
use crate::roles::{Cast, as_user};

/// Writes a decision of the team with its reason, as the admin area does.
async fn decide(vereniging: VerenigingId, action: &str, reason: &str) -> laravel::Result<()> {
    decide_with(vereniging, action, Some(reason), None).await
}

async fn decide_with(
    vereniging: VerenigingId,
    action: &str,
    reason: Option<&str>,
    note: Option<&str>,
) -> laravel::Result<()> {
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
                    "INSERT INTO admin_audit_reasons (record_id, reason, note)
                     VALUES (currval('admin_audit_records_id_seq'), {reason}, {note})"
                )
                .statement()
                .await?;
            }
            Ok(())
        })
        .await
    })
    .await
}

async fn email_of(vereniging: VerenigingId, user: &User) -> laravel::Result<String> {
    vereniging
        .scope(async || user.person().await)
        .await
        .map(|person| person.email)
}

// NOTE: verwerkersovereenkomst artikel 15 lid 8: on misuse the stichting restricts the vereniging
// to reading and exporting at once and tells it why.
#[laravel::test]
async fn a_suspended_vereniging_reads_and_exports_and_changes_nothing(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "suspended_reads_only", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        decide(a.id, "vereniging_suspended", "Spam naar adressen buiten de vereniging").await?;

        for user in [&a.pen, &a.lid] {
            let refused = submit(app, a.id, user, 1_250, 7).await;
            refused.assert_forbidden();
            assert!(refused.text().contains("suspended"), "{}", refused.text());
        }
        as_user(
            app.put("/settings/sign-in/hardware-key").json(json!({ "on": true })),
            a.id,
            &a.pen,
        )
        .await
        .assert_forbidden();
        let home = as_user(app.get("/home"), a.id, &a.pen).await;
        home.assert_ok();
        assert_eq!(
            home.assert_inertia().prop("shell").map(|shell| &shell["banner"]),
            Some(&json!({ "kind": "suspended", "reason": "Spam naar adressen buiten de vereniging" }))
        );
        as_user(app.get("/settings/export"), a.id, &a.pen).await.assert_ok();
        let boekjaar =
            a.id.scope(async || Boekjaar::query().first().await)
                .await?
                .expect("a boekjaar");
        as_user(app.get(format!("/exports/{}", boekjaar.id)), a.id, &a.pen)
            .await
            .assert_ok();

        // Another vereniging works on.
        submit(app, b.id, &b.lid, 1_250, 8).await.assert_redirect();

        // The lift ends it.
        decide(a.id, "suspension_lifted", "Opgelost na overleg").await?;
        submit(app, a.id, &a.lid, 1_250, 9).await.assert_redirect();
        let home = as_user(app.get("/home"), a.id, &a.pen).await;
        assert_ne!(
            home.assert_inertia()
                .prop("shell")
                .map(|shell| shell["banner"]["kind"].clone()),
            Some(json!("suspended"))
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_bestuur_hears_the_suspension_and_its_lift_once_with_the_reason(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "suspension_mail", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        Cast::new(app, "B").await?;
        let id = a.id;
        id.scope(async || {
            let sealed =
                encryption::encrypt(id, &format!("verenigingen/{id}/role_address"), b"bestuur@example.test").await?;
            db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {id}")
                .statement()
                .await
                .map(drop)
        })
        .await?;
        let name = id.scope(async || Vereniging::find_or_fail(id).await).await?.name;
        decide(id, "vereniging_suspended", "Spam naar adressen buiten de vereniging").await?;

        let queue = queue::fake();
        decision::send_due().await?;
        decision::send_due().await?;
        let pushed = queue.pushed::<DecisionMailing>();
        assert_eq!(pushed.len(), 1, "each notice goes on the queue once");
        let notice = pushed.first().map(|job| job.job().notice).expect("a job");

        let mail = mail::fake();
        app.job(DecisionMailing { notice, vereniging: id })
            .await
            .assert_succeeded();
        let mut to = vec![email_of(id, &a.pen).await?, email_of(id, &a.bestuurslid).await?];
        to.push("bestuur@example.test".to_owned());
        for email in &to {
            mail.assert_sent_where::<DecisionMail>(|sent| sent.has_to(email));
        }
        // The count holds B's bestuur out, whose test addresses repeat A's.
        mail.assert_sent_times::<DecisionMail>(to.len());
        mail.assert_sent_where::<DecisionMail>(|sent| {
            let html = sent.html().unwrap_or_default();
            sent.subject() == format!("OpenCash heeft de administratie van {name} beperkt")
                && html.contains("Spam naar adressen buiten de vereniging")
                && !html.contains(":vereniging")
        });
        for user in [&a.kascommissie, &a.aspirant, &a.lid] {
            let email = email_of(id, user).await?;
            assert!(
                mail.sent::<DecisionMail>().iter().all(|sent| !sent.has_to(&email)),
                "{email}"
            );
        }

        decide(id, "suspension_lifted", "Opgelost na overleg").await?;
        decision::send_due().await?;
        let lift = queue
            .pushed::<DecisionMailing>()
            .iter()
            .map(|job| job.job().notice)
            .find(|pushed| *pushed != notice)
            .expect("the lift's job");
        app.job(DecisionMailing {
            notice: lift,
            vereniging: id,
        })
        .await
        .assert_succeeded();
        mail.assert_sent_where::<DecisionMail>(|sent| {
            sent.subject() == format!("De administratie van {name} werkt weer volledig")
                && sent.html().unwrap_or_default().contains("Opgelost na overleg")
        });

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_no_decision_notice(_app: Application) -> laravel::Result<()> {
    let refused = db::using_connection(ADMIN_CONNECTION, async {
        db::query!("SELECT reason FROM decision_notices").statement().await
    })
    .await;
    assert!(refused.is_err(), "the admin user reads the vereniging's rows");

    Ok(())
}

async fn give_role_address(id: VerenigingId) -> laravel::Result<()> {
    id.scope(async || {
        let sealed =
            encryption::encrypt(id, &format!("verenigingen/{id}/role_address"), b"bestuur@example.test").await?;
        db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {id}")
            .statement()
            .await
            .map(drop)
    })
    .await
}

async fn set_status(id: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    id.scope(async || {
        let mut row = Vereniging::find_or_fail(id).await?;
        update!(row { status }).await.map(drop)
    })
    .await
}

/// Queues the due decisions and runs the one job, then returns the mail it sent.
async fn mail_the_decision(app: &Application, id: VerenigingId) -> laravel::Result<mail::MailFake> {
    let queue = queue::fake();
    decision::send_due().await?;
    let notice = queue
        .pushed::<DecisionMailing>()
        .last()
        .map(|job| job.job().notice)
        .expect("a job");
    let mail = mail::fake();
    app.job(DecisionMailing { notice, vereniging: id })
        .await
        .assert_succeeded();
    Ok(mail)
}

// NOTE: docs/ARCHITECTURE.md 4.3: the penningmeester answers the team's question in the app, the
// vereniging stays pending, and the team hears of the answer without its text.
#[laravel::test]
async fn the_penningmeester_answers_the_question_once_and_the_team_hears_it(app: Application) -> laravel::Result<()> {
    with_own_database(
        &app,
        "review_question",
        4,
        &[("ADMIN_NOTIFY_ADDRESS", "ops@example.test")],
        async |app| {
            let a = Cast::new(app, "A").await?;
            let b = Cast::new(app, "B").await?;
            set_status(a.id, VerenigingStatus::Pending).await?;
            give_role_address(a.id).await?;
            let name = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.name;
            decide(a.id, "question_asked", "Kunnen jullie de statuten sturen?").await?;

            let mail = mail_the_decision(app, a.id).await?;
            mail.assert_sent_where::<DecisionMail>(|sent| {
                sent.subject() == format!("Een vraag over de aanmelding van {name}")
                    && sent
                        .html()
                        .unwrap_or_default()
                        .contains("Kunnen jullie de statuten sturen?")
                    && sent.has_to("bestuur@example.test")
            });

            let home = as_user(app.get("/home"), a.id, &a.pen).await;
            let banner = home
                .assert_inertia()
                .prop("shell")
                .map(|shell| shell["banner"].clone())
                .expect("a banner");
            assert_eq!(banner["kind"], "pending");
            assert_eq!(banner["question"]["text"], "Kunnen jullie de statuten sturen?");
            assert_eq!(banner["question"]["answered"], false);
            assert_eq!(banner["question"]["canAnswer"], true);
            let question = banner["question"]["id"].as_i64().expect("an id");
            let path = format!("/aanmelding/vragen/{question}/antwoord");

            // Only the penningmeester answers; a member, the bestuur and another vereniging cannot.
            for user in [&a.lid, &a.bestuurslid, &a.kascommissie] {
                as_user(app.post(&path).json(json!({ "answer": "Hier" })), a.id, user)
                    .await
                    .assert_forbidden();
            }
            as_user(app.post(&path).json(json!({ "answer": "Hier" })), b.id, &b.pen)
                .await
                .assert_status(409);
            for answer in [
                json!({}),
                json!({ "answer": "" }),
                json!({ "answer": "x".repeat(2001) }),
            ] {
                as_user(app.post(&path).json(answer), a.id, &a.pen)
                    .await
                    .assert_invalid(&["answer"]);
            }

            let queue = queue::fake();
            as_user(
                app.post(&path).json(json!({ "answer": "Ze staan op onze website." })),
                a.id,
                &a.pen,
            )
            .await
            .assert_redirect();
            as_user(app.post(&path).json(json!({ "answer": "Nog een keer." })), a.id, &a.pen)
                .await
                .assert_status(409);
            let pushed = queue.pushed::<TeamAnswerNotice>();
            assert_eq!(pushed.len(), 1);

            let mail = mail::fake();
            app.job(TeamAnswerNotice { vereniging: a.id }).await.assert_succeeded();
            mail.assert_sent_where::<TeamAnswerMail>(|sent| {
                let html = sent.html().unwrap_or_default();
                sent.has_to("ops@example.test")
                    && sent.subject() == format!("Antwoord van {name}")
                    && html.contains(&format!("/admin/verenigingen/{}", a.id))
                    && !html.contains("Ze staan op onze website.")
            });
            mail.assert_sent_times::<TeamAnswerMail>(1);

            let questions =
                db::using_connection(ADMIN_CONNECTION, async { AdminQuestion::query().get().await }).await?;
            assert_eq!(questions.len(), 1);
            assert_eq!(questions[0].answer.as_deref(), Some("Ze staan op onze website."));
            let status = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.status;
            assert_eq!(status, VerenigingStatus::Pending);

            Ok(())
        },
    )
    .await
}

#[laravel::test]
async fn the_bestuur_hears_the_approval(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "review_approval", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        set_status(a.id, VerenigingStatus::Pending).await?;
        give_role_address(a.id).await?;
        let name = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.name;
        decide_with(a.id, "vereniging_approved", None, None).await?;

        let mail = mail_the_decision(app, a.id).await?;
        mail.assert_sent_where::<DecisionMail>(|sent| {
            sent.subject() == format!("De aanmelding van {name} is goedgekeurd") && sent.has_to("bestuur@example.test")
        });

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.3: a rejection turns the administration read-only with its export
// for 30 days, and the mail names the reason, the note, the last day and the bezwaar by reply.
#[laravel::test]
async fn a_rejected_vereniging_reads_and_exports_and_hears_why(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "review_rejection", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        set_status(a.id, VerenigingStatus::Pending).await?;
        give_role_address(a.id).await?;
        let name = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.name;
        decide_with(
            a.id,
            "vereniging_rejected",
            Some("not_a_vereniging"),
            Some("Het is een stichting."),
        )
        .await?;

        let found = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?;
        let until = found.deletable_from().expect("a deletion day").yesterday()?;
        let mail = mail_the_decision(app, a.id).await?;
        mail.assert_sent_where::<DecisionMail>(|sent| {
            let html = sent.html().unwrap_or_default();
            sent.subject() == format!("De aanmelding van {name} is afgewezen")
                && html.contains("Geen vereniging")
                && html.contains("Het is een stichting.")
                && html.contains(&until.strftime("%Y-%m-%d").to_string())
                && html.contains("bezwaar")
                && !html.contains(":until")
        });

        submit(app, a.id, &a.lid, 1_250, 7).await.assert_forbidden();
        let home = as_user(app.get("/home"), a.id, &a.pen).await;
        let banner = home
            .assert_inertia()
            .prop("shell")
            .map(|shell| shell["banner"].clone())
            .expect("a banner");
        assert_eq!(banner["kind"], "rejected");
        assert_eq!(banner["reason"], "not_a_vereniging");
        as_user(app.get("/settings/export"), a.id, &a.pen).await.assert_ok();

        Ok(())
    })
    .await
}

async fn rejection_reasons() -> laravel::Result<usize> {
    let reasons = db::using_connection(ADMIN_CONNECTION, async { AdminAuditReason::query().get().await }).await?;
    Ok(reasons.iter().filter(|reason| reason.note.is_some()).count())
}

// NOTE: AVG art. 5 lid 1 onder e; docs/ARCHITECTURE.md 4.3: the reason and note of a rejection go
// after 12 months, also for a vereniging a preservation order keeps; a suspension's reason stays.
#[laravel::test]
async fn the_reason_of_a_rejection_goes_after_twelve_months(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "review_erase", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        set_status(a.id, VerenigingStatus::Pending).await?;
        decide_with(
            a.id,
            "vereniging_rejected",
            Some("abuse"),
            Some("Synthetische toelichting."),
        )
        .await?;
        decide(b.id, "vereniging_suspended", "Synthetische schorsing.").await?;
        let suspensions = async || {
            db::using_connection(ADMIN_CONNECTION, async { AdminAuditReason::query().get().await })
                .await
                .map(|reasons| reasons.into_iter().filter(|reason| reason.note.is_none()).count())
        };
        let decided = today()?;

        app.travel_to(
            decided
                .checked_add(12.months())?
                .checked_sub(1.day())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        decision::erase_rejection_reasons().await?;
        assert_eq!(rejection_reasons().await?, 1, "kept the day before the 12 months");

        app.travel_to(
            decided
                .checked_add(12.months())?
                .checked_add(1.day())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        decision::erase_rejection_reasons().await?;
        assert_eq!(rejection_reasons().await?, 0);
        assert_eq!(suspensions().await?, 1, "a suspension keeps its reason");

        Ok(())
    })
    .await
}

async fn hold(vereniging: VerenigingId, action: &str) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
             VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging})"
        )
        .statement()
        .await
    })
    .await
    .map(drop)
}

// NOTE: docs/ARCHITECTURE.md 4.3 and 4.11, decision 4 on #759: a rejected vereniging reads only for
// the 30 days of an exit and then goes by the schedule with its reason, unless a hold runs.
#[laravel::test]
async fn a_rejected_vereniging_goes_after_its_30_days_unless_a_hold_runs(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "review_rejected_deletion", 4, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        own.command_args([
            "vereniging:create",
            "Afgewezen",
            "Pen",
            "pen@example.test",
            "2026-09-01",
        ])
        .await
        .assert_successful();
        let rejected = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a vereniging");
        set_status(rejected, VerenigingStatus::Pending).await?;
        decide_with(
            rejected,
            "vereniging_rejected",
            Some("abuse"),
            Some("Synthetische toelichting."),
        )
        .await?;
        let exists = async || {
            rejected
                .scope(async || Vereniging::find(rejected).await)
                .await
                .map(|found| found.is_some())
        };
        let decided = today()?;

        own.travel_to(
            decided
                .checked_add(29.days())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        Vereniging::delete_departed().await?;
        assert!(exists().await?, "the 30 read-only days run");

        own.travel_to(
            decided
                .checked_add(30.days())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        hold(rejected, "hold_started").await?;
        Vereniging::delete_departed().await?;
        assert!(exists().await?, "a hold keeps it");
        assert_eq!(rejection_reasons().await?, 1);

        hold(rejected, "hold_lifted").await?;
        Vereniging::delete_departed().await?;
        assert!(!exists().await?);
        assert_eq!(rejection_reasons().await?, 0, "its reason goes with it");

        Ok(())
    })
    .await
}

/// Writes a record of a bezwaar as the bestuur does, with the day it came in for a received one.
async fn object(vereniging: VerenigingId, action: &str, received_on: Option<Date>) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::query!(
            "INSERT INTO admin_audit_records (actor, role, action, vereniging_id, received_on)
             VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging}, {received_on})"
        )
        .statement()
        .await
    })
    .await
    .map(drop)
}

async fn set_leaves_on(id: VerenigingId, leaves_on: Date) -> laravel::Result<()> {
    id.scope(async || {
        let mut row = Vereniging::find_or_fail(id).await?;
        update!(row { leaves_on }).await.map(drop)
    })
    .await
}

// NOTE: verwerkersovereenkomst artikel 15 lid 6 and docs/ARCHITECTURE.md 4.3: while a bezwaar runs
// nothing is deleted, not even the reason of the rejection; dismissed, the 30 days for the export
// count from that decision.
#[laravel::test]
async fn a_running_bezwaar_keeps_a_rejected_vereniging_until_its_dismissal_and_30_days(
    app: Application,
) -> laravel::Result<()> {
    with_own_database(&app, "objection_dismissed", 4, &[], async |own| {
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        own.command_args([
            "vereniging:create",
            "Afgewezen",
            "Pen",
            "pen@example.test",
            "2026-09-01",
        ])
        .await
        .assert_successful();
        let rejected = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a vereniging");
        set_status(rejected, VerenigingStatus::Pending).await?;
        decide_with(
            rejected,
            "vereniging_rejected",
            Some("abuse"),
            Some("Synthetische toelichting."),
        )
        .await?;
        let exists = async || {
            rejected
                .scope(async || Vereniging::find(rejected).await)
                .await
                .map(|found| found.is_some())
        };
        let decided = today()?;
        object(rejected, "objection_received", Some(decided)).await?;

        own.travel_to(
            decided
                .checked_add(12.months())?
                .checked_add(1.day())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        Vereniging::delete_departed().await?;
        assert!(exists().await?, "a running bezwaar keeps it");
        decision::erase_rejection_reasons().await?;
        assert_eq!(rejection_reasons().await?, 1, "and the reason of its rejection");

        // Dismissed long after the first 30 days, it has 30 days again from the dismissal.
        set_leaves_on(rejected, decided.checked_sub(40.days())?).await?;
        object(rejected, "objection_dismissed", None).await?;
        let found = rejected
            .scope(async || Vereniging::find_or_fail(rejected).await)
            .await?;
        assert_eq!(found.status, VerenigingStatus::Rejected);
        assert_eq!(found.leaves_on, Some(decided.yesterday()?));
        own.travel_to(
            decided
                .checked_add(29.days())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        Vereniging::delete_departed().await?;
        assert!(exists().await?, "the 30 days after the dismissal run");

        own.travel_to(
            decided
                .checked_add(30.days())?
                .at(12, 0, 0, 0)
                .in_tz("Europe/Amsterdam")?,
        );
        Vereniging::delete_departed().await?;
        assert!(!exists().await?);

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.3: an upheld bezwaar reverses the rejection; the vereniging works
// again and its bestuur hears the approval.
#[laravel::test]
async fn an_upheld_bezwaar_makes_the_rejected_vereniging_active_and_tells_the_bestuur(
    app: Application,
) -> laravel::Result<()> {
    with_own_database(&app, "objection_upheld", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        set_status(a.id, VerenigingStatus::Pending).await?;
        give_role_address(a.id).await?;
        let name = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.name;
        decide_with(a.id, "vereniging_rejected", Some("wrong_details"), None).await?;
        submit(app, a.id, &a.lid, 1_250, 7).await.assert_forbidden();

        object(a.id, "objection_received", Some(today()?)).await?;
        // The banner names the day the bezwaar came in and no last day, as nothing goes until the
        // decision.
        let banner = as_user(app.get("/home"), a.id, &a.pen)
            .await
            .assert_inertia()
            .prop("shell")
            .map(|shell| shell["banner"].clone())
            .expect("a banner");
        assert_eq!(
            banner,
            json!({ "kind": "objection", "reason": "wrong_details", "date": today()? })
        );
        object(a.id, "objection_upheld", None).await?;
        let found = a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?;
        assert_eq!(found.status, VerenigingStatus::Active);
        assert_eq!(found.leaves_on, None);

        let mail = mail_the_decision(app, a.id).await?;
        mail.assert_sent_where::<DecisionMail>(|sent| {
            sent.subject() == format!("De aanmelding van {name} is goedgekeurd") && sent.has_to("bestuur@example.test")
        });
        submit(app, a.id, &a.lid, 1_250, 8).await.assert_redirect();
        let home = as_user(app.get("/home"), a.id, &a.pen).await;
        assert_eq!(
            home.assert_inertia().prop("shell").map(|shell| shell["banner"].clone()),
            Some(json!(null))
        );

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.3: only the stichting's bestuur records and decides a bezwaar, only
// on a rejected vereniging, one at a time, and the database refuses every other transition.
#[laravel::test]
async fn the_database_refuses_a_bezwaar_out_of_turn(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "objection_refused", 4, &[], async |app| {
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        set_status(a.id, VerenigingStatus::Pending).await?;
        decide_with(a.id, "vereniging_rejected", Some("abuse"), None).await?;
        let day = today()?;
        let refused = async |vereniging: VerenigingId, role: &str, action: &str, received_on: Option<Date>| {
            db::using_connection(ADMIN_CONNECTION, async {
                db::query!(
                    "INSERT INTO admin_audit_records (actor, role, action, vereniging_id, received_on)
                     VALUES ('synthetic-sub', {role}, {action}, {vereniging}, {received_on})"
                )
                .statement()
                .await
            })
            .await
            .is_err()
        };

        assert!(
            refused(a.id, "bestuur", "objection_upheld", None).await,
            "no bezwaar runs"
        );
        assert!(
            refused(a.id, "bestuur", "objection_dismissed", None).await,
            "no bezwaar runs"
        );
        assert!(
            refused(a.id, "support", "objection_received", Some(day)).await,
            "support"
        );
        assert!(refused(a.id, "bestuur", "objection_received", None).await, "no day");
        assert!(
            refused(a.id, "bestuur", "objection_received", Some(day.tomorrow()?)).await,
            "a day to come"
        );
        assert!(
            refused(a.id, "bestuur", "objection_received", Some(day.checked_sub(1.day())?)).await,
            "a day before the rejection"
        );
        assert!(
            refused(b.id, "bestuur", "objection_received", Some(day)).await,
            "not rejected"
        );
        assert!(
            refused(a.id, "bestuur", "hold_started", Some(day)).await,
            "a day on another action"
        );

        object(a.id, "objection_received", Some(day)).await?;
        assert!(
            refused(a.id, "bestuur", "objection_received", Some(day)).await,
            "one at a time"
        );
        assert!(refused(a.id, "support", "objection_upheld", None).await, "support");
        object(a.id, "objection_dismissed", None).await?;
        assert!(refused(a.id, "bestuur", "objection_upheld", None).await, "decided once");
        assert_eq!(
            a.id.scope(async || Vereniging::find_or_fail(a.id).await).await?.status,
            VerenigingStatus::Rejected
        );

        Ok(())
    })
    .await
}
