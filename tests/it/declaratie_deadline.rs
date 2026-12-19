// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{AuditAction, AuditRecord, Declaratie, Document, User, VerenigingId};
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::json;

use super::bank_import::iban;
use super::declaraties::{get, last, photo, prop};
use super::documents::session;
use super::roles::Cast;
use super::verenigingen::vereniging;
use super::year_end::tick_all;

const SETTINGS: &str = "/settings/declaraties";

/// Hands in a declaratie of an expense on 5 October 2026 as `user`, with `reason` for coming late.
async fn hand_in(app: &Application, a: VerenigingId, user: &User, reason: Option<&str>) -> TestResponse {
    let iban = iban(7);
    let mut form = vec![
        ("date", "2026-10-05"),
        ("cents", "1250"),
        ("description", "Taart"),
        ("iban", iban.as_str()),
        ("holder", "Synthetisch Lid"),
    ];
    if let Some(reason) = reason {
        form.push(("late_reason", reason));
    }
    app.post("/declaraties")
        .acting_as(user)
        .with_session(session(a))
        .from("/declaraties")
        .form(form)
        .attach("receipt", Attachment::from_data(photo(), "bon.png"))
        .await
}

/// Moves the clock to noon of `day` in the Netherlands.
fn on(app: &Application, day: Date) -> laravel::Result<()> {
    app.travel_to(day.at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    Ok(())
}

async fn count(a: VerenigingId) -> laravel::Result<(u64, u64)> {
    a.scope(async || Ok((Declaratie::query().count().await?, Document::query().count().await?)))
        .await
}

// NOTE: decision on #437 (2026-12-18): the deadline is 60 days after the expense date by default; a
// later declaratie is accepted with the member's reason, never refused, and the penningmeester sees it.
#[laravel::test]
async fn a_declaratie_past_the_deadline_is_accepted_with_the_members_reason(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;

    // The 60th day after the expense is on time and asks for no reason.
    on(&app, date(2026, 12, 4))?;
    let page = get(&app, a, &cast.lid, "/declaraties").await;
    assert_eq!(
        (prop(&page, "lateBefore"), prop(&page, "deadlineDays")),
        (json!("2026-10-05"), json!(60))
    );
    hand_in(&app, a, &cast.lid, None).await.assert_redirect();
    let on_time = last(a).await?;
    assert_eq!(on_time.late_reason, None);

    // The 61st day asks for the reason, and keeps nothing until it is given.
    on(&app, date(2026, 12, 5))?;
    for missing in [None, Some("  ")] {
        hand_in(&app, a, &cast.lid, missing)
            .await
            .assert_invalid_messages(&[("late_reason", "lateReason")]);
    }
    assert_eq!(
        count(a).await?,
        (1, 1),
        "a refused form keeps no declaratie and no receipt"
    );
    hand_in(&app, a, &cast.lid, Some(" Bon pas later gevonden "))
        .await
        .assert_redirect();
    let late = last(a).await?;
    let sealed = late.late_reason.clone().expect("a late declaratie keeps its reason");
    assert!(
        !sealed.windows(5).any(|part| part == b"later"),
        "the reason is encrypted"
    );
    assert_eq!(
        late.decrypt_late_reason().await?.as_deref(),
        Some("Bon pas later gevonden")
    );

    // The penningmeester sees it as late with the reason, in the queue and on its page.
    let queue = get(&app, a, &cast.pen, "/declaraties/beoordelen").await;
    let flags: Vec<_> = prop(&queue, "queue")
        .as_array()
        .expect("a queue")
        .iter()
        .map(|row| (row["id"].clone(), row["late"].clone()))
        .collect();
    assert_eq!(
        flags,
        vec![(json!(on_time.id), json!(false)), (json!(late.id), json!(true))]
    );
    let shown = get(&app, a, &cast.pen, &format!("/declaraties/{}", late.id)).await;
    assert_eq!(
        prop(&shown, "declaratie")["lateReason"],
        json!("Bon pas later gevonden")
    );
    assert!(
        !prop(&shown, "review").is_null(),
        "the penningmeester may still approve it"
    );
    Ok(())
}

// NOTE: decision on #437 (2026-12-18): an expense in a closed boekjaar is late by itself.
#[laravel::test]
async fn an_expense_in_a_closed_boekjaar_is_late_within_the_days(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    on(&app, date(2026, 10, 10))?;
    let first = a
        .scope(async || Ok(app::models::Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let boekjaren = |path: String| {
        app.post(path)
            .acting_as(&cast.pen)
            .with_session(session(a))
            .from("/settings/boekjaren")
    };
    boekjaren("/settings/boekjaren".to_owned()).await.assert_redirect();
    a.scope(async || tick_all(&cast.pen, first).await).await?;
    boekjaren(format!("/settings/boekjaren/{first}/afsluiting"))
        .await
        .assert_redirect();

    let page = get(&app, a, &cast.lid, "/declaraties").await;
    assert_eq!(prop(&page, "lateBefore"), json!("2027-09-01"));
    hand_in(&app, a, &cast.lid, None)
        .await
        .assert_invalid_messages(&[("late_reason", "lateReason")]);
    hand_in(&app, a, &cast.lid, Some("Bon pas later gevonden"))
        .await
        .assert_redirect();
    assert!(last(a).await?.late_reason.is_some());
    Ok(())
}

// NOTE: decision on #437 (2026-12-18): the penningmeester sets the deadline; the other roles read it.
#[laravel::test]
async fn only_the_penningmeester_sets_the_deadline_of_the_own_vereniging(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let put = async |user: &User, v: VerenigingId, body| {
        app.put(SETTINGS)
            .acting_as(user)
            .with_session(session(v))
            .from(SETTINGS)
            .json(body)
            .await
    };
    let days = async |v: VerenigingId| v.scope(async || Declaratie::deadline_days(v).await).await;

    let page = get(&app, a, &cast.pen, SETTINGS).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Declaraties")
        .equals("deadlineDays", 60)
        .equals("canConfigure", true);
    for reader in [&cast.bestuurslid, &cast.aspirant] {
        get(&app, a, reader, SETTINGS)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("canConfigure", false);
    }
    get(&app, a, &cast.lid, SETTINGS).await.assert_forbidden();

    for refused in [&cast.bestuurslid, &cast.aspirant, &cast.kascommissie, &cast.lid] {
        put(refused, a, json!({ "days": 30 })).await.assert_forbidden();
    }
    for wrong in [json!({ "days": 0 }), json!({ "days": -5 }), json!({})] {
        put(&cast.pen, a, wrong)
            .await
            .assert_invalid_messages(&[("days", "deadlineDays")]);
    }
    assert_eq!(days(a).await?, 60);

    put(&cast.pen, a, json!({ "days": 90 })).await.assert_redirect();
    assert_eq!(
        (days(a).await?, days(b).await?),
        (90, 60),
        "another vereniging keeps its own"
    );
    a.scope(async || {
        let set = AuditRecord::query()
            .filter(
                AuditRecord::action.eq(AuditAction::DeclaratieDeadlineSet) & AuditRecord::subject_id.eq(i64::from(a)),
            )
            .count()
            .await?;
        assert_eq!(set, 1);
        Ok(())
    })
    .await?;

    // The penningmeester of another vereniging changes only the own.
    put(&pen_b, b, json!({ "days": 14 })).await.assert_redirect();
    assert_eq!((days(a).await?, days(b).await?), (90, 14));
    Ok(())
}
