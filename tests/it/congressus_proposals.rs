// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking proposals of Congressus sale invoices in Te verwerken: the split into receivable,
//! btw and revenue, the accounts, the credit invoice, the write-off, Overslaan and who may confirm.

use app::congressus::invoices::Item;
use app::congressus::members::Member;
use app::congressus::money::Euros;
use app::congressus::proposal::{Rate, Split, SplitError, split};
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BtwPlicht, BtwStatus, CongressusInvoice,
    CongressusInvoiceId, CongressusSync, JournalEntryId, JournalLine, REDACTED, Relatie, RelatieId, User, VerenigingId,
};
use laravel::http::client::HttpFake;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::civil::date;
use laravel::{queue, storage};
use serde_json::{Value, json};

use crate::congressus_sync::{congressus, invoice, page, with_key};
use crate::database::check_now;
use crate::redactions::{redact, refusal};
use crate::retention::{boekjaar_exists, run_on};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const TE_VERWERKEN: &str = "/te-verwerken";
const SKIP: &str = "/te-verwerken/congressus/overslaan";

fn euros(literal: &str) -> Euros {
    Euros::parse(literal).expect("a synthetic amount")
}

fn item(quantity: i64, price: &str, vat: &str) -> Item {
    Item {
        name: None,
        description: None,
        quantity,
        price: euros(price),
        vat_percentage: euros(vat),
    }
}

fn rate(vat: &str, btw: i64, revenue: i64) -> Rate {
    Rate {
        percentage: euros(vat),
        btw,
        revenue,
    }
}

// NOTE: decision 4 on #58 and Wet OB 1968 art. 8 lid 1: the btw is rounded once per rate over the
// price excl. btw, and the revenue takes the rest, so the entry equals the Congressus total.
#[test]
fn a_four_decimal_invoice_excl_btw_splits_to_the_cent() {
    // 3 × 3.3333 = 9.9999 excl.; btw 21 % is 2.099979, so 2.10; 12.0999 incl. is 12.10.
    assert_eq!(
        split(&[item(3, "3.3333", "21")], euros("12.0999"), euros("9.9999")),
        Ok(Split {
            receivable: 1210,
            rates: vec![rate("21", 210, 1000)],
        })
    );
}

#[test]
fn an_invoice_incl_btw_at_two_rates_splits_per_rate() {
    // 12.10 incl. 21 % holds 2.10 btw; 2 × 5.45 = 10.90 incl. 9 % holds 0.90.
    assert_eq!(
        split(
            &[item(1, "12.10", "21"), item(2, "5.45", "9")],
            euros("23"),
            euros("20")
        ),
        Ok(Split {
            receivable: 2300,
            rates: vec![rate("9", 90, 1000), rate("21", 210, 1000)],
        })
    );
}

#[test]
fn a_half_cent_rounds_away_from_zero_on_either_side() {
    // 0.25 excl. at 10 % is 2.5 cents of btw.
    assert_eq!(
        split(&[item(1, "0.25", "10")], euros("0.275"), euros("0.25")),
        Ok(Split {
            receivable: 28,
            rates: vec![rate("10", 3, 25)],
        })
    );
    assert_eq!(
        split(&[item(-1, "0.25", "10")], euros("-0.275"), euros("-0.25")),
        Ok(Split {
            receivable: -28,
            rates: vec![rate("10", -3, -25)],
        })
    );
}

#[test]
fn an_invoice_that_does_not_add_up_is_refused() {
    assert_eq!(
        split(&[item(1, "10", "21")], euros("13"), euros("11")),
        Err(SplitError::PricesDisagree)
    );
    // Equal prices mean no btw, so a line with btw contradicts them.
    assert_eq!(
        split(&[item(1, "10", "21")], euros("10"), euros("10")),
        Err(SplitError::PricesDisagree)
    );
    assert_eq!(split(&[], euros("0"), euros("0")), Err(SplitError::NoItems));
    assert_eq!(
        split(&[item(1, "10", "-21")], euros("10"), euros("10")),
        Err(SplitError::NegativeRate)
    );
}

/// A vereniging with a Congressus key whose sync read `invoices`; btw-plichtig from 1 September
/// 2026 when `plichtig`.
pub(crate) async fn synced(
    app: &Application,
    invoices: Vec<Value>,
    plichtig: bool,
) -> laravel::Result<(VerenigingId, User, HttpFake)> {
    let http = congressus(page(invoices, None));
    let (a, pen) = vereniging(app, "A").await?;
    if plichtig {
        a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
            .await?;
    }
    with_key(app, a, &pen).await;
    CongressusSync::run(a).await?;

    Ok((a, pen, http))
}

pub(crate) async fn row(vereniging: VerenigingId, congressus_id: i64) -> laravel::Result<CongressusInvoice> {
    vereniging
        .scope(async || {
            CongressusInvoice::query()
                .filter(CongressusInvoice::congressus_id.eq(congressus_id))
                .first_or_fail()
                .await
        })
        .await
}

pub(crate) async fn id_of(vereniging: VerenigingId, congressus_id: i64) -> laravel::Result<CongressusInvoiceId> {
    Ok(row(vereniging, congressus_id).await?.id)
}

async fn account(vereniging: VerenigingId, number: &str) -> laravel::Result<AccountId> {
    vereniging
        .scope(async || {
            Ok(Account::query()
                .filter(Account::number.eq(number))
                .first_or_fail()
                .await?
                .id)
        })
        .await
}

/// The lines of an entry as (account number, signed cents, btw code).
pub(crate) async fn entry_lines(
    vereniging: VerenigingId,
    entry: app::models::JournalEntryId,
) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    vereniging
        .scope(async || {
            check_now().await?;
            let mut booked = Vec::new();
            for line in JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry))
                .order_by(JournalLine::id)
                .get()
                .await?
            {
                let account = Account::query()
                    .filter(Account::id.eq(line.account_id))
                    .first_or_fail()
                    .await?;
                booked.push((account.number, line.amount.get(), line.btw_code));
            }
            Ok(booked)
        })
        .await
}

pub(crate) fn of(number: &str, cents: i64, code: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, code.map(str::to_owned))
}

async fn proposals(app: &Application, vereniging: VerenigingId, user: &User) -> Vec<Value> {
    let page = as_user(app.get(TE_VERWERKEN), vereniging, user).await;
    page.assert_inertia()
        .prop("invoices")
        .and_then(Value::as_array)
        .cloned()
        .expect("the invoices")
}

pub(crate) fn book(app: &Application, invoice: CongressusInvoiceId, body: Value) -> TestRequest {
    app.post(format!("/te-verwerken/congressus/{invoice}/boeking"))
        .json(body)
}

/// Keeps the relatie of Congressus member `member` for `vereniging`, as the member sync does.
pub(crate) async fn member_relatie(vereniging: VerenigingId, member: i64) -> laravel::Result<RelatieId> {
    let synced = Member {
        id: member,
        name: "Synthetisch Lid".to_owned(),
        username: None,
        email: None,
        iban: None,
        status: None,
        deleted: false,
    };
    vereniging
        .scope(async || Ok(Relatie::keep_member(vereniging, &synced, None).await?.id))
        .await
}

/// The relatie each line of `entry` names, in line order.
pub(crate) async fn relaties_of(
    vereniging: VerenigingId,
    entry: JournalEntryId,
) -> laravel::Result<Vec<Option<RelatieId>>> {
    vereniging
        .scope(async || {
            Ok(JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry))
                .order_by(JournalLine::id)
                .get()
                .await?
                .into_iter()
                .map(|line| line.relatie_id)
                .collect())
        })
        .await
}

fn write_off(app: &Application, invoice: CongressusInvoiceId) -> TestRequest {
    app.post(format!("/te-verwerken/congressus/{invoice}/afboeking"))
        .json(json!({}))
}

pub(crate) async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<usize> {
    vereniging
        .scope(async || {
            Ok(AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .get()
                .await?
                .len())
        })
        .await
}

// NOTE: decisions 1 to 4 on #58: a contribution of a member books Debiteuren leden against
// Contributie and Te betalen btw (rubriek 1a), the btw rounded once over the price excl. btw.
#[laravel::test]
async fn a_four_decimal_contribution_books_once_on_confirmation(app: Application) -> laravel::Result<()> {
    let (a, pen, _http) = synced(
        &app,
        vec![invoice(
            301,
            json!({
                "items": [{ "name": "Contributie", "quantity": 3, "price": 3.3333, "vat_percentage": 21 }],
                "price_inclusive_vat": 12.0999,
                "price_exclusive_vat": 9.9999,
                "vat": 2.1,
                "price_unpaid": 12.0999,
            }),
        )],
        true,
    )
    .await?;
    let shown = proposals(&app, a, &pen).await;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["receivable"], 1210);
    assert_eq!(shown[0]["rates"][0]["btw"], 210);
    assert_eq!(shown[0]["rates"][0]["revenue"], 1000);
    assert_eq!(shown[0]["blocked"], Value::Null);
    assert_eq!(
        shown[0]["rates"][0]["account"],
        json!(account(a, "8000").await?),
        "a contribution goes to Contributie by default"
    );
    let invoice = id_of(a, 301).await?;

    as_user(book(&app, invoice, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    let entry = row(a, 301).await?.journal_entry_id.expect("the invoice is booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [
            of("1210", 1210, None),
            of("8000", -1000, Some("1a")),
            of("1600", -210, Some("1a"))
        ]
    );
    assert_eq!(audited(a, AuditAction::CongressusInvoiceBooked).await?, 1);
    assert!(proposals(&app, a, &pen).await.is_empty());
    as_user(book(&app, invoice, json!({})), a, &pen)
        .await
        .assert_invalid(&["invoice"]);
    CongressusSync::run(a).await?;
    assert!(
        proposals(&app, a, &pen).await.is_empty(),
        "a sync does not bring it back"
    );
    assert_eq!(row(a, 301).await?.journal_entry_id, Some(entry));

    Ok(())
}

// NOTE: decisions 2 and 3 on #58: a type without a default waits for its account, which
// "Onthouden" keeps per type and btw percentage; without a member it is Debiteuren.
#[laravel::test]
async fn an_event_invoice_waits_for_its_account_and_remembers_it(app: Application) -> laravel::Result<()> {
    let event = json!({ "invoice_type": "event_participation", "member_id": null });
    let (a, pen, _http) = synced(&app, vec![invoice(401, event.clone()), invoice(402, event)], true).await?;
    let deelnemers = account(a, "8100").await?;
    let shown = proposals(&app, a, &pen).await;
    assert_eq!(shown[0]["rates"][0]["account"], Value::Null);
    let first = id_of(a, 401).await?;

    as_user(book(&app, first, json!({})), a, &pen)
        .await
        .assert_invalid(&["accounts"]);
    assert!(row(a, 401).await?.journal_entry_id.is_none());

    as_user(
        book(
            &app,
            first,
            json!({ "accounts": [{ "percentage": "21", "account": deelnemers }], "remember": true }),
        ),
        a,
        &pen,
    )
    .await
    .assert_redirect_to("/settings/users");

    let entry = row(a, 401).await?.journal_entry_id.expect("booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [
            of("1200", 1210, None),
            of("8100", -1000, Some("1a")),
            of("1600", -210, Some("1a"))
        ]
    );
    let shown = proposals(&app, a, &pen).await;
    assert_eq!(shown[0]["congressusId"], 402);
    assert_eq!(shown[0]["rates"][0]["account"], json!(deelnemers));
    assert_eq!(audited(a, AuditAction::CongressusRevenueAccountRemembered).await?, 1);

    Ok(())
}

// NOTE: decision 6 on #58: Congressus API v30 names no original of a credit invoice, so it books
// the same accounts and btw on the other side.
#[laravel::test]
async fn a_credit_invoice_books_the_same_lines_on_the_other_side(app: Application) -> laravel::Result<()> {
    let (a, pen, _http) = synced(
        &app,
        vec![invoice(
            501,
            json!({
                "items": [{ "name": "Contributie", "quantity": 1, "price": -10, "vat_percentage": 21 }],
                "price_inclusive_vat": -12.1,
                "price_exclusive_vat": -10,
                "vat": -2.1,
                "price_unpaid": -12.1,
            }),
        )],
        true,
    )
    .await?;

    as_user(book(&app, id_of(a, 501).await?, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    let entry = row(a, 501).await?.journal_entry_id.expect("booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [
            of("1210", -1210, None),
            of("8000", 1000, Some("1a")),
            of("1600", 210, Some("1a"))
        ]
    );

    Ok(())
}

// NOTE: decision 1 on #58: lines that add up to neither price refuse the invoice with a message.
#[laravel::test]
async fn an_invoice_whose_lines_match_neither_price_is_refused(app: Application) -> laravel::Result<()> {
    let (a, pen, _http) = synced(
        &app,
        vec![invoice(
            601,
            json!({ "price_inclusive_vat": 13, "price_exclusive_vat": 11, "price_unpaid": 13 }),
        )],
        true,
    )
    .await?;
    assert_eq!(proposals(&app, a, &pen).await[0]["blocked"], "pricesDisagree");

    as_user(book(&app, id_of(a, 601).await?, json!({})), a, &pen)
        .await
        .assert_invalid(&["invoice"]);
    assert!(row(a, 601).await?.journal_entry_id.is_none());

    Ok(())
}

// NOTE: Wet OB 1968 art. 1 and the btw status of the vereniging (#256): btw on a day the
// vereniging is not btw-plichtig is refused, as the Geld in form refuses a tariff then.
#[laravel::test]
async fn btw_is_refused_while_the_vereniging_is_not_btw_plichtig(app: Application) -> laravel::Result<()> {
    let (a, pen, _http) = synced(
        &app,
        vec![
            invoice(701, json!({})),
            invoice(
                702,
                json!({
                    "items": [{ "name": "Contributie", "quantity": 1, "price": 10, "vat_percentage": 0 }],
                    "price_inclusive_vat": 10,
                    "price_exclusive_vat": 10,
                    "vat": 0,
                    "price_unpaid": 10,
                }),
            ),
        ],
        false,
    )
    .await?;
    let shown = proposals(&app, a, &pen).await;
    assert_eq!(shown[0]["blocked"], "notBtwPlichtig");
    assert_eq!(shown[1]["blocked"], Value::Null);

    as_user(book(&app, id_of(a, 701).await?, json!({})), a, &pen)
        .await
        .assert_invalid(&["invoice"]);
    as_user(book(&app, id_of(a, 702).await?, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    let entry = row(a, 702).await?.journal_entry_id.expect("booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [of("1210", 1000, None), of("8000", -1000, None)]
    );

    Ok(())
}

// NOTE: decision 5 on #58: an uncollectible invoice becomes a proposal to write off on Oninbare
// contributie, for the penningmeester to confirm, never automatic.
#[laravel::test]
async fn an_uncollectible_invoice_is_written_off_once_on_confirmation(app: Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen, _http) = synced(
        &app,
        vec![invoice(801, json!({ "invoice_status": "uncollectible" }))],
        true,
    )
    .await?;
    let invoice = id_of(a, 801).await?;
    as_user(write_off(&app, invoice), a, &pen)
        .await
        .assert_invalid(&["invoice"]);

    as_user(book(&app, invoice, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");
    let shown = proposals(&app, a, &pen).await;
    assert_eq!(shown[0]["writeOff"], 1210);
    assert!(
        row(a, 801).await?.write_off_entry_id.is_none(),
        "nothing is written off by itself"
    );

    as_user(write_off(&app, invoice), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    let entry = row(a, 801).await?.write_off_entry_id.expect("written off");
    assert_eq!(
        entry_lines(a, entry).await?,
        [of("4630", 1210, None), of("1210", -1210, None)]
    );
    assert!(proposals(&app, a, &pen).await.is_empty());
    as_user(write_off(&app, invoice), a, &pen)
        .await
        .assert_invalid(&["invoice"]);
    assert_eq!(audited(a, AuditAction::CongressusInvoiceWrittenOff).await?, 1);

    Ok(())
}

// NOTE: owner decision of 2026-12-19 on #973: the receivable names the member's relatie, so the
// write-off of what stays unpaid settles that relatie; a member the sync has not read names none.
#[laravel::test]
async fn a_member_invoice_and_its_write_off_name_the_members_relatie(app: Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen, _http) = synced(
        &app,
        vec![
            invoice(811, json!({ "invoice_status": "uncollectible" })),
            invoice(812, json!({ "member_id": 8 })),
        ],
        true,
    )
    .await?;
    let (b, _) = vereniging(&app, "B").await?;
    let theirs = member_relatie(b, 7).await?;
    let mine = member_relatie(a, 7).await?;
    assert_ne!(mine, theirs);

    for congressus_id in [811, 812] {
        as_user(book(&app, id_of(a, congressus_id).await?, json!({})), a, &pen)
            .await
            .assert_redirect();
    }
    as_user(write_off(&app, id_of(a, 811).await?), a, &pen)
        .await
        .assert_redirect();

    let booked = row(a, 811).await?;
    let entry = booked.journal_entry_id.expect("booked");
    assert_eq!(relaties_of(a, entry).await?, [Some(mine), None, None]);
    let written_off = booked.write_off_entry_id.expect("written off");
    assert_eq!(relaties_of(a, written_off).await?, [None, Some(mine)]);
    let open = a
        .scope(async || app::models::relatie::open_items(a, date(2026, 12, 31)).await)
        .await?;
    assert!(open.get(&Some(mine)).is_none_or(|open| open.settled()), "{open:?}");
    let unsynced = row(a, 812).await?.journal_entry_id.expect("booked");
    assert!(
        relaties_of(a, unsynced).await?.iter().all(Option::is_none),
        "a member the sync has not read names no relatie"
    );

    Ok(())
}

// NOTE: decided on #58 (2026-12-18): Overslaan takes several invoices out at once, each with an
// audit record, and a later sync keeps them out.
#[laravel::test]
async fn skipped_invoices_leave_te_verwerken_for_good(app: Application) -> laravel::Result<()> {
    let (a, pen, _http) = synced(
        &app,
        vec![
            invoice(901, json!({})),
            invoice(902, json!({})),
            invoice(903, json!({})),
        ],
        true,
    )
    .await?;
    let (first, second, third) = (id_of(a, 901).await?, id_of(a, 902).await?, id_of(a, 903).await?);
    as_user(book(&app, third, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    as_user(app.post(SKIP).json(json!({ "invoices": [first, third] })), a, &pen)
        .await
        .assert_invalid(&["invoices"]);
    assert!(
        row(a, 901).await?.skipped_at.is_none(),
        "nothing is skipped when one is refused"
    );

    as_user(app.post(SKIP).json(json!({ "invoices": [first, second] })), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    assert!(proposals(&app, a, &pen).await.is_empty());
    CongressusSync::run(a).await?;
    assert!(proposals(&app, a, &pen).await.is_empty());
    assert!(row(a, 902).await?.skipped_at.is_some());
    assert_eq!(audited(a, AuditAction::CongressusInvoiceSkipped).await?, 2);
    as_user(book(&app, first, json!({})), a, &pen)
        .await
        .assert_invalid(&["invoice"]);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_confirms_writes_off_or_skips(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(
        vec![invoice(1001, json!({ "invoice_status": "uncollectible" }))],
        None,
    ));
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    a.scope(async || BtwStatus::set(&cast.pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    with_key(&app, a, &cast.pen).await;
    CongressusSync::run(a).await?;
    let invoice = id_of(a, 1001).await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(book(&app, invoice, json!({})), a, user)
            .await
            .assert_forbidden();
        as_user(write_off(&app, invoice), a, user).await.assert_forbidden();
        as_user(app.post(SKIP).json(json!({ "invoices": [invoice] })), a, user)
            .await
            .assert_forbidden();
    }
    let untouched = row(a, 1001).await?;
    assert!(untouched.journal_entry_id.is_none() && untouched.skipped_at.is_none());

    Ok(())
}

#[laravel::test]
async fn an_invoice_of_another_vereniging_is_out_of_reach(app: Application) -> laravel::Result<()> {
    let (a, _, _http) = synced(&app, vec![invoice(1101, json!({}))], true).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let invoice = id_of(a, 1101).await?;

    as_user(book(&app, invoice, json!({})), b, &other)
        .await
        .assert_not_found();
    as_user(write_off(&app, invoice), b, &other).await.assert_not_found();
    as_user(app.post(SKIP).json(json!({ "invoices": [invoice] })), b, &other)
        .await
        .assert_invalid(&["invoices"]);
    assert!(proposals(&app, b, &other).await.is_empty());
    let untouched = row(a, 1101).await?;
    assert!(untouched.journal_entry_id.is_none() && untouched.skipped_at.is_none());

    Ok(())
}

// NOTE: decided on #58 (2026-12-18): the receivables in the ledger are reconciled against what
// Congressus has open on the booked invoices.
#[laravel::test]
async fn te_verwerken_sets_the_receivables_beside_what_congressus_has_open(app: Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen, _http) = synced(&app, vec![invoice(1201, json!({ "price_unpaid": 2.1 }))], true).await?;
    let receivables = |page: &TestResponse| page.assert_inertia().prop("receivables").cloned();
    assert_eq!(
        receivables(&as_user(app.get(TE_VERWERKEN), a, &pen).await),
        Some(Value::Null)
    );

    as_user(book(&app, id_of(a, 1201).await?, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");

    assert_eq!(
        receivables(&as_user(app.get(TE_VERWERKEN), a, &pen).await),
        Some(json!({ "ledger": 1210, "congressus": 210 }))
    );

    Ok(())
}

// NOTE: BW 2:10 lid 3 and docs/ARCHITECTURE.md 4.11: a booked invoice goes with its entry, and an
// unbooked or skipped one with the boekjaar of its date.
#[laravel::test]
async fn the_invoices_go_with_their_boekjaar(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    app.travel_to(date(2026, 12, 1).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen, _http) = synced(
        &app,
        vec![
            invoice(1301, json!({})),
            invoice(1302, json!({})),
            invoice(1303, json!({})),
        ],
        true,
    )
    .await?;
    as_user(book(&app, id_of(a, 1301).await?, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");
    as_user(
        app.post(SKIP).json(json!({ "invoices": [id_of(a, 1302).await?] })),
        a,
        &pen,
    )
    .await
    .assert_redirect_to("/settings/users");
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    for on in [
        date(2035, 5, 31),
        date(2035, 7, 31),
        date(2035, 8, 24),
        date(2035, 9, 1),
    ] {
        run_on(&app, on).await?;
    }

    assert!(!boekjaar_exists(a, first).await?, "the boekjaar is deleted");
    let left = a.scope(async || CongressusInvoice::query().get().await).await?;
    assert!(left.is_empty(), "no invoice of the boekjaar stays");

    Ok(())
}

// NOTE: AVG art. 17 lid 1: the invoice the entry booked names the addressee and may describe its
// lines; a redaction of the entry's description takes them out, and the next sync leaves them out.
#[laravel::test]
async fn a_redaction_takes_the_addressee_out_of_the_booked_invoice(app: Application) -> laravel::Result<()> {
    let described = json!({
        "items": [{ "name": "Contributie", "description": "Lid Synthetisch", "quantity": 1, "price": 10.0, "vat_percentage": 21 }],
    });
    let (a, pen, _http) = synced(&app, vec![invoice(301, described)], true).await?;
    let id = id_of(a, 301).await?;
    as_user(book(&app, id, json!({})), a, &pen)
        .await
        .assert_redirect_to("/settings/users");
    let entry = row(a, 301).await?.journal_entry_id.expect("the invoice is booked");
    let posted = a
        .scope(async || app::models::JournalEntry::find_or_fail(entry).await)
        .await?;

    redact(
        &app,
        a,
        &pen,
        &posted,
        json!({ "part": "description", "ground": "niet_nodig" }),
    )
    .await
    .assert_redirect();
    CongressusSync::run(a).await?;

    let kept = row(a, 301).await?;
    assert!(kept.redacted_at.is_some());
    let details = a.scope(async || kept.decrypt_details().await).await?;
    assert_eq!(details.addressee.as_deref(), Some(REDACTED));
    assert_eq!(details.items[0].description.as_deref(), Some(REDACTED));
    assert_eq!(
        (details.member_id, details.number.as_deref()),
        (Some(7), Some("SYN-301")),
        "the write-off still finds the receivable"
    );
    let rewritten = refusal(
        a,
        &format!("UPDATE congressus_invoices SET details = details || '\\x00'::bytea WHERE id = {id}"),
    )
    .await;
    assert!(rewritten.is_some(), "the redacted details are kept");

    Ok(())
}
