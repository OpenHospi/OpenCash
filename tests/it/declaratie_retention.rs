// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{AuditAction, AuditRecord, Declaratie, DeclaratieStatus, Document, VerenigingId};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;

use super::declaraties::{get, last, post, submit};
use super::roles::Cast;

const QUESTION: &str = "Did you check that no order to preserve data runs for vereniging";

async fn clear(app: &Application, vereniging: VerenigingId, checked: bool) -> laravel::testing::TestCommandResult {
    app.command_args(["declaraties:clear", &vereniging.to_string()])
        .expects_confirmation(format!("{QUESTION} `{vereniging}`?"), checked)
        .await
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
// declaratie go 12 months after the rejection, counted in Dutch calendar days; the decision stays.
#[laravel::test]
async fn a_rejected_declaraties_receipt_and_iban_go_on_the_day_twelve_months_on(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3495, 7).await.assert_redirect();
    let approved = last(a).await?.id;
    submit(&app, a, &cast.lid, 4500, 7).await.assert_redirect();
    let rejected = last(a).await?;
    let receipt = rejected.document_id.expect("a submitted declaratie has its receipt");
    let files = format!("documents/{a}/{receipt}/1");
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
        json!({ "account": super::declaraties::account(a, "4010").await?, "kind": "aankoop" }),
    )
    .await
    .assert_redirect();

    // The day before the 12 months, nothing goes.
    app.travel_to(date(2027, 10, 12).at(23, 59, 0, 0).in_tz("Europe/Amsterdam")?);
    clear(&app, a, true)
        .await
        .assert_successful()
        .assert_error_output_contains("Removed the receipt and IBAN of 0 rejected");
    assert!(last(a).await?.iban.is_some());
    disk.assert_exists(&files).await;

    // On the day itself, the receipt, its files and the IBAN go; the decision and reason stay.
    app.travel_to(date(2027, 10, 13).at(0, 0, 30, 0).in_tz("Europe/Amsterdam")?);
    clear(&app, a, true)
        .await
        .assert_successful()
        .assert_error_output_contains("Removed the receipt and IBAN of 1 rejected");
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
    clear(&app, a, true).await.assert_successful();
    assert_eq!(cleared_records(a).await?, 1);
    Ok(())
}

#[laravel::test]
async fn nothing_goes_without_the_check_for_an_order_to_preserve(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 4500, 7).await.assert_redirect();
    let id = last(a).await?.id;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/declaraties/{id}/afwijzing"),
        json!({ "reason": "Geen bon" }),
    )
    .await
    .assert_redirect();
    app.travel(400.days());

    clear(&app, a, false).await.assert_failed();
    assert!(last(a).await?.iban.is_some());
    assert_eq!(cleared_records(a).await?, 0);
    Ok(())
}
