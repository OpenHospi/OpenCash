// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The daily proposal of Mollie payments in Te verwerken (#706): one entry per day against the
//! Mollie-saldo, the coding from Onthouden or the last choice, refunds on their payment's coding,
//! and only the penningmeester confirming, over synthetic movements as the pull stores them.

use app::encryption::rotation::ReplaceDataKey;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, BtwPlicht, BtwStatus, CongressusInvoice, JournalEntry, JournalLine,
    MollieCoding, MollieConnection, MollieTransaction, MollieTransactionId, REDACTED, User, VerenigingId,
    recognition_key,
};
use app::rules::BtwTariefKind;
use laravel::db;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use crate::database::{check_now, with_own_database};
use crate::encryption;
use crate::journal::{self, ON, SOURCE, zaalhuur};
use crate::mollie::{GRANTED, connect, mollie, tokens, with_mollie};
use crate::redactions::{redact, refusal};
use crate::retention::{Books, boekjaar_exists, books, post, run_on};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;
use opencash_money::Cents;

pub(crate) const TE_VERWERKEN: &str = "/te-verwerken";

fn day_url(on: &str) -> String {
    format!("/te-verwerken/mollie/{on}")
}

/// Connects Mollie for `vereniging` and starts the pull on 1 September 2026 on account 2010.
pub(crate) async fn started(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<AccountId> {
    app.travel_to(date(2026, 12, 18).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let _http = mollie(tokens(GRANTED));
    connect(app, vereniging, pen).await;
    let saldo = account(vereniging, "2010").await?;
    as_user(
        app.post("/integrations/mollie/start")
            .json(json!({ "on": "2026-09-01", "account": saldo })),
        vereniging,
        pen,
    )
    .await
    .assert_redirect();

    Ok(saldo)
}

pub(crate) async fn account(vereniging: VerenigingId, number: &str) -> laravel::Result<AccountId> {
    vereniging
        .scope(async || {
            Ok(Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::number.eq(number))
                .first_or_fail()
                .await?
                .id)
        })
        .await
}

/// Stores a movement as the pull does; `recognition` stands for the blind index of its key.
pub(crate) async fn movement(
    vereniging: VerenigingId,
    kind: &str,
    payment: &str,
    cents: i64,
    on: Date,
    recognition: Option<u8>,
) -> laravel::Result<MollieTransactionId> {
    vereniging
        .scope(async || {
            let id = db::query!("SELECT nextval('mollie_transactions_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?;
            let id = MollieTransactionId::from(id);
            create!(MollieTransaction {
                id,
                vereniging_id: vereniging,
                mollie_id: format!("baltr_Synthetic{id}"),
                kind: kind.to_owned(),
                payment_id: Some(payment.to_owned()),
                settlement_id: None,
                payment_link_id: None,
                profile_id: Some("pfl_Synthetic01".to_owned()),
                cents: Cents::new(cents)?,
                deduction_cents: Cents::ZERO,
                occurred_on: on,
                description: None,
                recognition: recognition.map(|byte| vec![byte; 32]),
                journal_entry_id: None,
            })
            .await?;
            Ok(id)
        })
        .await
}

async fn stored(vereniging: VerenigingId, id: MollieTransactionId) -> laravel::Result<MollieTransaction> {
    vereniging
        .scope(async || MollieTransaction::find_or_fail(id).await)
        .await
}

/// The lines of the entry `id` was booked with, as account number, cents and btw code, sorted.
pub(crate) async fn booked(
    vereniging: VerenigingId,
    id: MollieTransactionId,
) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    let entry = stored(vereniging, id).await?.journal_entry_id.or_abort(500)?;
    vereniging
        .scope(async || {
            let mut lines = Vec::new();
            for line in JournalLine::query()
                .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(entry))
                .get()
                .await?
            {
                let number = Account::find_or_fail(line.account_id).await?.number;
                lines.push((number, line.amount.get(), line.btw_code));
            }
            lines.sort();
            Ok(lines)
        })
        .await
}

async fn actions(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

pub(crate) fn line(number: &str, cents: i64, btw: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, btw.map(str::to_owned))
}

pub(crate) async fn confirm(
    app: &Application,
    vereniging: VerenigingId,
    pen: &User,
    on: &str,
    rows: Value,
) -> TestResponse {
    as_user(app.post(day_url(on)).json(json!({ "rows": rows })), vereniging, pen).await
}

pub(crate) fn mollie_prop(page: &TestResponse) -> Value {
    page.assert_inertia().prop("mollie").cloned().unwrap_or_default()
}

// NOTE: decision of 2026-12-18 on #61: one proposal per day books the Mollie-saldo against one
// line per coding, and Onthouden keeps a payment's coding for its recognition key.
#[laravel::test(app = with_mollie)]
async fn a_day_books_its_payments_as_one_entry_and_onthouden_proposes_the_next(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let fees = account(a, "8100").await?;
    let contributie = account(a, "8000").await?;
    let first = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    let second = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;
    let third = movement(a, "payment", "tr_Synthetic03", 2_500, date(2026, 9, 15), Some(2)).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["on"], json!("2026-09-15"));
    assert_eq!(page[0]["count"], json!(3));
    assert_eq!(page[0]["cents"], json!(5_500));
    assert_eq!(page[0]["rows"][0]["coding"], Value::Null);

    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([
            { "transaction": first, "account": fees, "remember": true },
            { "transaction": second, "account": fees },
            { "transaction": third, "account": contributie },
        ]),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, first).await?,
        [
            line("2010", 5_500, None),
            line("8000", -2_500, None),
            line("8100", -3_000, None)
        ]
    );
    for id in [second, third] {
        assert_eq!(
            stored(a, id).await?.journal_entry_id,
            stored(a, first).await?.journal_entry_id
        );
    }
    assert_eq!(stored(a, third).await?.account_id, Some(contributie));
    assert_eq!(actions(a, AuditAction::MollieDayBooked).await?, 1);
    assert_eq!(actions(a, AuditAction::MollieCodingRemembered).await?, 1);

    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": first, "account": fees }]),
    )
    .await
    .assert_invalid_messages(&[("rows", "mollieDayBooked")]);

    let next = movement(a, "payment", "tr_Synthetic04", 1_500, date(2026, 9, 20), Some(1)).await?;
    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page.as_array().map(Vec::len), Some(1));
    assert_eq!(page[0]["rows"][0]["id"], json!(next));
    assert_eq!(page[0]["rows"][0]["coding"]["account"], json!(fees));
    assert_eq!(page[0]["rows"][0]["origin"], json!("rule"));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn without_onthouden_the_last_choice_for_the_key_is_proposed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let sponsoring = account(a, "8200").await?;
    let first = movement(a, "payment", "tr_Synthetic01", 4_000, date(2026, 9, 15), Some(3)).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": first, "account": sponsoring }]),
    )
    .await
    .assert_redirect();
    movement(a, "payment", "tr_Synthetic02", 4_000, date(2026, 9, 16), Some(3)).await?;
    movement(a, "payment", "tr_Synthetic03", 4_000, date(2026, 9, 16), Some(4)).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["coding"]["account"], json!(sponsoring));
    assert_eq!(page[0]["rows"][0]["origin"], json!("last"));
    assert_eq!(page[0]["rows"][1]["coding"], Value::Null);
    assert_eq!(actions(a, AuditAction::MollieCodingRemembered).await?, 0);

    Ok(())
}

// NOTE: Wet OB 1968 art. 9 and 29 lid 1: the payment includes the btw of its tariff, and a refund
// lowers the btw of the refunded vergoeding in the tijdvak of the refund, on the payment's coding.
#[laravel::test(app = with_mollie)]
async fn a_refund_books_on_its_payments_coding_and_btw_in_its_own_day(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    started(&app, a, &pen).await?;
    let bar = account(a, "8400").await?;
    let fees = account(a, "8100").await?;
    let payment = movement(a, "payment", "tr_Synthetic01", 12_100, date(2026, 9, 15), Some(5)).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": payment, "account": bar, "btw": "hoog" }]),
    )
    .await
    .assert_redirect();
    // 121.00 incl. 21%: 12100 × 21 / 121 = 21.00 btw.
    assert_eq!(
        booked(a, payment).await?,
        [
            line("1600", -2_100, Some("1a")),
            line("2010", 12_100, None),
            line("8400", -10_000, Some("1a"))
        ]
    );

    let refund = movement(a, "refund", "tr_Synthetic01", -12_100, date(2026, 10, 2), None).await?;
    let other = movement(a, "payment", "tr_Synthetic02", 1_500, date(2026, 10, 2), Some(6)).await?;
    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), a, &pen).await);
    assert_eq!(page[0]["rows"][0]["coding"]["account"], json!(bar));
    assert_eq!(page[0]["rows"][0]["coding"]["btw"], json!("hoog"));
    assert_eq!(page[0]["rows"][0]["origin"], json!("original"));
    assert_eq!(page[0]["rows"][0]["fixed"], json!(true));

    // The refund takes the payment's coding, whatever its row says.
    confirm(
        &app,
        a,
        &pen,
        "2026-10-02",
        json!([
            { "transaction": refund, "account": fees },
            { "transaction": other, "account": fees },
        ]),
    )
    .await
    .assert_redirect();
    check_now().await?;
    assert_eq!(
        booked(a, refund).await?,
        [
            line("1600", 2_100, Some("1a")),
            line("2010", -10_600, None),
            line("8100", -1_500, None),
            line("8400", 10_000, Some("1a")),
        ]
    );
    let refunded = stored(a, refund).await?;
    assert_eq!(
        (refunded.account_id, refunded.btw),
        (Some(bar), Some(BtwTariefKind::Hoog))
    );

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_day_with_a_missing_wrong_or_unknown_coding_is_refused_whole(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let saldo = started(&app, a, &pen).await?;
    let fees = account(a, "8100").await?;
    let reserve = account(a, "0500").await?;
    let first = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    let second = movement(a, "payment", "tr_Synthetic02", 2_000, date(2026, 9, 15), Some(1)).await?;

    let refused = [
        (
            json!([{ "transaction": first, "account": fees }]),
            "rows",
            "mollieDayChanged",
        ),
        (
            json!([
                { "transaction": first, "account": fees },
                { "transaction": first, "account": fees },
            ]),
            "rows",
            "mollieDayChanged",
        ),
        (
            json!([{ "transaction": first, "account": fees }, { "transaction": second }]),
            "rows.1.account",
            "required",
        ),
        (
            json!([{ "transaction": first, "account": saldo }, { "transaction": second, "account": fees }]),
            "rows.0.account",
            "mollieSaldoCoding",
        ),
        (
            json!([
                { "transaction": first, "account": fees },
                { "transaction": second, "account": reserve, "btw": "hoog" },
            ]),
            "rows.1.account",
            "category",
        ),
    ];
    for (rows, field, message) in refused {
        confirm(&app, a, &pen, "2026-09-15", rows)
            .await
            .assert_invalid_messages(&[(field, message)]);
    }
    confirm(
        &app,
        a,
        &pen,
        "2026-09-16",
        json!([{ "transaction": first, "account": fees }]),
    )
    .await
    .assert_invalid_messages(&[("rows", "mollieDayBooked")]);
    for id in [first, second] {
        assert_eq!(stored(a, id).await?.journal_entry_id, None);
    }
    assert_eq!(actions(a, AuditAction::MollieDayBooked).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_booked_movement_never_changes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let fees = account(a, "8100").await?;
    let contributie = account(a, "8000").await?;
    let id = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": id, "account": fees }]),
    )
    .await
    .assert_redirect();

    let changed = a
        .scope(async || {
            let mut row = MollieTransaction::find_or_fail(id).await?;
            update!(row {
                account_id: Some(contributie)
            })
            .await
            .map(drop)
        })
        .await;
    assert!(changed.is_err(), "the trigger refuses a change to a booked movement");

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_confirms_a_day(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    started(&app, cast.id, &cast.pen).await?;
    let fees = account(cast.id, "8100").await?;
    let id = movement(cast.id, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        confirm(
            &app,
            cast.id,
            actor,
            "2026-09-15",
            json!([{ "transaction": id, "account": fees }]),
        )
        .await
        .assert_forbidden();
    }
    for reader in [&cast.bestuurslid, &cast.aspirant] {
        let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), cast.id, reader).await);
        assert_eq!(page[0]["rows"][0]["id"], json!(id), "a reader sees the waiting day");
    }
    as_user(app.get(TE_VERWERKEN), cast.id, &cast.lid)
        .await
        .assert_forbidden();
    assert_eq!(stored(cast.id, id).await?.journal_entry_id, None);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_sees_or_books_the_day(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    started(&app, a, &pen_a).await?;
    started(&app, b, &pen_b).await?;
    let fees_b = account(b, "8100").await?;
    let of_a = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    let of_b = movement(b, "payment", "tr_Synthetic02", 3_000, date(2026, 9, 15), Some(1)).await?;

    let page = mollie_prop(&as_user(app.get(TE_VERWERKEN), b, &pen_b).await);
    assert_eq!(page[0]["rows"].as_array().map(Vec::len), Some(1));
    assert_eq!(page[0]["rows"][0]["id"], json!(of_b));

    confirm(
        &app,
        b,
        &pen_b,
        "2026-09-15",
        json!([
            { "transaction": of_a, "account": fees_b },
            { "transaction": of_b, "account": fees_b },
        ]),
    )
    .await
    .assert_invalid_messages(&[("rows", "mollieDayChanged")]);
    assert_eq!(stored(a, of_a).await?.journal_entry_id, None);
    assert_eq!(stored(b, of_b).await?.journal_entry_id, None);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.11: the retention erases a boekjaar whole, so a booked Mollie
// movement and the opening entry of the connection go with their entries, and nothing holds it up.
#[laravel::test(app = with_mollie)]
async fn the_retention_erases_a_boekjaar_with_its_mollie_bookings(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let Books { first, .. } = books(&app, a, &pen).await?;
    let fees = account(a, "8100").await?;
    let opening = a
        .scope(async || post(&pen, date(2026, 9, 1), "2010", "0500", 1_000).await)
        .await?;
    a.scope(async || {
        let mut connection = MollieConnection::of(a).await?.or_abort(404)?;
        update!(connection {
            opening_entry_id: Some(opening.id)
        })
        .await
        .map(drop)
    })
    .await?;
    let id = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": id, "account": fees }]),
    )
    .await
    .assert_redirect();
    check_now().await?;

    for on in [
        date(2035, 5, 31),
        date(2035, 7, 31),
        date(2035, 8, 24),
        date(2035, 9, 1),
    ] {
        run_on(&app, on).await?;
    }
    assert!(!boekjaar_exists(a, first).await?, "the boekjaar went");
    let left = a
        .scope(async || {
            MollieTransaction::query()
                .filter(MollieTransaction::id.eq(id))
                .exists()
                .await
        })
        .await?;
    assert!(!left, "the booked movement went with its entry");
    let connection = a.scope(async || MollieConnection::of(a).await?.or_abort(404)).await?;
    assert_eq!(connection.opening_entry_id, None);
    assert_eq!(connection.pull_from, Some(date(2026, 9, 1)), "the connection stays");

    Ok(())
}

// NOTE: a coding kept with Onthouden holds only the blind index of its key, so a new data key
// rebuilds it from the payments that carry the key, booked ones included.
#[laravel::test]
async fn a_new_data_key_rebuilds_the_index_of_a_kept_coding(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_new_data_key_rebuilds_the_index_of_a", 4, &[], async |app| {
        let (a, pen) = encryption::vereniging(app, "A", "pen@example.test").await?;
        let key = recognition_key(None, "pfl_Synthetic01", "");
        let (before, id) = a
            .scope(async || {
                let index = app::encryption::blind_index(a, "mollie_transactions.recognition", key.as_bytes()).await?;
                let entry = JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await?;
                let id = movement(a, "payment", "tr_Synthetic01", 1_000, ON, None).await?;
                let mut row = MollieTransaction::find_or_fail(id).await?;
                // A booked movement with a description, and a redacted Congressus invoice of the
                // same entry: only the rekey user rewrites either.
                let description =
                    app::encryption::encrypt(a, &format!("mollie_transactions/{id}/description"), b"Synthetisch").await?;
                update!(row {
                    description: Some(description),
                    recognition: Some(index.clone()),
                    journal_entry_id: Some(entry.id)
                })
                .await?;
                let invoice = db::query!("SELECT nextval('congressus_invoices_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                let details = app::encryption::encrypt(
                    a,
                    &format!("congressus_invoices/{invoice}/details"),
                    br#"{"number":null,"invoice_type":null,"member_id":null,"addressee":"[verwijderd]","items":[],"payments":[]}"#,
                )
                .await?;
                db::query!(
                    "INSERT INTO congressus_invoices (id, congressus_id, status, price_inclusive_vat, price_exclusive_vat,
                         vat, price_paid, price_unpaid, details, journal_entry_id, redacted_at)
                     VALUES ({invoice}, 1, 'paid', 0, 0, 0, 0, 0, {details}, {entry.id}, now())"
                )
                .insert()
                .await?;
                create!(MollieCoding {
                    vereniging_id: a,
                    recognition: index.clone(),
                    account_id: journal::account("4000").await?,
                    kostenplaats_id: None,
                    subkostenplaats_id: None,
                    btw: None,
                    created_by: pen.id,
                })
                .await?;
                Ok((index, id))
            })
            .await?;

        let _queue = queue::fake();
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: false,
        })
        .await
        .assert_succeeded();
        app.travel(16.minutes());
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: true,
        })
        .await
        .assert_succeeded();

        let (payment, coding, description, addressee) = app
            .scope(async || {
                a.scope(async || {
                    let movement = MollieTransaction::find_or_fail(id).await?;
                    let invoice = CongressusInvoice::query().first_or_fail().await?;
                    Ok((
                        movement.recognition.clone(),
                        MollieCoding::query().first_or_fail().await?.recognition,
                        movement.decrypt_description().await?,
                        invoice.decrypt_details().await?.addressee,
                    ))
                })
                .await
            })
            .await?;
        assert_eq!(
            description.as_deref(),
            Some("Synthetisch"),
            "the description moves to the new key"
        );
        assert_eq!(addressee.as_deref(), Some(REDACTED), "so do the redacted invoice details");
        assert_ne!(payment.as_ref(), Some(&before), "the payment's index is rebuilt");
        assert_eq!(payment, Some(coding), "and the kept coding follows it");

        Ok(())
    })
    .await
}

// NOTE: AVG art. 17 lid 1: Mollie's description of a booked payment repeats what the day's entry
// holds, so a redaction of the entry's description takes it and its recognition index out; the
// database refuses any other change to a booked movement's texts.
#[laravel::test(app = with_mollie)]
async fn a_redaction_takes_the_description_out_of_the_booked_movements(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    started(&app, a, &pen).await?;
    let fees = account(a, "8100").await?;
    let id = movement(a, "payment", "tr_Synthetic01", 1_000, date(2026, 9, 15), Some(1)).await?;
    a.scope(async || {
        let mut row = MollieTransaction::find_or_fail(id).await?;
        let description =
            app::encryption::encrypt(a, &format!("mollie_transactions/{id}/description"), b"Synthetisch Lid").await?;
        update!(row {
            description: Some(description)
        })
        .await
        .map(drop)
    })
    .await?;
    confirm(
        &app,
        a,
        &pen,
        "2026-09-15",
        json!([{ "transaction": id, "account": fees }]),
    )
    .await
    .assert_redirect();
    let entry = stored(a, id).await?.journal_entry_id.or_abort(500)?;
    let user = pen.id;
    let unredacted = refusal(
        a,
        &format!("UPDATE mollie_transactions SET recognition = NULL WHERE id = {id}"),
    )
    .await;
    assert!(unredacted.is_some(), "a booked movement keeps its texts");
    let other_text = refusal(
        a,
        &format!(
            "INSERT INTO redactions (journal_entry_id, part, ground, redacted_by)
                 VALUES ({entry}, 'description', 'niet_nodig', {user});
             UPDATE mollie_transactions SET description = description || '\\x00'::bytea, recognition = NULL
              WHERE id = {id}"
        ),
    )
    .await;
    assert!(other_text.is_some(), "a redaction admits only a sealed [verwijderd]");

    let posted = a.scope(async || JournalEntry::find_or_fail(entry).await).await?;
    redact(
        &app,
        a,
        &pen,
        &posted,
        json!({ "part": "description", "ground": "niet_nodig" }),
    )
    .await
    .assert_redirect();

    let after = stored(a, id).await?;
    assert_eq!(
        a.scope(async || after.decrypt_description().await).await?,
        Some(REDACTED.to_owned())
    );
    assert_eq!(after.recognition, None, "the recognition index goes too");
    assert_eq!((after.cents.get(), after.account_id), (1_000, Some(fees)));

    Ok(())
}
