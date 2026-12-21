// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{AuditAction, AuditRecord, Declaratie, DeclaratieStatus, Document, VerenigingId};
use laravel::db;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;

use super::database::{unique_id, with_own_database};
use super::declaraties::{get, last, post, submit};
use super::retention::hold;
use super::roles::Cast;

/// Submits a declaratie for the cast's member and rejects it as its penningmeester.
async fn reject_one(app: &Application, cast: &Cast) -> laravel::Result<Declaratie> {
    submit(app, cast.id, &cast.lid, 4500, 7).await.assert_redirect();
    let declaratie = last(cast.id).await?;
    post(
        app,
        cast.id,
        &cast.pen,
        &format!("/declaraties/{}/afwijzing", declaratie.id),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();
    Ok(declaratie)
}

async fn cleared_records(a: VerenigingId) -> laravel::Result<u64> {
    a.scope(async || {
        AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::DeclaratieCleared))
            .count()
            .await
    })
    .await
}

// NOTE: AVG art. 5 lid 1 onder e; owner, 2026-12-15: the receipt and IBAN of a rejected
// declaratie go 12 months after the rejection, counted in Dutch calendar days, in every vereniging;
// the decision stays.
#[laravel::test]
async fn a_rejected_declaraties_receipt_and_iban_go_on_the_day_twelve_months_on(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let other = Cast::new(&app, "B").await?;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let approved = last(a).await?.id;
    submit(&app, a, &cast.lid, 4500, 7).await.assert_redirect();
    let rejected = last(a).await?;
    let receipt = rejected.document_id.expect("a submitted declaratie has its receipt");
    let files = format!("documents/{a}/{receipt}/original");
    disk.assert_exists(&files).await;

    // Rejected just after midnight on 13 October in the Netherlands, still 12 October in UTC.
    app.travel_to(date(2026, 10, 13).at(0, 30, 0, 0).in_tz("Europe/Amsterdam")?);
    post(
        &app,
        a,
        &cast.pen,
        &format!("/declaraties/{}/afwijzing", rejected.id),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();
    post(
        &app,
        a,
        &cast.pen,
        &format!("/declaraties/{approved}/goedkeuring"),
        json!({ "account": super::declaraties::account(a, "4010").await?, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(a).await? }),
    )
    .await
    .assert_redirect();
    let elsewhere = reject_one(&app, &other).await?;

    // The day before the 12 months, nothing goes.
    app.travel_to(date(2027, 10, 12).at(23, 59, 0, 0).in_tz("Europe/Amsterdam")?);
    Declaratie::clear_rejected().await?;
    assert!(last(a).await?.iban.is_some());
    disk.assert_exists(&files).await;
    assert_eq!(cleared_records(a).await?, 0);

    // On the day itself, the receipt, its files and the IBAN go; the decision and reason stay.
    app.travel_to(date(2027, 10, 13).at(0, 0, 30, 0).in_tz("Europe/Amsterdam")?);
    Declaratie::clear_rejected().await?;
    let kept = last(a).await?;
    assert_eq!(kept.id, rejected.id);
    assert_eq!(
        (
            kept.document_id,
            kept.iban.as_ref(),
            kept.holder.as_ref(),
            kept.iban_index.as_ref()
        ),
        (None, None, None, None)
    );
    assert_eq!(kept.status, DeclaratieStatus::Afgewezen);
    assert!(kept.decided_at.is_some());
    assert_eq!(kept.decrypt_reason().await?.as_deref(), Some("Geen bon"));
    let gone = a
        .scope(async || Document::query().filter(Document::id.eq(receipt)).exists().await)
        .await?;
    assert!(!gone, "the receipt's row is deleted");
    disk.assert_missing(&files).await;
    assert_eq!(cleared_records(a).await?, 1);
    let cleared_elsewhere = last(other.id).await?;
    assert_eq!(cleared_elsewhere.id, elsewhere.id);
    assert_eq!(
        (cleared_elsewhere.document_id, cleared_elsewhere.iban.as_ref()),
        (None, None),
        "every vereniging is cleared"
    );
    let page = get(&app, a, &cast.lid, &format!("/declaraties/{}", rejected.id)).await;
    page.assert_ok();

    // The approved declaratie keeps everything, and a second run removes nothing more.
    let paid = a
        .scope(async || {
            Declaratie::query()
                .filter(Declaratie::id.eq(approved))
                .first_or_fail()
                .await
        })
        .await?;
    assert!(paid.iban.is_some() && paid.document_id.is_some());
    Declaratie::clear_rejected().await?;
    assert_eq!(cleared_records(a).await?, 1);
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.14: nothing of a vereniging goes while a preservation order for
// it runs; the order holds no other vereniging. The hold is an admin record, so it commits.
#[laravel::test]
async fn a_held_vereniging_keeps_its_rejected_declaraties_until_the_hold_is_lifted(
    app: Application,
) -> laravel::Result<()> {
    with_own_database(&app, "declaratie_holds", 4, &[], async |own| {
        let _disk = storage::fake("local")?;
        let _queue = queue::fake();
        let start = unique_id();
        db::query!("SELECT setval('verenigingen_id_seq', {start})")
            .statement()
            .await?;
        let held = Cast::new(own, "A").await?;
        let free = Cast::new(own, "B").await?;
        reject_one(own, &held).await?;
        reject_one(own, &free).await?;
        hold(held.id, "hold_started").await?;
        own.travel(400.days());

        Declaratie::clear_rejected().await?;
        assert!(last(held.id).await?.iban.is_some(), "kept under the hold");
        assert_eq!(cleared_records(held.id).await?, 0);
        assert!(
            last(free.id).await?.iban.is_none(),
            "the hold keeps no other vereniging"
        );

        hold(held.id, "hold_lifted").await?;
        Declaratie::clear_rejected().await?;
        assert!(last(held.id).await?.iban.is_none(), "gone once the hold is lifted");
        assert_eq!(cleared_records(held.id).await?, 1);
        Ok(())
    })
    .await
}
