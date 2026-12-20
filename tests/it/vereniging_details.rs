// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Vereniging: the bestuur changes the name and the general e-mail address and
//! every bestuurslid hears of it; nobody changes the KvK number there (decision on #1091).

use app::encryption;
use app::mail::{VerenigingDetailsMail, VerenigingDetailsNotice};
use app::models::{AuditAction, AuditRecord, Grant, User, Vereniging, VerenigingId};
use laravel::db;
use laravel::mail;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;

use super::documents::session;
use super::verenigingen::{give_role, member, vereniging};

const SETTINGS: &str = "/settings/vereniging";

async fn change(app: &Application, vereniging: VerenigingId, user: &User, fields: &[(&str, &str)]) -> TestResponse {
    app.put(SETTINGS)
        .acting_as(user)
        .with_session(session(vereniging))
        .from(SETTINGS)
        .form(fields.to_vec())
        .await
}

async fn page(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    app.get(SETTINGS)
        .acting_as(user)
        .with_session(session(vereniging))
        .await
}

/// A vereniging with its role address, a bestuurslid, an aspirant, a kascommissielid and a member.
async fn with_bestuur(app: &Application) -> laravel::Result<(VerenigingId, User, [User; 4])> {
    let (a, pen) = vereniging(app, "Synthetica").await?;
    let others = a
        .scope(async || {
            let sealed =
                encryption::encrypt(a, &format!("verenigingen/{a}/role_address"), b"bestuur@example.test").await?;
            db::query!("UPDATE verenigingen SET role_address = {sealed}, kvk_number = '12345678' WHERE id = {a}")
                .update()
                .await?;
            let bestuur = member("Bestuurslid").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
            let aspirant = member("Aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let kascommissie = member("Kascommissielid").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok([bestuur, aspirant, kascommissie, member("Lid").await?])
        })
        .await?;

    Ok((a, pen, others))
}

async fn details(vereniging: VerenigingId) -> laravel::Result<(String, Option<String>, Option<String>)> {
    vereniging
        .scope(async || {
            let found = Vereniging::find_or_fail(vereniging).await?;
            let notices = found.decrypt_role_address().await?;
            Ok((found.name, found.kvk_number, notices))
        })
        .await
}

// NOTE: decision on #1091 (owner, 2026-12-20): the bestuur changes the name and the address for
// notices, and every bestuurslid gets a mail about the change.
#[laravel::test]
async fn a_bestuurslid_changes_the_details_and_the_bestuur_hears_of_it(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let mail = mail::fake();
    let (a, _, [bestuur, ..]) = with_bestuur(&app).await?;

    page(&app, a, &bestuur)
        .await
        .assert_inertia()
        .component("Settings/Vereniging")
        .equals("name", "Synthetica")
        .equals("kvk", "12345678")
        .equals("notices", "bestuur@example.test")
        .equals("canEdit", true);

    let changed = change(
        &app,
        a,
        &bestuur,
        &[
            ("name", " Studievereniging Synthetica "),
            ("notices", "Penningmeester@Example.test"),
            ("kvk", "87654321"),
        ],
    )
    .await;
    changed.assert_redirect_to(SETTINGS);
    assert_eq!(
        details(a).await?,
        (
            "Studievereniging Synthetica".to_owned(),
            Some("12345678".to_owned()),
            Some("penningmeester@example.test".to_owned())
        ),
        "the KvK number stays"
    );
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::VerenigingDetailsChanged))
                .count()
                .await
        })
        .await?;
    assert_eq!(audited, 1);
    // The old address for notices hears of the change at once (decision on #1091).
    mail.assert_sent_times::<VerenigingDetailsMail>(1);
    mail.assert_sent_to::<VerenigingDetailsMail>("bestuur@example.test");

    let pushed = queue.pushed::<VerenigingDetailsNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert!(job.name && job.notices);
    app.job(VerenigingDetailsNotice { ..*job }).await.assert_succeeded();
    mail.assert_sent_times::<VerenigingDetailsMail>(4);
    for to in [
        "pen@example.test",
        "Bestuurslid@example.test",
        "penningmeester@example.test",
    ] {
        mail.assert_sent_to::<VerenigingDetailsMail>(to);
    }

    // The same details again change nothing and tell nobody.
    change(
        &app,
        a,
        &bestuur,
        &[
            ("name", "Studievereniging Synthetica"),
            ("notices", "penningmeester@example.test"),
        ],
    )
    .await
    .assert_redirect_to(SETTINGS);
    assert_eq!(queue.pushed::<VerenigingDetailsNotice>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_the_bestuur_changes_the_details(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (a, _, [_, aspirant, kascommissie, lid]) = with_bestuur(&app).await?;

    page(&app, a, &aspirant).await.assert_inertia().equals("canEdit", false);
    page(&app, a, &kascommissie).await.assert_forbidden();
    page(&app, a, &lid).await.assert_forbidden();
    for user in [&aspirant, &kascommissie, &lid] {
        change(&app, a, user, &[("name", "Overgenomen"), ("notices", "x@example.test")])
            .await
            .assert_forbidden();
    }
    assert_eq!(details(a).await?.0, "Synthetica");
    assert!(queue.pushed::<VerenigingDetailsNotice>().is_empty());

    Ok(())
}

#[laravel::test]
async fn a_missing_name_or_a_wrong_address_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_bestuur(&app).await?;
    let long = "n".repeat(201);

    for (fields, field) in [
        ([("name", ""), ("notices", "bestuur@example.test")], "name"),
        ([("name", long.as_str()), ("notices", "bestuur@example.test")], "name"),
        ([("name", "Synthetica"), ("notices", "geen adres")], "notices"),
        ([("name", "Synthetica"), ("notices", "")], "notices"),
    ] {
        change(&app, a, &pen, &fields)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }
    assert_eq!(details(a).await?.2.as_deref(), Some("bestuur@example.test"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 (#558): a pending vereniging reaches no third party, and the
// general e-mail address could be anyone's.
#[laravel::test]
async fn a_pending_vereniging_sends_no_mail_about_its_details(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (a, pen, _) = with_bestuur(&app).await?;
    a.scope(async || {
        db::query!("UPDATE verenigingen SET status = 'pending' WHERE id = {a}")
            .update()
            .await
            .map(drop)
    })
    .await?;

    change(
        &app,
        a,
        &pen,
        &[("name", "Synthetica"), ("notices", "iemand@example.test")],
    )
    .await
    .assert_redirect_to(SETTINGS);
    let pushed = queue.pushed::<VerenigingDetailsNotice>();
    let mail = mail::fake();
    app.job(VerenigingDetailsNotice { ..*pushed[0].job() })
        .await
        .assert_succeeded();
    mail.assert_nothing_sent();

    Ok(())
}
