// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The files read in from the package before go when their retention ends: the closed file on its
//! own date, the current file and the switch with the first boekjaar (docs/ARCHITECTURE.md 4.11).

use app::models::retention::{RetentionMail, RetentionMailing};
use app::models::xaf_switch::FileKind;
use app::models::{AuditAction, AuditRecord, XafAccount, XafCode, XafFile, XafLine, XafSwitch};
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil::date;

use super::retention::run_on;
use super::verenigingen::vereniging;
use super::xaf_import::{bytes, file, switched};

/// Counts the lines of the file of `kind`.
async fn lines_of(kind: FileKind) -> laravel::Result<usize> {
    let mut count = 0;
    for file in XafFile::query().filter(XafFile::kind.eq(kind)).get().await? {
        count += XafLine::query()
            .filter(XafLine::xaf_file_id.eq(file.id))
            .count()
            .await?;
    }

    Ok(count as usize)
}

// NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4 (7 years); docs/ARCHITECTURE.md 4.11: one year more and
// one notice 3 months before; the closed year ends before the first.
#[laravel::test]
async fn the_closed_file_goes_on_its_own_date_and_the_current_file_stays(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, Some(bytes(&file()))).await?;
    let (closed, current_lines) = a
        .scope(async || {
            let closed = XafFile::query()
                .filter(XafFile::kind.eq(FileKind::Afgesloten))
                .first_or_fail()
                .await?;
            assert!(lines_of(FileKind::Afgesloten).await? > 0);
            Ok((closed.id, lines_of(FileKind::Lopend).await?))
        })
        .await?;
    assert!(current_lines > 0);

    // The closed year ends on 2026-08-31: kept until 2034-08-31, deleted on 2034-09-01.
    let queue = queue::fake();
    for (on, notices) in [
        (date(2034, 5, 30), 0),
        (date(2034, 5, 31), 1),
        (date(2034, 7, 31), 1),
        (date(2034, 8, 31), 1),
    ] {
        run_on(&app, on).await?;
        assert_eq!(queue.pushed::<RetentionMailing>().len(), notices, "notices on {on}");
        assert!(
            a.scope(async || XafFile::query().filter(XafFile::id.eq(closed)).exists().await)
                .await?,
            "kept on {on}"
        );
    }
    let pushed = queue.pushed::<RetentionMailing>();
    let job = pushed[0].job();
    assert_eq!((job.xaf_file, job.deleted_from), (Some(closed), date(2034, 9, 1)));

    let mail = mail::fake();
    app.job(RetentionMailing { ..*job }).await.assert_succeeded();
    mail.assert_sent_where::<RetentionMail>(|notice| {
        notice.has_to("pen@example.test")
            && notice.text().is_some_and(|text| {
                text.contains("de XAF van boekjaar 2025-09-01 tot en met 2026-08-31")
                    && text.contains("Op of na 2034-09-01")
            })
    });

    run_on(&app, date(2034, 9, 1)).await?;
    a.scope(async || {
        assert!(!XafFile::query().filter(XafFile::id.eq(closed)).exists().await?);
        assert_eq!(lines_of(FileKind::Afgesloten).await?, 0);
        assert_eq!(
            lines_of(FileKind::Lopend).await?,
            current_lines,
            "the current file stays"
        );
        assert!(
            XafSwitch::query().exists().await?,
            "the switch stays with the first boekjaar"
        );
        // Every account and code left is one a line of the current file uses.
        for account in XafAccount::query().get().await? {
            assert!(
                XafLine::query()
                    .filter(XafLine::xaf_account_id.eq(account.id))
                    .exists()
                    .await?,
                "account {} is used",
                account.acc_id
            );
        }
        let unused_codes = db::query!(
            "SELECT count(*) FROM xaf_codes c
              WHERE NOT EXISTS (SELECT FROM xaf_lines x WHERE c.id IN (x.cost_id, x.project_id, x.vat_id))"
        )
        .scalar::<i64>()
        .await?;
        assert_eq!(unused_codes, Some(0));
        assert!(XafCode::query().exists().await?, "the codes of the current file stay");
        let record = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::XafFileDeleted))
            .first_or_fail()
            .await?;
        assert_eq!(record.subject_id, i64::from(closed));
        assert_eq!(record.actor_id, None);
        Ok(())
    })
    .await?;

    // The first boekjaar ends on 2027-08-31 and takes the switch and the current file with it.
    for on in [
        date(2035, 5, 31),
        date(2035, 7, 31),
        date(2035, 8, 24),
        date(2035, 9, 1),
    ] {
        run_on(&app, on).await?;
    }
    a.scope(async || {
        assert!(!XafSwitch::query().exists().await?);
        assert!(!XafFile::query().exists().await?);
        assert!(!XafLine::query().exists().await?);
        assert!(!XafAccount::query().exists().await?);
        assert!(!XafCode::query().exists().await?);
        assert!(
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BoekjaarDeleted))
                .exists()
                .await?
        );
        Ok(())
    })
    .await?;

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12: a confirmed switch is history; only the retention run removes it.
#[laravel::test]
async fn only_the_retention_run_removes_a_confirmed_switch(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switched(&app, a, &pen, Some(bytes(&file()))).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    switched(&app, b, &pen_b, Some(bytes(&file()))).await?;
    let closed_b = b
        .scope(async || {
            XafFile::query()
                .filter(XafFile::kind.eq(FileKind::Afgesloten))
                .first_or_fail()
                .await
        })
        .await?
        .id;

    a.scope(async || {
        let closed = XafFile::query()
            .filter(XafFile::kind.eq(FileKind::Afgesloten))
            .first_or_fail()
            .await?
            .id;
        for sql in [
            format!("DELETE FROM xaf_files WHERE id = {closed}"),
            format!("DELETE FROM xaf_lines WHERE xaf_file_id = {closed}"),
            "DELETE FROM xaf_switches".to_owned(),
            format!(
                "SELECT set_config('opencash.retention_erase', 'on', true); DELETE FROM xaf_lines WHERE xaf_file_id = {closed}"
            ),
        ] {
            let refused =
                db::transaction(async |tx| tx.query(db::AssertSqlSafe(sql.as_str())).unprepared().await.map(drop)).await;
            assert!(
                refused.as_ref().is_err_and(|error| error.to_string().contains("kept")),
                "{sql}: {refused:?}"
            );
        }
        // Before its date the call deletes nothing, and another vereniging's file is out of reach.
        for (file, on, outcome) in [
            (closed, "2034-08-31", "not_due"),
            (closed_b, "2034-09-01", "erased_before"),
        ] {
            let answer = db::query!("SELECT erase_xaf_file({file}, {on}::date)")
                .scalar::<String>()
                .await?;
            assert_eq!(answer.as_deref(), Some(outcome), "{file} on {on}");
        }
        assert!(XafFile::query().filter(XafFile::id.eq(closed)).exists().await?);
        Ok(())
    })
    .await?;
    assert!(
        b.scope(async || XafFile::query().filter(XafFile::id.eq(closed_b)).exists().await)
            .await?
    );

    Ok(())
}
