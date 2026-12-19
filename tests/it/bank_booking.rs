// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    Account, AccountId, AuditAction, AuditRecord, BankLine, Boekjaar, BoekjaarState, BtwPlicht, BtwStatus,
    JournalEntry, JournalLine, User, VerenigingId,
};
use laravel::db;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::bank_import::{Line, by_iban, camt, iban, imported, lines, number, upload};
use super::database::check_now;
use super::documents::session;
use super::year_end::close_ticked;

// NOTE: docs/ARCHITECTURE.md 6: the penningmeester confirms or changes the booking, which posts one
// balanced entry on the line's date; the line then leaves Te verwerken and is booked once.
#[laravel::test]
async fn processing_a_line_posts_one_balanced_entry_and_proposes_it_next_time(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let contributie = number(a, "8000").await?;
    let bank = number(a, "1100").await?;
    let line = lines(a).await?[0].id;
    let book = |body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(json!({ "account": contributie, "description": "Contributie lid" }))
        .await
        .assert_redirect();
    a.scope(async || {
        check_now().await?;
        let stored = BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await?;
        let entry = stored.journal_entry_id.expect("the line has its entry");
        let posted = JournalEntry::find_or_fail(entry).await?;
        assert_eq!(posted.booked_on.to_string(), "2026-10-01");
        let booked: Vec<(AccountId, i64)> = JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry))
            .order_by(JournalLine::id)
            .get()
            .await?
            .into_iter()
            .map(|line| (line.account_id, line.amount.get()))
            .collect();
        assert_eq!(booked, [(contributie, -12_500), (bank, 12_500)]);
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::BankLineProcessed))
            .filter(AuditRecord::subject_id.eq(i64::from(line)))
            .count()
            .await?;
        assert_eq!(audited, 1);
        Ok(())
    })
    .await?;
    book(json!({ "account": contributie, "description": "Nog eens" }))
        .await
        .assert_invalid_messages(&[("account", "bankLineProcessed")]);
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1, "a line is booked once");
        Ok(())
    })
    .await?;

    // The next line from the same counterparty gets the same booking as a proposal.
    let next = [Line(2_500, "REF-0020", "Synthetisch Lid", 2, "Contributie 2027")];
    upload(
        &app,
        a,
        &pen,
        camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &next, "EUR"),
    )
    .await
    .assert_redirect();
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 2)
        .equals("lines.0.proposal", Value::Null)
        .equals("lines.1.proposal.account", json!(contributie))
        .equals("accounts.0.figures.bank", 110_950)
        .equals("accounts.0.figures.ledger", 12_500)
        .equals("accounts.0.figures.difference", 98_450);
    // The refused delete ends the test's transaction, so it comes last.
    let deleted = a
        .scope(async || db::query!("DELETE FROM bank_lines").update().await)
        .await;
    assert!(
        deleted.is_err_and(|error| error.to_string().contains("a bank line is kept")),
        "a bank line is kept"
    );

    Ok(())
}

#[laravel::test]
async fn a_line_books_only_on_an_open_account_and_a_kostenplaats_of_a_result(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let savings = number(a, "1110").await?;
    let algemeen = a
        .scope(async || Ok(app::models::Kostenplaats::query().first_or_fail().await?.id))
        .await?;
    let line = lines(a).await?[1].id;
    app.post(format!("/te-verwerken/{line}/boeking"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": savings, "kostenplaats": algemeen, "description": "Sparen" }))
        .await
        .assert_invalid(&["lines.0.kostenplaats"]);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));

    Ok(())
}

/// The lines of the entry a bank line got, as (account number, signed cents, btw code).
async fn booked_lines(
    vereniging: VerenigingId,
    line: app::models::BankLineId,
) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    vereniging
        .scope(async || {
            check_now().await?;
            let stored = BankLine::query().filter(BankLine::id.eq(line)).first_or_fail().await?;
            let entry = stored.journal_entry_id.expect("the line has its entry");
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

fn of(number: &str, cents: i64, code: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, code.map(str::to_owned))
}

/// A btw-plichtige vereniging, from 1 September 2026, with the two lines of [`LINES`] waiting.
async fn btw_plichtig(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = imported(app, "A", 1).await?;
    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    Ok((a, pen))
}

// NOTE: Wet OB 1968 art. 9 and 15, Uitvoeringsbesluit OB 1968 art. 5a: as in Geld uit and Geld in,
// the line's amount includes the btw of its tariff, booked rounded to cents on Te vorderen btw
// (rubriek 5b) for money out and on Te betalen btw (1a, 1b) for money in.
#[laravel::test]
async fn a_bank_line_books_its_btw_by_tariff(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("lines.0.tarieven.hoog", 21)
        .equals("lines.0.tarieven.laag", 9);
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(
        waiting[1].id,
        json!({ "account": food, "description": "Drukwerk", "btw": "hoog" }),
    )
    .await
    .assert_redirect();
    book(
        waiting[0].id,
        json!({ "account": contributie, "description": "Kaartverkoop", "btw": "laag" }),
    )
    .await
    .assert_redirect();

    // 40.50 incl. 21%: 4050 × 21 / 121 = 702.89, so 7.03 btw.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("4010", 3_347, Some("5b")),
            of("1610", 703, Some("5b")),
            of("1100", -4_050, None)
        ]
    );
    // 125.00 incl. 9%: 12500 × 9 / 109 = 1032.11, so 10.32 btw.
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("8000", -11_468, Some("1b")),
            of("1600", -1_032, Some("1b")),
            of("1100", 12_500, None)
        ]
    );

    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is the tax the invoice charges, so a
// typed amount is booked as typed; one more than a cent from the tariff needs a reason (owner,
// 2026-12-15: people decide, OpenCash reminds).
#[laravel::test]
async fn a_typed_btw_amount_on_a_bank_line_is_booked_and_a_wide_one_needs_a_reason(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    // The tariff gives 7.03; 7.01 is two cents off.
    let wide = json!({ "account": food, "description": "Drukwerk", "btw": "hoog", "btw_cents": 701 });
    book(waiting[1].id, wide.clone())
        .await
        .assert_invalid_messages(&[("reason", "btwReason")]);
    let mut reasoned = wide;
    reasoned["reason"] = json!("Zo op de factuur");
    book(waiting[1].id, reasoned).await.assert_redirect();
    // The tariff gives 10.32; 10.33 is one cent off and needs no reason.
    book(
        waiting[0].id,
        json!({ "account": contributie, "description": "Kaartverkoop", "btw": "laag", "btw_cents": 1033 }),
    )
    .await
    .assert_redirect();

    // Both entries are posted before the deferred balance check runs.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("4010", 3_349, Some("5b")),
            of("1610", 701, Some("5b")),
            of("1100", -4_050, None)
        ]
    );
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("8000", -11_467, Some("1b")),
            of("1600", -1_033, Some("1b")),
            of("1100", 12_500, None)
        ]
    );
    a.scope(async || {
        let line = BankLine::query()
            .filter(BankLine::id.eq(waiting[1].id))
            .first_or_fail()
            .await?;
        let entry = JournalEntry::find_or_fail(line.journal_entry_id.expect("booked")).await?;
        assert_eq!(entry.decrypt_reason().await?.as_deref(), Some("Zo op de factuur"));
        Ok(())
    })
    .await?;

    Ok(())
}

// NOTE: Wet OB 1968 art. 34f makes a credit note an invoice, so under art. 15 lid 1 onder a it
// lowers the voorbelasting of the period it comes in (Belastingdienst, Stichting en Vereniging
// Loket, "Aftrek voorbelasting": "wanneer zij het factuurbedrag (voor een deel) heeft
// teruggekregen"); art. 29 lid 1 and 4 lower the btw owed by a refund in the period it is fixed.
#[laravel::test]
async fn money_in_on_a_cost_or_out_on_an_income_lowers_its_btw(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = btw_plichtig(&app).await?;
    let food = number(a, "4010").await?;
    let contributie = number(a, "8000").await?;
    let waiting = lines(a).await?;
    let book = |line: app::models::BankLineId, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };

    book(
        waiting[0].id,
        json!({ "account": food, "description": "Creditnota drukwerk", "btw": "hoog" }),
    )
    .await
    .assert_redirect();
    book(
        waiting[1].id,
        json!({ "account": contributie, "description": "Terugbetaling kaartje", "btw": "laag", "btw_cents": 334 }),
    )
    .await
    .assert_redirect();

    // 125.00 back incl. 21%: 12500 × 21 / 121 = 2169.42, so 21.69 less voorbelasting.
    assert_eq!(
        booked_lines(a, waiting[0].id).await?,
        [
            of("4010", -10_331, Some("5b")),
            of("1610", -2_169, Some("5b")),
            of("1100", 12_500, None)
        ]
    );
    // 40.50 refunded incl. 9%: 4050 × 9 / 109 = 334.40, so 3.34 less btw owed.
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [
            of("8000", 3_716, Some("1b")),
            of("1600", 334, Some("1b")),
            of("1100", -4_050, None)
        ]
    );
    let mut figures = a
        .scope(async || {
            app::models::report::btw_figures(
                a,
                laravel::time::civil::date(2026, 10, 1),
                laravel::time::civil::date(2026, 12, 31),
            )
            .await
        })
        .await?
        .into_iter()
        .map(|figure| (figure.rubriek, figure.btw.get()))
        .collect::<Vec<_>>();
    figures.sort();
    assert_eq!(
        figures,
        [("1b".to_owned(), -334), ("5b".to_owned(), -2_169)],
        "the aangifte shows both as a lower btw"
    );

    Ok(())
}

// NOTE: Wet OB 1968 art. 9 and 15: btw is on a cost or an income; a line on a balans account books
// without it, and btw applies only while the vereniging is btw-plichtig on the line's date.
#[laravel::test]
async fn a_bank_line_takes_btw_only_on_a_result_while_btw_plichtig(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let food = number(a, "4010").await?;
    let declaraties = number(a, "1410").await?;
    let waiting = lines(a).await?;
    let book = |body: Value| {
        app.post(format!("/te-verwerken/{}/boeking", waiting[1].id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };
    // Btw-plichtig from the day after the lines.
    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 10, 2), BtwPlicht::BtwPlichtig).await)
        .await?;
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("lines.1.tarieven", Value::Null);
    book(json!({ "account": food, "description": "Drukwerk", "btw": "hoog" }))
        .await
        .assert_invalid_messages(&[("lines.0.btw", "btw")]);
    book(json!({ "account": food, "description": "Drukwerk", "btw_cents": 703 }))
        .await
        .assert_invalid_messages(&[("lines.0.btw", "btw")]);

    a.scope(async || BtwStatus::set(&pen, laravel::time::civil::date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    book(json!({ "account": declaraties, "description": "Declaratie", "btw": "hoog" }))
        .await
        .assert_invalid_messages(&[("lines.0.account", "category")]);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    book(json!({ "account": declaraties, "description": "Declaratie" }))
        .await
        .assert_redirect();
    assert_eq!(
        booked_lines(a, waiting[1].id).await?,
        [of("1410", 4_050, None), of("1100", -4_050, None)]
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 6: a boekjaar closes only when Te verwerken is empty.
#[laravel::test]
async fn a_boekjaar_does_not_close_while_a_line_waits(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;
    let refused = a.scope(async || Boekjaar::close(&pen, first, None).await).await;
    assert_eq!(refused.unwrap_err().status().as_u16(), 422);

    let suspense = number(a, "2100").await?;
    for line in lines(a).await? {
        app.post(format!("/te-verwerken/{}/boeking", line.id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "account": suspense, "description": "Nog uitzoeken" }))
            .await
            .assert_redirect();
    }
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 0)
        .equals("parked", -8_450);
    a.scope(async || close_ticked(&pen, first).await).await
}

// NOTE: docs/ARCHITECTURE.md 6: the section Boekjaren names why a boekjaar does not close.
#[laravel::test]
async fn closing_a_boekjaar_with_a_waiting_line_names_the_lines(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let first = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    app.post(format!("/settings/boekjaren/{first}/afsluiting"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/settings/boekjaren")
        .await
        .assert_invalid_messages(&[("boekjaar", "boekjaarLinesWaiting")]);
    let open = a.scope(async || Boekjaar::find_or_fail(first).await).await?;
    assert_eq!(open.state, BoekjaarState::Open);

    Ok(())
}
