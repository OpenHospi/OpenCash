// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Recurring bookings and Kopiëren (#604).

use app::models::{
    AccountId, AuditAction, AuditRecord, BankLine, Grant, JournalEntry, JournalLine, RecurringBooking, Role, User,
    VerenigingId,
};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use super::bank_import::{iban, imported, lines, number};
use super::database::check_now;
use super::documents::session;
use super::verenigingen::{give_role, member, vereniging};
use opencash_money::Cents;

/// Sets the clock to noon on `day` in Amsterdam, where the boekjaar's dates are local.
fn on(app: &Application, day: Date) -> laravel::Result<()> {
    app.travel_to(day.at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    Ok(())
}

/// A monthly Geld uit of € 250 for rent from the bank (1100) on 4300, first on `first`.
fn rent(bank: AccountId, cost: AccountId, first: &str) -> Value {
    json!({
        "kind": "uit", "date": first, "description": "Huur opslag", "from": bank,
        "lines": [{ "account": cost, "cents": "25000" }], "interval": "monthly",
    })
}

async fn template(vereniging: VerenigingId) -> laravel::Result<RecurringBooking> {
    vereniging
        .scope(async || RecurringBooking::query().first_or_fail().await)
        .await
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

async fn entries(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            check_now().await?;
            JournalEntry::query().count().await
        })
        .await
}

/// The signed lines of the last entry, by account.
async fn last_lines(vereniging: VerenigingId) -> laravel::Result<(String, Vec<(AccountId, i64)>)> {
    vereniging
        .scope(async || {
            check_now().await?;
            let entry = JournalEntry::query()
                .order_by(JournalEntry::id.desc())
                .first_or_fail()
                .await?;
            let lines = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry.id))
                .order_by(JournalLine::id)
                .get()
                .await?
                .into_iter()
                .map(|line| (line.account_id, line.amount.get()))
                .collect();
            Ok((entry.booked_on.to_string(), lines))
        })
        .await
}

// NOTE: #604: a recurring booking is proposed on each due date and never posts itself; Boeken
// posts it through the booking form and the next date counts from the first, so the 31st stays
// at the end of a shorter month.
#[laravel::test]
async fn a_recurring_booking_waits_until_it_is_booked_and_then_moves_a_month_on(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    on(&app, date(2026, 10, 20))?;

    app.post("/boekingen/terugkerend")
        .acting_as(&pen)
        .with_session(session(a))
        .json(rent(bank, cost, "2026-10-31"))
        .await
        .assert_redirect_to("/boekingen/terugkerend");
    let saved = template(a).await?;
    assert!(
        !String::from_utf8_lossy(&saved.form).contains("Huur"),
        "the form is encrypted"
    );
    assert_eq!(
        (saved.account_id, saved.cents.map(Cents::get)),
        (Some(bank), Some(-25_000))
    );
    assert_eq!(entries(a).await?, 0, "saving posts nothing");
    assert_eq!(audited(a, AuditAction::RecurringBookingCreated).await?, 1);
    app.get("/boekingen/terugkerend")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .component("Boekingen/Terugkerend")
        .has_count("recurring", 1)
        .equals("recurring.0.description", "Huur opslag")
        .equals("recurring.0.cents", 25_000)
        .equals("recurring.0.next", "2026-10-31");
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("due", 0);

    // On its date it waits in Te verwerken, and still posts nothing by itself.
    on(&app, date(2026, 11, 2))?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("due", 1)
        .equals("due.0.id", i64::from(saved.id));
    assert_eq!(entries(a).await?, 0, "a due booking posts nothing");
    app.get(format!("/boekingen/nieuw?recurring={}", saved.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("recurring.form.date", "2026-10-31")
        .equals("recurring.form.description", "Huur opslag");

    let book = |day: &str| {
        let mut booking = rent(bank, cost, day);
        booking["recurring"] = json!(saved.id.to_string());
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(booking)
    };
    book("2026-10-31").await.assert_redirect_to("/boekingen");
    assert_eq!(
        last_lines(a).await?,
        ("2026-10-31".to_owned(), vec![(cost, 25_000), (bank, -25_000)])
    );
    assert_eq!(template(a).await?.next_on, date(2026, 11, 30), "the end of November");
    book("2026-11-30").await.assert_redirect_to("/boekingen");
    assert_eq!(
        template(a).await?.next_on,
        date(2026, 12, 31),
        "the 31st again, counted from the first date"
    );
    assert_eq!(entries(a).await?, 2);

    Ok(())
}

#[laravel::test]
async fn overslaan_moves_the_date_on_without_booking_and_the_end_date_stops_it(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    on(&app, date(2026, 12, 1))?;
    let mut quarterly = rent(bank, cost, "2026-10-15");
    quarterly["interval"] = json!("quarterly");
    quarterly["ends_on"] = json!("2027-01-15");
    app.post("/boekingen/terugkerend")
        .acting_as(&pen)
        .with_session(session(a))
        .json(quarterly)
        .await
        .assert_redirect();
    let id = template(a).await?.id;
    let skip = || {
        app.post(format!("/boekingen/terugkerend/{id}/overslaan"))
            .acting_as(&pen)
            .with_session(session(a))
    };

    skip().await.assert_redirect();
    assert_eq!(template(a).await?.next_on, date(2027, 1, 15));
    assert_eq!(entries(a).await?, 0, "Overslaan books nothing");
    assert_eq!(audited(a, AuditAction::RecurringBookingSkipped).await?, 1);
    skip().await.assert_redirect();
    let ended = template(a).await?;
    assert_eq!(ended.next_on, date(2027, 4, 15));
    assert!(!ended.running(), "the end date has passed");
    skip().await.assert_status(422);
    on(&app, date(2027, 5, 1))?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("due", 0);
    app.get(format!("/boekingen/nieuw?recurring={id}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_not_found();

    app.delete(format!("/boekingen/terugkerend/{id}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect_to("/boekingen/terugkerend");
    a.scope(async || {
        assert_eq!(RecurringBooking::query().count().await?, 0);
        Ok(())
    })
    .await?;
    assert_eq!(audited(a, AuditAction::RecurringBookingStopped).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_recurring_booking_is_checked_as_its_first_booking(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    let save = |body: Value| {
        app.post("/boekingen/terugkerend")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    // The boekjaar of the tests starts on 1 September 2026.
    save(rent(bank, cost, "2026-08-31")).await.assert_invalid(&["date"]);
    let mut ends = rent(bank, cost, "2026-10-31");
    ends["ends_on"] = json!("2026-10-30");
    save(ends)
        .await
        .assert_invalid_messages(&[("ends_on", "endsBeforeStart")]);
    let mut wrong = rent(bank, cost, "2026-10-31");
    wrong["iban"] = json!("NL00TEST0000000001");
    save(wrong).await.assert_invalid_messages(&[("iban", "iban")]);
    let mut unbalanced = rent(bank, cost, "2026-10-31");
    unbalanced["kind"] = json!("memoriaal");
    unbalanced["lines"] = json!([{ "account": cost, "debit": "100" }, { "account": bank, "credit": "99" }]);
    save(unbalanced).await.assert_status(422);
    let mut open = rent(bank, cost, "2026-10-31");
    open["lines"] = json!([{ "cents": "25000" }]);
    save(open).await.assert_invalid(&["lines.0.account"]);
    a.scope(async || {
        assert_eq!(RecurringBooking::query().count().await?, 0, "nothing is saved");
        Ok(())
    })
    .await
}

// NOTE: decision of 2026-12-18 on #604, as the document match of #344: the same amount, the
// template's IBAN when it has one, and a booking date within 7 days of the due date; a proposal
// the penningmeester confirms, booked with the bank line as its source.
#[laravel::test]
async fn a_bank_line_that_pays_a_due_booking_is_proposed_and_booked_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // The second line pays € 40,50 to iban(3) on 1 October 2026.
    let (a, pen) = imported(&app, "A", 1).await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    on(&app, date(2026, 10, 2))?;
    let save = |first: &str, payee: u64| {
        let mut printing = rent(bank, cost, first);
        printing["description"] = json!("Drukwerk");
        printing["lines"] = json!([{ "account": cost, "cents": "4050" }]);
        printing["iban"] = json!(iban(payee));
        app.post("/boekingen/terugkerend")
            .acting_as(&pen)
            .with_session(session(a))
            .json(printing)
    };
    let proposed = async || -> Value {
        let page = app.get("/te-verwerken").acting_as(&pen).with_session(session(a)).await;
        let lines = page.assert_inertia().prop("lines").cloned().unwrap_or_default();
        lines[1]["recurring"].clone()
    };

    // A week and a day away, or from another IBAN, is no match.
    save("2026-10-09", 3).await.assert_redirect();
    save("2026-10-01", 4).await.assert_redirect();
    assert_eq!(proposed().await, Value::Null);
    // Seven days away from the same IBAN is.
    save("2026-10-08", 3).await.assert_redirect();
    let matched = a
        .scope(async || {
            RecurringBooking::query()
                .order_by(RecurringBooking::id.desc())
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(proposed().await["id"], json!(matched.id));

    let line = lines(a).await?[1].id;
    let confirm = |recurring| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "recurring": recurring, "description": "Drukwerk oktober" }))
    };
    // Without a recurring booking the line still needs its account.
    app.post(format!("/te-verwerken/{line}/boeking"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "description": "Drukwerk oktober" }))
        .await
        .assert_invalid_messages(&[("account", "required")]);
    let first = template(a).await?.id;
    confirm(first)
        .await
        .assert_invalid_messages(&[("recurring", "recurringMismatch")]);
    confirm(matched.id).await.assert_redirect();
    assert_eq!(
        last_lines(a).await?,
        ("2026-10-01".to_owned(), vec![(cost, 4_050), (bank, -4_050)])
    );
    let stored = a
        .scope(async || BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await)
        .await?;
    assert!(stored.journal_entry_id.is_some(), "the line has its entry");
    let moved = a
        .scope(async || {
            RecurringBooking::query()
                .filter(RecurringBooking::id.eq(matched.id))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(moved.next_on, date(2026, 11, 8), "the due booking is paid");
    confirm(matched.id)
        .await
        .assert_invalid_messages(&[("account", "bankLineProcessed")]);
    assert_eq!(entries(a).await?, 1, "a line is booked once");

    Ok(())
}

#[laravel::test]
async fn kopieren_fills_the_form_with_the_entry_as_a_memoriaal_of_today(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    on(&app, date(2026, 11, 2))?;
    let mut booking = rent(bank, cost, "2026-10-31");
    booking.as_object_mut().map(|form| form.remove("interval"));
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking)
        .await
        .assert_redirect_to("/boekingen");
    let entry = a.scope(async || JournalEntry::query().first_or_fail().await).await?;

    app.get(format!("/boekingen/{}", entry.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canCopy", true);
    app.get(format!("/boekingen/nieuw?copy={}", entry.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("copy.kind", "memoriaal")
        .equals("copy.date", "2026-11-02")
        .equals("copy.description", "Huur opslag")
        .equals("copy.lines.0.account", json!(cost))
        .equals("copy.lines.0.debit", 25_000)
        .equals("copy.lines.1.account", json!(bank))
        .equals("copy.lines.1.credit", 25_000);
    assert_eq!(entries(a).await?, 1, "Kopiëren posts nothing");
    app.get(format!("/boekingen/nieuw?copy={}", entry.id))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();

    Ok(())
}

async fn holder(pen: &User, name: &str, grant: Grant, books: bool) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;
    if books {
        Role::set_may_book(pen, holder.id, true).await?;
    }

    Ok(holder)
}

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester keeps the recurring bookings, as the
// other settings of the ledger; a bestuurslid who may book, the aspirant-penningmeester, the
// kascommissie, a member and another vereniging reach none of them.
#[laravel::test]
async fn only_the_penningmeester_of_the_vereniging_reaches_its_recurring_bookings(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (bank, cost) = (number(a, "1100").await?, number(a, "4300").await?);
    on(&app, date(2026, 11, 2))?;
    app.post("/boekingen/terugkerend")
        .acting_as(&pen)
        .with_session(session(a))
        .json(rent(bank, cost, "2026-10-31"))
        .await
        .assert_redirect();
    let id = template(a).await?.id;
    let others = a
        .scope(async || {
            Ok(vec![
                holder(&pen, "boeker", Grant::Bestuur, true).await?,
                holder(&pen, "aspirant", Grant::AspirantPenningmeester, false).await?,
                holder(
                    &pen,
                    "kas",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                    false,
                )
                .await?,
                member("lid").await?,
            ])
        })
        .await?;

    for user in &others {
        app.get("/boekingen/terugkerend")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
        app.post("/boekingen/terugkerend")
            .acting_as(user)
            .with_session(session(a))
            .json(rent(bank, cost, "2026-10-31"))
            .await
            .assert_forbidden();
        app.post(format!("/boekingen/terugkerend/{id}/overslaan"))
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
        app.delete(format!("/boekingen/terugkerend/{id}"))
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    let mut booking = rent(bank, cost, "2026-10-31");
    booking["recurring"] = json!(id.to_string());
    app.post("/boekingen")
        .acting_as(&others[0])
        .with_session(session(a))
        .json(booking)
        .await
        .assert_forbidden();
    app.get("/te-verwerken")
        .acting_as(&others[1])
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("due", 0);

    app.get("/boekingen/terugkerend")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("recurring", 0);
    app.get(format!("/boekingen/nieuw?recurring={id}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.post(format!("/boekingen/terugkerend/{id}/overslaan"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.delete(format!("/boekingen/terugkerend/{id}"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    let (bank_b, cost_b) = (number(b, "1100").await?, number(b, "4300").await?);
    let mut theirs = rent(bank_b, cost_b, "2026-10-31");
    theirs["recurring"] = json!(id.to_string());
    app.post("/boekingen")
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(theirs)
        .await
        .assert_not_found();
    let kept = template(a).await?;
    assert_eq!(kept.next_on, date(2026, 10, 31), "nobody else moved it on");
    assert_eq!(entries(b).await?, 0);

    Ok(())
}

// NOTE: RecurringBooking::make refuses anyone but the penningmeester, so the booking form offers
// Herhalen to the penningmeester alone and never to a bestuurslid who may book.
#[laravel::test]
async fn the_booking_form_offers_herhalen_only_to_the_penningmeester(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let boeker = a
        .scope(async || holder(&pen, "boeker", Grant::Bestuur, true).await)
        .await?;

    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("canRepeat", true);
    app.get("/boekingen/nieuw")
        .acting_as(&boeker)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canRepeat", false);

    Ok(())
}
