// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Booking Mollie's proposals without a click (#833): a setting, off by default, that only the
//! penningmeester switches, and entries that record "OpenCash automatisch", the rule and who
//! turned it on.

use app::models::{
    AuditAction, AuditRecord, Automatic, JournalEntry, JournalEntryId, MollieConnection, MollieInvoice,
    MollieSettlement, MollieTransaction, MollieTransactionId, User, VerenigingId,
};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::database::check_now;
use crate::mollie::with_mollie;
use crate::mollie_day::{TE_VERWERKEN, account, confirm, movement, started};
use crate::mollie_invoice::{plichtig, waiting};
use crate::mollie_settlement::{example, settlement};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const AUTOMATIC: &str = "/integrations/mollie/automatic";
const KOPPELINGEN: &str = "/settings/koppelingen/mollie";

async fn turn(app: &Application, vereniging: VerenigingId, user: &User, on: bool) -> TestResponse {
    as_user(app.post(AUTOMATIC).json(json!({ "on": on })), vereniging, user).await
}

async fn connection(vereniging: VerenigingId) -> laravel::Result<MollieConnection> {
    vereniging
        .scope(async || MollieConnection::of(vereniging).await?.or_abort(404))
        .await
}

async fn switched(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::MollieAutomaticChanged))
                .count()
                .await
        })
        .await
}

async fn entry_of(vereniging: VerenigingId, id: MollieTransactionId) -> laravel::Result<Option<JournalEntry>> {
    vereniging
        .scope(async || {
            let Some(entry) = MollieTransaction::find_or_fail(id).await?.journal_entry_id else {
                return Ok(None);
            };
            JournalEntry::find(entry).await
        })
        .await
}

async fn book(vereniging: VerenigingId) -> laravel::Result<()> {
    vereniging
        .scope(async || MollieConnection::book_automatically(vereniging, "test").await)
        .await
}

/// Books a payment of key 1 on 8100 by hand and keeps that coding with Onthouden, so the next
/// payment of that key is proposed on it by a rule.
async fn coded(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<()> {
    chosen(app, vereniging, pen, true).await
}

/// Books a payment of key 1 on 8100 by hand, kept with Onthouden when `remember` is set.
async fn chosen(app: &Application, vereniging: VerenigingId, pen: &User, remember: bool) -> laravel::Result<()> {
    let first = movement(
        vereniging,
        "payment",
        "tr_Synthetic01",
        1_000,
        date(2026, 9, 14),
        Some(1),
    )
    .await?;
    let fees = account(vereniging, "8100").await?;
    confirm(
        app,
        vereniging,
        pen,
        "2026-09-14",
        json!([{ "transaction": first, "account": fees, "remember": remember }]),
    )
    .await
    .assert_redirect();

    Ok(())
}

// NOTE: owner decision of 2026-12-15 (docs/ARCHITECTURE.md 4.12): fully automatic booking is a
// setting, off by default.
#[laravel::test(app = with_mollie)]
async fn the_setting_starts_off_and_only_the_penningmeester_switches_it(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    started(&app, a, &cast.pen).await?;
    assert_eq!(connection(a).await?.automatic_by, None);
    let page = as_user(app.get(KOPPELINGEN), a, &cast.pen).await;
    assert_eq!(
        page.assert_inertia().prop("details").map(|mollie| &mollie["automatic"]),
        Some(&Value::Null)
    );

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        turn(&app, a, user, true).await.assert_forbidden();
    }
    assert_eq!(connection(a).await?.automatic_by, None);
    assert_eq!(switched(a).await?, 0);

    turn(&app, a, &cast.pen, true).await.assert_redirect();
    let on = connection(a).await?;
    assert_eq!(on.automatic_by, Some(cast.pen.id));
    assert!(on.automatic_at.is_some());
    turn(&app, a, &cast.pen, true).await.assert_redirect();
    assert_eq!(switched(a).await?, 1, "turning it on again changes nothing");
    let page = as_user(app.get(KOPPELINGEN), a, &cast.bestuurslid).await;
    let shown = page.assert_inertia().prop("details").cloned().unwrap_or_default();
    assert_eq!(shown["automatic"]["by"], json!("Pen"));

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        turn(&app, a, user, false).await.assert_forbidden();
    }
    turn(&app, a, &cast.pen, false).await.assert_redirect();
    let off = connection(a).await?;
    assert_eq!((off.automatic_by, off.automatic_at), (None, None));
    assert_eq!(switched(a).await?, 2);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_switches_the_setting(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    turn(&app, b, &pen_b, true).await.assert_not_found();
    assert_eq!(connection(a).await?.automatic_by, None);
    assert_eq!(switched(a).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn while_the_setting_is_off_every_proposal_waits(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    coded(&app, a, &pen).await?;
    let next = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;
    a.scope(async || MollieSettlement::store(a, &settlement(example()), date(2026, 9, 16)).await)
        .await?;

    book(a).await?;

    assert!(entry_of(a, next).await?.is_none());
    let settlements = a.scope(async || MollieSettlement::proposals(a).await).await?;
    assert_eq!(settlements.len(), 1);

    Ok(())
}

// NOTE: AWR art. 52 lid 6: the inspecteur gets insight into how the administratie works, so an
// automatic entry records "OpenCash automatisch", its rule and who turned the rule on.
#[laravel::test(app = with_mollie)]
async fn a_whole_proposal_books_as_opencash_automatisch_with_its_rule(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    plichtig(a, &cast.pen).await?;
    started(&app, a, &cast.pen).await?;
    coded(&app, a, &cast.pen).await?;
    let next = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;
    a.scope(async || MollieSettlement::store(a, &settlement(example()), date(2026, 9, 16)).await)
        .await?;
    let invoice = waiting(a).await?;
    turn(&app, a, &cast.pen, true).await.assert_redirect();

    book(a).await?;
    check_now().await?;

    let entry = entry_of(a, next).await?.or_abort(500)?;
    assert_eq!(entry.automatic, Some(Automatic::MollieDay));
    assert_eq!(entry.posted_by, cast.pen.id);
    assert_eq!(entry.booked_on, date(2026, 9, 15));
    let costs = a
        .scope(async || MollieSettlement::query().first_or_fail().await)
        .await?;
    let costs_entry: JournalEntryId = costs.journal_entry_id.or_abort(500)?;
    let costs_entry = a.scope(async || JournalEntry::find_or_fail(costs_entry).await).await?;
    assert_eq!(costs_entry.automatic, Some(Automatic::MollieSettlement));
    assert_eq!(costs.account_id, Some(account(a, "4610").await?));
    let btw_entry = a
        .scope(async || MollieInvoice::find_or_fail(invoice).await)
        .await?
        .journal_entry_id
        .or_abort(500)?;
    let btw_entry = a.scope(async || JournalEntry::find_or_fail(btw_entry).await).await?;
    assert_eq!(btw_entry.automatic, Some(Automatic::MollieInvoice));

    // A second run finds nothing left to book.
    let entries = a.scope(async || JournalEntry::query().count().await).await?;
    book(a).await?;
    assert_eq!(a.scope(async || JournalEntry::query().count().await).await?, entries);

    let page = as_user(app.get(format!("/boekingen/{}", entry.id)), a, &cast.bestuurslid).await;
    let shown = page.assert_inertia().prop("entry").cloned().unwrap_or_default();
    assert_eq!(shown["automatic"], json!("mollie_day"));
    assert_eq!(shown["postedBy"], json!("Pen"));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_proposal_without_a_coding_or_of_today_waits(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    coded(&app, a, &pen).await?;
    // One movement of the day has no coding, so the whole day waits.
    let known = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;
    let unknown = movement(a, "payment", "tr_Synthetic03", 2_500, date(2026, 9, 15), Some(2)).await?;
    // Today is 18 December 2026 in `started`: the day has not ended.
    let today = movement(a, "payment", "tr_Synthetic04", 3_000, date(2026, 12, 18), Some(1)).await?;
    turn(&app, a, &pen, true).await.assert_redirect();

    book(a).await?;

    for id in [known, unknown, today] {
        assert!(entry_of(a, id).await?.is_none());
    }
    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let days = page.assert_inertia().prop("mollie").cloned().unwrap_or_default();
    assert_eq!(days.as_array().map(Vec::len), Some(2));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_proposal_the_ledger_refuses_waits_and_the_next_still_books(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    coded(&app, a, &pen).await?;
    // No open boekjaar holds 2020, so posting that day is refused.
    let refused = movement(a, "payment", "tr_Synthetic02", 2_000, date(2020, 1, 15), Some(1)).await?;
    let next = movement(a, "payment", "tr_Synthetic03", 2_500, date(2026, 9, 15), Some(1)).await?;
    turn(&app, a, &pen, true).await.assert_redirect();

    book(a).await?;
    check_now().await?;

    assert!(entry_of(a, refused).await?.is_none());
    assert_eq!(
        entry_of(a, next).await?.and_then(|entry| entry.automatic),
        Some(Automatic::MollieDay)
    );

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn the_setting_of_one_vereniging_books_nothing_of_another(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    turn(&app, a, &pen, true).await.assert_redirect();
    let (b, pen_b) = vereniging(&app, "B").await?;
    started(&app, b, &pen_b).await?;
    coded(&app, b, &pen_b).await?;
    let waiting = movement(b, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;

    book(a).await?;
    book(b).await?;

    assert!(entry_of(b, waiting).await?.is_none());

    Ok(())
}

// NOTE: decision of 2026-12-19 on #833: only a coding kept with Onthouden books by itself; the last
// choice for a key stays a proposal, so one ad-hoc choice never repeats itself unseen.
#[laravel::test(app = with_mollie)]
async fn a_proposal_on_the_last_choice_only_waits_for_a_click(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    chosen(&app, a, &pen, false).await?;
    let next = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;
    turn(&app, a, &pen, true).await.assert_redirect();

    book(a).await?;

    assert!(entry_of(a, next).await?.is_none());
    let page = as_user(app.get(TE_VERWERKEN), a, &pen).await;
    let days = page.assert_inertia().prop("mollie").cloned().unwrap_or_default();
    assert_eq!(days[0]["rows"][0]["origin"], json!("last"));

    Ok(())
}

// NOTE: decision of 2026-12-19 on #833: the rule books with the authority of who turned it on, so
// it stands still, shown on Koppelingen and Te verwerken, until a penningmeester turns it on.
#[laravel::test(app = with_mollie)]
async fn the_setting_stands_still_when_its_penningmeester_steps_down(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    started(&app, a, &cast.pen).await?;
    coded(&app, a, &cast.pen).await?;
    turn(&app, a, &cast.pen, true).await.assert_redirect();
    as_user(
        app.post(format!("/settings/users/{}/penningmeester-proposal", cast.aspirant.id)),
        a,
        &cast.bestuurslid,
    )
    .await
    .assert_redirect();
    as_user(
        app.post(format!("/settings/users/{}/penningmeester", cast.aspirant.id)),
        a,
        &cast.pen,
    )
    .await
    .assert_redirect();
    as_user(
        app.put(format!("/settings/users/{}/role", cast.pen.id))
            .form([("kind", "bestuur")]),
        a,
        &cast.aspirant,
    )
    .await
    .assert_redirect();
    let waiting = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;

    book(a).await?;

    assert!(entry_of(a, waiting).await?.is_none());
    let koppelingen = as_user(app.get(KOPPELINGEN), a, &cast.aspirant).await;
    let shown = koppelingen
        .assert_inertia()
        .prop("details")
        .cloned()
        .unwrap_or_default();
    assert_eq!(shown["automatic"]["standsStill"], json!(true));
    assert_eq!(shown["automatic"]["by"], json!("Pen"));
    let te_verwerken = as_user(app.get(TE_VERWERKEN), a, &cast.aspirant).await;
    assert_eq!(
        te_verwerken.assert_inertia().prop("automaticStill"),
        Some(&json!("Pen"))
    );

    // The new penningmeester turns it on in their own name, and it books again.
    turn(&app, a, &cast.aspirant, true).await.assert_redirect();
    assert_eq!(connection(a).await?.automatic_by, Some(cast.aspirant.id));
    assert_eq!(switched(a).await?, 2);
    book(a).await?;
    check_now().await?;
    let entry = entry_of(a, waiting).await?.or_abort(500)?;
    assert_eq!(entry.posted_by, cast.aspirant.id);
    let te_verwerken = as_user(app.get(TE_VERWERKEN), a, &cast.aspirant).await;
    assert_eq!(te_verwerken.assert_inertia().prop("automaticStill"), Some(&Value::Null));

    Ok(())
}
