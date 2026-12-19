// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The notices of the stichting's bestuur: written in the admin area with ids only in the chain,
//! sent by the app to the role holders and the role address (verwerkersovereenkomst artikel 10,
//! 12, 13, 18 and 19; docs/ARCHITECTURE.md 4.1 and 4.13).

use app::encryption;
use app::mail::{NoticeMail, NoticeMailingJob};
use app::models::User;
use app::models::notice;
use laravel::db::AssertSqlSafe;
use laravel::mail;
use laravel::queue;

use super::*;
use crate::roles::Cast;

async fn give_role_address(vereniging: VerenigingId, email: &str) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let sealed = encryption::encrypt(
                vereniging,
                &format!("verenigingen/{vereniging}/role_address"),
                email.as_bytes(),
            )
            .await?;
            db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {vereniging}")
                .statement()
                .await
                .map(drop)
        })
        .await
}

async fn email_of(vereniging: VerenigingId, user: &User) -> laravel::Result<String> {
    vereniging
        .scope(async || user.person().await)
        .await
        .map(|person| person.email)
}

#[laravel::test]
async fn only_the_bestuur_sends_a_notice_and_the_chain_holds_ids_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_notice_roles", 4, &SIGN_IN, async |app| {
        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let notice = json!({ "subject": "Nieuwe subverwerker", "body": "Over 14 dagen." });
        app.post("/admin/notices")
            .with_cookies_from(&support)
            .json(notice.clone())
            .await
            .assert_forbidden();
        assert!(audited(AdminAction::NoticeSent).await?.is_empty());

        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        for empty in [
            json!({ "subject": "", "body": "Tekst" }),
            json!({ "subject": "Onderwerp", "body": "" }),
        ] {
            app.post("/admin/notices")
                .with_cookies_from(&bestuur)
                .json(empty)
                .await
                .assert_invalid(&[]);
        }
        app.post("/admin/notices")
            .with_cookies_from(&bestuur)
            .json(json!({ "vereniging": 999, "subject": "Onderwerp", "body": "Tekst" }))
            .await
            .assert_not_found();
        assert!(audited(AdminAction::NoticeSent).await?.is_empty());

        app.post("/admin/notices")
            .with_cookies_from(&bestuur)
            .json(notice)
            .await
            .assert_redirect_to("/admin");
        app.post("/admin/notices")
            .with_cookies_from(&bestuur)
            .json(json!({ "vereniging": 1, "subject": "Datalek", "body": "Wat er gebeurde." }))
            .await
            .assert_redirect_to("/admin/verenigingen/1");
        let records = audited(AdminAction::NoticeSent).await?;
        let targets: Vec<_> = records.iter().map(|record| record.vereniging_id).collect();
        assert_eq!(targets, [None, Some(VerenigingId::from(1))]);
        assert!(records.iter().all(|record| record.role == AdminRole::Bestuur));

        // Every vereniging gets the first notice, the one named gets the second, each handed on once.
        let queue = queue::fake();
        notice::send_due().await?;
        notice::send_due().await?;
        let mut pushed: Vec<_> = queue
            .pushed::<NoticeMailingJob>()
            .iter()
            .map(|job| (job.job().notice, job.job().vereniging))
            .collect();
        pushed.sort_unstable_by_key(|&(notice, vereniging)| (notice, i64::from(vereniging)));
        let (first, second) = (pushed[0].0, pushed[2].0);
        assert_eq!(
            pushed,
            [
                (first, VerenigingId::from(1)),
                (first, VerenigingId::from(2)),
                (second, VerenigingId::from(1)),
            ]
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_notice_reaches_the_role_holders_and_the_role_address_once(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_notice_mail", 4, &SIGN_IN, async |app| {
        let a = Cast::new(app, "A").await?;
        Cast::new(app, "B").await?;
        give_role_address(a.id, "bestuur@example.test").await?;
        let google = Google::new();
        let bestuur = signed_in(app, &google, &BOARD_MEMBER).await;
        app.post("/admin/notices")
            .with_cookies_from(&bestuur)
            .json(json!({ "vereniging": a.id, "subject": "Datalek", "body": "Eerste alinea.\n\nTweede alinea." }))
            .await
            .assert_redirect();
        let queue = queue::fake();
        notice::send_due().await?;
        let notice = queue
            .pushed::<NoticeMailingJob>()
            .first()
            .map(|job| job.job().notice)
            .expect("a job");

        let mail = mail::fake();
        let run = || NoticeMailingJob {
            notice,
            vereniging: a.id,
        };
        app.job(run()).await.assert_succeeded();
        let mut to = vec![email_of(a.id, &a.pen).await?, email_of(a.id, &a.bestuurslid).await?];
        to.push("bestuur@example.test".to_owned());
        for email in &to {
            mail.assert_sent_where::<NoticeMail>(|sent| sent.has_to(email));
        }
        mail.assert_sent_times::<NoticeMail>(to.len());
        mail.assert_sent_where::<NoticeMail>(|sent| {
            let html = sent.html().unwrap_or_default();
            sent.subject() == "Datalek"
                && html.contains("<p style=\"white-space: pre-line\">Eerste alinea.</p>")
                && html.contains("Tweede alinea.")
                && !html.contains(":vereniging")
        });
        // The count above holds B's bestuur out, whose test addresses repeat A's.
        for user in [&a.kascommissie, &a.aspirant, &a.lid] {
            let email = email_of(a.id, user).await?;
            assert!(
                mail.sent::<NoticeMail>().iter().all(|sent| !sent.has_to(&email)),
                "{email}"
            );
        }

        // A retry mails nobody twice.
        app.job(run()).await.assert_succeeded();
        mail.assert_sent_times::<NoticeMail>(to.len());

        // A vereniging deleted after the notice was written gets nothing.
        app.job(NoticeMailingJob {
            notice,
            vereniging: VerenigingId::from(999),
        })
        .await
        .assert_succeeded();
        mail.assert_sent_times::<NoticeMail>(to.len());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_admin_user_reads_no_address_and_no_delivery(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_notice_addresses", 2, &SIGN_IN, async |_| {
        for query in [
            "SELECT role_address FROM verenigingen",
            "SELECT email FROM users",
            "SELECT user_id FROM notice_deliveries",
            "SELECT vereniging_id FROM notice_mailings",
        ] {
            let refused = db::using_connection(ADMIN_CONNECTION, async {
                db::default_connection()?
                    .query(AssertSqlSafe(query.to_owned()))
                    .statement()
                    .await
            })
            .await;
            assert!(refused.is_err(), "the admin user reads {query}");
        }

        Ok(())
    })
    .await
}
