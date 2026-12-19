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
        MailKind::Dormancy,
        MailKind::RetentionNotice,
        MailKind::DeletionConfirmed,
    ];
    for kind in allowed {
        assert!(kind.while_pending(), "{kind:?}");
    }
    for kind in [MailKind::DeclaratieSubmitted, MailKind::BoekjaarReopened] {
        assert!(!kind.while_pending(), "{kind:?}");
    }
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
        Boekjaar::close(&pen, id).await?;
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
