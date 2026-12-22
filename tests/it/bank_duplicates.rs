// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Lines stored under key version 1, which left a payment's AddtlTxInf out of the derived key
//! (#564): an unambiguous match moves them to version 2, an ambiguous one is a possible duplicate
//! for the penningmeester.

use app::encryption;
use app::models::{AuditAction, AuditRecord, BankLine, BankLineId, Grant, LineDetails, Role, User, VerenigingId};
use laravel::db;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use opencash_bank::{BankTransaction, read_camt053};
use serde_json::json;

use super::bank_import::{lines, number, upload};
use super::documents::session;
use super::verenigingen::{give_role, member, vereniging};

pub(crate) const TRIODOS: &str = include_str!("../../crates/opencash-bank/tests/fixtures/profiles/triodos/daily.xml");

/// The Triodos file without its first booking day.
fn second_day() -> String {
    let first = TRIODOS.find("<Stmt>").expect("a statement")..TRIODOS.find("</Stmt>").expect("its end") + 7;
    let mut file = TRIODOS.to_owned();
    file.replace_range(first, "");
    file
}

/// The first booking day of the Triodos file with its sponsoring entry once per text, in that order.
fn first_day_with(texts: &[&str]) -> String {
    let start = TRIODOS.find("      <Ntry>").expect("an entry");
    let end = TRIODOS.find("    </Stmt>").expect("the end of the first day");
    let second = TRIODOS
        .find("    <Stmt>\n      <Id>0000000000001/2")
        .expect("the second day");
    let file_end = TRIODOS.find("  </BkToCstmrStmt>").expect("the file end");
    let entries: String = texts
        .iter()
        .map(|text| TRIODOS[start..end].replace("SPONSORING SYNTH-2026/0001", text))
        .collect();
    let closing = 36_137 + 159_500 * i64::try_from(texts.len()).expect("a few lines");
    format!(
        "{}{entries}{}{}",
        &TRIODOS[..start],
        &TRIODOS[end..second],
        &TRIODOS[file_end..]
    )
    .replace("1956.37", &format!("{}.{:02}", closing / 100, closing % 100))
}

/// The lines of the first statement of `file`.
pub(crate) fn transactions(file: &str) -> Vec<BankTransaction> {
    read_camt053(file.as_bytes())
        .expect("the file reads")
        .statements
        .remove(0)
        .transactions
}

/// A vereniging with the synthetic Triodos account registered and the second day imported.
pub(crate) async fn with_second_day(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = vereniging(app, "A").await?;
    let bank = number(a, "1100").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": bank, "iban": "NL29TRIO0000000001", "own": true }))
        .await
        .assert_redirect();
    upload(app, a, &pen, second_day().into_bytes()).await.assert_redirect();
    Ok((a, pen))
}

/// Stores `transaction` of 2026-10-01 as a line of key version 1, sealed as the import seals it, in
/// the statement of the second day.
pub(crate) async fn plant_first_version(
    vereniging: VerenigingId,
    transaction: &BankTransaction,
) -> laravel::Result<BankLineId> {
    let key = transaction
        .first_version_key
        .as_ref()
        .expect("a derived key")
        .to_stored();
    vereniging
        .scope(async || {
            let day = BankLine::query().first_or_fail().await?;
            let id = db::query!("SELECT nextval('bank_lines_id_seq')")
                .scalar::<BankLineId>()
                .await?
                .expect("an id");
            let details = LineDetails {
                key: key.clone(),
                counterparty: Some("Synthetische Sponsor".into()),
                iban: None,
                description: "SPONSORING SYNTH-2026/0001".into(),
                code: Some("RCDT".into()),
                references: Vec::new(),
                reversal: false,
                return_reason: None,
            };
            let sealed = encryption::encrypt(
                vereniging,
                &format!("bank_lines/{id}/details"),
                &serde_json::to_vec(&details)?,
            )
            .await?;
            let index = encryption::blind_index(vereniging, "bank_lines.line_key", key.as_bytes()).await?;
            let cents = transaction.amount.cents().get();
            db::query!(
                "INSERT INTO bank_lines (id, bank_account_id, bank_statement_id, line_key, line_key_version, booked_on,
                                         cents, details)
                 VALUES ({id}, {day.bank_account_id}, {day.bank_statement_id}, {index}, 1, '2026-10-01', {cents},
                         {sealed})"
            )
            .insert()
            .await?;
            Ok(id)
        })
        .await
}

pub(crate) async fn audited(
    vereniging: VerenigingId,
    action: AuditAction,
    subject: BankLineId,
) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action) & AuditRecord::subject_id.eq(i64::from(subject)))
                .count()
                .await
        })
        .await
}

// NOTE: #564: a line stored under key version 1 whose day holds no other line with that key is the
// same line; it is not added again and moves to version 2, with an audit record.
#[laravel::test]
async fn a_line_stored_under_the_first_key_version_is_not_added_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = with_second_day(&app).await?;
    let sponsor = &transactions(TRIODOS)[0];
    let planted = plant_first_version(a, sponsor).await?;

    upload(&app, a, &pen, TRIODOS.as_bytes().to_vec())
        .await
        .assert_redirect();

    let stored = lines(a).await?;
    assert_eq!(
        stored
            .iter()
            .map(|line| (line.cents.get(), line.line_key_version, line.possible_duplicate_of))
            .collect::<Vec<_>>(),
        [(-90_200, 2, None), (-5_856, 2, None), (159_500, 2, None)],
        "the planted line stays the only sponsoring line"
    );
    let upgraded = stored.iter().find(|line| line.id == planted).expect("the planted line");
    let key = sponsor.key.to_stored();
    let index = a
        .scope(async || encryption::blind_index(a, "bank_lines.line_key", key.as_bytes()).await)
        .await?;
    assert_eq!(upgraded.line_key, index);
    let details = a.scope(async || upgraded.decrypt_details().await).await?;
    assert_eq!(details.key, key, "the details carry the key of version 2");
    assert_eq!(audited(a, AuditAction::BankLineKeyUpgraded, planted).await?, 1);

    Ok(())
}

// NOTE: #564 (owner, 2026-12-18): key version 1 numbered two lines that differ only in AddtlTxInf by
// their order, so a later download that lists a new one first neither drops it nor adds the stored
// line again: both show as a possible duplicate of the stored line.
#[laravel::test]
async fn a_reordered_day_shows_both_lines_as_possible_duplicates(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = with_second_day(&app).await?;
    let stored_first = &transactions(&first_day_with(&["SPONSORING SYNTH-A", "SPONSORING SYNTH-B"]))[0];
    let planted = plant_first_version(a, stored_first).await?;

    upload(
        &app,
        a,
        &pen,
        first_day_with(&["SPONSORING SYNTH-B", "SPONSORING SYNTH-A"]).into_bytes(),
    )
    .await
    .assert_redirect();

    let stored = lines(a).await?;
    let sponsoring = stored
        .iter()
        .filter(|line| line.cents.get() == 159_500)
        .map(|line| (line.id == planted, line.line_key_version, line.possible_duplicate_of))
        .collect::<Vec<_>>();
    assert_eq!(
        sponsoring,
        [(true, 1, None), (false, 2, Some(planted)), (false, 2, Some(planted))]
    );
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 5)
        .equals("lines.0.possibleDuplicate", false)
        .equals("lines.1.possibleDuplicate", true)
        .equals("lines.2.possibleDuplicate", true)
        .equals("lines.3.possibleDuplicate", false);

    Ok(())
}

/// The vereniging of [`a_reordered_day_shows_both_lines_as_possible_duplicates`]: the planted line
/// and the two possible duplicates of it.
pub(crate) async fn with_possible_duplicates(
    app: &Application,
) -> laravel::Result<(VerenigingId, User, [BankLineId; 2])> {
    let (a, pen) = with_second_day(app).await?;
    let stored_first = &transactions(&first_day_with(&["SPONSORING SYNTH-A", "SPONSORING SYNTH-B"]))[0];
    plant_first_version(a, stored_first).await?;
    upload(
        app,
        a,
        &pen,
        first_day_with(&["SPONSORING SYNTH-B", "SPONSORING SYNTH-A"]).into_bytes(),
    )
    .await
    .assert_redirect();
    let possible = lines(a)
        .await?
        .into_iter()
        .filter(|line| line.possible_duplicate_of.is_some())
        .map(|line| line.id)
        .collect::<Vec<_>>();
    Ok((a, pen, possible.try_into().expect("two possible duplicates")))
}

async fn decide(
    app: &Application,
    vereniging: VerenigingId,
    user: &User,
    line: BankLineId,
    decision: &str,
) -> TestResponse {
    app.post(format!("/te-verwerken/{line}/dubbel"))
        .acting_as(user)
        .with_session(session(vereniging))
        .json(json!({ "decision": decision }))
        .await
}

// NOTE: #564: people decide, OpenCash reminds: a confirmed duplicate leaves Te verwerken without an
// entry and stays stored; a kept line waits to be booked; each decision is audited and taken once.
#[laravel::test]
async fn the_penningmeester_confirms_one_possible_duplicate_and_keeps_the_other(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, [first, second]) = with_possible_duplicates(&app).await?;
    let waiting = a.scope(async || BankLine::count_waiting(a).await).await?;

    decide(&app, a, &pen, first, "confirmed").await.assert_redirect();
    decide(&app, a, &pen, second, "kept").await.assert_redirect();

    assert_eq!(a.scope(async || BankLine::count_waiting(a).await).await?, waiting - 1);
    assert_eq!(lines(a).await?.len(), 5, "a confirmed duplicate stays stored");
    assert_eq!(audited(a, AuditAction::BankLineDuplicateConfirmed, first).await?, 1);
    assert_eq!(audited(a, AuditAction::BankLineDuplicateKept, second).await?, 1);
    // The stored line of version 1, the kept line, and the second day.
    app.get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("lines", 4)
        .equals("lines.1.id", json!(second))
        .equals("lines.1.possibleDuplicate", false);

    for line in [first, second] {
        decide(&app, a, &pen, line, "kept")
            .await
            .assert_invalid_messages(&[("decision", "bankLineDecided")]);
    }
    let contributie = number(a, "8000").await?;
    app.post(format!("/te-verwerken/{first}/boeking"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": contributie, "description": "Sponsoring" }))
        .await
        .assert_invalid_messages(&[("account", "bankLineProcessed")]);

    Ok(())
}

#[laravel::test]
async fn a_decision_needs_a_possible_duplicate_and_a_known_answer(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, [first, _]) = with_possible_duplicates(&app).await?;
    let plain = lines(a).await?[0].id;

    decide(&app, a, &pen, plain, "confirmed").await.assert_not_found();
    decide(&app, a, &pen, first, "both").await.assert_invalid(&["decision"]);
    app.post(format!("/te-verwerken/{first}/dubbel"))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({}))
        .await
        .assert_invalid_messages(&[("decision", "required")]);
    assert!(lines(a).await?.iter().all(|line| line.duplicate.is_none()));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester decides; another vereniging reaches no line.
#[laravel::test]
async fn only_the_penningmeester_of_the_vereniging_decides(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen, [first, _]) = with_possible_duplicates(&app).await?;
    let others = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, bestuurslid.id, true).await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok(vec![bestuurslid, aspirant, member("lid").await?])
        })
        .await?;
    for user in &others {
        decide(&app, a, user, first, "confirmed").await.assert_forbidden();
    }
    let (b, pen_b) = vereniging(&app, "B").await?;
    decide(&app, b, &pen_b, first, "confirmed").await.assert_not_found();

    assert!(lines(a).await?.iter().all(|line| line.duplicate.is_none()));

    Ok(())
}
