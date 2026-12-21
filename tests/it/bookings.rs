// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BtwPlicht, BtwStatus, Grant, JournalEntry, JournalLine,
    Kostenplaats, KostenplaatsId, Length, NewEntry, NewLine, Role, Subkostenplaats, User, Vereniging, VerenigingId,
};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::database::check_now;
use super::verenigingen::{give_role, member, vereniging};

/// The session of a user signed in to `vereniging` just now.
fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

/// The id of an account by its number, as the form sends it: text.
async fn account(number: &str) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id
        .to_string())
}

async fn id_of(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// The lines of the only entry, as (account, signed cents, kostenplaats, subkostenplaats).
async fn posted() -> laravel::Result<Vec<(AccountId, i64, Option<KostenplaatsId>, Option<i64>)>> {
    check_now().await?;
    let entry = JournalEntry::query().first_or_fail().await?;
    assert_eq!(entry.decrypt_description().await?, "Borrel");
    Ok(JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry.id))
        .order_by(JournalLine::id)
        .get()
        .await?
        .into_iter()
        .map(|line| {
            (
                line.account_id,
                line.amount.get(),
                line.kostenplaats_id,
                line.subkostenplaats_id.map(i64::from),
            )
        })
        .collect())
}

fn booking(kind: &str, extra: Value) -> Value {
    let mut body = json!({ "kind": kind, "date": "2026-10-05", "description": "Borrel" });
    if let (Value::Object(body), Value::Object(extra)) = (&mut body, extra) {
        body.extend(extra);
    }
    body
}

async fn with_role(pen: &User, name: &str, grant: Grant) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;

    Ok(holder)
}

// NOTE: owner decision 2026-12-16 on #124 (docs/ARCHITECTURE.md 4.12): Geld uit books each
// category on its cost account and adds the kas or bank line that balances them.
#[laravel::test]
async fn geld_uit_adds_the_bank_line_that_balances_the_categories(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food, decor, algemeen, borrel) = a
        .scope(async || {
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?
                .id;
            Ok((
                account("1100").await?,
                account("4010").await?,
                account("4040").await?,
                algemeen,
                borrel,
            ))
        })
        .await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "uit",
            json!({ "from": bank, "lines": [
                { "account": food, "kostenplaats": borrel.to_string(), "cents": "2245" },
                { "account": decor, "cents": "1250" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        assert_eq!(
            posted().await?,
            [
                (id_of("4010").await?, 2245, Some(borrel), None),
                (id_of("4040").await?, 1250, Some(algemeen), None),
                (id_of("1100").await?, -3495, None, None),
            ]
        );
        let actions: Vec<_> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|record| (record.action, record.source))
            .collect();
        assert!(actions.contains(&(AuditAction::JournalEntryPosted, Some("POST /boekingen".to_owned()))));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn geld_in_overboeking_and_memoriaal_post_balanced_entries(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, kas, savings, contributie, prepaid, drukwerk) = a
        .scope(async || {
            Ok((
                account("1100").await?,
                account("1000").await?,
                account("1110").await?,
                account("8000").await?,
                account("1240").await?,
                account("4300").await?,
            ))
        })
        .await?;
    let post = async |body: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
            .assert_redirect_to("/boekingen");
    };

    post(booking(
        "in",
        json!({ "from": kas, "lines": [{ "account": contributie, "cents": "5000" }] }),
    ))
    .await;
    post(booking(
        "overboeking",
        json!({ "from": bank, "to": savings, "cents": "10000" }),
    ))
    .await;
    post(booking(
        "memoriaal",
        json!({ "lines": [
            { "account": prepaid, "debit": "60000", "credit": null },
            { "account": drukwerk, "debit": null, "credit": "60000" },
        ] }),
    ))
    .await;

    a.scope(async || {
        check_now().await?;
        let entries = JournalEntry::query().order_by(JournalEntry::number).get().await?;
        assert_eq!(entries.iter().map(|entry| entry.number).collect::<Vec<_>>(), [1, 2, 3]);
        let mut amounts = Vec::new();
        for entry in &entries {
            let lines = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry.id))
                .order_by(JournalLine::id)
                .get()
                .await?;
            amounts.push(lines.iter().map(|line| line.amount.get()).collect::<Vec<_>>());
        }
        assert_eq!(amounts, [vec![-5000, 5000], vec![10000, -10000], vec![60000, -60000]]);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn an_unbalanced_memoriaal_is_refused_and_nothing_is_stored(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (prepaid, drukwerk) = a
        .scope(async || Ok((account("1240").await?, account("4300").await?)))
        .await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "memoriaal",
            json!({ "lines": [
                { "account": prepaid, "debit": "25400" },
                { "account": drukwerk, "credit": "24500" },
            ] }),
        ))
        .await
        .assert_invalid(&["lines"]);
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "memoriaal",
            json!({ "lines": [
                { "account": prepaid, "debit": "100", "credit": "100" },
                { "account": drukwerk, "credit": "100" },
            ] }),
        ))
        .await
        .assert_invalid(&["lines.0.debit"]);

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_form_refuses_what_the_pickers_do_not_offer(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    let foreign = b.scope(async || account("4010").await).await?;
    let (bank, kas, food, contributie, prepaid, disabled, inactive, borrel, gala) = a
        .scope(async || {
            let mut old = Kostenplaats::seed(a, 220, "Oud").await?;
            update!(old { active: false }).await?;
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
            let bar = Kostenplaats::seed(a, 230, "Bar").await?.id;
            let gala = Subkostenplaats::add(&pen, bar, "Gala").await?.id;
            Ok((
                account("1100").await?,
                account("1000").await?,
                account("4010").await?,
                account("8000").await?,
                account("1240").await?,
                account("4420").await?,
                old.id.to_string(),
                borrel.to_string(),
                gala.to_string(),
            ))
        })
        .await?;
    let refused = async |body: Value, field: &str| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
            .assert_invalid(&[field]);
    };
    let uit = |line: Value| booking("uit", json!({ "from": bank, "lines": [line] }));

    // Only the enabled lasten accounts are categories of Geld uit, only baten of Geld in.
    refused(uit(json!({ "account": disabled, "cents": "100" })), "lines.0.account").await;
    refused(
        uit(json!({ "account": contributie, "cents": "100" })),
        "lines.0.account",
    )
    .await;
    refused(uit(json!({ "account": foreign, "cents": "100" })), "lines.0.account").await;
    refused(
        booking(
            "in",
            json!({ "from": kas, "lines": [{ "account": food, "cents": "100" }] }),
        ),
        "lines.0.account",
    )
    .await;
    refused(uit(json!({ "account": food })), "lines.0.cents").await;
    refused(uit(json!({ "account": food, "cents": "0" })), "lines.0.cents").await;
    // Only an enabled kas or bank account pays or receives.
    refused(
        booking(
            "uit",
            json!({ "from": prepaid, "lines": [{ "account": food, "cents": "100" }] }),
        ),
        "from",
    )
    .await;
    refused(
        booking("overboeking", json!({ "from": bank, "to": bank, "cents": "100" })),
        "to",
    )
    .await;
    // Only an active kostenplaats, on a result line; a subkostenplaats only under its own one
    // and only while the layer is on.
    refused(
        uit(json!({ "account": food, "kostenplaats": inactive, "cents": "100" })),
        "lines.0.kostenplaats",
    )
    .await;
    refused(
        booking(
            "memoriaal",
            json!({ "lines": [
                { "account": prepaid, "kostenplaats": borrel, "debit": "100" },
                { "account": food, "credit": "100" },
            ] }),
        ),
        "lines.0.kostenplaats",
    )
    .await;
    refused(
        uit(json!({ "account": food, "kostenplaats": borrel, "subkostenplaats": gala, "cents": "100" })),
        "lines.0.subkostenplaats",
    )
    .await;
    a.scope(async || Vereniging::set_subkostenplaatsen(&pen, true).await)
        .await?;
    refused(
        uit(json!({ "account": food, "kostenplaats": borrel, "subkostenplaats": gala, "cents": "100" })),
        "lines.0.subkostenplaats",
    )
    .await;
    // A date outside an open boekjaar.
    let mut closed = uit(json!({ "account": food, "cents": "100" }));
    closed["date"] = json!("2026-08-31");
    refused(closed, "date").await;

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_subkostenplaats_of_the_line_s_kostenplaats_is_booked(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food, bar, gala) = a
        .scope(async || {
            Vereniging::set_subkostenplaatsen(&pen, true).await?;
            let bar = Kostenplaats::seed(a, 230, "Bar").await?.id;
            let gala = Subkostenplaats::add(&pen, bar, "Gala").await?.id;
            Ok((account("1100").await?, account("4010").await?, bar, gala))
        })
        .await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "uit",
            json!({ "from": bank, "lines": [
                { "account": food, "kostenplaats": bar.to_string(), "subkostenplaats": gala.to_string(), "cents": "995" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        let lines = posted().await?;
        assert_eq!(lines[0], (id_of("4010").await?, 995, Some(bar), Some(gala.into())));
        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-16 on #124: the aspirant-penningmeester and the kascommissie never
// book, a bestuurslid only when the bestuur grants it.
#[laravel::test]
async fn only_a_role_that_may_book_sees_and_posts_the_form(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (kas, aspirant, bestuur, booker, nobody, body) = a
        .scope(async || {
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = with_role(&pen, "aspirant", Grant::AspirantPenningmeester).await?;
            let bestuur = with_role(&pen, "bestuur", Grant::Bestuur).await?;
            let booker = with_role(&pen, "booker", Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            let body = booking(
                "uit",
                json!({ "from": account("1100").await?, "lines": [{ "account": account("4010").await?, "cents": "100" }] }),
            );
            Ok((kas, aspirant, bestuur, booker, member("nobody").await?, body))
        })
        .await?;

    for user in [&kas, &aspirant, &bestuur, &nobody] {
        app.get("/boekingen/nieuw")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
        app.post("/boekingen")
            .acting_as(user)
            .with_session(session(a))
            .json(body.clone())
            .await
            .assert_forbidden();
    }
    for user in [&pen, &booker] {
        app.get("/boekingen/nieuw")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .component("Boekingen/Create");
        app.post("/boekingen")
            .acting_as(user)
            .with_session(session(a))
            .json(body.clone())
            .await
            .assert_redirect_to("/boekingen");
    }
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 2);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_form_offers_only_enabled_accounts_and_active_kostenplaatsen(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        let mut old = Kostenplaats::seed(a, 220, "Oud").await?;
        update!(old { active: false }).await?;
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
        let mut gone = Subkostenplaats::add(&pen, borrel.id, "Weg").await?;
        Subkostenplaats::add(&pen, borrel.id, "Borrel november").await?;
        gone.set_active(&pen, false).await
    })
    .await?;

    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Boekingen/Create")
        .equals("subkostenplaatsen", Value::Null)
        .has_count("kostenplaatsen", 2)
        .equals("kostenplaatsen.0.number", "100")
        .equals("kostenplaatsen.1.name", "Borrel")
        .equals("moneyAccounts.0.number", "1000")
        .equals("moneyAccounts.1.number", "1100")
        .satisfies("accounts", |accounts: Vec<Value>| {
            let numbers: Vec<&str> = accounts
                .iter()
                .filter_map(|account| account["number"].as_str())
                .collect();
            let kind = |number: &str| {
                accounts
                    .iter()
                    .find(|account| account["number"] == number)
                    .map(|account| account["kind"].clone())
            };
            numbers.is_sorted()
                && !numbers.contains(&"4420")
                && !numbers.contains(&"1600")
                && kind("1100") == Some(json!("bezitting"))
                && kind("0500") == Some(json!("eigenVermogen"))
                && kind("1400") == Some(json!("schuld"))
                && kind("8000") == Some(json!("baten"))
                && kind("4010") == Some(json!("lasten"))
        });

    a.scope(async || Vereniging::set_subkostenplaatsen(&pen, true).await)
        .await?;
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .satisfies("subkostenplaatsen", |subs: serde_json::Map<String, Value>| {
            let listed: Vec<&Value> = subs
                .values()
                .flat_map(|list| list.as_array().into_iter().flatten())
                .collect();
            listed.len() == 1 && listed[0]["number"] == "210.02" && listed[0]["name"] == "Borrel november"
        });

    Ok(())
}

#[laravel::test]
async fn the_list_shows_the_entries_of_the_own_vereniging_to_every_ledger_role(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (kas, nobody, body) = a
        .scope(async || {
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            let body = booking(
                "uit",
                json!({ "from": account("1100").await?, "lines": [{ "account": account("4010").await?, "cents": "3495" }] }),
            );
            Ok((kas, member("nobody").await?, body))
        })
        .await?;
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(body)
        .await
        .assert_redirect_to("/boekingen");

    for user in [&pen, &kas] {
        app.get("/boekingen")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_ok()
            .assert_inertia()
            .component("Boekingen/Index")
            .has_count("rows", 1)
            .equals("rows.0.number", "2026-0001")
            .equals("rows.0.description", "Borrel")
            .equals("rows.0.kostenplaats", "100 Algemeen")
            .equals("rows.0.cents", 3495)
            .equals("canBook", user.id == pen.id);
    }
    app.get("/boekingen")
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.get("/boekingen")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("rows", 0);

    Ok(())
}

/// Posts an entry of `cents` from the bank on 4010 with `description`.
async fn spent(pen: &User, on: laravel::time::civil::Date, description: &str) -> laravel::Result<()> {
    let line = async |number: &str, side: Side| -> laravel::Result<NewLine> {
        Ok(NewLine {
            account: id_of(number).await?,
            booking: Signed::new(side, Amount::new(500).expect("a positive amount")),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        })
    };
    let lines = vec![line("4010", Side::Debit).await?, line("1100", Side::Credit).await?];
    JournalEntry::post(pen, "bookings-test", NewEntry::new(on, description.to_owned(), lines)?)
        .await
        .map(drop)
}

/// The descriptions of a list response.
fn descriptions(response: &laravel::testing::TestResponse) -> Vec<String> {
    response
        .assert_ok()
        .assert_inertia()
        .prop("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["description"].as_str().map(str::to_owned))
        .collect()
}

// NOTE: owner decision 2026-12-16 on #124: search decrypts and filters the descriptions of the
// selected boekjaar on the server, so it runs within one boekjaar.
#[laravel::test]
async fn search_finds_descriptions_and_numbers_within_the_selected_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, kas, nobody) = a
        .scope(async || {
            let first = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
            spent(&pen, date(2026, 10, 1), "Borrel november").await?;
            spent(&pen, date(2026, 10, 2), "Bitterballen BORREL").await?;
            spent(&pen, date(2026, 10, 3), "Drukwerk almanak").await?;
            spent(&pen, date(2027, 9, 10), "Borrel september").await?;
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok((first, kas, member("nobody").await?))
        })
        .await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let search = |user: &User, vereniging: VerenigingId, query: String| {
        app.get(format!("/boekingen?{query}"))
            .acting_as(user)
            .with_session(session(vereniging))
    };

    for user in [&pen, &kas] {
        let found = search(user, a, format!("boekjaar={first}&zoek=borrel")).await;
        assert_eq!(descriptions(&found), ["Bitterballen BORREL", "Borrel november"]);
        found
            .assert_inertia()
            .equals("table.query.zoek", "borrel")
            .equals("table.page.total", 2);
    }
    assert_eq!(
        descriptions(&search(&pen, a, format!("boekjaar={first}&zoek=2026-0003")).await),
        ["Drukwerk almanak"]
    );
    let none = search(&pen, a, format!("boekjaar={first}&zoek=lustrum")).await;
    assert!(descriptions(&none).is_empty());
    assert_eq!(
        descriptions(&search(&pen, a, format!("boekjaar={first}&zoek=%20%20")).await).len(),
        3,
        "a blank search lists every entry"
    );

    search(&nobody, a, format!("boekjaar={first}&zoek=borrel"))
        .await
        .assert_forbidden();
    assert!(descriptions(&search(&pen_b, b, "zoek=borrel".to_owned()).await).is_empty());
    search(&pen_b, b, format!("boekjaar={first}&zoek=borrel"))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn search_results_come_a_page_at_a_time(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        for day in 1..=26 {
            spent(&pen, date(2026, 10, day), "Borrel").await?;
        }
        spent(&pen, date(2026, 10, 27), "Drukwerk").await
    })
    .await?;
    let page = |number: u32| {
        app.get(format!("/boekingen?zoek=borrel&per_page=25&page={number}"))
            .acting_as(&pen)
            .with_session(session(a))
    };

    let first = page(1).await;
    assert_eq!(descriptions(&first).len(), 25);
    first
        .assert_inertia()
        .equals("table.page.total", 26)
        .equals("table.page.last", 2);
    let second = page(2).await;
    assert_eq!(descriptions(&second).len(), 1);
    second
        .assert_inertia()
        .equals("table.page.current", 2)
        .equals("rows.0.number", "2026-0001");

    Ok(())
}

/// Posts `cents` between `debit` and `credit` with `description`, its result line on kostenplaats
/// `on` when given.
async fn moved(
    pen: &User,
    description: &str,
    (debit, credit): (&str, &str),
    cents: i64,
    on: Option<KostenplaatsId>,
) -> laravel::Result<JournalEntry> {
    let amount = Amount::new(cents).expect("a positive amount");
    let line = async |number: &str, side: Side| -> laravel::Result<NewLine> {
        Ok(NewLine {
            account: id_of(number).await?,
            booking: Signed::new(side, amount),
            kostenplaats: on.filter(|_| number.starts_with(['4', '8'])),
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        })
    };
    let lines = vec![line(debit, Side::Debit).await?, line(credit, Side::Credit).await?];
    JournalEntry::post(
        pen,
        "bookings-test",
        NewEntry::new(date(2026, 10, 1), description.to_owned(), lines)?,
    )
    .await
}

// NOTE: RGS 3.9: 1000 is the kas (BLimKasKas) and 1100 the bank (BLimBanRba) of the default chart.
#[laravel::test]
async fn the_boekingen_filter_on_kostenplaats_kind_and_correction_and_count_each_facet(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bar, algemeen) = a
        .scope(async || {
            let bar = Kostenplaats::add(&pen, 220, "Bar").await?.id;
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::number.eq(100))
                .first_or_fail()
                .await?
                .id;
            let bier = moved(&pen, "Bier", ("4010", "1000"), 2_000, Some(bar)).await?;
            moved(&pen, "Opbrengst bar", ("1000", "8000"), 5_000, Some(bar)).await?;
            moved(&pen, "Kas naar bank", ("1100", "1000"), 10_000, None).await?;
            moved(&pen, "Vooruitbetaald", ("1200", "4010"), 1_500, Some(algemeen)).await?;
            JournalEntry::reverse(
                &pen,
                "bookings-test",
                bier.id,
                date(2026, 10, 2),
                "Bier terug".to_owned(),
            )
            .await?;
            Ok((bar, algemeen))
        })
        .await?;
    let list = |query: String| {
        app.get(format!("/boekingen?{query}"))
            .acting_as(&pen)
            .with_session(session(a))
    };

    let all = list(String::new()).await;
    assert_eq!(
        descriptions(&all),
        ["Bier terug", "Vooruitbetaald", "Kas naar bank", "Opbrengst bar", "Bier"]
    );
    all.assert_inertia()
        .equals("table.facets.soort.counts.uit", 1)
        .equals("table.facets.soort.counts.in", 2)
        .equals("table.facets.soort.counts.overboeking", 1)
        .equals("table.facets.soort.counts.memoriaal", 1)
        .equals("table.facets.correctie.counts.ja", 1)
        .equals("table.facets.correctie.counts.nee", 4)
        .equals(&format!("table.facets.kostenplaats.counts.{bar}"), 3)
        .equals(&format!("table.facets.kostenplaats.counts.{algemeen}"), 1)
        .equals("table.facets.kostenplaats.counts.0", 1);
    assert_eq!(
        descriptions(&list("kostenplaats[]=0".to_owned()).await),
        ["Kas naar bank"]
    );
    assert_eq!(
        descriptions(&list("soort[]=in&soort[]=overboeking".to_owned()).await),
        ["Bier terug", "Kas naar bank", "Opbrengst bar"]
    );
    let bar_only = list(format!("kostenplaats[]={bar}&correctie[]=nee")).await;
    assert_eq!(descriptions(&bar_only), ["Opbrengst bar", "Bier"]);
    bar_only
        .assert_inertia()
        .equals("table.facets.correctie.counts.ja", 1)
        .equals("table.facets.soort.counts.uit", 1)
        .equals("table.facets.soort.counts.in", 1)
        .equals(&format!("table.facets.kostenplaats.counts.{algemeen}"), 1);
    assert_eq!(
        descriptions(&list("correctie[]=ja&zoek=bier".to_owned()).await),
        ["Bier terug"]
    );

    Ok(())
}

#[laravel::test]
async fn the_boekingen_sort_on_each_column_both_ways(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        let bar = Kostenplaats::add(&pen, 220, "Bar").await?.id;
        moved(&pen, "Cola", ("4010", "1000"), 300, Some(bar)).await?;
        moved(&pen, "appels", ("4010", "1000"), 900, None).await?;
        moved(&pen, "Bier", ("4010", "1000"), 600, None).await.map(drop)
    })
    .await?;
    let sorted = async |query: &str| {
        descriptions(
            &app.get(format!("/boekingen?{query}"))
                .acting_as(&pen)
                .with_session(session(a))
                .await,
        )
    };

    assert_eq!(sorted("").await, ["Bier", "appels", "Cola"]);
    assert_eq!(sorted("dir=asc").await, ["Cola", "appels", "Bier"]);
    assert_eq!(sorted("sort=omschrijving&dir=asc").await, ["appels", "Bier", "Cola"]);
    assert_eq!(sorted("sort=omschrijving").await, ["Cola", "Bier", "appels"]);
    assert_eq!(sorted("sort=bedrag").await, ["appels", "Bier", "Cola"]);
    assert_eq!(sorted("sort=bedrag&dir=asc").await, ["Cola", "Bier", "appels"]);
    assert_eq!(sorted("sort=kostenplaats").await[0], "Cola");
    assert_eq!(sorted("sort=onzin&dir=opzij").await, ["Bier", "appels", "Cola"]);

    Ok(())
}

/// The lines of the entry with `number`, as (account number, signed cents, btw code).
async fn lines_of(number: i64) -> laravel::Result<Vec<(String, i64, Option<String>)>> {
    check_now().await?;
    let entry = JournalEntry::query()
        .filter(JournalEntry::number.eq(number))
        .first_or_fail()
        .await?;
    let mut lines = Vec::new();
    for line in JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry.id))
        .order_by(JournalLine::id)
        .get()
        .await?
    {
        let account = Account::query()
            .filter(Account::id.eq(line.account_id))
            .first_or_fail()
            .await?;
        lines.push((account.number, line.amount.get(), line.btw_code));
    }

    Ok(lines)
}

fn of(number: &str, cents: i64, code: Option<&str>) -> (String, i64, Option<String>) {
    (number.to_owned(), cents, code.map(str::to_owned))
}

// NOTE: Wet OB 1968 art. 9 and 15, Uitvoeringsbesluit OB 1968 art. 5a: a line's amount includes the
// btw of its tariff; OpenCash books the btw, rounded to cents, on Te vorderen btw (rubriek 5b) for
// Geld uit and on Te betalen btw (1a, 1b) for Geld in.
#[laravel::test]
async fn a_btw_plichtige_vereniging_books_the_btw_of_each_line(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, kas, food, decor, contributie) = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Ok((
                account("1100").await?,
                account("1000").await?,
                account("4010").await?,
                account("4040").await?,
                account("8000").await?,
            ))
        })
        .await?;
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("btw", true);

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "uit",
            json!({ "from": bank, "lines": [
                { "account": food, "cents": "12100", "btw": "hoog" },
                { "account": decor, "cents": "1000", "btw": "laag" },
                { "account": decor, "cents": "500" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "in",
            json!({ "from": kas, "lines": [
                { "account": contributie, "cents": "10900", "btw": "laag" },
                { "account": contributie, "cents": "1000", "btw": "hoog" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        assert_eq!(
            lines_of(1).await?,
            [
                of("4010", 10_000, Some("5b")),
                of("1610", 2_100, Some("5b")),
                of("4040", 917, Some("5b")),
                of("1610", 83, Some("5b")),
                of("4040", 500, None),
                of("1100", -13_600, None),
            ]
        );
        assert_eq!(
            lines_of(2).await?,
            [
                of("8000", -10_000, Some("1b")),
                of("1600", -900, Some("1b")),
                of("8000", -826, Some("1a")),
                of("1600", -174, Some("1a")),
                of("1000", 11_900, None),
            ]
        );
        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_a_btw_plichtige_vereniging_books_btw_and_only_from_its_ingangsdatum(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || Ok((account("1100").await?, account("4010").await?)))
        .await?;
    let with_btw = |date: &str| {
        let mut body = booking(
            "uit",
            json!({ "from": bank, "lines": [{ "account": food, "cents": "12100", "btw": "hoog" }] }),
        );
        body["date"] = json!(date);
        body
    };
    let refused = async |body: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
            .assert_invalid(&["lines.0.btw"]);
    };

    refused(with_btw("2026-10-05")).await;
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("btw", false);
    a.scope(async || BtwStatus::set(&pen, date(2026, 10, 1), BtwPlicht::Kor).await)
        .await?;
    refused(with_btw("2026-10-05")).await;
    a.scope(async || BtwStatus::set(&pen, date(2026, 10, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    refused(with_btw("2026-09-30")).await;
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(with_btw("2026-10-01"))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1);
        Ok(())
    })
    .await
}

/// A Geld uit booking of one line of € 121 at 21 %, with `extra` fields on the line and the form.
fn invoice(bank: &str, food: &str, line: Value, form: Value) -> Value {
    let mut line_body = json!({ "account": food, "cents": "12100", "btw": "hoog" });
    if let (Value::Object(body), Value::Object(extra)) = (&mut line_body, line) {
        body.extend(extra);
    }
    let mut body = booking("uit", json!({ "from": bank, "lines": [line_body] }));
    if let (Value::Object(body), Value::Object(extra)) = (&mut body, form) {
        body.extend(extra);
    }
    body
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is the tax the invoice charges, so a
// typed btw amount is booked as typed; the tariff's amount (art. 9, Uitvoeringsbesluit art. 5a) is
// only the proposal.
#[laravel::test]
async fn a_typed_btw_amount_is_booked_as_typed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, kas, food, contributie) = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Ok((
                account("1100").await?,
                account("1000").await?,
                account("4010").await?,
                account("8000").await?,
            ))
        })
        .await?;
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("tarieven.hoog", 21)
        .equals("tarieven.laag", 9);

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "uit",
            json!({ "from": bank, "lines": [
                { "account": food, "cents": "12100", "btw": "hoog", "btw_cents": "2101" },
                { "account": food, "cents": "12100", "btw": "hoog", "btw_cents": "2099" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking(
            "in",
            json!({ "from": kas, "lines": [
                { "account": contributie, "cents": "10900", "btw": "laag", "btw_cents": "899" },
                { "account": contributie, "cents": "10900", "btw": "laag", "btw_cents": "901" },
            ] }),
        ))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        assert_eq!(
            lines_of(1).await?,
            [
                of("4010", 9_999, Some("5b")),
                of("1610", 2_101, Some("5b")),
                of("4010", 10_001, Some("5b")),
                of("1610", 2_099, Some("5b")),
                of("1100", -24_200, None),
            ]
        );
        assert_eq!(
            lines_of(2).await?,
            [
                of("8000", -10_001, Some("1b")),
                of("1600", -899, Some("1b")),
                of("8000", -9_999, Some("1b")),
                of("1600", -901, Some("1b")),
                of("1000", 21_800, None),
            ]
        );
        for entry in JournalEntry::query().get().await? {
            assert_eq!(entry.decrypt_reason().await?, None);
        }
        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-15 (people decide, OpenCash reminds): a btw amount more than a cent
// away from the tariff is a warning the penningmeester overrides with a reason, never a refusal.
#[laravel::test]
async fn a_btw_amount_more_than_a_cent_off_needs_a_reason_that_stays_with_the_entry(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Ok((account("1100").await?, account("4010").await?))
        })
        .await?;
    let post = async |body: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
    };

    post(invoice(&bank, &food, json!({ "btw_cents": "2102" }), json!({})))
        .await
        .assert_invalid(&["reason"]);
    post(invoice(
        &bank,
        &food,
        json!({ "btw_cents": "2098" }),
        json!({ "reason": "  " }),
    ))
    .await
    .assert_invalid(&["reason"]);
    for refused in ["12100", "12101", "-1"] {
        post(invoice(
            &bank,
            &food,
            json!({ "btw_cents": refused }),
            json!({ "reason": "Factuur" }),
        ))
        .await
        .assert_invalid(&["lines.0.btw_cents"]);
    }
    let mut untaxed = invoice(&bank, &food, json!({ "btw_cents": "100" }), json!({}));
    untaxed["lines"][0]["btw"] = Value::Null;
    post(untaxed).await.assert_invalid(&["lines.0.btw"]);
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await?;

    post(invoice(
        &bank,
        &food,
        json!({ "btw_cents": "2000" }),
        json!({ "reason": "Factuur rondt per regel af" }),
    ))
    .await
    .assert_redirect_to("/boekingen");
    post(invoice(
        &bank,
        &food,
        json!({ "btw_cents": "0" }),
        json!({ "reason": "Geen btw op de factuur" }),
    ))
    .await
    .assert_redirect_to("/boekingen");
    post(invoice(&bank, &food, json!({}), json!({ "reason": "Niet nodig" })))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        assert_eq!(
            lines_of(1).await?,
            [
                of("4010", 10_100, Some("5b")),
                of("1610", 2_000, Some("5b")),
                of("1100", -12_100, None)
            ]
        );
        assert_eq!(
            lines_of(2).await?,
            [of("4010", 12_100, Some("5b")), of("1100", -12_100, None)]
        );
        let reasons = async |number: i64| -> laravel::Result<Option<String>> {
            JournalEntry::query()
                .filter(JournalEntry::number.eq(number))
                .first_or_fail()
                .await?
                .decrypt_reason()
                .await
        };
        assert_eq!(reasons(1).await?.as_deref(), Some("Factuur rondt per regel af"));
        assert_eq!(reasons(2).await?.as_deref(), Some("Geen btw op de factuur"));
        assert_eq!(reasons(3).await?, None);
        let audit = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::JournalEntryPosted))
            .count()
            .await?;
        assert_eq!(audit, 3);
        Ok(())
    })
    .await
}
