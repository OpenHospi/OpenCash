// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A Congressus invoice paid through Mollie leaves no open item on the member's relatie (#1120):
//! the invoice's booking or the next Mollie day moves what Congressus reports paid through Mollie
//! onto debiteuren without a relatie, where the Mollie day credits the payment. Over synthetic
//! invoices and movements, Mollie and Congressus faked.

use std::collections::HashMap;

use app::models::{AccountId, CongressusSync, JournalLine, RelatieId, User, VerenigingId, relatie::Open};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::congressus_proposals::{book, entry_lines, id_of, member_relatie, of, row};
use crate::congressus_sync::{invoice, page, with_key};
use crate::database::check_now;
use crate::mollie::{GRANTED, mollie, tokens};
use crate::mollie_day::{account, confirm, movement, started};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const PROFILE: &str = "pfl_Synthetic01";

/// Fakes Mollie with the Congressus profile, and Congressus with `invoices` on every page.
fn fakes(invoices: Vec<Value>) -> client::HttpFake {
    mollie(tokens(GRANTED))
        .with(
            "api.mollie.com/v2/profiles*",
            json!({
                "count": 1,
                "_embedded": { "profiles": [{ "resource": "profile", "id": PROFILE, "name": "Synthetische webshop" }] },
                "_links": { "next": null },
            }),
        )
        .with(
            "api.congressus.nl/v30/vat-categories*",
            json!({ "data": [], "has_next": false }),
        )
        .with("api.congressus.nl/v30/sale-invoices*", page(invoices, None))
}

/// A synthetic contribution of 12.10 without btw for member 7, paid in full by `payment` if any.
fn contribution(id: i64, payment: Option<Value>) -> Value {
    let (status, paid, unpaid) = if payment.is_some() {
        ("paid", json!(12.1), json!(0))
    } else {
        ("open", json!(0), json!(12.1))
    };
    invoice(
        id,
        json!({
            "invoice_status": status,
            "items": [{ "name": "Contributie", "description": null, "quantity": 1, "price": 12.1, "vat_percentage": 0 }],
            "price_exclusive_vat": 12.1,
            "vat": 0,
            "payments": payment.into_iter().collect::<Vec<_>>(),
            "price_paid": paid,
            "price_unpaid": unpaid,
        }),
    )
}

/// A payment through Congressus' Mollie checkout, as the live read on #1120 found it.
fn through_mollie(id: i64) -> Value {
    json!({
        "id": id,
        "sale_invoice_id": 1,
        "payment_date_time": "2026-10-02T12:00:00.000000",
        "payment_method": "ideal",
        "payment_type": "external",
        "payment_status": "paid",
        "payment_amount": 12.1,
        "created": "2026-10-02T12:00:00.000000",
    })
}

/// Connects Mollie and Congressus for `vereniging`, marks the Congressus profile and keeps the
/// relatie of member 7.
async fn connected(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<RelatieId> {
    let relatie = keyed(app, vereniging, pen).await?;
    mark(app, vereniging, pen, PROFILE).await;

    Ok(relatie)
}

/// Connects Mollie and Congressus for `vereniging` without marking a profile, and keeps the
/// relatie of member 7.
async fn keyed(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<RelatieId> {
    started(app, vereniging, pen).await?;
    let _http = fakes(Vec::new());
    with_key(app, vereniging, pen).await;

    member_relatie(vereniging, 7).await
}

/// Marks `profile` as the Congressus profile, or clears the mark with an empty one.
async fn mark(app: &Application, vereniging: VerenigingId, pen: &User, profile: &str) {
    let _http = fakes(Vec::new());
    as_user(
        app.post("/integrations/mollie/congressus")
            .json(json!({ "profile": profile })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect();
}

/// Reads `invoices` as the nightly sync does.
async fn sync(vereniging: VerenigingId, invoices: Vec<Value>) -> laravel::Result<()> {
    let _http = fakes(invoices);
    CongressusSync::run(vereniging).await
}

/// Books the Mollie payment of 12.10 through the Congressus profile on its day, on Debiteuren.
async fn mollie_day(app: &Application, vereniging: VerenigingId, pen: &User, payment: &str, on: &str) {
    let parsed: laravel::time::civil::Date = on.parse().expect("a date");
    let id = movement(vereniging, "payment", payment, 1_210, parsed, None)
        .await
        .expect("the movement");
    let debiteuren = account(vereniging, "1200").await.expect("Debiteuren");
    confirm(
        app,
        vereniging,
        pen,
        on,
        json!([{ "transaction": id, "account": debiteuren }]),
    )
    .await
    .assert_redirect();
}

async fn open(vereniging: VerenigingId) -> laravel::Result<HashMap<Option<RelatieId>, Open>> {
    check_now().await?;
    vereniging
        .scope(async || app::models::relatie::open_items(vereniging, date(2026, 12, 31)).await)
        .await
}

fn settled(open: &HashMap<Option<RelatieId>, Open>, relatie: Option<RelatieId>) -> bool {
    open.get(&relatie).is_none_or(|open| open.settled())
}

/// The balance of `account` over every line of `vereniging`, with or without a relatie.
async fn balance(vereniging: VerenigingId, account: AccountId) -> laravel::Result<i64> {
    check_now().await?;
    vereniging
        .scope(async || {
            let lines = JournalLine::query()
                .filter(JournalLine::account_id.eq(account))
                .get()
                .await?;
            Ok(lines.iter().map(|line| line.amount.get()).sum())
        })
        .await
}

// NOTE: live read on #1120 (2026-12-20): a Mollie payment reads `payment_type` `external` on the
// invoice; the booking moves it off the relatie onto Debiteuren, where the Mollie day credits it.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn an_invoice_paid_through_mollie_before_booking_settles_its_relatie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mine = connected(&app, a, &pen).await?;
    sync(a, vec![contribution(901, Some(through_mollie(1)))]).await?;

    as_user(book(&app, id_of(a, 901).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    let booked = row(a, 901).await?;
    assert_eq!(booked.mollie_paid.get(), 1_210);
    assert_eq!(booked.mollie_settled.get(), 1_210);
    assert_eq!(
        entry_lines(a, booked.journal_entry_id.expect("booked")).await?,
        [
            of("1210", 1_210, None),
            of("8000", -1_210, None),
            of("1210", -1_210, None),
            of("1200", 1_210, None),
        ]
    );
    mollie_day(&app, a, &pen, "tr_Synthetic01", "2026-10-02").await;

    let open = open(a).await?;
    assert!(settled(&open, Some(mine)), "{open:?}");
    assert!(settled(&open, None), "the Mollie day's credit nets on Overig: {open:?}");

    Ok(())
}

// NOTE: #1120: a payment Congressus reports after the invoice was booked moves with the next Mollie
// day, once; a later day moves nothing again.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn a_mollie_payment_after_booking_settles_with_the_next_mollie_day_once(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mine = connected(&app, a, &pen).await?;
    sync(a, vec![contribution(902, None)]).await?;
    as_user(book(&app, id_of(a, 902).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    assert!(!settled(&open(a).await?, Some(mine)), "the invoice is open");

    sync(a, vec![contribution(902, Some(through_mollie(2)))]).await?;
    assert_eq!(row(a, 902).await?.mollie_paid.get(), 1_210);
    mollie_day(&app, a, &pen, "tr_Synthetic02", "2026-10-02").await;
    assert_eq!(row(a, 902).await?.mollie_settled.get(), 1_210);
    let open_after = open(a).await?;
    assert!(settled(&open_after, Some(mine)), "{open_after:?}");
    assert!(settled(&open_after, None), "{open_after:?}");

    // Another payment of the same amount, on another day and through another invoice Congressus
    // has not reported yet, moves nothing and stays on Overig.
    mollie_day(&app, a, &pen, "tr_Synthetic03", "2026-10-03").await;
    assert_eq!(row(a, 902).await?.mollie_settled.get(), 1_210);
    let later = open(a).await?;
    assert!(settled(&later, Some(mine)), "{later:?}");
    assert_eq!(later.get(&None).map(|open| open.receivable), Some(-1_210));

    Ok(())
}

// NOTE: live read on #1120 (2026-12-20): a payment marked by hand in Congressus Manager reads
// `bank / payment`; it is no Mollie payment, so the relatie waits for the bank line that pays it.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn a_payment_marked_by_hand_is_never_taken_for_mollie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mine = connected(&app, a, &pen).await?;
    let by_hand = json!({
        "id": 3, "sale_invoice_id": 1, "payment_date_time": "2026-10-02T12:00:00.000000",
        "payment_method": "bank", "payment_type": "payment", "payment_status": "paid",
        "payment_amount": 12.1, "created": "2026-10-02T12:00:00.000000",
    });
    sync(a, vec![contribution(903, Some(by_hand))]).await?;

    as_user(book(&app, id_of(a, 903).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    let booked = row(a, 903).await?;
    assert_eq!(booked.mollie_paid.get(), 0);
    assert_eq!(
        entry_lines(a, booked.journal_entry_id.expect("booked")).await?,
        [of("1210", 1_210, None), of("8000", -1_210, None)]
    );
    assert!(
        !settled(&open(a).await?, Some(mine)),
        "the relatie waits for its bank line"
    );

    Ok(())
}

// NOTE: #1120: a Mollie payment reaches Debiteuren only through the marked Congressus profile
// (#770); without one the relatie keeps its open item for the penningmeester.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn without_a_congressus_profile_nothing_moves(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mine = connected(&app, a, &pen).await?;
    mark(&app, a, &pen, "").await;
    sync(a, vec![contribution(904, Some(through_mollie(4)))]).await?;

    as_user(book(&app, id_of(a, 904).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    assert_eq!(row(a, 904).await?.mollie_settled.get(), 0);
    assert!(!settled(&open(a).await?, Some(mine)));

    Ok(())
}

// NOTE: tenant-isolation rule and #1120: a Mollie day moves only its own vereniging's invoices, and
// only the penningmeester books the day that moves them.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn a_mollie_day_moves_only_its_own_verenigings_invoices(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let mine = connected(&app, a, &cast.pen).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let theirs = {
        let _http = fakes(Vec::new());
        with_key(&app, b, &pen_b).await;
        member_relatie(b, 7).await?
    };
    for (vereniging, pen) in [(a, &cast.pen), (b, &pen_b)] {
        sync(vereniging, vec![contribution(905, None)]).await?;
        as_user(book(&app, id_of(vereniging, 905).await?, json!({})), vereniging, pen)
            .await
            .assert_redirect();
        sync(vereniging, vec![contribution(905, Some(through_mollie(5)))]).await?;
    }

    let id = movement(a, "payment", "tr_Synthetic05", 1_210, date(2026, 10, 2), None).await?;
    let debiteuren = account(a, "1200").await?;
    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        confirm(
            &app,
            a,
            actor,
            "2026-10-02",
            json!([{ "transaction": id, "account": debiteuren }]),
        )
        .await
        .assert_forbidden();
    }
    assert_eq!(row(a, 905).await?.mollie_settled.get(), 0);
    confirm(
        &app,
        a,
        &cast.pen,
        "2026-10-02",
        json!([{ "transaction": id, "account": debiteuren }]),
    )
    .await
    .assert_redirect();

    assert_eq!(row(a, 905).await?.mollie_settled.get(), 1_210);
    assert!(settled(&open(a).await?, Some(mine)));
    assert_eq!(row(b, 905).await?.mollie_settled.get(), 0);
    assert!(
        !settled(&open(b).await?, Some(theirs)),
        "B's relatie is out of A's reach"
    );

    Ok(())
}

// NOTE: #1170: a Mollie payment from before the Congressus profile was marked was booked like any
// other Mollie payment, so marking the profile counts it as settled; only later ones move.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn marking_the_profile_leaves_earlier_mollie_payments_where_they_are(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let mine = keyed(&app, a, &pen).await?;
    let theirs = connected(&app, b, &pen_b).await?;
    for vereniging in [a, b] {
        sync(
            vereniging,
            vec![contribution(906, Some(through_mollie(6))), contribution(907, None)],
        )
        .await?;
    }
    as_user(book(&app, id_of(a, 906).await?, json!({})), a, &pen)
        .await
        .assert_redirect();

    mark(&app, a, &pen, PROFILE).await;
    assert_eq!(row(a, 906).await?.mollie_settled.get(), 1_210);
    assert_eq!(
        row(b, 906).await?.mollie_settled.get(),
        0,
        "B's invoices are out of A's reach"
    );
    as_user(book(&app, id_of(a, 907).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    sync(
        a,
        vec![
            contribution(906, Some(through_mollie(6))),
            contribution(907, Some(through_mollie(7))),
        ],
    )
    .await?;
    mollie_day(&app, a, &pen, "tr_Synthetic07", "2026-10-02").await;

    assert_eq!(row(a, 906).await?.mollie_settled.get(), 1_210);
    assert_eq!(row(a, 907).await?.mollie_settled.get(), 1_210);
    let left = open(a).await?;
    assert_eq!(
        left.get(&Some(mine)).map(|open| open.receivable),
        Some(1_210),
        "906 waits for the penningmeester, 907 moved: {left:?}"
    );
    as_user(book(&app, id_of(b, 906).await?, json!({})), b, &pen_b)
        .await
        .assert_redirect();
    assert_eq!(
        row(b, 906).await?.mollie_settled.get(),
        1_210,
        "B marked first, so its payment moves"
    );
    assert!(settled(&open(b).await?, Some(theirs)));

    Ok(())
}

// NOTE: owner decision of 2026-12-20 on #1171: a payment through the Congressus profile books on
// Debiteuren only, so the move from a contribution on Debiteuren leden leaves both at zero.
#[laravel::test(app = crate::mollie::with_mollie)]
async fn a_paid_contribution_leaves_debiteuren_and_debiteuren_leden_at_zero(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let mine = connected(&app, a, &pen).await?;
    connected(&app, b, &pen_b).await?;
    for vereniging in [a, b] {
        sync(vereniging, vec![contribution(908, None)]).await?;
    }
    as_user(book(&app, id_of(a, 908).await?, json!({})), a, &pen)
        .await
        .assert_redirect();
    as_user(book(&app, id_of(b, 908).await?, json!({})), b, &pen_b)
        .await
        .assert_redirect();
    sync(a, vec![contribution(908, Some(through_mollie(8)))]).await?;
    let leden = account(a, "1210").await?;
    let movement_a = movement(a, "payment", "tr_Synthetic08", 1_210, date(2026, 10, 8), None).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-10-08",
        json!([{ "transaction": movement_a, "account": leden }]),
    )
    .await
    .assert_invalid_messages(&[("rows.0.account", "mollieCongressusDebiteuren")]);
    confirm(
        &app,
        a,
        &pen,
        "2026-10-08",
        json!([{ "transaction": movement_a, "account": account(a, "1200").await? }]),
    )
    .await
    .assert_redirect();

    assert_eq!(balance(a, account(a, "1200").await?).await?, 0);
    assert_eq!(balance(a, leden).await?, 0);
    assert!(settled(&open(a).await?, Some(mine)));
    assert_eq!(
        balance(b, account(b, "1210").await?).await?,
        1_210,
        "B's contribution stays open"
    );
    assert_eq!(balance(b, account(b, "1200").await?).await?, 0);

    Ok(())
}
