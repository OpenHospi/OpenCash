// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging the stichting's bestuur suspended: it reads and exports, changes nothing, and its
//! bestuur hears the reason at once and again at the lift (verwerkersovereenkomst artikel 15
//! lid 8; docs/ARCHITECTURE.md 4.1).

use app::config::database::ADMIN_CONNECTION;
use app::encryption;
use app::models::suspension::{self, SuspensionMail, SuspensionMailing};
use app::models::{Boekjaar, User, Vereniging, VerenigingId};
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::database::with_own_database;
use crate::declaraties::submit;
use crate::roles::{Cast, as_user};

/// Writes a decision of the stichting's bestuur with its reason, as the admin area does.
async fn decide(vereniging: VerenigingId, action: &str, reason: &str) -> laravel::Result<()> {
    db::using_connection(ADMIN_CONNECTION, async {
        db::transaction(async |_| {
            db::query!(
                "INSERT INTO admin_audit_records (actor, role, action, vereniging_id)
                 VALUES ('synthetic-sub', 'bestuur', {action}, {vereniging})"
            )
            .statement()
            .await?;
            db::query!(
                "INSERT INTO admin_audit_reasons (record_id, reason)
                 VALUES (currval('admin_audit_records_id_seq'), {reason})"
            )
            .statement()
            .await
            .map(drop)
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
            app.put("/settings/users/hardware-key").json(json!({ "on": true })),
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
        suspension::send_due().await?;
        suspension::send_due().await?;
        let pushed = queue.pushed::<SuspensionMailing>();
        assert_eq!(pushed.len(), 1, "each notice goes on the queue once");
        let notice = pushed.first().map(|job| job.job().notice).expect("a job");

        let mail = mail::fake();
        app.job(SuspensionMailing { notice, vereniging: id })
            .await
            .assert_succeeded();
        let mut to = vec![email_of(id, &a.pen).await?, email_of(id, &a.bestuurslid).await?];
        to.push("bestuur@example.test".to_owned());
        for email in &to {
            mail.assert_sent_where::<SuspensionMail>(|sent| sent.has_to(email));
        }
        // The count holds B's bestuur out, whose test addresses repeat A's.
        mail.assert_sent_times::<SuspensionMail>(to.len());
        mail.assert_sent_where::<SuspensionMail>(|sent| {
            let html = sent.html().unwrap_or_default();
            sent.subject() == format!("OpenCash heeft de administratie van {name} beperkt")
                && html.contains("Spam naar adressen buiten de vereniging")
                && !html.contains(":vereniging")
        });
        for user in [&a.kascommissie, &a.aspirant, &a.lid] {
            let email = email_of(id, user).await?;
            assert!(
                mail.sent::<SuspensionMail>().iter().all(|sent| !sent.has_to(&email)),
                "{email}"
            );
        }

        decide(id, "suspension_lifted", "Opgelost na overleg").await?;
        suspension::send_due().await?;
        let lift = queue
            .pushed::<SuspensionMailing>()
            .iter()
            .map(|job| job.job().notice)
            .find(|pushed| *pushed != notice)
            .expect("the lift's job");
        app.job(SuspensionMailing {
            notice: lift,
            vereniging: id,
        })
        .await
        .assert_succeeded();
        mail.assert_sent_where::<SuspensionMail>(|sent| {
            sent.subject() == format!("De administratie van {name} werkt weer volledig")
                && sent.html().unwrap_or_default().contains("Opgelost na overleg")
        });

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_no_suspension_notice(_app: Application) -> laravel::Result<()> {
    let refused = db::using_connection(ADMIN_CONNECTION, async {
        db::query!("SELECT reason FROM suspension_notices").statement().await
    })
    .await;
    assert!(refused.is_err(), "the admin user reads the vereniging's rows");

    Ok(())
}
