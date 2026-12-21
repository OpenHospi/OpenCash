// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    AuditAction, AuditRecord, Betaling, BetalingKind, Jaaroverzicht, Line, Ontvanger, Role, User, VerenigingId,
    Warning, ubd_cents,
};
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use super::database::check_now;
use super::declaraties::{account, get, last, post, submit};
use super::documents::session;
use super::roles::Cast;

const REGISTER: &str = "/betalingen-aan-personen";

fn line(kind: BetalingKind, cents: i64, first: Date, last: Date) -> Line {
    Line {
        kind,
        paid_on: last,
        cents,
        first_month: first,
        last_month: last,
        minutes: None,
    }
}

fn month(year: i16, month: i8) -> Date {
    date(year, month, 1)
}

fn year_of(lines: &[Line]) -> Jaaroverzicht {
    Jaaroverzicht::of(2026, true, lines).expect("no overflow")
}

fn payment(name: &str, cents: i64, kind: &str, first: &str, last: &str) -> Value {
    json!({
        "name": name,
        "date": "2026-10-01",
        "cents": cents,
        "first_month": first,
        "last_month": last,
        "kind": kind,
    })
}

async fn put(app: &Application, a: VerenigingId, user: &User, path: &str, body: Value) -> TestResponse {
    app.put(path)
        .acting_as(user)
        .with_session(session(a))
        .from(REGISTER)
        .json(body)
        .await
}

async fn betalingen(a: VerenigingId) -> laravel::Result<Vec<Betaling>> {
    a.scope(async || Betaling::query().order_by(Betaling::id).get().await)
        .await
}

fn prop(response: &TestResponse, name: &str) -> Value {
    response.assert_inertia().prop(name).cloned().unwrap_or(Value::Null)
}

// NOTE: Belastingdienst, "Vrijwilligersregeling": a lump sum divided by the months worked; the
// remainder cents go to the first months, so the months sum to the payment exactly.
#[test]
fn a_lump_sum_spreads_over_its_months() {
    let overview = year_of(&[line(
        BetalingKind::Vrijwilligersvergoeding,
        60_002,
        month(2026, 1),
        month(2026, 3),
    )]);

    assert_eq!(&overview.months[..4], &[20_001, 20_001, 20_000, 0]);
    assert_eq!(overview.total, 60_002);
    assert!(overview.warnings.is_empty(), "{:?}", overview.warnings);
    let paid_at_once = year_of(&[line(
        BetalingKind::Vrijwilligersvergoeding,
        66_001,
        month(2026, 1),
        month(2026, 3),
    )]);
    assert_eq!(
        paid_at_once.warnings,
        [Warning::OverMonth { month: 1 }],
        "22,001 in January"
    );
}

// NOTE: Belastingdienst, "Vrijwilligersregeling": per kalenderjaar, niet per seizoen; the months
// of a season in another calendar year count there.
#[test]
fn a_season_counts_per_calendar_year() {
    let season = line(BetalingKind::Vacatiegeld, 100_000, month(2025, 9), month(2026, 6));

    assert_eq!(year_of(&[season]).total, 60_000, "January to June 2026");
    assert_eq!(
        Jaaroverzicht::of(2025, true, &[season]).expect("no overflow").total,
        40_000
    );
}

// NOTE: Wet LB 1964 art. 2 lid 6 (2026): € 220 per month and € 2.200 per calendar year; OpenCash
// warns from 80 percent of the year limit.
#[test]
fn the_limits_warn_at_just_below_and_just_above_each_threshold() {
    let year = |cents| {
        year_of(&[line(
            BetalingKind::Vrijwilligersvergoeding,
            cents,
            month(2026, 1),
            month(2026, 12),
        )])
    };

    assert!(year(175_999).warnings.is_empty());
    assert_eq!(year(176_000).warnings, [Warning::Near]);
    assert_eq!(year(220_000).warnings, [Warning::Near], "at the limit is within it");
    assert!(year(220_000).within());
    assert_eq!(year(220_012).warnings[0], Warning::OverYear);
    assert!(!year(220_012).within());

    let one = |cents| {
        year_of(&[line(
            BetalingKind::Vrijwilligersvergoeding,
            cents,
            month(2026, 5),
            month(2026, 5),
        )])
    };
    assert!(one(22_000).warnings.is_empty());
    assert_eq!(one(22_001).warnings, [Warning::OverMonth { month: 5 }]);
}

// NOTE: Belastingdienst, "Vrijwilligersregeling": a kostenvergoeding alone does not count, beside a
// vergoeding it does; in natura counts; an aankoop voor de vereniging never counts.
#[test]
fn only_vergoedingen_and_costs_beside_them_count() {
    let may = |kind, cents| line(kind, cents, month(2026, 5), month(2026, 5));

    let costs = year_of(&[may(BetalingKind::Kostenvergoeding, 50_000)]);
    assert_eq!(costs.total, 0);
    assert!(costs.warnings.is_empty());

    let beside = year_of(&[
        may(BetalingKind::Vrijwilligersvergoeding, 10_000),
        may(BetalingKind::Kostenvergoeding, 15_000),
    ]);
    assert_eq!(beside.total, 25_000);
    assert_eq!(beside.warnings, [Warning::OverMonth { month: 5 }]);

    let others = year_of(&[
        may(BetalingKind::Natura, 4_500),
        may(BetalingKind::Aankoop, 90_000),
        may(BetalingKind::FactuurMetBtw, 90_000),
        may(BetalingKind::FactuurZonderBtw, 90_000),
        may(BetalingKind::Loon, 90_000),
    ]);
    assert_eq!(others.total, 4_500);
}

// NOTE: Wet LB 1964 art. 2 lid 7: the amounts are replaced each calendar year; 2027 is not
// published in the vendored law, so OpenCash says the limits are unknown.
#[test]
fn a_year_without_published_limits_is_unknown() {
    let lines = [line(
        BetalingKind::Vrijwilligersvergoeding,
        1_000,
        month(2027, 1),
        month(2027, 1),
    )];
    let overview = Jaaroverzicht::of(2027, true, &lines).expect("no overflow");

    assert_eq!(overview.warnings, [Warning::Unknown]);
    assert!(overview.grenzen.is_none());
    assert!(!overview.within());
}

// NOTE: Belastingdienst, "Vrijwilligersregeling" 2026: € 5,75 an hour from 21, € 3,40 below.
#[test]
fn an_hourly_rate_above_the_norm_warns() {
    let hourly = |cents, minutes| Line {
        minutes: Some(minutes),
        ..line(
            BetalingKind::Vrijwilligersvergoeding,
            cents,
            month(2026, 3),
            month(2026, 3),
        )
    };

    assert!(year_of(&[hourly(5_750, 600)]).warnings.is_empty(), "€ 5,75 an hour");
    assert_eq!(
        year_of(&[hourly(5_751, 600)]).warnings,
        [Warning::Hourly {
            paid_on: month(2026, 3),
            cents_per_hour: 575,
            norm: 575
        }]
    );
    let young = Jaaroverzicht::of(2026, false, &[hourly(3_500, 600)]).expect("no overflow");
    assert_eq!(
        young.warnings,
        [Warning::Hourly {
            paid_on: month(2026, 3),
            cents_per_hour: 350,
            norm: 340
        }]
    );
}

// NOTE: Uitvoeringsbesluit IB 2001 art. 22a lid 2 and 3: an invoice with btw, loon and a volunteer
// within the limits are left out; kostenvergoedingen are named.
#[test]
fn the_ubd_amounts_leave_out_what_the_decree_exempts() {
    let paid = |kind, cents| line(kind, cents, month(2026, 4), month(2026, 4));
    let lines = [
        paid(BetalingKind::Vrijwilligersvergoeding, 10_000),
        paid(BetalingKind::Kostenvergoeding, 2_000),
        paid(BetalingKind::FactuurZonderBtw, 30_000),
        paid(BetalingKind::FactuurMetBtw, 40_000),
        paid(BetalingKind::Loon, 50_000),
        paid(BetalingKind::Aankoop, 60_000),
    ];

    assert_eq!(ubd_cents(2026, false, &lines), Ok(42_000));
    assert_eq!(ubd_cents(2026, true, &lines), Ok(30_000));
    assert_eq!(ubd_cents(2025, false, &lines), Ok(0), "paid in 2026");
}

// NOTE: docs/ARCHITECTURE.md 6.1 (owner, 2026-12-15 and 2026-12-16): the bestuur, the kascommissie
// and the aspirant-penningmeester see the register, no other member.
#[laravel::test]
async fn the_register_shows_to_every_role_and_no_other_member(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    post(
        &app,
        a,
        &cast.pen,
        REGISTER,
        payment(
            "Synthetische Vrijwilliger",
            22_000,
            "vrijwilligersvergoeding",
            "2026-09-01",
            "2026-09-01",
        ),
    )
    .await
    .assert_redirect_to(format!("{REGISTER}?jaar=2026"));

    for reader in [&cast.pen, &cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
        let page = get(&app, a, reader, &format!("{REGISTER}?jaar=2026")).await;
        page.assert_ok();
        let people = prop(&page, "people");
        assert_eq!(people[0]["name"], "Synthetische Vrijwilliger");
        assert_eq!(people[0]["total"], 22_000);
        assert_eq!(prop(&page, "limits")["grenzen"]["year"], 220_000);
        assert_eq!(
            prop(&page, "limits")["grenzen"]["source"],
            "Wet LB 1964 art. 2 lid 6 (BWBR0002471_2026-01-01_2.xml)"
        );
        let person = format!("{REGISTER}/personen/{}?jaar=2026", people[0]["id"]);
        let shown = get(&app, a, reader, &person).await;
        shown.assert_ok();
        assert_eq!(prop(&shown, "months")[8], 22_000);
    }
    get(&app, a, &cast.lid, REGISTER).await.assert_forbidden();
    let id = betalingen(a).await?[0].ontvanger_id;
    get(&app, a, &cast.lid, &format!("{REGISTER}/personen/{id}"))
        .await
        .assert_forbidden();
    get(&app, a, &cast.lid, &format!("{REGISTER}?formaat=csv"))
        .await
        .assert_forbidden();

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: the kascommissie and the aspirant-penningmeester read and change
// nothing; a member without a role reaches only the own declaraties.
#[laravel::test]
async fn only_the_penningmeester_records_or_removes_a_payment(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let body = payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01");
    for refused in [&cast.kascommissie, &cast.aspirant, &cast.lid, &cast.bestuurslid] {
        post(&app, a, refused, REGISTER, body.clone()).await.assert_forbidden();
    }
    assert!(betalingen(a).await?.is_empty());

    post(&app, a, &cast.pen, REGISTER, body).await.assert_redirect();
    let id = betalingen(a).await?[0].id;
    for refused in [&cast.kascommissie, &cast.aspirant, &cast.lid, &cast.bestuurslid] {
        let response = app
            .delete(format!("{REGISTER}/{id}"))
            .acting_as(refused)
            .with_session(session(a))
            .await;
        response.assert_forbidden();
    }
    app.delete(format!("{REGISTER}/{id}"))
        .acting_as(&cast.pen)
        .with_session(session(a))
        .from(REGISTER)
        .await
        .assert_redirect();
    assert!(betalingen(a).await?.is_empty());
    let actions = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.is_in([AuditAction::BetalingRecorded, AuditAction::BetalingRemoved]))
                .count()
                .await
        })
        .await?;
    assert_eq!(actions, 2, "the recording and the removal are both in the audit chain");

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_nothing_of_the_register(app: Application) -> laravel::Result<()> {
    let one = Cast::new(&app, "A").await?;
    let two = Cast::new(&app, "B").await?;
    post(
        &app,
        one.id,
        &one.pen,
        REGISTER,
        payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01"),
    )
    .await
    .assert_redirect();
    let betaling = &betalingen(one.id).await?[0];

    let page = get(&app, two.id, &two.pen, &format!("{REGISTER}?jaar=2026")).await;
    assert_eq!(prop(&page, "people"), json!([]));
    assert_eq!(prop(&page, "payments"), json!([]));
    get(
        &app,
        two.id,
        &two.pen,
        &format!("{REGISTER}/personen/{}", betaling.ontvanger_id),
    )
    .await
    .assert_not_found();
    app.delete(format!("{REGISTER}/{}", betaling.id))
        .acting_as(&two.pen)
        .with_session(session(two.id))
        .await
        .assert_not_found();
    let mut paid_to_other = payment("", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01");
    paid_to_other["name"] = Value::Null;
    paid_to_other["ontvanger"] = json!(betaling.ontvanger_id);
    post(&app, two.id, &two.pen, REGISTER, paid_to_other)
        .await
        .assert_not_found();
    let mut other_member = payment("", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01");
    other_member["name"] = Value::Null;
    other_member["member"] = json!(one.lid.id);
    post(&app, two.id, &two.pen, REGISTER, other_member)
        .await
        .assert_invalid_messages(&[("member", "member")]);
    assert_eq!(betalingen(one.id).await?.len(), 1);
    assert!(betalingen(two.id).await?.is_empty());

    Ok(())
}

// NOTE: UAVG art. 46: OpenCash never records a BSN, so a payment with one is refused whole.
#[laravel::test]
async fn a_payment_with_a_bsn_is_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let mut body = payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01");
    body["bsn"] = json!("000000000");

    let response = post(&app, cast.id, &cast.pen, REGISTER, body).await;
    assert!(response.status().is_client_error(), "status {}", response.status());
    assert!(betalingen(cast.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn months_out_of_order_or_mid_month_are_refused(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    for (first, last) in [("2026-10-01", "2026-09-01"), ("2026-09-15", "2026-09-01")] {
        post(
            &app,
            cast.id,
            &cast.pen,
            REGISTER,
            payment("Synthetisch", 5_000, "vacatiegeld", first, last),
        )
        .await
        .assert_invalid_messages(&[("last_month", "months")]);
    }
    post(
        &app,
        cast.id,
        &cast.pen,
        REGISTER,
        payment("", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01"),
    )
    .await
    .assert_invalid_messages(&[("ontvanger", "required")]);
    assert!(betalingen(cast.id).await?.is_empty());

    Ok(())
}

// NOTE: Belastingdienst, "Vrijwilligersregeling" and Handboek Loonheffingen §18.20: reiskosten a
// volunteer declares count beside a vergoeding; a purchase for the vereniging never does.
#[laravel::test]
async fn own_costs_from_a_declaratie_count_beside_an_allowance(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    submit(&app, a, &cast.lid, 3_000, 7).await.assert_redirect();
    let declaratie = last(a).await?;
    let cost = account(a, "4010").await?;
    post(
        &app,
        a,
        &cast.pen,
        &format!("/declaraties/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "eigen_kosten", "kostenplaats": super::declaraties::algemeen(a).await? }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    let mut allowance = payment("", 20_000, "vrijwilligersvergoeding", "2026-10-01", "2026-10-01");
    allowance["name"] = Value::Null;
    allowance["member"] = json!(cast.lid.id);
    post(&app, a, &cast.pen, REGISTER, allowance).await.assert_redirect();

    let page = get(&app, a, &cast.pen, &format!("{REGISTER}?jaar=2026")).await;
    let person = &prop(&page, "people")[0];
    assert_eq!(person["name"], "lid");
    assert_eq!(person["total"], 23_000, "the declared reiskosten of October count");
    assert_eq!(person["status"], "overMonth");

    Ok(())
}

// NOTE: owner decision on #101 (2026-12-18): the register holds personal data, so only the
// penningmeester writes it, also when the bestuur let a bestuurslid book.
#[laravel::test]
async fn a_bestuurslid_who_books_reads_the_register_and_writes_nothing(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    a.scope(async || Role::set_may_book(&cast.pen, cast.bestuurslid.id, true).await)
        .await?;
    let body = payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01");
    post(&app, a, &cast.pen, REGISTER, body.clone()).await.assert_redirect();
    let rows = betalingen(a).await?;
    let (id, ontvanger) = (rows[0].id, rows[0].ontvanger_id);
    let person = format!("{REGISTER}/personen/{ontvanger}");

    let booker = &cast.bestuurslid;
    post(&app, a, booker, REGISTER, body).await.assert_forbidden();
    app.delete(format!("{REGISTER}/{id}"))
        .acting_as(booker)
        .with_session(session(a))
        .await
        .assert_forbidden();
    put(
        &app,
        a,
        booker,
        &format!("{REGISTER}/jaar"),
        json!({ "year": 2026, "grond": "geen" }),
    )
    .await
    .assert_forbidden();
    put(&app, a, booker, &person, json!({ "year": 2026, "adult": true }))
        .await
        .assert_forbidden();
    put(
        &app,
        a,
        booker,
        &format!("{person}/gegevens"),
        json!({ "year": 2026, "address": "Voorbeeldstraat 1, 1234 AB Voorbeeld", "birth_date": "2000-01-01" }),
    )
    .await
    .assert_forbidden();
    assert_eq!(betalingen(a).await?.len(), 1, "the refusals changed nothing");

    let page = get(&app, a, booker, &format!("{REGISTER}?jaar=2026")).await;
    page.assert_ok();
    assert_eq!(prop(&page, "canEdit"), false);
    let shown = get(&app, a, booker, &format!("{person}?jaar=2026")).await;
    shown.assert_ok();
    assert_eq!(prop(&shown, "canEdit"), false);
    let own = get(&app, a, &cast.pen, &format!("{REGISTER}?jaar=2026")).await;
    assert_eq!(prop(&own, "canEdit"), true);

    Ok(())
}

// NOTE: Wet LB 1964 art. 2 lid 6: only an ANBI, a sportorganisatie or a body not subject to or
// exempt from vpb may use the regeling; OpenCash warns, never refuses.
#[laravel::test]
async fn the_year_records_the_ground_and_warns_when_there_is_none(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let year = format!("{REGISTER}/jaar");
    put(
        &app,
        a,
        &cast.kascommissie,
        &year,
        json!({ "year": 2026, "grond": "geen" }),
    )
    .await
    .assert_forbidden();
    put(&app, a, &cast.pen, &year, json!({ "year": 2026, "grond": "geen" }))
        .await
        .assert_redirect();
    post(
        &app,
        a,
        &cast.pen,
        REGISTER,
        payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01"),
    )
    .await
    .assert_redirect();

    let page = get(&app, a, &cast.bestuurslid, &format!("{REGISTER}?jaar=2026")).await;
    assert_eq!(prop(&page, "notEligible"), true);
    assert_eq!(prop(&page, "regeling")["grond"], "geen");
    let other = get(&app, a, &cast.bestuurslid, &format!("{REGISTER}?jaar=2025")).await;
    assert_eq!(prop(&other, "notEligible"), false, "the ground holds per calendar year");

    Ok(())
}

// NOTE: Uitvoeringsbesluit IB 2001 art. 22a: an inhoudingsplichtige vereniging names the payee's
// name, address and date of birth, the latter only for the payees the overview names.
#[laravel::test]
async fn an_inhoudingsplichtige_vereniging_gets_the_ubd_overview(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    put(
        &app,
        a,
        &cast.pen,
        &format!("{REGISTER}/jaar"),
        json!({ "year": 2026, "grond": "geen_vpb", "inhoudingsplichtig": true }),
    )
    .await
    .assert_redirect();
    for body in [
        payment(
            "Binnen de grenzen",
            10_000,
            "vrijwilligersvergoeding",
            "2026-09-01",
            "2026-09-01",
        ),
        payment("Zonder btw", 30_000, "factuur_zonder_btw", "2026-09-01", "2026-09-01"),
        payment("Met btw", 30_000, "factuur_met_btw", "2026-09-01", "2026-09-01"),
        payment("Erboven", 30_000, "vrijwilligersvergoeding", "2026-09-01", "2026-09-01"),
    ] {
        post(&app, a, &cast.pen, REGISTER, body).await.assert_redirect();
    }

    let page = get(&app, a, &cast.pen, &format!("{REGISTER}?jaar=2026")).await;
    let ubd = prop(&page, "ubd");
    let named: Vec<(&str, i64)> = ubd
        .as_array()
        .expect("an overview")
        .iter()
        .map(|row| {
            (
                row["name"].as_str().unwrap_or_default(),
                row["cents"].as_i64().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(named, [("Erboven", 30_000), ("Zonder btw", 30_000)]);

    let (named_id, exempt_id) = a
        .scope(async || {
            let mut named = None;
            let mut exempt = None;
            for ontvanger in Ontvanger::query().get().await? {
                match ontvanger.decrypt_name().await?.as_str() {
                    "Erboven" => named = Some(ontvanger.id),
                    "Binnen de grenzen" => exempt = Some(ontvanger.id),
                    _ => {}
                }
            }
            Ok((named.or_abort(500)?, exempt.or_abort(500)?))
        })
        .await?;
    let details =
        json!({ "year": 2026, "address": "Voorbeeldstraat 1, 1234 AB Voorbeeld", "birth_date": "2000-01-01" });
    put(
        &app,
        a,
        &cast.pen,
        &format!("{REGISTER}/personen/{exempt_id}/gegevens"),
        details.clone(),
    )
    .await
    .assert_not_found();
    put(
        &app,
        a,
        &cast.aspirant,
        &format!("{REGISTER}/personen/{named_id}/gegevens"),
        details.clone(),
    )
    .await
    .assert_forbidden();
    put(
        &app,
        a,
        &cast.pen,
        &format!("{REGISTER}/personen/{named_id}/gegevens"),
        details,
    )
    .await
    .assert_redirect();
    let page = get(&app, a, &cast.pen, &format!("{REGISTER}?jaar=2026")).await;
    assert_eq!(prop(&page, "ubd")[0]["birthDate"], "2000-01-01");
    let stored = a.scope(async || Ontvanger::find_in(a, named_id).await).await?;
    let sealed = stored.birth_date.expect("a date of birth");
    assert!(
        !sealed.windows(10).any(|window| window == b"2000-01-01"),
        "the date of birth is encrypted"
    );

    let not_withholding = Cast::new(&app, "B").await?;
    let page = get(
        &app,
        not_withholding.id,
        &not_withholding.pen,
        &format!("{REGISTER}?jaar=2026"),
    )
    .await;
    assert_eq!(prop(&page, "ubd"), Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_age_holds_per_person_per_year(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    post(
        &app,
        a,
        &cast.pen,
        REGISTER,
        payment("Synthetisch", 5_000, "vacatiegeld", "2026-09-01", "2026-09-01"),
    )
    .await
    .assert_redirect();
    let id = betalingen(a).await?[0].ontvanger_id;
    let path = format!("{REGISTER}/personen/{id}");
    put(
        &app,
        a,
        &cast.kascommissie,
        &path,
        json!({ "year": 2026, "adult": true }),
    )
    .await
    .assert_forbidden();
    put(&app, a, &cast.pen, &path, json!({ "year": 2026, "adult": true }))
        .await
        .assert_redirect();

    let shown = get(&app, a, &cast.pen, &format!("{path}?jaar=2026")).await;
    assert_eq!(prop(&shown, "person")["adult"], true);
    let next = get(&app, a, &cast.pen, &format!("{path}?jaar=2027")).await;
    assert_eq!(prop(&next, "person")["adult"], false);
    assert_eq!(prop(&next, "warnings"), json!([]));
    assert_eq!(prop(&next, "limits")["grenzen"], Value::Null, "2027 is not published");

    Ok(())
}

// NOTE: ASVS 5.0 1.2.10: export cells are neutralised; the register and the year overview export
// to Excel, CSV and PDF.
#[laravel::test]
async fn the_register_and_the_year_overview_export(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    let mut paid = payment(
        "=Synthetisch",
        22_050,
        "vrijwilligersvergoeding",
        "2026-09-01",
        "2026-09-01",
    );
    paid["minutes"] = json!(3_850);
    post(&app, a, &cast.pen, REGISTER, paid).await.assert_redirect();

    let csv = get(
        &app,
        a,
        &cast.kascommissie,
        &format!("{REGISTER}?jaar=2026&formaat=csv"),
    )
    .await;
    csv.assert_ok();
    let text = csv.text();
    assert!(
        text.contains("'=Synthetisch,2026-10-01,Vrijwilligersvergoeding,2026-09,64:10,220.50"),
        "{text}"
    );
    let year = get(
        &app,
        a,
        &cast.kascommissie,
        &format!("{REGISTER}?jaar=2026&formaat=csv&overzicht=jaar"),
    )
    .await;
    let text = year.text();
    assert!(text.contains("'=Synthetisch,Nee,Boven de maandgrens,220.50"), "{text}");
    for format in ["xlsx", "pdf"] {
        for overzicht in ["register", "jaar", "ubd"] {
            get(
                &app,
                a,
                &cast.bestuurslid,
                &format!("{REGISTER}?jaar=2026&formaat={format}&overzicht={overzicht}"),
            )
            .await
            .assert_ok();
        }
    }
    let id = betalingen(a).await?[0].ontvanger_id;
    let person = get(
        &app,
        a,
        &cast.aspirant,
        &format!("{REGISTER}/personen/{id}?jaar=2026&formaat=csv"),
    )
    .await;
    let text = person.text();
    assert!(text.contains("september,220.50"), "{text}");

    Ok(())
}
