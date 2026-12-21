// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The reports under Rapporten: Grootboek, Saldibalans, Staat van baten en lasten and the
//! kostenplaatsen, checked against figures computed by hand.

use app::http::middleware::SignedIn;
use std::collections::BTreeMap;

use app::models::report;
use app::models::{
    Account, AccountChange, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BtwPlicht, BtwStatus, Grant,
    JournalEntry, Kostenplaats, KostenplaatsId, Kostenplaatsgroep, Length, NewEntry, NewLine, Subkostenplaats,
    SubkostenplaatsId, User, Vereniging, VerenigingId,
};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::verenigingen::{give_role, member, vereniging};
use super::year_end::close_ticked;

const SOURCE: &str = "reports-test";

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// One line: `cents` on `number`, debit or credit, with an optional kostenplaats and subkostenplaats.
async fn line(
    number: &str,
    side: Side,
    cents: i64,
    kostenplaats: Option<KostenplaatsId>,
    subkostenplaats: Option<SubkostenplaatsId>,
) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: account(number).await?,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats,
        subkostenplaats,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    })
}

async fn post(pen: &User, on: Date, description: &str, lines: Vec<NewLine>) -> laravel::Result<JournalEntry> {
    JournalEntry::post(pen, SOURCE, NewEntry::new(on, description.to_owned(), lines)?).await
}

/// The books of the tests: the boekjaren, Borrel and its subkostenplaatsen.
struct Books {
    first: BoekjaarId,
    second: BoekjaarId,
    borrel: KostenplaatsId,
    november: SubkostenplaatsId,
    december: SubkostenplaatsId,
}

/// Posts seven entries in two boekjaren (2026-2027 and 2027-2028):
///
/// | entry | date | debit | credit | cents |
/// |---|---|---|---|---|
/// | 1 | 2026-09-05 | 1100 Bank | 0500 Algemene reserve | 100000 |
/// | 2 | 2026-10-01 | 1100 Bank | 8000 Contributie | 50000 |
/// | 3 | 2026-10-10 | 4010 Eten en drinken (210, 210.01) | 1100 Bank | 12000 |
/// | 4 | 2026-10-12 | 4010 Eten en drinken (210) | 1100 Bank | 3000 |
/// | 5 | 2026-11-01 | 0100 Inventaris | 1100 Bank | 60000 |
/// | 6 | 2026-12-01 | 4300 Drukwerk | 0110 Afschrijving inventaris | 6000 |
/// | 7 | 2027-09-10 | 1100 Bank | 8000 Contributie | 20000 |
async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<Books> {
    vereniging
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            let second = Boekjaar::open_next(pen, Length::TwelveMonths).await?.id;
            let borrel = Kostenplaats::seed(vereniging, 210, "Borrel").await?.id;
            let november = Subkostenplaats::add(pen, borrel, "Borrel november").await?.id;
            let mut december = Subkostenplaats::add(pen, borrel, "Borrel december").await?;
            december.set_active(pen, false).await?;
            let (d, c) = (Side::Debit, Side::Credit);
            post(
                pen,
                date(2026, 9, 5),
                "Beginvermogen",
                vec![
                    line("1100", d, 100_000, None, None).await?,
                    line("0500", c, 100_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2026, 10, 1),
                "Contributie oktober",
                vec![
                    line("1100", d, 50_000, None, None).await?,
                    line("8000", c, 50_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2026, 10, 10),
                "Borrel november",
                vec![
                    line("4010", d, 12_000, Some(borrel), Some(november)).await?,
                    line("1100", c, 12_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2026, 10, 12),
                "Bitterballen",
                vec![
                    line("4010", d, 3_000, Some(borrel), None).await?,
                    line("1100", c, 3_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2026, 11, 1),
                "Nieuwe tap",
                vec![
                    line("0100", d, 60_000, None, None).await?,
                    line("1100", c, 60_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2026, 12, 1),
                "Afschrijving tap",
                vec![
                    line("4300", d, 6_000, None, None).await?,
                    line("0110", c, 6_000, None, None).await?,
                ],
            )
            .await?;
            post(
                pen,
                date(2027, 9, 10),
                "Contributie september",
                vec![
                    line("1100", d, 20_000, None, None).await?,
                    line("8000", c, 20_000, None, None).await?,
                ],
            )
            .await?;

            Ok(Books {
                first,
                second,
                borrel,
                november,
                december: december.id,
            })
        })
        .await
}

/// Sends a GET as `user`, signed in to `vereniging` just now.
async fn get(app: &Application, path: &str, vereniging: VerenigingId, user: &User) -> TestResponse {
    let now = laravel::now().timestamp();
    app.get(path)
        .acting_as(user)
        .with_session(json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } }))
        .await
}

fn prop(response: &TestResponse, path: &str) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop(path)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The rows of a report as (number, a figure) pairs.
fn pairs(rows: &Value, figure: &str) -> Vec<(String, i64)> {
    rows.as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            (
                row["number"].as_str().unwrap_or_default().to_owned(),
                row[figure].as_i64().unwrap_or_default(),
            )
        })
        .collect()
}

fn owned(rows: &[(&str, i64)]) -> Vec<(String, i64)> {
    rows.iter()
        .map(|(number, cents)| ((*number).to_owned(), *cents))
        .collect()
}

#[laravel::test]
async fn the_saldibalans_matches_the_hand_computed_saldi_in_each_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    let first = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    first.assert_inertia().component("Rapporten/Saldibalans");
    let rows = prop(&first, "rows");
    assert_eq!(
        pairs(&rows, "debit"),
        owned(&[
            ("0100", 60_000),
            ("0110", 0),
            ("0500", 0),
            ("1100", 75_000),
            ("4010", 15_000),
            ("4300", 6_000),
            ("8000", 0)
        ])
    );
    assert_eq!(
        pairs(&rows, "credit"),
        owned(&[
            ("0100", 0),
            ("0110", 6_000),
            ("0500", 100_000),
            ("1100", 0),
            ("4010", 0),
            ("4300", 0),
            ("8000", 50_000)
        ])
    );
    // NOTE: RGS 3.9: 0110 (BMvaBeiCae) is credit by nature but lies in rubriek BMva, a bezitting.
    assert_eq!(rows[1]["kind"], "bezitting");
    assert_eq!(rows[2]["kind"], "eigenVermogen");
    assert_eq!(rows[6]["kind"], "baten");
    assert_eq!(prop(&first, "total"), json!({ "debit": 156_000, "credit": 156_000 }));
    assert!(
        rows.as_array()
            .into_iter()
            .flatten()
            .all(|row| row["unappropriated"].is_null())
    );

    // NOTE: settled on #272 (2026-12-17): the balance accounts carry on, and the result of
    // 2026-2027 (29000 credit) shows on 0590 Resultaat boekjaar as not yet appropriated.
    let second = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    let rows = prop(&second, "rows");
    assert_eq!(
        pairs(&rows, "debit"),
        owned(&[
            ("0100", 60_000),
            ("0110", 0),
            ("0500", 0),
            ("0590", 0),
            ("1100", 95_000),
            ("8000", 0)
        ])
    );
    let result = rows
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["number"] == "0590")
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        (result["credit"].as_i64(), result["unappropriated"].as_i64()),
        (Some(29_000), Some(29_000))
    );
    assert_eq!(prop(&second, "total"), json!({ "debit": 155_000, "credit": 155_000 }));

    Ok(())
}

#[laravel::test]
async fn te_ontvangen_narrows_the_saldibalans_to_the_debiteuren(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = a
        .scope(async || {
            let (d, c) = (Side::Debit, Side::Credit);
            post(
                &pen,
                date(2026, 10, 1),
                "Factuur sponsor",
                vec![
                    line("1200", d, 30_000, None, None).await?,
                    line("8200", c, 30_000, None, None).await?,
                ],
            )
            .await?;
            post(
                &pen,
                date(2026, 10, 2),
                "Contributie lid",
                vec![
                    line("1210", d, 5_000, None, None).await?,
                    line("8000", c, 5_000, None, None).await?,
                ],
            )
            .await?;
            Ok::<_, laravel::Error>(Boekjaar::query().first_or_fail().await?.id)
        })
        .await?;

    // NOTE: RGS 3.9: 1200 (BVorDeb) and 1210 (BVorOvrLek) make up Te ontvangen; the baten stay out.
    let narrowed = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={year}&rekeningen=debiteuren"),
        a,
        &pen,
    )
    .await;
    let rows = prop(&narrowed, "rows");
    assert_eq!(pairs(&rows, "debit"), owned(&[("1200", 30_000), ("1210", 5_000)]));
    assert_eq!(prop(&narrowed, "total"), json!({ "debit": 35_000, "credit": 0 }));
    assert_eq!(prop(&narrowed, "filter"), json!("debiteuren"));

    // A value the page does not know shows every account.
    let every = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={year}&rekeningen=crediteuren"),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&every, "rows").as_array().map(Vec::len), Some(4));
    assert_eq!(prop(&every, "total"), json!({ "debit": 35_000, "credit": 35_000 }));
    assert_eq!(prop(&every, "filter"), Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_staat_van_baten_en_lasten_and_the_grootboek_show_each_side_positive(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    staat.assert_inertia().component("Rapporten/StaatVanBatenEnLasten");
    // NOTE: owner, 2026-12-17 on #329: the accounts group under their level-2 RGS code with our own
    // heading; 8000 is WOvb, 4010 and 4300 are WBed.
    let baten = prop(&staat, "baten");
    assert_eq!(
        (baten.as_array().map(Vec::len), &baten[0]["heading"]),
        (Some(1), &json!("Overige baten"))
    );
    assert_eq!(pairs(&baten[0]["lines"], "cents"), owned(&[("8000", 50_000)]));
    let lasten = prop(&staat, "lasten");
    assert_eq!(
        (lasten.as_array().map(Vec::len), &lasten[0]["heading"]),
        (Some(1), &json!("Bedrijfskosten"))
    );
    assert_eq!(
        pairs(&lasten[0]["lines"], "cents"),
        owned(&[("4010", 15_000), ("4300", 6_000)])
    );
    assert_eq!(
        prop(&staat, "totals"),
        json!({ "baten": 50_000, "lasten": 21_000, "result": 29_000, "previous": null })
    );

    let grootboek = get(&app, &format!("/rapporten/grootboek?boekjaar={}", books.first), a, &pen).await;
    let groups = prop(&grootboek, "groups");
    let kinds: Vec<&str> = groups
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|group| group["kind"].as_str())
        .collect();
    assert_eq!(kinds, ["bezitting", "eigenVermogen", "baten", "lasten"]);
    assert_eq!(
        pairs(&groups[0]["lines"], "cents"),
        owned(&[("0100", 60_000), ("0110", -6_000), ("1100", 75_000)])
    );
    assert_eq!(pairs(&groups[1]["lines"], "cents"), owned(&[("0500", 100_000)]));

    Ok(())
}

/// The prior-year figure of each row, `null` where the account had no saldo that year.
fn previous(rows: &Value) -> Vec<(String, Value)> {
    rows.as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            (
                row["number"].as_str().unwrap_or_default().to_owned(),
                row["previous"].clone(),
            )
        })
        .collect()
}

#[laravel::test]
async fn the_saldibalans_and_the_grootboek_show_the_saldo_of_the_boekjaar_before(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    for report in ["saldibalans", "grootboek"] {
        let first = get(&app, &format!("/rapporten/{report}?boekjaar={}", books.first), a, &pen).await;
        assert_eq!(prop(&first, "prior"), Value::Null, "{report}");
    }
    let first = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    assert!(previous(&prop(&first, "rows")).iter().all(|(_, cents)| cents.is_null()));

    // NOTE: BW 2:363 lid 5: the figure of the boekjaar before beside each account. The saldibalans
    // shows it debit positive; 0590 had no saldo in 2026-2027.
    let second = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&second, "prior"), json!({ "label": "2026-2027" }));
    assert_eq!(
        previous(&prop(&second, "rows")),
        [
            ("0100", json!(60_000)),
            ("0110", json!(-6_000)),
            ("0500", json!(-100_000)),
            ("0590", Value::Null),
            ("1100", json!(75_000)),
            ("8000", json!(-50_000)),
        ]
        .map(|(number, cents)| (number.to_owned(), cents))
    );

    // The grootboek shows it on the side of the account's kind, as the boekjaar itself.
    let grootboek = get(
        &app,
        &format!("/rapporten/grootboek?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&grootboek, "prior"), json!({ "label": "2026-2027" }));
    let groups = prop(&grootboek, "groups");
    assert_eq!(
        previous(&groups[0]["lines"]),
        [
            ("0100", json!(60_000)),
            ("0110", json!(-6_000)),
            ("1100", json!(75_000))
        ]
        .map(|(number, cents)| (number.to_owned(), cents))
    );
    assert_eq!(
        previous(&groups[1]["lines"]),
        [("0500", json!(100_000)), ("0590", Value::Null)].map(|(number, cents)| (number.to_owned(), cents))
    );

    Ok(())
}

#[laravel::test]
async fn an_account_page_runs_from_its_beginsaldo_to_its_eindsaldo(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (bank, contributie) = a
        .scope(async || Ok((account("1100").await?, account("8000").await?)))
        .await?;

    let first = get(
        &app,
        &format!("/rapporten/grootboek/{bank}?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    first
        .assert_inertia()
        .component("Rapporten/Rekening")
        .equals("account.kind", "bezitting");
    assert_eq!(
        prop(&first, "begin"),
        json!({ "date": "2026-09-01", "saldo": 0, "first": true })
    );
    let lines = prop(&first, "rows");
    assert_eq!(
        pairs(&lines, "saldo"),
        owned(&[
            ("2026-0001", 100_000),
            ("2026-0002", 150_000),
            ("2026-0003", 138_000),
            ("2026-0004", 135_000),
            ("2026-0005", 75_000),
        ])
    );
    assert_eq!(lines[2]["description"], "Borrel november");
    assert_eq!(
        (lines[2]["debit"].as_i64(), lines[2]["credit"].as_i64()),
        (Some(0), Some(12_000))
    );
    assert_eq!(
        prop(&first, "end"),
        json!({ "date": "2027-08-31", "saldo": 75_000, "last": true })
    );

    let second = get(
        &app,
        &format!("/rapporten/grootboek/{bank}?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&second, "begin")["saldo"], 75_000);
    assert_eq!(prop(&second, "end")["saldo"], 95_000);

    // A result account starts every boekjaar at zero.
    let result = get(
        &app,
        &format!("/rapporten/grootboek/{contributie}?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&result, "begin")["saldo"], 0);
    assert_eq!(prop(&result, "end")["saldo"], -20_000);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): the rows per subkostenplaats, inactive ones
// and "Zonder subkostenplaats" included, add up to the kostenplaats.
#[laravel::test]
async fn the_kostenplaats_page_splits_its_figures_per_subkostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let base = format!("/rapporten/kostenplaatsen/{}?boekjaar={}", books.borrel, books.first);

    let page = get(&app, &base, a, &pen).await;
    page.assert_inertia()
        .component("Rapporten/Kostenplaats")
        .equals("kostenplaats.number", "210");
    assert_eq!(
        prop(&page, "totals"),
        json!({ "baten": 0, "lasten": 15_000, "saldo": -15_000 })
    );
    let split = prop(&page, "split");
    assert_eq!(
        split
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| (row["number"].clone(), row["lasten"].as_i64(), row["saldo"].as_i64()))
            .collect::<Vec<_>>(),
        [
            (json!("210.01"), Some(12_000), Some(-12_000)),
            (json!("210.02"), Some(0), Some(0)),
            (Value::Null, Some(3_000), Some(-3_000)),
        ]
    );
    assert_eq!(prop(&page, "rows").as_array().map(Vec::len), Some(2));
    assert_eq!(split[0]["href"], format!("{base}&subkostenplaats[]={}", books.november));
    let counts = &prop(&page, "table")["facets"]["subkostenplaats"]["counts"];
    assert_eq!(
        (
            &counts[books.november.to_string()],
            &counts[books.december.to_string()],
            &counts["0"]
        ),
        (&json!(1), &json!(0), &json!(1))
    );
    assert_eq!(prop(&page, "accounts")[0]["label"], "4010 Eten en drinken");

    let november = get(&app, &format!("{base}&subkostenplaats[]={}", books.november), a, &pen).await;
    assert_eq!(
        pairs(&prop(&november, "rows"), "cents"),
        owned(&[("2026-0003", -12_000)])
    );
    assert_eq!(prop(&november, "rows")[0]["subkostenplaats"], "210.01 Borrel november");
    let december = get(&app, &format!("{base}&subkostenplaats[]={}", books.december), a, &pen).await;
    assert_eq!(prop(&december, "rows"), json!([]));
    let without = get(&app, &format!("{base}&subkostenplaats[]=0"), a, &pen).await;
    assert_eq!(pairs(&prop(&without, "rows"), "cents"), owned(&[("2026-0004", -3_000)]));
    let cheapest = get(&app, &format!("{base}&sort=bedrag&dir=desc"), a, &pen).await;
    assert_eq!(prop(&cheapest, "rows")[0]["cents"], -3_000);
    let oldest = get(&app, &format!("{base}&dir=asc"), a, &pen).await;
    assert_eq!(prop(&oldest, "rows")[0]["number"], "2026-0003");
    let searched = get(&app, &format!("{base}&zoek=2026-0004"), a, &pen).await;
    assert_eq!(prop(&searched, "rows").as_array().map(Vec::len), Some(1));

    let list = get(
        &app,
        &format!("/rapporten/kostenplaatsen?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    assert_eq!(
        pairs(&prop(&list, "kostenplaatsen"), "saldo"),
        owned(&[("100", 44_000), ("210", -15_000)])
    );
    assert_eq!(
        prop(&list, "total"),
        json!({ "budgets": {}, "baten": 50_000, "lasten": 21_000, "saldo": 29_000, "verschil": null, "warning": null })
    );

    Ok(())
}

/// Every report page of vereniging `a`'s books.
fn pages(books: &Books, bank: AccountId) -> Vec<String> {
    let year = books.first;
    vec![
        format!("/rapporten/grootboek?boekjaar={year}"),
        format!("/rapporten/grootboek/{bank}?boekjaar={year}"),
        format!("/rapporten/saldibalans?boekjaar={year}"),
        format!("/rapporten/balans?boekjaar={year}"),
        format!("/rapporten/staat-van-baten-en-lasten?boekjaar={year}"),
        format!("/rapporten/kostenplaatsen?boekjaar={year}"),
        format!("/rapporten/kostenplaatsen/{}?boekjaar={year}", books.borrel),
    ]
}

#[laravel::test]
async fn every_role_reads_the_reports_and_a_member_without_a_role_does_not(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (bank, readers, lid) = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                (
                    "kascommissie",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                give_role(&pen, user.id, grant).await?;
                readers.push(user);
            }
            Ok((account("1100").await?, readers, member("lid").await?))
        })
        .await?;

    for path in pages(&books, bank) {
        for reader in std::iter::once(&pen).chain(&readers) {
            get(&app, &path, a, reader).await.assert_ok();
        }
        get(&app, &path, a, &lid).await.assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn another_vereniging_gets_nothing_of_the_reports(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let bank = a.scope(async || account("1100").await).await?;
    let (b, other) = vereniging(&app, "B").await?;

    // Ids of A, asked for by B's penningmeester: the account, the kostenplaats and the boekjaar.
    for path in pages(&books, bank) {
        get(&app, &path, b, &other).await.assert_not_found();
    }
    for path in [
        format!("/rapporten/grootboek/{bank}"),
        format!("/rapporten/kostenplaatsen/{}", books.borrel),
    ] {
        get(&app, &path, b, &other).await.assert_not_found();
    }
    let own = get(&app, "/rapporten/saldibalans", b, &other).await;
    assert_eq!(prop(&own, "rows"), json!([]));
    assert_eq!(prop(&own, "total"), json!({ "debit": 0, "credit": 0 }));
    let kostenplaatsen = get(&app, "/rapporten/kostenplaatsen", b, &other).await;
    assert_eq!(
        pairs(&prop(&kostenplaatsen, "kostenplaatsen"), "saldo"),
        owned(&[("100", 0)])
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): each report goes to Excel, CSV and PDF.
#[laravel::test]
async fn a_report_exports_the_figures_it_shows_as_csv_excel_and_pdf(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let year = books.first;

    let csv = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={year}&formaat=csv"),
        a,
        &pen,
    )
    .await;
    csv.assert_ok().assert_download("Saldibalans 2026-2027.csv");
    assert_eq!(
        csv.text(),
        "Rekening,Soort,Debet,Credit\n\
         0100 Inventaris,Bezitting,600.00,0.00\n\
         0110 Afschrijving inventaris,Bezitting,0.00,60.00\n\
         0500 Algemene reserve,Eigen vermogen,0.00,1000.00\n\
         1100 Bank,Bezitting,750.00,0.00\n\
         4010 Eten en drinken,Lasten,150.00,0.00\n\
         4300 Drukwerk,Lasten,60.00,0.00\n\
         8000 Contributie,Baten,0.00,500.00\n\
         Totaal,,1560.00,1560.00\n"
    );
    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={year}&formaat=csv"),
        a,
        &pen,
    )
    .await;
    assert!(staat.text().ends_with("Resultaat,,290.00,\n"), "{}", staat.text());

    let xlsx = get(
        &app,
        &format!("/rapporten/kostenplaatsen?boekjaar={year}&formaat=xlsx"),
        a,
        &pen,
    )
    .await;
    xlsx.assert_ok().assert_download("Kostenplaatsen 2026-2027.xlsx");
    assert!(xlsx.bytes().starts_with(b"PK"), "an Office Open XML package is a zip");
    let pdf = get(
        &app,
        &format!("/rapporten/kostenplaatsen/{}?boekjaar={year}&formaat=pdf", books.borrel),
        a,
        &pen,
    )
    .await;
    pdf.assert_ok()
        .assert_download("Kostenplaatsen 210 Borrel 2026-2027.pdf");
    assert!(pdf.bytes().starts_with(b"%PDF"));

    Ok(())
}

// NOTE: ASVS 5.0 1.2.10: a field that starts with =, +, -, @, a tab or a null gets a quote first.
#[laravel::test]
async fn an_export_neutralises_text_that_starts_a_formula(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let bank = a
        .scope(async || {
            post(
                &pen,
                date(2026, 10, 20),
                "=HYPERLINK(\"https://example.test\")",
                vec![
                    line("4010", Side::Debit, 100, None, None).await?,
                    line("1100", Side::Credit, 100, None, None).await?,
                ],
            )
            .await?;
            account("1100").await
        })
        .await?;

    let csv = get(
        &app,
        &format!("/rapporten/grootboek/{bank}?boekjaar={}&formaat=csv", books.first),
        a,
        &pen,
    )
    .await
    .text();
    assert!(csv.contains("\"'=HYPERLINK(\"\"https://example.test\"\")\""), "{csv}");
    assert!(!csv.contains("\n=HYPERLINK"), "{csv}");

    Ok(())
}

#[laravel::test]
async fn an_export_has_the_scope_of_its_page(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (bank, kas, lid) = a
        .scope(async || {
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok((account("1100").await?, kas, member("lid").await?))
        })
        .await?;
    let (b, other) = vereniging(&app, "B").await?;

    for path in pages(&books, bank) {
        let export = format!("{path}&formaat=csv");
        get(&app, &export, a, &kas).await.assert_ok();
        get(&app, &export, a, &lid).await.assert_forbidden();
        get(&app, &export, b, &other).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn the_account_of_the_result_opens_with_the_earlier_result(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let result = a.scope(async || account("0590").await).await?;

    let first = get(
        &app,
        &format!("/rapporten/grootboek/{result}?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&first, "begin")["saldo"], 0);
    let second = get(
        &app,
        &format!("/rapporten/grootboek/{result}?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&second, "begin")["saldo"], -29_000);
    assert_eq!(prop(&second, "end")["saldo"], -29_000);

    Ok(())
}

// NOTE: the approved fixture of the account page: a month, one kostenplaats, and corrected
// entries hidden; the saldi follow the selection.
#[laravel::test]
async fn the_account_page_narrows_to_dates_a_kostenplaats_and_uncorrected_entries_and_searches(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (bank, food) = a
        .scope(async || {
            let wrong = post(
                &pen,
                date(2026, 10, 15),
                "Verkeerd geboekt",
                vec![
                    line("4010", Side::Debit, 700, Some(books.borrel), None).await?,
                    line("1100", Side::Credit, 700, None, None).await?,
                ],
            )
            .await?;
            JournalEntry::reverse(&pen, SOURCE, wrong.id, date(2026, 10, 16), "Tegenboeking".to_owned()).await?;
            Ok((account("1100").await?, account("4010").await?))
        })
        .await?;
    let base = format!("/rapporten/grootboek/{bank}?boekjaar={}", books.first);

    let page = get(&app, &base, a, &pen).await;
    assert_eq!(prop(&page, "range"), json!({ "van": null, "tot": null }));
    assert_eq!(prop(&page, "table")["facets"]["correctie"]["counts"]["ja"], 2);

    let october = get(&app, &format!("{base}&van=2026-10-01&tot=2026-10-31"), a, &pen).await;
    assert_eq!(
        prop(&october, "begin"),
        json!({ "date": "2026-10-01", "saldo": 100_000, "first": true })
    );
    assert_eq!(
        pairs(&prop(&october, "rows"), "saldo"),
        owned(&[
            ("2026-0002", 150_000),
            ("2026-0003", 138_000),
            ("2026-0004", 135_000),
            ("2026-0007", 134_300),
            ("2026-0008", 135_000),
        ])
    );
    assert_eq!(
        prop(&october, "end"),
        json!({ "date": "2026-10-31", "saldo": 135_000, "last": true })
    );
    let newest = get(&app, &format!("{base}&van=2026-10-01&tot=2026-10-31&dir=desc"), a, &pen).await;
    assert_eq!(prop(&newest, "rows")[0]["number"], "2026-0008");
    assert_eq!(prop(&newest, "begin")["saldo"], 100_000);

    // A search hides lines but keeps each saldo, and the page starts after the hidden ones.
    let borrel_line = get(
        &app,
        &format!("{base}&van=2026-10-01&tot=2026-10-31&zoek=borrel"),
        a,
        &pen,
    )
    .await;
    assert_eq!(
        pairs(&prop(&borrel_line, "rows"), "saldo"),
        owned(&[("2026-0003", 138_000)])
    );
    assert_eq!(
        prop(&borrel_line, "begin"),
        json!({ "date": "2026-10-10", "saldo": 150_000, "first": false })
    );

    let uncorrected = get(
        &app,
        &format!("{base}&van=2026-10-01&tot=2026-10-31&correctie[]=nee"),
        a,
        &pen,
    )
    .await;
    assert_eq!(
        pairs(&prop(&uncorrected, "rows"), "saldo"),
        owned(&[("2026-0002", 150_000), ("2026-0003", 138_000), ("2026-0004", 135_000)])
    );

    let borrel = get(
        &app,
        &format!(
            "/rapporten/grootboek/{food}?boekjaar={}&kostenplaats[]={}",
            books.first, books.borrel
        ),
        a,
        &pen,
    )
    .await;
    assert_eq!(
        pairs(&prop(&borrel, "rows"), "saldo"),
        owned(&[
            ("2026-0003", 12_000),
            ("2026-0004", 15_000),
            ("2026-0007", 15_700),
            ("2026-0008", 15_000)
        ])
    );

    // A range outside the boekjaar keeps no line; another vereniging's kostenplaats keeps none.
    let later = get(&app, &format!("{base}&van=2027-09-01"), a, &pen).await;
    assert_eq!(prop(&later, "rows"), json!([]));
    let (b, _) = vereniging(&app, "B").await?;
    let foreign = b.scope(async || Kostenplaats::seed(b, 220, "Bar").await).await?.id;
    let other = get(&app, &format!("{base}&kostenplaats[]={foreign}"), a, &pen).await;
    assert_eq!(prop(&other, "rows"), json!([]));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-16): a named range of a hundred is a heading in
// the reports; an unnamed one shows its number, and without names there are no headings.
#[laravel::test]
async fn the_kostenplaatsen_report_shows_the_named_ranges_as_headings(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let path = format!("/rapporten/kostenplaatsen?boekjaar={}", books.first);
    let groups = |response: &TestResponse| -> Vec<Value> {
        prop(response, "kostenplaatsen")
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| row["group"].clone())
            .collect()
    };

    assert_eq!(groups(&get(&app, &path, a, &pen).await), [Value::Null, Value::Null]);
    a.scope(async || Kostenplaatsgroep::name_all(&pen, &BTreeMap::from([(200, "Commissies".to_owned())])).await)
        .await?;
    let named = get(&app, &path, a, &pen).await;
    assert_eq!(groups(&named), [json!("100"), json!("200 Commissies")]);
    let csv = get(&app, &format!("{path}&formaat=csv"), a, &pen).await.text();
    assert!(csv.contains("\n200 Commissies,,,\n210 Borrel,"), "{csv}");

    Ok(())
}

// NOTE: owner, 2026-12-17 on #329: every level-2 W code of the RGS versions the database holds has
// a heading of our own, so no account of the Staat lands under a bare code.
#[laravel::test]
async fn every_rgs_category_of_the_staat_has_a_heading(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let codes = a
        .scope(async || {
            db::query!("SELECT code FROM rgs_codes WHERE level = 2 AND code LIKE 'W%' ORDER BY code")
                .select_as::<String>()
                .await
        })
        .await?;
    assert!(!codes.is_empty());
    let missing: Vec<&String> = codes
        .iter()
        .filter(|code| report::category(&report::CATEGORIES, code).is_none())
        .collect();
    assert!(missing.is_empty(), "no heading for {missing:?}");
    let accounts = a
        .scope(async || {
            db::query!("SELECT rgs_code FROM accounts WHERE rgs_code LIKE 'W%'")
                .select_as::<String>()
                .await
        })
        .await?;
    assert!(
        accounts
            .iter()
            .all(|code| report::category(&report::CATEGORIES, code).is_some())
    );
    assert_eq!(
        report::CATEGORIES.len(),
        codes.len(),
        "a heading for a code RGS does not have"
    );

    Ok(())
}

/// The groups of a balans side as (heading, [(number, cents)]).
fn grouped(groups: &Value) -> Vec<(String, Vec<(String, i64)>)> {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .map(|group| {
            (
                group["heading"].as_str().unwrap_or_default().to_owned(),
                pairs(&group["lines"], "cents"),
            )
        })
        .collect()
}

fn group(heading: &str, lines: &[(&str, i64)]) -> (String, Vec<(String, i64)>) {
    (heading.to_owned(), owned(lines))
}

// NOTE: BW 2:364: the balans splits the activa and the passiva by kind; BW 2:373 lid 1 onder g: the
// result not yet appropriated shows in the eigen vermogen. The boekjaren start on 1 September.
#[laravel::test]
async fn the_balans_balances_and_its_result_is_the_change_in_equity(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    let first = get(&app, &format!("/rapporten/balans?boekjaar={}", books.first), a, &pen).await;
    first.assert_inertia().component("Rapporten/Balans");
    assert_eq!(
        grouped(&prop(&first, "activa")),
        [
            group("Materiële vaste activa", &[("0100", 60_000), ("0110", -6_000)]),
            group("Liquide middelen", &[("1100", 75_000)]),
        ]
    );
    // 0590 has no saldo in the first boekjaar, so the result is a line of its own.
    let passiva = prop(&first, "passiva");
    assert_eq!(
        grouped(&passiva),
        [group("Eigen vermogen", &[("0500", 100_000), ("", 29_000)])]
    );
    assert_eq!(passiva[0]["lines"][1]["name"], "Resultaat boekjaar");
    assert_eq!(
        prop(&first, "totals"),
        json!({ "activa": 129_000, "passiva": 129_000, "previous": null })
    );

    let second = get(&app, &format!("/rapporten/balans?boekjaar={}", books.second), a, &pen).await;
    assert_eq!(
        grouped(&prop(&second, "passiva")),
        [group("Eigen vermogen", &[("0500", 100_000), ("0590", 49_000)])]
    );
    assert_eq!(
        prop(&second, "totals"),
        json!({ "activa": 149_000, "passiva": 149_000, "previous": { "activa": 129_000, "passiva": 129_000 } })
    );
    // The equity grew by the result of the second boekjaar, 200,00 contributie.
    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&staat, "totals")["result"], 149_000 - 129_000);
    assert_eq!(prop(&staat, "bestemming"), json!([]));

    let csv = get(
        &app,
        &format!("/rapporten/balans?boekjaar={}&formaat=csv", books.first),
        a,
        &pen,
    )
    .await;
    csv.assert_ok().assert_download("Balans 2026-2027.csv");
    assert_eq!(
        csv.text(),
        "Rekening,Bedrag,Vorig jaar\n\
         Activa,,\n\
         Materiële vaste activa,,\n\
         0100 Inventaris,600.00,\n\
         0110 Afschrijving inventaris,-60.00,\n\
         Liquide middelen,,\n\
         1100 Bank,750.00,\n\
         Totaal activa,1290.00,\n\
         Passiva,,\n\
         Eigen vermogen,,\n\
         0500 Algemene reserve,1000.00,\n\
         Resultaat boekjaar,290.00,\n\
         Totaal passiva,1290.00,\n"
    );
    for format in ["xlsx", "pdf"] {
        get(
            &app,
            &format!("/rapporten/balans?boekjaar={}&formaat={format}", books.first),
            a,
            &pen,
        )
        .await
        .assert_ok()
        .assert_download(&format!("Balans 2026-2027.{format}"));
    }

    Ok(())
}

// NOTE: RGS 3.9: 1100 Bank (BLimBanRba) reports on its omslagcode BSchSakRba while overdrawn, a
// schuld under the kortlopende schulden (BW 2:363 lid 2: no netting against the activa).
#[laravel::test]
async fn an_overdrawn_bank_account_shows_as_a_schuld(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    a.scope(async || {
        post(
            &pen,
            date(2027, 10, 1),
            "Drukwerk almanak",
            vec![
                line("4300", Side::Debit, 100_000, None, None).await?,
                line("1100", Side::Credit, 100_000, None, None).await?,
            ],
        )
        .await
    })
    .await?;

    let balans = get(&app, &format!("/rapporten/balans?boekjaar={}", books.second), a, &pen).await;
    assert_eq!(
        grouped(&prop(&balans, "activa")),
        [
            group("Materiële vaste activa", &[("0100", 60_000), ("0110", -6_000)]),
            // Nothing in the bank now; last year's figure stays beside it.
            group("Liquide middelen", &[("1100", 0)]),
        ]
    );
    assert_eq!(
        grouped(&prop(&balans, "passiva")),
        [
            group("Eigen vermogen", &[("0500", 100_000), ("0590", -51_000)]),
            group("Kortlopende schulden", &[("1100", 5_000)]),
        ]
    );
    assert_eq!(
        prop(&balans, "totals"),
        json!({ "activa": 54_000, "passiva": 54_000, "previous": { "activa": 129_000, "passiva": 129_000 } })
    );
    // The saldibalans keeps the account's own kind.
    let saldibalans = get(
        &app,
        &format!("/rapporten/saldibalans?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    let bank = prop(&saldibalans, "rows")
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["number"] == "1100")
        .cloned()
        .unwrap_or_default();
    assert_eq!((&bank["kind"], &bank["credit"]), (&json!("bezitting"), &json!(5_000)));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.8: an addition to a bestemmingsreserve is resultaatbestemming under
// the result, never a cost; the balans then shows only the rest of the result.
#[laravel::test]
async fn a_bestemmingsreserve_shows_as_resultaatbestemming_under_the_result(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    a.scope(async || {
        post(
            &pen,
            date(2027, 8, 31),
            "Resultaatbestemming",
            vec![
                line("0590", Side::Debit, 20_000, None, None).await?,
                line("0510", Side::Credit, 20_000, None, None).await?,
            ],
        )
        .await
    })
    .await?;

    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.first),
        a,
        &pen,
    )
    .await;
    assert_eq!(
        prop(&staat, "totals"),
        json!({ "baten": 50_000, "lasten": 21_000, "result": 29_000, "previous": null })
    );
    assert_eq!(pairs(&prop(&staat, "bestemming"), "cents"), owned(&[("0510", 20_000)]));
    let lasten: Vec<String> = prop(&staat, "lasten")
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| pairs(&group["lines"], "cents"))
        .map(|(number, _)| number)
        .collect();
    assert_eq!(lasten, ["4010", "4300"]);

    let balans = get(&app, &format!("/rapporten/balans?boekjaar={}", books.first), a, &pen).await;
    assert_eq!(
        grouped(&prop(&balans, "passiva")),
        [group(
            "Eigen vermogen",
            &[("0500", 100_000), ("0510", 20_000), ("0590", 9_000)]
        )]
    );
    assert_eq!(
        prop(&balans, "totals"),
        json!({ "activa": 129_000, "passiva": 129_000, "previous": null })
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-15): a floor of the buffer on the algemene reserve
// warns and never blocks; only the penningmeester sets it, and the audit log records it.
#[laravel::test]
async fn the_balans_warns_when_the_algemene_reserve_falls_below_its_floor(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let bestuurslid = a
        .scope(async || {
            let user = member("bestuurslid").await?;
            give_role(&pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;
    let now = laravel::now().timestamp();
    let set = |user: &User, cents: Value| {
        app.put("/settings/begroting/waarschuwingen")
            .acting_as(user)
            .with_session(json!({ "signed_in": SignedIn { vereniging: a, at: now, seen: now } }))
            .json(json!({ "percent": 80, "cents": cents }))
    };
    let path = format!("/rapporten/balans?boekjaar={}", books.first);
    assert_eq!(prop(&get(&app, &path, a, &pen).await, "floor"), Value::Null);

    set(&bestuurslid, json!(150_000)).await.assert_forbidden();
    set(&pen, json!(-1))
        .await
        .assert_invalid_messages(&[("cents", "bufferFloor")]);
    set(&pen, json!(150_000)).await.assert_redirect();
    assert_eq!(
        prop(&get(&app, &path, a, &pen).await, "floor"),
        json!({ "cents": 150_000, "reserve": 100_000, "below": true })
    );
    set(&pen, json!(100_000)).await.assert_redirect();
    assert_eq!(prop(&get(&app, &path, a, &bestuurslid).await, "floor")["below"], false);
    set(&pen, Value::Null).await.assert_redirect();
    assert_eq!(prop(&get(&app, &path, a, &pen).await, "floor"), Value::Null);
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::BufferFloorSet))
                .count()
                .await
        })
        .await?;
    assert_eq!(audited, 3);

    Ok(())
}

/// The rows of the btw overview's `sections`, by rubriek.
fn btw_rows(page: &TestResponse) -> BTreeMap<String, Value> {
    prop(page, "sections")
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|section| section["rows"].as_array().cloned().unwrap_or_default())
        .map(|row| (row["rubriek"].as_str().unwrap_or_default().to_owned(), row))
        .collect()
}

/// A line with a btw-code.
async fn btw_line(number: &str, side: Side, cents: i64, code: &str) -> laravel::Result<NewLine> {
    let mut line = line(number, side, cents, None, None).await?;
    line.btw_code = Some(code.to_owned());
    Ok(line)
}

// NOTE: GSP OB aangifte & Suppletie 2025_3: 5a sums the btw of 1a to 4b and the total is 5a minus
// 5b; a tijdvak of a boekjaar from 1 September is a boekjaarkwartaal (Uitvoeringsregeling AWR 1994
// art. 25 lid 2), here September to November.
#[laravel::test]
async fn the_btw_overview_sums_each_rubriek_of_the_tijdvak(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    get(&app, "/rapporten/btw", a, &pen).await.assert_not_found();
    let home = get(&app, "/home", a, &pen).await;
    assert!(!prop(&home, "shell").to_string().contains("/rapporten/btw"));

    let kas = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            let (d, c) = (Side::Debit, Side::Credit);
            post(
                &pen,
                date(2026, 10, 3),
                "Advertentie almanak",
                vec![
                    line("1100", d, 12_100, None, None).await?,
                    btw_line("8000", c, 10_000, "1a").await?,
                    btw_line("1600", c, 2_100, "1a").await?,
                ],
            )
            .await?;
            post(
                &pen,
                date(2026, 10, 4),
                "Drukwerk",
                vec![
                    btw_line("4300", d, 1_000, "5b").await?,
                    btw_line("1610", d, 210, "5b").await?,
                    line("1100", c, 1_210, None, None).await?,
                ],
            )
            .await?;
            // A sale in the next tijdvak stays out of this one.
            post(
                &pen,
                date(2026, 12, 1),
                "Advertentie december",
                vec![
                    line("1100", d, 1_210, None, None).await?,
                    btw_line("8000", c, 1_000, "1a").await?,
                    btw_line("1600", c, 210, "1a").await?,
                ],
            )
            .await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Vereniging::set_btw_id(&pen, Some("NL123456789B01")).await?;
            Ok(kas)
        })
        .await?;

    let page = get(&app, "/rapporten/btw?tijdvak=2026-09-01", a, &kas).await;
    assert_eq!(prop(&page, "btwId"), json!("NL123456789B01"));
    page.assert_inertia().component("Rapporten/Btw");
    assert_eq!(
        prop(&page, "tijdvak"),
        json!({ "from": "2026-09-01", "to": "2026-11-30" })
    );
    let rows = btw_rows(&page);
    assert_eq!(
        (&rows["1a"]["base"], &rows["1a"]["btw"]),
        (&json!(10_000), &json!(2_100))
    );
    assert_eq!((&rows["1e"]["base"], &rows["1e"]["btw"]), (&json!(0), &Value::Null));
    assert_eq!((&rows["5a"]["base"], &rows["5a"]["btw"]), (&Value::Null, &json!(2_100)));
    assert_eq!((&rows["5b"]["base"], &rows["5b"]["btw"]), (&Value::Null, &json!(210)));
    assert_eq!(rows["1b"]["href"], Value::Null);
    assert_eq!(rows["1a"]["href"], "/rapporten/btw?tijdvak=2026-09-01&rubriek=1a");
    assert_eq!(prop(&page, "total"), json!(1_890));
    assert_eq!(prop(&page, "aangifteTotal"), json!(1_800));
    assert_eq!(prop(&page, "drill"), Value::Null);

    let drill = get(&app, "/rapporten/btw?tijdvak=2026-09-01&rubriek=1a", a, &pen).await;
    let lines = prop(&drill, "drill.lines");
    assert_eq!(
        (pairs(&lines, "base"), pairs(&lines, "btw")),
        (
            owned(&[("2026-0007", 10_000), ("2026-0007", 0)]),
            owned(&[("2026-0007", 0), ("2026-0007", 2_100)])
        )
    );
    assert!(
        lines
            .as_array()
            .into_iter()
            .flatten()
            .all(|line| line["description"] == "Advertentie almanak"),
        "{lines}"
    );
    let next = get(&app, "/rapporten/btw?tijdvak=2026-12-01", a, &pen).await;
    assert_eq!(prop(&next, "total"), json!(210));
    let csv = get(&app, "/rapporten/btw?tijdvak=2026-09-01&formaat=csv", a, &pen).await;
    csv.assert_ok()
        .assert_download("Btw-overzicht 1 september 2026 – 30 november 2026.csv");
    assert!(csv.text().contains("\nBtw-id NL123456789B01,,,,\n"), "{}", csv.text());
    assert!(
        csv.text().ends_with("Te betalen of terug te vragen,,18.90,,18.00\n"),
        "{}",
        csv.text()
    );
    let home = get(&app, "/home", a, &pen).await;
    assert!(prop(&home, "shell").to_string().contains("/rapporten/btw"));

    // Another vereniging never sees A's figures, and a member without a role reads nothing.
    let (b, other) = vereniging(&app, "B").await?;
    get(&app, "/rapporten/btw", b, &other).await.assert_not_found();
    let lid = a.scope(async || member("lid").await).await?;
    get(&app, "/rapporten/btw", a, &lid).await.assert_forbidden();

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12: a btw-code comes from the table of codes, never free text.
// NOTE: Belastingdienst, "Invullen rubrieken": "rond je alle bedragen af op hele euro's. Dit mag
// je in het voordeel van de stichting of vereniging doen." 5a sums the rounded rubrieken.
#[laravel::test]
async fn the_btw_overview_shows_the_whole_euros_of_the_aangifte(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    a.scope(async || {
        BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        let (d, c) = (Side::Debit, Side::Credit);
        let entries = [
            (
                "Advertentie",
                vec![
                    line("1100", d, 12_199, None, None).await?,
                    btw_line("8000", c, 10_049, "1a").await?,
                    btw_line("1600", c, 2_150, "1a").await?,
                ],
            ),
            (
                "Kaartverkoop",
                vec![
                    line("1100", d, 1_089, None, None).await?,
                    btw_line("8000", c, 999, "1b").await?,
                    btw_line("1600", c, 90, "1b").await?,
                ],
            ),
            (
                "Creditnota",
                vec![
                    btw_line("8000", d, 1_050, "1c").await?,
                    btw_line("1600", d, 220, "1c").await?,
                    line("1100", c, 1_270, None, None).await?,
                ],
            ),
            (
                "Drukwerk",
                vec![
                    btw_line("4300", d, 1_000, "5b").await?,
                    btw_line("1610", d, 201, "5b").await?,
                    line("1100", c, 1_201, None, None).await?,
                ],
            ),
        ];
        for (description, lines) in entries {
            post(&pen, date(2026, 10, 3), description, lines).await?;
        }
        Ok(())
    })
    .await?;

    let page = get(&app, "/rapporten/btw?tijdvak=2026-09-01", a, &pen).await;
    let rows = btw_rows(&page);
    let figures = |code: &str| {
        let row = &rows[code];
        [&row["base"], &row["aangifteBase"], &row["btw"], &row["aangifteBtw"]].map(Value::clone)
    };
    assert_eq!(
        figures("1a"),
        [json!(10_049), json!(10_000), json!(2_150), json!(2_100)]
    );
    assert_eq!(figures("1b"), [json!(999), json!(900), json!(90), json!(0)]);
    assert_eq!(figures("1c"), [json!(-1_050), json!(-1_100), json!(-220), json!(-300)]);
    assert_eq!(figures("1e"), [json!(0), json!(0), Value::Null, Value::Null]);
    assert_eq!(figures("5a"), [Value::Null, Value::Null, json!(2_020), json!(1_800)]);
    assert_eq!(figures("5b"), [Value::Null, Value::Null, json!(201), json!(300)]);
    assert_eq!(prop(&page, "total"), json!(1_819));
    assert_eq!(prop(&page, "aangifteTotal"), json!(1_500));

    let csv = get(&app, "/rapporten/btw?tijdvak=2026-09-01&formaat=csv", a, &pen).await;
    assert!(csv.text().contains(",100.49,21.50,100.00,21.00\n"), "{}", csv.text());
    assert!(csv.text().contains(",,2.01,,3.00\n"), "{}", csv.text());
    assert!(
        csv.text().ends_with("Te betalen of terug te vragen,,18.19,,15.00\n"),
        "{}",
        csv.text()
    );

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_btw_code_it_does_not_know(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let refused = a
        .scope(async || {
            post(
                &pen,
                date(2026, 10, 5),
                "Onbekende code",
                vec![
                    line("1100", Side::Debit, 100, None, None).await?,
                    btw_line("8000", Side::Credit, 100, "9z").await?,
                ],
            )
            .await
        })
        .await;
    let error = refused.expect_err("a code outside btw_codes");
    assert!(error.to_string().contains("journal_lines_btw_code_foreign"), "{error}");

    Ok(())
}

// NOTE: Data Act (Regulation (EU) 2023/2854) art. 26(b): the register on /juridisch/export names
// the columns of every export, so each report's CSV header must stand in its row, in both languages.
#[laravel::test]
async fn the_export_page_names_the_columns_of_every_report(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let bank = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            account("1100").await
        })
        .await?;
    let mut paths = pages(&books, bank);
    paths.push(String::from("/rapporten/btw?tijdvak=2026-09-01"));
    for (locale, markdown) in [
        ("nl", include_str!("../../docs/legal/exportformaten.md")),
        ("en", include_str!("../../docs/legal/export-formats.md")),
    ] {
        let rows: Vec<&str> = markdown
            .split("\n\n")
            .find(|block| block.starts_with('|'))
            .expect("the page opens with the table of reports")
            .lines()
            .skip(2)
            .collect();
        assert_eq!(rows.len(), paths.len(), "{locale}: one row per report");
        for (path, row) in paths.iter().zip(rows) {
            let now = laravel::now().timestamp();
            let csv = app
                .get(format!("{path}&formaat=csv"))
                .acting_as(&pen)
                .with_session(json!({
                    "signed_in": SignedIn { vereniging: a, at: now, seen: now },
                    "locale": locale,
                }))
                .await
                .text();
            let header = csv.lines().next().unwrap_or_default().replace(',', ", ");
            assert!(row.contains(&header), "{locale} {path}: {header:?} is not in {row:?}");
        }
    }

    Ok(())
}

/// The lines of the groups of a side as (number, this year, the prior year).
fn compared(groups: &Value) -> Vec<(String, i64, Option<i64>)> {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["lines"].as_array().cloned().unwrap_or_default())
        .map(|line| {
            (
                line["number"].as_str().unwrap_or_default().to_owned(),
                line["cents"].as_i64().unwrap_or_default(),
                line["previous"].as_i64(),
            )
        })
        .collect()
}

fn row(number: &str, cents: i64, previous: Option<i64>) -> (String, i64, Option<i64>) {
    (number.to_owned(), cents, previous)
}

// NOTE: BW 2:363 lid 5: "Zoveel mogelijk wordt bij iedere post van de jaarrekening het bedrag van
// het voorafgaande boekjaar vermeld" (#88). The first boekjaar of the books has no beginbalans, so
// its column stays empty.
#[laravel::test]
async fn the_balans_and_the_staat_show_the_prior_boekjaar_per_line(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;

    let first = get(&app, &format!("/rapporten/balans?boekjaar={}", books.first), a, &pen).await;
    assert_eq!(prop(&first, "prior"), Value::Null);
    assert_eq!(prop(&first, "totals")["previous"], Value::Null);
    assert!(compared(&prop(&first, "activa")).iter().all(|line| line.2.is_none()));

    let balans = get(&app, &format!("/rapporten/balans?boekjaar={}", books.second), a, &pen).await;
    assert_eq!(prop(&balans, "prior"), json!({ "label": "2026-2027" }));
    assert_eq!(
        compared(&prop(&balans, "activa")),
        [
            row("0100", 60_000, Some(60_000)),
            row("0110", -6_000, Some(-6_000)),
            row("1100", 95_000, Some(75_000)),
        ]
    );
    // The result of 2026-2027 sat apart last year and on 0590 now.
    assert_eq!(
        compared(&prop(&balans, "passiva")),
        [row("0500", 100_000, Some(100_000)), row("0590", 49_000, Some(29_000))]
    );
    assert_eq!(
        prop(&balans, "totals")["previous"],
        json!({ "activa": 129_000, "passiva": 129_000 })
    );

    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    assert_eq!(compared(&prop(&staat, "baten")), [row("8000", 20_000, Some(50_000))]);
    // An account without lines this year still shows last year's figure.
    assert_eq!(
        compared(&prop(&staat, "lasten")),
        [row("4010", 0, Some(15_000)), row("4300", 0, Some(6_000))]
    );
    assert_eq!(
        prop(&staat, "totals")["previous"],
        json!({ "baten": 50_000, "lasten": 21_000, "result": 29_000 })
    );

    let csv = get(
        &app,
        &format!(
            "/rapporten/staat-van-baten-en-lasten?boekjaar={}&formaat=csv",
            books.second
        ),
        a,
        &pen,
    )
    .await
    .text();
    assert!(csv.starts_with("Rekening,Soort,Bedrag,Vorig jaar\n"), "{csv}");
    assert!(csv.contains("4300 Drukwerk,Lasten,0.00,60.00\n"), "{csv}");
    assert!(csv.ends_with("Resultaat,,200.00,290.00\n"), "{csv}");

    Ok(())
}

// NOTE: #88: the prior-year figure follows the account, so an account that moved to another RGS
// code compares under its code of today; a first boekjaar compares with its beginbalans.
#[laravel::test]
async fn the_prior_year_follows_an_account_to_its_new_rgs_code(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    a.scope(async || {
        let mut drukwerk = Account::query()
            .filter(Account::number.eq("4300"))
            .first_or_fail()
            .await?;
        let change = AccountChange {
            rgs_code: laravel::validation::Sometimes::Present("WAfsAivOek".to_owned()),
            ..AccountChange::default()
        };
        Account::change(&pen, &mut drukwerk, change).await
    })
    .await?;

    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    let lasten = prop(&staat, "lasten");
    assert_eq!(
        (&lasten[0]["heading"], &lasten[1]["heading"]),
        (&json!("Afschrijvingen"), &json!("Bedrijfskosten"))
    );
    assert_eq!(
        compared(&lasten),
        [row("4300", 0, Some(6_000)), row("4010", 0, Some(15_000))]
    );

    Ok(())
}

#[laravel::test]
async fn a_first_boekjaar_compares_its_balans_with_its_beginbalans(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let first = a
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            let lines = vec![
                line("1100", Side::Debit, 80_000, None, None).await?,
                line("0500", Side::Credit, 80_000, None, None).await?,
            ];
            JournalEntry::post(
                &pen,
                SOURCE,
                NewEntry::new(date(2026, 9, 1), "Beginbalans".to_owned(), lines)?.opening(),
            )
            .await?;
            post(
                &pen,
                date(2026, 10, 1),
                "Contributie",
                vec![
                    line("1100", Side::Debit, 10_000, None, None).await?,
                    line("8000", Side::Credit, 10_000, None, None).await?,
                ],
            )
            .await?;
            Ok(first)
        })
        .await?;

    let balans = get(&app, &format!("/rapporten/balans?boekjaar={first}"), a, &pen).await;
    assert_eq!(prop(&balans, "prior"), json!({ "beginbalans": true }));
    assert_eq!(compared(&prop(&balans, "activa")), [row("1100", 90_000, Some(80_000))]);
    assert_eq!(
        compared(&prop(&balans, "passiva")),
        [row("0500", 80_000, Some(80_000)), row("", 10_000, Some(0))]
    );
    // The staat has no source for the year before OpenCash: its column stays empty.
    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={first}"),
        a,
        &pen,
    )
    .await;
    assert_eq!(prop(&staat, "prior"), Value::Null);
    assert_eq!(compared(&prop(&staat, "baten")), [row("8000", 10_000, None)]);

    Ok(())
}

/// Changes the RGS code of the account numbered `number`.
async fn recode(pen: &User, number: &str, rgs_code: &str) -> laravel::Result<()> {
    let mut account = Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?;
    let change = AccountChange {
        rgs_code: laravel::validation::Sometimes::Present(rgs_code.to_owned()),
        ..AccountChange::default()
    };
    Account::change(pen, &mut account, change).await
}

/// The figures a report page shows: every prop of the report pages but the shell.
async fn figures(app: &Application, path: &str, vereniging: VerenigingId, user: &User) -> Vec<Value> {
    const FIGURES: [&str; 23] = [
        "groups",
        "account",
        "begin",
        "end",
        "lines",
        "rows",
        "total",
        "totals",
        "activa",
        "passiva",
        "prior",
        "floor",
        "baten",
        "lasten",
        "bestemming",
        "kostenplaatsen",
        "onvoorzien",
        "budget",
        "kostenplaats",
        "subkostenplaatsen",
        "versions",
        "version",
        "shown",
    ];
    let response = get(app, path, vereniging, user).await;
    FIGURES.iter().map(|key| prop(&response, key)).collect()
}

// NOTE: #495: a closed boekjaar reports with the RGS codes it closed with (boekjaar_accounts); the
// open boekjaar after it still compares its prior year under the codes of today (#88).
#[laravel::test]
async fn a_closed_boekjaar_reports_with_the_rgs_codes_it_closed_with(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let books = books(&pen, a).await?;
    let (bank, drukwerk) = a
        .scope(async || {
            close_ticked(&pen, books.first).await?;
            Ok((account("1100").await?, account("4300").await?))
        })
        .await?;
    let mut paths = pages(&books, bank);
    paths.push(format!("/rapporten/grootboek/{drukwerk}?boekjaar={}", books.first));
    let mut before = Vec::with_capacity(paths.len());
    for path in &paths {
        before.push(figures(&app, path, a, &pen).await);
    }

    a.scope(async || {
        recode(&pen, "4300", "WAfsAivOek").await?;
        recode(&pen, "0100", "BIvaKouVvpInv").await
    })
    .await?;

    for (path, before) in paths.iter().zip(before) {
        assert_eq!(figures(&app, path, a, &pen).await, before, "{path}");
    }
    let staat = get(
        &app,
        &format!("/rapporten/staat-van-baten-en-lasten?boekjaar={}", books.second),
        a,
        &pen,
    )
    .await;
    let lasten = prop(&staat, "lasten");
    assert_eq!(lasten[0]["heading"], json!("Afschrijvingen"));
    assert_eq!(compared(&lasten)[0], row("4300", 0, Some(6_000)));

    Ok(())
}

// NOTE: BW 2:364: every level-2 B code of the RGS versions the database holds has a heading of our
// own, so no account of the balans lands under a bare code.
#[laravel::test]
async fn every_rgs_category_of_the_balans_has_a_heading(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let codes = a
        .scope(async || {
            db::query!("SELECT code FROM rgs_codes WHERE level = 2 AND code LIKE 'B%' ORDER BY code")
                .select_as::<String>()
                .await
        })
        .await?;
    assert!(!codes.is_empty());
    let missing: Vec<&String> = codes
        .iter()
        .filter(|code| report::category(&report::BALANS_CATEGORIES, code).is_none())
        .collect();
    assert!(missing.is_empty(), "no heading for {missing:?}");
    assert_eq!(
        report::BALANS_CATEGORIES.len(),
        codes.len(),
        "a heading for a code RGS does not have"
    );

    Ok(())
}
