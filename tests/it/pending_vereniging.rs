// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What a vereniging that waits for its review sends (#558).

use app::models::{
    Boekjaar, DeclaratieNotice, MailKind, ReopenedNotice, UnknownDeviceNotice, Vereniging, VerenigingId,
    VerenigingStatus,
};
use laravel::mail;
use laravel::model::update;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use super::declaraties::{last, submit};
use super::verenigingen::{member, vereniging};

async fn set_status(a: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    a.scope(async || {
        let mut row = Vereniging::find_or_fail(a).await?;
        update!(row { status }).await.map(drop)
    })
    .await
}

// NOTE: decision on #558 (2026-12-18): while pending only the invitation, the codes, security
// notices, the team's notice and the warnings before deletion go out.
#[test]
fn a_pending_vereniging_sends_only_the_allowed_kinds_of_mail() {
    let allowed = [
        MailKind::Invitation,
        MailKind::SignupCode,
        MailKind::RecoveryCode,
        MailKind::UnknownDevice,
        MailKind::FailedSecondFactor,
        MailKind::PasskeyChanged,
        MailKind::HardwareKeyRequired,
        MailKind::TeamSignupNotice,
        MailKind::TeamAnswerNotice,
        MailKind::DecisionNotice,
        MailKind::TeamKvkExtractNotice,
        MailKind::TeamTakeoverNotice,
        MailKind::TakeoverRequested,
        MailKind::TakeoverObjected,
        MailKind::AgreementConfirmed,
        MailKind::AdminNotice,
        MailKind::Dormancy,
        MailKind::RetentionNotice,
        MailKind::LeavingSet,
        MailKind::DeletionConfirmed,
    ];
    for kind in allowed {
        assert!(kind.while_pending(), "{kind:?}");
    }
    let a = VerenigingId::from(1);
    for kind in [MailKind::DeclaratieSubmitted(a), MailKind::BoekjaarReopened(a)] {
        assert!(!kind.while_pending(), "{kind:?}");
    }
}

#[laravel::test]
async fn the_one_send_function_refuses_a_held_mail_while_pending(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    set_status(a, VerenigingStatus::Pending).await?;
    assert!(MailKind::DeclaratieSubmitted(a).to("lid@example.test").await?.is_none());
    assert!(MailKind::BoekjaarReopened(a).to("lid@example.test").await?.is_none());
    assert!(MailKind::Invitation.to("lid@example.test").await?.is_some());

    set_status(a, VerenigingStatus::Active).await?;
    assert!(MailKind::DeclaratieSubmitted(a).to("lid@example.test").await?.is_some());

    Ok(())
}

/// Every mail starts at `MailKind::to`, so a new path cannot skip the check of a pending
/// vereniging (#778).
#[test]
fn every_mail_starts_at_mail_kind() {
    let starts = [
        "mail::to(",
        "mail::mailer(",
        "mail::send(",
        "mail::queue(",
        "mail::send_background(",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![root.clone()];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let starts_here = starts.iter().filter(|start| text.contains(*start)).count();
                if starts_here > 0 && path != root.join("models/vereniging.rs") {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    assert!(found.is_empty(), "start the mail with MailKind::to: {found:?}");
}

#[laravel::test]
async fn a_pending_vereniging_mails_no_declaratie_or_reopened_boekjaar(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let lid = a.scope(async || member("Lid").await).await?;
    submit(&app, a, &lid, 1250, 1).await.assert_redirect();
    let declaratie = last(a).await?;
    let queue = queue::fake();
    a.scope(async || {
        let id = Boekjaar::query().first_or_fail().await?.id;
        Boekjaar::close(&pen, id, None).await?;
        Boekjaar::reopen(&pen, id, "Late bon").await
    })
    .await?;
    let reopened = queue.pushed::<ReopenedNotice>();
    assert_eq!(reopened.len(), 1);
    set_status(a, VerenigingStatus::Pending).await?;

    let mail = mail::fake();
    app.job(DeclaratieNotice {
        vereniging: a,
        declaratie: declaratie.id,
    })
    .await
    .assert_succeeded();
    app.job(ReopenedNotice { ..*reopened[0].job() })
        .await
        .assert_succeeded();
    mail.assert_nothing_sent();

    app.job(UnknownDeviceNotice {
        vereniging: a,
        user: lid.id,
        at: Timestamp::now(),
    })
    .await
    .assert_succeeded();
    mail.assert_sent_times::<app::models::UnknownDeviceMail>(1);

    set_status(a, VerenigingStatus::Active).await?;
    app.job(DeclaratieNotice {
        vereniging: a,
        declaratie: declaratie.id,
    })
    .await
    .assert_succeeded();
    app.job(ReopenedNotice { ..*reopened[0].job() })
        .await
        .assert_succeeded();
    mail.assert_sent_times::<app::models::DeclaratieMail>(1);
    mail.assert_sent_times::<app::models::ReopenedMail>(1);

    Ok(())
}
