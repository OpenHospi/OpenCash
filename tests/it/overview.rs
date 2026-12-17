// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Overzicht: the figures of the boekjaar, the commissies, the last entries and the work
//! waiting, per role and per vereniging.

use app::http::middleware::SignedIn;
use app::models::{
    Account, Boekjaar, Grant, JournalEntry, Kostenplaats, KostenplaatsId, NewEntry, NewLine, Role, User, VerenigingId,
};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::verenigingen::{member, vereniging};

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

async fn home(app: &Application, vereniging: VerenigingId, user: &User) -> TestResponse {
    let now = laravel::now().timestamp();
    app.get("/home")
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

    let shown = ledger(&home(&app, a, &pen).await);
    assert_eq!(shown["boekjaar"], json!("2026-2027"));
    assert_eq!(shown["canBook"], json!(true));
    // Bank 100000 + 50000 - 12000 and kas 5000; contributie 55000 less lasten 12000.
    assert_eq!(
        shown["figures"],
        json!({ "money": 143_000, "result": 43_000, "lasten": 12_000, "budget": null })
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
                (
                    "kascommissie",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                Role::grant(&pen, user.id, grant).await?;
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
    assert_eq!(ledger(&home(&app, a, &lid).await), Value::Null);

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
        json!({ "money": 0, "result": 0, "lasten": 0, "budget": null })
    );
    assert_eq!(shown["commissies"], json!([]));
    assert_eq!(shown["entries"], json!([]));

    Ok(())
}
