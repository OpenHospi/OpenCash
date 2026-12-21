// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The direct debits and storno of Congressus sale invoices on the bank statement: the match on
//! the invoice number or end-to-end id and the amount, the batch of one day, the storno, and who
//! may confirm (#698).

use app::congressus::collection::{Candidate, Kind, Line as BankText, Matched, match_line, mentions};
use app::models::{AuditAction, BankLine, BankLineId, CongressusSync, JournalEntry, User, VerenigingId};
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use crate::bank_import::{Line, by_iban, camt, iban, lines, register, upload};
use crate::congressus_proposals::{audited, book, entry_lines, id_of, member_relatie, of, relaties_of, row, synced};
use crate::congressus_sync::{congressus, invoice, page, with_key};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const TE_VERWERKEN: &str = "/te-verwerken";

fn candidate(number: &str, receivable: i64, collected: i64) -> Candidate {
    Candidate {
        number: Some(number.to_owned()),
        receivable,
        collected,
        direct_debit: false,
        payments: Vec::new(),
    }
}

fn debit(number: &str, receivable: i64, payments: &[(Date, i64)]) -> Candidate {
    Candidate {
        direct_debit: true,
        payments: payments.to_vec(),
        ..candidate(number, receivable, 0)
    }
}

fn text<'a>(cents: i64, texts: &'a [&'a str], returned: bool) -> BankText<'a> {
    BankText {
        cents,
        booked_on: date(2026, 10, 5),
        texts,
        returned,
    }
}

#[test]
fn an_invoice_number_counts_only_as_a_whole() {
    assert!(mentions("Incasso SYN-301 contributie", "SYN-301"));
    assert!(mentions("CONGRESSUS-SYN-301", "SYN-301"));
    assert!(!mentions("Incasso SYN-3010", "SYN-301"));
    assert!(!mentions("XSYN-301", "SYN-301"));
    assert!(!mentions("Incasso", ""));
}

#[test]
fn a_named_collection_takes_what_is_open_and_shows_a_difference() {
    let invoices = [candidate("SYN-1", 1210, 0), candidate("SYN-2", 500, 500)];
    assert_eq!(
        match_line(&text(1210, &["Incasso SYN-1"], false), &invoices),
        Some(Matched {
            kind: Kind::Collection,
            parts: vec![(0, 1210)],
            difference: 0
        })
    );
    assert_eq!(
        match_line(&text(1000, &["Incasso", "SYN-1"], false), &invoices),
        Some(Matched {
            kind: Kind::Collection,
            parts: vec![(0, 1210)],
            difference: -210
        })
    );
    // An invoice collected in full is not collected again.
    assert_eq!(match_line(&text(500, &["Incasso SYN-2"], false), &invoices), None);
    // Money out is never a collection.
    assert_eq!(match_line(&text(-1210, &["SYN-1"], false), &invoices), None);
}

#[test]
fn a_storno_returns_what_was_collected() {
    let invoices = [candidate("SYN-1", 1210, 1210), candidate("SYN-2", 500, 0)];
    assert_eq!(
        match_line(&text(-1210, &["Storno SYN-1 MD06"], true), &invoices),
        Some(Matched {
            kind: Kind::Storno,
            parts: vec![(0, 1210)],
            difference: 0
        })
    );
    // Nothing was collected of SYN-2, and a line not marked returned is no storno.
    assert_eq!(match_line(&text(-500, &["SYN-2"], true), &invoices), None);
    assert_eq!(match_line(&text(-1210, &["SYN-1"], false), &invoices), None);
}

#[test]
fn a_batch_matches_the_direct_debits_of_exactly_one_day() {
    let first = date(2026, 10, 3);
    let second = date(2026, 10, 4);
    let invoices = [
        debit("SYN-1", 1210, &[(first, 1210)]),
        debit("SYN-2", 500, &[(first, 500), (second, 1710)]),
        debit("SYN-3", 2000, &[(second, 1000)]),
        Candidate {
            direct_debit: false,
            ..debit("SYN-4", 1710, &[(first, 1710)])
        },
    ];
    assert_eq!(
        match_line(&text(1710, &["SEPA incasso batch"], false), &invoices),
        Some(Matched {
            kind: Kind::Collection,
            parts: vec![(0, 1210), (1, 500)],
            difference: 0
        })
    );
    // A cent off matches no day.
    assert_eq!(match_line(&text(1711, &["SEPA incasso batch"], false), &invoices), None);
    // A payment above what is open does not count: on 4 October only SYN-3's 10.00 does.
    assert_eq!(
        match_line(&text(1000, &["SEPA incasso batch"], false), &invoices),
        Some(Matched {
            kind: Kind::Collection,
            parts: vec![(2, 1000)],
            difference: 0
        })
    );
    // A payment after the line does not count.
    let later = [debit("SYN-5", 900, &[(date(2026, 10, 6), 900)])];
    assert_eq!(match_line(&text(900, &["SEPA incasso batch"], false), &later), None);
    // Two days with the same sum are ambiguous.
    let twice = [
        debit("SYN-6", 700, &[(first, 700)]),
        debit("SYN-7", 700, &[(second, 700)]),
    ];
    assert_eq!(match_line(&text(700, &["SEPA incasso batch"], false), &twice), None);
}

/// A synthetic statement of one line on `day` October 2026 for the vereniging's bank account 1.
pub(crate) fn statement_on(day: u8, line: Line<'_>) -> String {
    let day = format!("2026-10-{day:02}");
    String::from_utf8(camt(&by_iban(&iban(1)), 0, &day, &day, &[line], "EUR"))
        .expect("the synthetic statement is UTF-8")
}

/// The statement with `reference` as the end-to-end id of its one payment.
fn with_end_to_end(file: &str, reference: &str) -> String {
    file.replace(
        "<TxDtls><RltdPties>",
        &format!("<TxDtls><Refs><EndToEndId>{reference}</EndToEndId></Refs><RltdPties>"),
    )
}

/// The statement with its one entry marked as a reversal.
fn reversed(file: &str) -> String {
    file.replace("</CdtDbtInd><Sts>", "</CdtDbtInd><RvslInd>true</RvslInd><Sts>")
}

/// Imports `file` for `vereniging` and returns the id of its line.
pub(crate) async fn import(
    app: &Application,
    vereniging: VerenigingId,
    pen: &User,
    file: String,
) -> laravel::Result<BankLineId> {
    let before = lines(vereniging).await?.len();
    upload(app, vereniging, pen, file.into_bytes()).await.assert_redirect();
    let all = lines(vereniging).await?;
    assert_eq!(all.len(), before + 1, "the statement adds one line");
    Ok(all.last().map(|line| line.id).expect("the new line"))
}

/// The Congressus match Te verwerken shows for `line`.
async fn shown(app: &Application, vereniging: VerenigingId, pen: &User, line: BankLineId) -> Value {
    let page = as_user(app.get(TE_VERWERKEN), vereniging, pen).await;
    page.assert_inertia()
        .prop("lines")
        .and_then(Value::as_array)
        .and_then(|lines| lines.iter().find(|shown| shown["id"] == json!(line)))
        .map(|shown| shown["congressus"].clone())
        .expect("the line waits")
}

fn collect(app: &Application, line: BankLineId) -> TestRequest {
    app.post(format!("{TE_VERWERKEN}/{line}/incasso")).json(json!({}))
}

async fn entry_of(vereniging: VerenigingId, line: BankLineId) -> laravel::Result<Option<app::models::JournalEntryId>> {
    vereniging
        .scope(async || {
            Ok(BankLine::query()
                .filter(BankLine::id.eq(line))
                .first_or_fail()
                .await?
                .journal_entry_id)
        })
        .await
}

/// A btw-plichtig vereniging with its bank account registered and the invoices Congressus sent
/// booked on their receivable.
pub(crate) async fn booked(
    app: &Application,
    invoices: Vec<Value>,
) -> laravel::Result<(VerenigingId, User, laravel::http::client::HttpFake)> {
    let ids: Vec<i64> = invoices.iter().filter_map(|invoice| invoice["id"].as_i64()).collect();
    let (a, pen, http) = synced(app, invoices, true).await?;
    register(app, a, &pen, 1).await.assert_redirect();
    for id in ids {
        as_user(book(app, id_of(a, id).await?, json!({})), a, &pen)
            .await
            .assert_redirect();
    }

    Ok((a, pen, http))
}

// NOTE: #698 (2026-12-18): a collection that names its invoice by number in the remittance books
// the bank against the receivable on confirmation, once.
#[laravel::test]
async fn a_collection_naming_its_invoice_books_against_the_receivable_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, _http) = booked(&app, vec![invoice(301, json!({}))]).await?;
    let line = import(
        &app,
        a,
        &pen,
        statement_on(
            5,
            Line(1_210, "REF-0301", "Synthetisch Lid", 2, "Incasso SYN-301 contributie"),
        ),
    )
    .await?;
    assert_eq!(
        shown(&app, a, &pen, line).await,
        json!({ "storno": false, "invoices": [{ "number": "SYN-301", "cents": 1210 }], "difference": 0 })
    );

    as_user(collect(&app, line), a, &pen).await.assert_redirect();

    let entry = entry_of(a, line).await?.expect("the line is booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [of("1100", 1_210, None), of("1210", -1_210, None)]
    );
    assert_eq!(audited(a, AuditAction::CongressusInvoiceCollected).await?, 1);
    as_user(collect(&app, line), a, &pen)
        .await
        .assert_invalid_messages(&[("line", "bankLineProcessed")]);
    // The same invoice named again has nothing open left.
    let again = import(
        &app,
        a,
        &pen,
        statement_on(
            6,
            Line(1_210, "REF-0302", "Synthetisch Lid", 2, "Incasso SYN-301 nogmaals"),
        ),
    )
    .await?;
    assert_eq!(shown(&app, a, &pen, again).await, Value::Null);
    as_user(collect(&app, again), a, &pen)
        .await
        .assert_invalid_messages(&[("line", "congressusNoMatch")]);
    a.scope(async || {
        assert_eq!(
            JournalEntry::query().count().await?,
            2,
            "the invoice and one collection"
        );
        Ok(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn a_collection_found_by_its_end_to_end_id_that_differs_is_not_booked(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, _http) = booked(&app, vec![invoice(311, json!({}))]).await?;
    let line = import(
        &app,
        a,
        &pen,
        with_end_to_end(
            &statement_on(5, Line(1_000, "REF-0311", "Synthetisch Lid", 2, "Contributie")),
            "SYN-311",
        ),
    )
    .await?;
    assert_eq!(
        shown(&app, a, &pen, line).await,
        json!({ "storno": false, "invoices": [{ "number": "SYN-311", "cents": 1210 }], "difference": -210 })
    );

    as_user(collect(&app, line), a, &pen)
        .await
        .assert_invalid_messages(&[("line", "congressusDifference")]);
    assert_eq!(entry_of(a, line).await?, None);

    Ok(())
}

// NOTE: #698 (2026-12-18): a batch the bank books as one amount matches the direct-debit payments
// Congressus recorded on one day when their sum is the amount exactly.
#[laravel::test]
async fn a_batch_books_the_direct_debits_of_its_day(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let paid = |amount: f64| {
        json!({ "use_direct_debit": true, "payments": [{ "id": 1, "payment_date_time": "2026-10-03T09:00:00",
                "payment_method": "sdd", "payment_status": "paid", "payment_amount": amount }] })
    };
    let (a, pen, _http) = booked(&app, vec![invoice(321, paid(12.1)), invoice(322, paid(12.1))]).await?;
    let line = import(
        &app,
        a,
        &pen,
        statement_on(
            5,
            Line(2_420, "REF-0321", "Synthetische Vereniging", 2, "SEPA incasso batch"),
        ),
    )
    .await?;
    assert_eq!(
        shown(&app, a, &pen, line).await,
        json!({ "storno": false, "invoices": [
            { "number": "SYN-321", "cents": 1210 }, { "number": "SYN-322", "cents": 1210 }
        ], "difference": 0 })
    );

    as_user(collect(&app, line), a, &pen).await.assert_redirect();

    let entry = entry_of(a, line).await?.expect("the batch is booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [of("1100", 2_420, None), of("1210", -2_420, None)]
    );
    assert_eq!(audited(a, AuditAction::CongressusInvoiceCollected).await?, 2);

    Ok(())
}

// NOTE: #698 (2026-12-18): a storno, a reversal naming a collected invoice, books the receivable
// open again, so a later collection of the invoice matches again.
#[laravel::test]
async fn a_storno_opens_the_receivable_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, _http) = booked(&app, vec![invoice(331, json!({}))]).await?;
    let collection = import(
        &app,
        a,
        &pen,
        statement_on(5, Line(1_210, "REF-0331", "Synthetisch Lid", 2, "Incasso SYN-331")),
    )
    .await?;
    as_user(collect(&app, collection), a, &pen).await.assert_redirect();
    let storno = import(
        &app,
        a,
        &pen,
        reversed(&statement_on(
            6,
            Line(-1_210, "REF-0332", "Synthetisch Lid", 2, "Storno SYN-331 MD06"),
        )),
    )
    .await?;
    assert_eq!(
        shown(&app, a, &pen, storno).await,
        json!({ "storno": true, "invoices": [{ "number": "SYN-331", "cents": 1210 }], "difference": 0 })
    );

    as_user(collect(&app, storno), a, &pen).await.assert_redirect();

    let entry = entry_of(a, storno).await?.expect("the storno is booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [of("1100", -1_210, None), of("1210", 1_210, None)]
    );
    let retry = import(
        &app,
        a,
        &pen,
        statement_on(
            7,
            Line(1_210, "REF-0333", "Synthetisch Lid", 2, "Incasso SYN-331 opnieuw"),
        ),
    )
    .await?;
    assert_eq!(
        shown(&app, a, &pen, retry).await["invoices"],
        json!([{ "number": "SYN-331", "cents": 1210 }]),
        "the invoice is open again"
    );

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_books_a_collection(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = congressus(page(vec![invoice(341, json!({}))], None));
    let cast = Cast::new(&app, "A").await?;
    let a = cast.id;
    a.scope(async || {
        app::models::BtwStatus::set(&cast.pen, date(2026, 9, 1), app::models::BtwPlicht::BtwPlichtig).await
    })
    .await?;
    with_key(&app, a, &cast.pen).await;
    CongressusSync::run(a).await?;
    as_user(book(&app, id_of(a, 341).await?, json!({})), a, &cast.pen)
        .await
        .assert_redirect();
    register(&app, a, &cast.pen, 1).await.assert_redirect();
    let line = import(
        &app,
        a,
        &cast.pen,
        statement_on(5, Line(1_210, "REF-0341", "Synthetisch Lid", 2, "Incasso SYN-341")),
    )
    .await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(collect(&app, line), a, user).await.assert_forbidden();
    }
    assert_eq!(entry_of(a, line).await?, None);
    assert!(row(a, 341).await?.journal_entry_id.is_some());

    Ok(())
}

#[laravel::test]
async fn a_line_of_another_vereniging_is_out_of_reach(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, _http) = booked(&app, vec![invoice(351, json!({}))]).await?;
    let line = import(
        &app,
        a,
        &pen,
        statement_on(5, Line(1_210, "REF-0351", "Synthetisch Lid", 2, "Incasso SYN-351")),
    )
    .await?;
    let (b, other) = vereniging(&app, "B").await?;

    as_user(collect(&app, line), b, &other).await.assert_not_found();
    assert_eq!(entry_of(a, line).await?, None);

    Ok(())
}

// NOTE: owner decision of 2026-12-19 on #973: a direct debit takes the receivable of each invoice's
// member, so the invoice and its collection net to zero on that relatie.
#[laravel::test]
async fn a_collection_settles_the_relatie_of_each_invoices_member(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, _http) = synced(
        &app,
        vec![invoice(371, json!({})), invoice(372, json!({ "member_id": 9 }))],
        true,
    )
    .await?;
    let seven = member_relatie(a, 7).await?;
    let nine = member_relatie(a, 9).await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    for congressus_id in [371, 372] {
        as_user(book(&app, id_of(a, congressus_id).await?, json!({})), a, &pen)
            .await
            .assert_redirect();
    }
    let line = import(
        &app,
        a,
        &pen,
        statement_on(
            5,
            Line(2_420, "REF-0371", "Synthetisch Lid", 2, "Incasso SYN-371 SYN-372"),
        ),
    )
    .await?;

    as_user(collect(&app, line), a, &pen).await.assert_redirect();

    let entry = entry_of(a, line).await?.expect("the line is booked");
    assert_eq!(
        entry_lines(a, entry).await?,
        [
            of("1100", 2_420, None),
            of("1210", -1_210, None),
            of("1210", -1_210, None)
        ]
    );
    let named = relaties_of(a, entry).await?;
    assert_eq!(named.first(), Some(&None), "the bank names no relatie");
    assert_eq!(
        named[1..].iter().copied().collect::<std::collections::HashSet<_>>(),
        [Some(seven), Some(nine)].into(),
        "each receivable names its member's relatie"
    );
    let open = a
        .scope(async || app::models::relatie::open_items(a, date(2026, 12, 31)).await)
        .await?;
    for relatie in [seven, nine] {
        assert!(open.get(&Some(relatie)).is_none_or(|open| open.settled()), "{open:?}");
    }

    Ok(())
}
