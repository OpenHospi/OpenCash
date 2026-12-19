// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The review of a signup: support and the bestuur approve, ask a question or reject with a fixed
//! reason; the database sets the status with the record (docs/ARCHITECTURE.md 4.3).

use app::models::AdminQuestion;
use laravel::time::civil::Date;

use super::*;

async fn leaves_on(vereniging: VerenigingId) -> laravel::Result<Option<Date>> {
    Ok(vereniging
        .scope(async || Vereniging::query().first_or_fail().await)
        .await?
        .leaves_on)
}

async fn yesterday_in_the_netherlands() -> laravel::Result<Date> {
    let yesterday = db::query!("SELECT ((now() AT TIME ZONE 'Europe/Amsterdam')::date - 1)::text")
        .select_as::<String>()
        .await?;
    Ok(yesterday.first().expect("a date").parse()?)
}

async fn status_of(vereniging: VerenigingId) -> laravel::Result<VerenigingStatus> {
    Ok(vereniging
        .scope(async || Vereniging::query().first_or_fail().await)
        .await?
        .status)
}

#[laravel::test]
async fn support_and_the_bestuur_approve_ask_and_reject_a_signup(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_review", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let (first, second) = (one(), VerenigingId::from(2));

        // NOTE: docs/ARCHITECTURE.md 4.3: support decides on a signup as the bestuur does.
        app.post("/admin/verenigingen/1/approval")
            .with_cookies_from(&support)
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        assert_eq!(status_of(first).await?, VerenigingStatus::Active);
        assert_eq!(
            status_of(second).await?,
            VerenigingStatus::Pending,
            "another signup waits on"
        );
        // An active vereniging takes no second approval, question or rejection.
        app.post("/admin/verenigingen/1/approval")
            .with_cookies_from(&support)
            .await
            .assert_status(409);
        app.post("/admin/verenigingen/1/questions")
            .with_cookies_from(&support)
            .json(json!({ "question": "Nog een vraag?" }))
            .await
            .assert_status(409);
        app.post("/admin/verenigingen/1/rejection")
            .with_cookies_from(&support)
            .json(json!({ "reason": "abuse" }))
            .await
            .assert_status(409);
        assert_eq!(audited(AdminAction::VerenigingApproved).await?.len(), 1);

        for question in [
            json!({}),
            json!({ "question": "" }),
            json!({ "question": "x".repeat(501) }),
        ] {
            app.post("/admin/verenigingen/2/questions")
                .with_cookies_from(&support)
                .json(question)
                .await
                .assert_invalid(&["question"]);
        }
        app.post("/admin/verenigingen/2/questions")
            .with_cookies_from(&support)
            .json(json!({ "question": "Kunnen jullie de statuten sturen?" }))
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        assert_eq!(
            status_of(second).await?,
            VerenigingStatus::Pending,
            "a question keeps it pending"
        );
        let asked = audited(AdminAction::QuestionAsked).await?;
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].vereniging_id, Some(second));
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("questions.0.question", "Kunnen jullie de statuten sturen?")
            .equals("questions.0.answer", Value::Null);
        app.get("/admin/aanmeldingen")
            .with_cookies_from(&support)
            .await
            .assert_inertia()
            .equals("questions.2", "open");

        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        for rejection in [
            json!({}),
            json!({ "reason": "spam" }),
            json!({ "reason": "abuse", "note": "x".repeat(2001) }),
        ] {
            app.post("/admin/verenigingen/2/rejection")
                .with_cookies_from(&bestuur)
                .json(rejection)
                .await
                .assert_status(422);
        }
        assert!(audited(AdminAction::VerenigingRejected).await?.is_empty());
        app.post("/admin/verenigingen/2/rejection")
            .with_cookies_from(&bestuur)
            .json(json!({ "reason": "no_answer", "note": "Twee herinneringen gestuurd." }))
            .await
            .assert_redirect_to("/admin/verenigingen/2");
        assert_eq!(status_of(second).await?, VerenigingStatus::Rejected);
        // NOTE: docs/ARCHITECTURE.md 4.3: read-only from the decision, for the 30 days of the exit.
        assert_eq!(leaves_on(second).await?, Some(yesterday_in_the_netherlands().await?));
        let rejected = audited(AdminAction::VerenigingRejected).await?;
        let reason = db::using_connection(ADMIN_CONNECTION, async {
            AdminAuditReason::query()
                .filter(AdminAuditReason::record_id.eq(rejected[0].id))
                .first_or_fail()
                .await
        })
        .await?;
        assert_eq!(reason.reason, "no_answer");
        assert_eq!(reason.note.as_deref(), Some("Twee herinneringen gestuurd."));
        app.get("/admin/verenigingen/2")
            .with_cookies_from(&bestuur)
            .await
            .assert_inertia()
            .equals("vereniging.leaving", true);

        app.post("/admin/verenigingen/999/approval")
            .with_cookies_from(&bestuur)
            .await
            .assert_not_found();

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_database_refuses_a_review_decision_outside_its_rules(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_review_rules", 4, &[], async |_| {
        let insert = async |action: &str, reason: Option<&str>, note: Option<&str>| {
            db::using_connection(ADMIN_CONNECTION, async {
                db::transaction(async |_| {
                    db::query!(
                        "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                         VALUES ('synthetic-sub', 'support', {action}, 2)"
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
        };
        assert!(
            insert("question_asked", None, None).await.is_err(),
            "a question needs its text"
        );
        assert!(
            insert("vereniging_rejected", Some("spam"), None).await.is_err(),
            "only a fixed reason"
        );
        assert!(
            insert("vereniging_rejected", None, None).await.is_err(),
            "a rejection needs a reason"
        );
        assert!(
            insert("vereniging_approved", Some("Goed"), None).await.is_err(),
            "an approval has no reason"
        );
        assert!(
            insert("question_asked", Some("Vraag?"), Some("Noot")).await.is_err(),
            "only a rejection has a note"
        );
        assert_eq!(status_of(VerenigingId::from(2)).await?, VerenigingStatus::Pending);

        insert("question_asked", Some("Vraag?"), None).await?;
        let questions = db::using_connection(ADMIN_CONNECTION, async { AdminQuestion::query().get().await }).await?;
        assert_eq!(questions.len(), 1);
        assert_eq!(questions[0].question, "Vraag?");

        Ok(())
    })
    .await
}
