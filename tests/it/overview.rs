// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Overzicht: the figures of the boekjaar, the commissies, the last entries and the work
//! waiting, per role and per vereniging.

use app::http::middleware::SignedIn;
use app::models::{
    Account, Boekjaar, CongressusSync, Grant, JournalEntry, Kostenplaats, KostenplaatsId, Length, NewEntry, NewLine,
    User, VerenigingId,
};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::congressus_sync::{congressus, contributie, invoice, members, page, with_key};
use super::verenigingen::{give_role, member, vereniging};

async fn line(number: &str, side: Side, cents: i64, kostenplaats: Option<KostenplaatsId>) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    })
}

/// Posts four entries in 2026-2027 and makes 210 Borrel a commissie:
///
/// | entry | debit | credit | cents |
/// |---|---|---|---|
/// | 1 | 1100 Bank | 0500 Algemene reserve | 100000 |
/// | 2 | 1100 Bank | 8000 Contributie | 50000 |
/// | 3 | 1000 Kas | 8000 Contributie | 5000 |
/// | 4 | 4010 Eten en drinken (210) | 1100 Bank | 12000 |
async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<KostenplaatsId> {
    vereniging
        .scope(async || {
            let mut borrel = Kostenplaats::seed(vereniging, 210, "Borrel").await?;
            borrel.set_commissie(pen, true).await?;
            Kostenplaats::seed(vereniging, 220, "Bibliotheek").await?;
            let (d, c) = (Side::Debit, Side::Credit);
            for (day, description, lines) in [
                (
                    5,
                    "Beginvermogen",
                    vec![
                        line("1100", d, 100_000, None).await?,
                        line("0500", c, 100_000, None).await?,
                    ],
                ),
                (
                    6,
                    "Contributie",
                    vec![
                        line("1100", d, 50_000, None).await?,
                        line("8000", c, 50_000, None).await?,
                    ],
                ),
                (
                    7,
                    "Contributie contant",
                    vec![line("1000", d, 5_000, None).await?, line("8000", c, 5_000, None).await?],
                ),
                (
                    8,
                    "Bitterballen",
                    vec![
                        line("4010", d, 12_000, Some(borrel.id)).await?,
                        line("1100", c, 12_000, None).await?,
                    ],
                ),
            ] {
                JournalEntry::post(
                    pen,
                    "overview-test",
                    NewEntry::new(date(2026, 9, day), description.to_owned(), lines)?,
                )
                .await?;
            }

            Ok(borrel.id)
        })
        .await
}

async fn post(pen: &User, vereniging: VerenigingId, on: Date, lines: Vec<(&str, Side, i64)>) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut posted = Vec::with_capacity(lines.len());
            for (number, side, cents) in lines {
                posted.push(line(number, side, cents, None).await?);
            }
            JournalEntry::post(pen, "overview-test", NewEntry::new(on, "Factuur".to_owned(), posted)?).await?;
            Ok(())
        })
        .await
}

async fn kascommissie(pen: &User, vereniging: VerenigingId) -> laravel::Result<User> {
    vereniging
        .scope(async || {
            let user = member("kascommissie").await?;
            give_role(
                pen,
                user.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok(user)
        })
        .await
}

async fn home(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    home_at(app, vereniging, user, "/home").await
}

async fn home_at(app: &Application, vereniging: VerenigingId, user: &User, uri: &str) -> TestResponse {
    let now = laravel::now().timestamp();
    app.get(uri)
        .acting_as(user)
        .with_session(json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } }))
        .await
}

fn ledger(response: &TestResponse) -> Value {
    response
        .assert_ok()
        .assert_inertia()
        .prop("ledger")
        .cloned()
        .unwrap_or(Value::Null)
}

#[laravel::test]
async fn the_overview_shows_the_hand_computed_figures_of_the_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let borrel = books(&pen, a).await?;
    let year = a.scope(async || Boekjaar::query().first_or_fail().await).await?.id;

    let response = home(&app, a, &pen).await;
    let shown = ledger(&response);
    assert_eq!(
        response.assert_inertia().prop("shell").map(|shell| &shell["boekjaar"]),
        Some(
            &json!({ "list": [{ "id": year, "label": "2026-2027", "closed": false }], "shown": year, "current": year })
        )
    );
    assert_eq!(shown["canBook"], json!(true));
    // Bank 100000 + 50000 - 12000 and kas 5000; contributie 55000 less lasten 12000.
    assert_eq!(
        shown["figures"],
        json!({ "money": 143_000, "result": 43_000, "receivable": 0, "lasten": 12_000, "budget": null })
    );
    assert_eq!(
        shown["commissies"],
        json!([{
            "id": borrel,
            "number": "210",
            "name": "Borrel",
            "href": format!("/rapporten/kostenplaatsen/{borrel}?boekjaar={year}"),
            "baten": 0,
            "lasten": 12_000,
            "saldo": -12_000,
        }]),
        "only the kostenplaats marked as a commissie"
    );
    let entries = shown["entries"].as_array().expect("entries");
    let numbers: Vec<&str> = entries.iter().filter_map(|entry| entry["number"].as_str()).collect();
    assert_eq!(numbers, ["2026-0004", "2026-0003", "2026-0002", "2026-0001"]);
    assert_eq!(entries[0]["description"], json!("Bitterballen"));
    assert_eq!(entries[0]["kostenplaats"], json!("210 Borrel"));
    assert_eq!(entries[0]["cents"], json!(12_000));
    assert_eq!(shown["todo"], json!([]));

    Ok(())
}

#[laravel::test]
async fn te_doen_lists_the_own_concepts_of_whoever_books(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let food = a
        .scope(async || {
            Ok(Account::query()
                .filter(Account::number.eq("4010"))
                .first_or_fail()
                .await?
                .id)
        })
        .await?;
    let now = laravel::now().timestamp();
    app.post("/boekingen/concepten")
        .acting_as(&pen)
        .with_session(json!({ "signed_in": SignedIn { vereniging: a, at: now, seen: now } }))
        .json(json!({ "kind": "uit", "description": "Taart", "lines": [{ "account": food.to_string(), "cents": "3495" }] }))
        .await
        .assert_redirect_to("/boekingen/concepten");

    let shown = ledger(&home(&app, a, &pen).await);
    assert_eq!(
        shown["todo"],
        json!([{ "href": "/boekingen/concepten", "kind": "concepten", "count": 1 }])
    );
    assert_eq!(shown["entries"], json!([]));

    Ok(())
}

#[laravel::test]
async fn the_read_roles_read_without_actions_and_a_member_without_a_role_reads_nothing(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let (readers, lid) = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                give_role(&pen, user.id, grant).await?;
                readers.push(user);
            }
            Ok((readers, member("lid").await?))
        })
        .await?;
    let own = ledger(&home(&app, a, &pen).await);

    for reader in &readers {
        let shown = ledger(&home(&app, a, reader).await);
        assert_eq!(shown["canBook"], json!(false));
        assert_eq!(shown["todo"], json!([]));
        assert_eq!(shown["figures"], own["figures"]);
        assert_eq!(shown["entries"], own["entries"]);
    }
    let nothing = home(&app, a, &lid).await;
    assert_eq!(ledger(&nothing), Value::Null);
    assert_eq!(
        nothing.assert_inertia().prop("shell").map(|shell| &shell["boekjaar"]),
        Some(&Value::Null)
    );

    Ok(())
}

#[laravel::test]
async fn another_vereniging_sees_none_of_the_figures(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;

    let shown = ledger(&home(&app, b, &other).await);
    assert_eq!(
        shown["figures"],
        json!({ "money": 0, "result": 0, "receivable": 0, "lasten": 0, "budget": null })
    );
    assert_eq!(shown["commissies"], json!([]));
    assert_eq!(shown["entries"], json!([]));

    Ok(())
}

#[laravel::test]
async fn te_ontvangen_sums_the_open_debit_saldi_of_the_debiteuren_up_to_today(app: Application) -> laravel::Result<()> {
    app.travel_to(date(2026, 12, 17).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let (d, c) = (Side::Debit, Side::Credit);
    // 1200 Debiteuren: 7000 invoiced.
    post(&pen, a, date(2026, 10, 1), vec![("1200", d, 7_000), ("8200", c, 7_000)]).await?;
    // 1210 Debiteuren leden: 3000 invoiced, 1000 paid, 2000 open.
    post(&pen, a, date(2026, 10, 2), vec![("1210", d, 3_000), ("8000", c, 3_000)]).await?;
    post(&pen, a, date(2026, 10, 3), vec![("1100", d, 1_000), ("1210", c, 1_000)]).await?;
    // After today: not yet to receive.
    post(&pen, a, date(2027, 3, 1), vec![("1200", d, 500), ("8200", c, 500)]).await?;

    let shown = ledger(&home(&app, a, &pen).await);
    assert_eq!(shown["figures"]["receivable"], json!(9_000));

    // A member who paid 4000 more than invoiced is owed money, so 1210 counts for nothing.
    post(&pen, a, date(2026, 10, 4), vec![("1100", d, 4_000), ("1210", c, 4_000)]).await?;
    let shown = ledger(&home(&app, a, &pen).await);
    assert_eq!(shown["figures"]["receivable"], json!(7_000));

    Ok(())
}

#[laravel::test]
async fn the_kascommissie_reads_the_saldibalans_beside_the_boekjaar_before_and_the_contributie(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let second = a
        .scope(async || Ok(Boekjaar::open_next(&pen, Length::TwelveMonths).await?.id))
        .await?;
    let (d, c) = (Side::Debit, Side::Credit);
    post(
        &pen,
        a,
        date(2027, 9, 10),
        vec![("1100", d, 20_000), ("8000", c, 20_000)],
    )
    .await?;
    let auditor = kascommissie(&pen, a).await?;
    app.travel_to(date(2027, 10, 15).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);

    let response = home(&app, a, &auditor).await;
    let page = response.assert_ok().assert_inertia();
    assert_eq!(
        page.prop("ledger"),
        Some(&Value::Null),
        "no figures, no Te doen, no action"
    );
    let view = page.prop("kascommissie").cloned().unwrap_or(Value::Null);
    assert_eq!(
        page.prop("shell").map(|shell| &shell["boekjaar"]["shown"]),
        Some(&json!(second))
    );
    assert_eq!(view["previous"], json!("2026-2027"));
    let bank = view["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["number"] == "1100"))
        .cloned()
        .unwrap_or(Value::Null);
    // 2026-2027 ends at 100000 + 50000 - 12000; 2027-2028 adds 20000.
    assert_eq!(
        (&bank["debit"], &bank["credit"], &bank["previous"]),
        (&json!(158_000), &json!(0), &json!(138_000))
    );
    let food = view["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["number"] == "4010"))
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        (&food["debit"], &food["credit"], &food["previous"]),
        (&json!(0), &json!(0), &json!(12_000)),
        "a result account starts the boekjaar at zero and keeps last year's saldo beside it"
    );
    let contributie = a
        .scope(async || {
            Ok(Account::query()
                .filter(Account::number.eq("8000"))
                .first_or_fail()
                .await?
                .id)
        })
        .await?;
    assert_eq!(
        view["contributie"],
        json!({
            "cents": 20_000,
            "href": format!("/rapporten/grootboek/{contributie}?boekjaar={second}"),
            "expected": null,
        })
    );
    let text = view.to_string();
    for action in ["/boekingen/nieuw", "/boekingen/concepten", "canBook", "todo"] {
        assert!(!text.contains(action), "the kascommissie gets no {action}");
    }

    Ok(())
}

#[laravel::test]
async fn only_the_kascommissie_gets_its_view(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let auditor = kascommissie(&pen, a).await?;

    let own = home(&app, a, &pen).await;
    assert_eq!(
        own.assert_ok().assert_inertia().prop("kascommissie"),
        Some(&Value::Null)
    );
    let view = home(&app, a, &auditor).await;
    let view = view
        .assert_ok()
        .assert_inertia()
        .prop("kascommissie")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(view["previous"], Value::Null, "the first boekjaar has none before it");
    assert!(
        view["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["previous"].is_null()))
    );

    let (b, other) = vereniging(&app, "B").await?;
    let auditor_b = kascommissie(&other, b).await?;
    let view = home(&app, b, &auditor_b).await;
    let view = view
        .assert_ok()
        .assert_inertia()
        .prop("kascommissie")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(view["rows"], json!([]), "nothing of vereniging A");
    assert_eq!(view["contributie"]["cents"], json!(0));

    Ok(())
}

#[laravel::test]
async fn the_overview_follows_the_chosen_boekjaar_of_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let (first, second) = a
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            Ok((first, Boekjaar::open_next(&pen, Length::TwelveMonths).await?.id))
        })
        .await?;
    let (d, c) = (Side::Debit, Side::Credit);
    post(
        &pen,
        a,
        date(2027, 9, 10),
        vec![("1100", d, 20_000), ("8000", c, 20_000)],
    )
    .await?;
    app.travel_to(date(2027, 10, 15).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);

    let today = home(&app, a, &pen).await;
    assert_eq!(
        today
            .assert_inertia()
            .prop("shell")
            .map(|shell| &shell["boekjaar"]["shown"]),
        Some(&json!(second))
    );
    assert_eq!(ledger(&today)["figures"]["result"], json!(20_000));

    let chosen = home_at(&app, a, &pen, &format!("/home?boekjaar={first}")).await;
    assert_eq!(
        chosen
            .assert_inertia()
            .prop("shell")
            .map(|shell| &shell["boekjaar"]["shown"]),
        Some(&json!(first))
    );
    let shown = ledger(&chosen);
    assert_eq!(shown["figures"]["result"], json!(43_000));
    assert_eq!(shown["entries"].as_array().map(Vec::len), Some(4));

    let (b, other) = vereniging(&app, "B").await?;
    home_at(&app, b, &other, &format!("/home?boekjaar={first}"))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_chosen_boekjaar_holds_for_the_session_on_every_page(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let (first, second) = a
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            Ok((first, Boekjaar::open_next(&pen, Length::TwelveMonths).await?.id))
        })
        .await?;
    app.travel_to(date(2027, 10, 15).at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    let now = laravel::now().timestamp();
    let session =
        |boekjaar: Value| json!({ "signed_in": SignedIn { vereniging: a, at: now, seen: now }, "boekjaar": boekjaar });

    // A link that opens a boekjaar keeps it as the session's choice.
    home_at(&app, a, &pen, &format!("/home?boekjaar={first}"))
        .await
        .assert_ok()
        .assert_session_has("boekjaar", first);

    // Every later page shows the choice, beside the current boekjaar the top bar returns to.
    let held = app
        .get("/home")
        .acting_as(&pen)
        .with_session(session(json!(first)))
        .await;
    let shell = held
        .assert_ok()
        .assert_inertia()
        .prop("shell")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        (&shell["boekjaar"]["shown"], &shell["boekjaar"]["current"]),
        (&json!(first), &json!(second))
    );
    assert_eq!(ledger(&held)["figures"]["result"], json!(43_000));

    // NOTE: #910: a new booking proposes a date in the chosen boekjaar, its last day here.
    for (choice, proposed) in [(json!(first), "2027-08-31"), (Value::Null, "2027-10-15")] {
        app.get("/boekingen/nieuw")
            .acting_as(&pen)
            .with_session(session(choice))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("date", proposed);
    }

    // A choice that names no boekjaar of the vereniging shows the current one.
    let (b, pen_b) = vereniging(&app, "B").await?;
    let foreign = b.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
    let fallback = app
        .get("/home")
        .acting_as(&pen)
        .with_session(session(json!(foreign)))
        .await;
    assert_eq!(
        fallback
            .assert_ok()
            .assert_inertia()
            .prop("shell")
            .map(|shell| &shell["boekjaar"]["shown"]),
        Some(&json!(second))
    );
    drop(pen_b);

    Ok(())
}

// NOTE: owner decision on #1026 (2026-12-19): Verwacht is what Congressus invoiced over the
// boekjaar, per member status; an invoice over the boekjaar's edge counts with its share of days.
#[laravel::test]
async fn the_kascommissie_sees_the_contributie_congressus_invoiced_per_member_status(
    app: Application,
) -> laravel::Result<()> {
    let _http = congressus(page(
        vec![
            contributie(201, 7, 120.0, "2026-09-01", Some("2027-08-31")),
            // Naar rato from 1 October, as Congressus invoiced it.
            contributie(202, 8, 110.0, "2026-10-01", Some("2027-08-31")),
            // 243 of 365 days of 10 euro is 665.75 cents.
            contributie(203, 9, 10.0, "2027-01-01", Some("2027-12-31")),
            contributie(204, 7, 120.0, "2027-09-01", Some("2028-08-31")),
            invoice(205, json!({})),
        ],
        None,
    ))
    .with("api.congressus.nl/v30/members*", members());
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    with_key(&app, a, &pen).await;
    CongressusSync::run(a).await?;
    let auditor = kascommissie(&pen, a).await?;

    let view = home(&app, a, &auditor).await;
    let view = view
        .assert_ok()
        .assert_inertia()
        .prop("kascommissie")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        view["contributie"]["cents"],
        json!(55_000),
        "the booked contributie stays"
    );
    assert_eq!(
        view["contributie"]["expected"],
        json!({
            "cents": 23_666,
            "statuses": [
                { "name": "Erelid", "members": 1, "cents": 666 },
                { "name": "Lid", "members": 2, "cents": 23_000 },
            ],
        })
    );

    Ok(())
}

#[laravel::test]
async fn without_congressus_the_card_shows_only_the_booked_contributie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    books(&pen, a).await?;
    let auditor = kascommissie(&pen, a).await?;

    let view = home(&app, a, &auditor).await;
    let view = view
        .assert_ok()
        .assert_inertia()
        .prop("kascommissie")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(view["contributie"]["cents"], json!(55_000));
    assert_eq!(view["contributie"]["expected"], Value::Null);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_counts_the_invoices_of_the_first(app: Application) -> laravel::Result<()> {
    let _http = congressus(page(
        vec![contributie(201, 7, 120.0, "2026-09-01", Some("2027-08-31"))],
        None,
    ))
    .with("api.congressus.nl/v30/members*", members());
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;
    CongressusSync::run(a).await?;

    let (b, other) = vereniging(&app, "B").await?;
    with_key(&app, b, &other).await;
    let auditor = kascommissie(&other, b).await?;
    let view = home(&app, b, &auditor).await;
    let view = view
        .assert_ok()
        .assert_inertia()
        .prop("kascommissie")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        view["contributie"]["expected"],
        json!({ "cents": 0, "statuses": [] }),
        "B has a key and no invoices of its own"
    );

    Ok(())
}
