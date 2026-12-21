// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What is still open, on Overzicht and in the handover dialogs: each count equals the list it
//! links to, each line shows only to whoever may open that list, and nothing crosses verenigingen
//! (#1378, #1413).

use app::models::{Account, Boekjaar, JaarstukkenTerm, JournalEntry, NewEntry, NewLine, User, VerenigingId};
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::declaraties::{get, post, prop, submit};
use super::documents::{pdf, session};
use super::payment_files::{approved, at_bank, bank};
use super::roles::Cast;

/// Books an invoice of 70,00 on 1200 Debiteuren, which stays open.
async fn invoice(pen: &User, a: VerenigingId) -> laravel::Result<()> {
    a.scope(async || {
        let line = async |number: &str, side| -> laravel::Result<NewLine> {
            Ok(NewLine {
                account: Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id,
                booking: Signed::new(side, Amount::new(7_000).expect("a positive amount")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            })
        };
        let lines = vec![line("1200", Side::Debit).await?, line("8200", Side::Credit).await?];
        JournalEntry::post(
            pen,
            "open-work-test",
            NewEntry::new(date(2026, 10, 1), "Factuur".to_owned(), lines)?,
        )
        .await?;
        Ok(())
    })
    .await
}

/// The open work on Overzicht of `user`.
async fn todo(app: &Application, cast: &Cast, user: &User) -> Vec<Value> {
    let home = get(app, cast.id, user, "/home").await;
    prop(&home, "ledger")["todo"].as_array().cloned().unwrap_or_default()
}

fn of<'a>(todo: &'a [Value], kind: &str) -> Option<&'a Value> {
    todo.iter().find(|item| item["kind"] == kind)
}

fn kinds(todo: &[Value]) -> Vec<&str> {
    todo.iter().filter_map(|item| item["kind"].as_str()).collect()
}

/// One waiting and one approved declaratie, an open invoice, a concept of the penningmeester and a
/// bank account without a statement.
async fn open_books(app: &Application, cast: &Cast) -> laravel::Result<()> {
    approved(app, cast, 2_500, 3).await?;
    submit(app, cast.id, &cast.lid, 3_495, 7).await.assert_redirect();
    invoice(&cast.pen, cast.id).await?;
    let food = super::declaraties::account(cast.id, "4010").await?;
    post(
        app,
        cast.id,
        &cast.pen,
        "/boekingen/concepten",
        json!({ "kind": "uit", "description": "Taart", "lines": [{ "account": food.to_string(), "cents": "3495" }] }),
    )
    .await
    .assert_redirect();
    bank(app, cast.id, &cast.pen, &at_bank("INGB", 1)).await?;
    Ok(())
}

#[laravel::test]
async fn each_count_equals_the_list_it_links_to_for_the_penningmeester_and_the_aspirant(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    open_books(&app, &cast).await?;

    for user in [&cast.pen, &cast.aspirant] {
        let todo = todo(&app, &cast, user).await;
        let queue = prop(&get(&app, cast.id, user, "/declaraties/beoordelen").await, "queue");
        assert_eq!(
            of(&todo, "beoordelen").map(|item| &item["count"]),
            Some(&json!(queue.as_array().map(Vec::len)))
        );
        let payable = prop(
            &get(&app, cast.id, user, "/declaraties/uitbetalen").await,
            "declaraties",
        );
        assert_eq!(
            of(&todo, "uitbetalen").map(|item| &item["count"]),
            Some(&json!(payable.as_array().map(Vec::len)))
        );
        let report = get(&app, cast.id, user, "/rapporten/openstaande-posten").await;
        let (lines, total) = (prop(&report, "lines"), prop(&report, "total"));
        let open = of(&todo, "openPosten").expect("open posten");
        assert_eq!(open["count"], json!(lines.as_array().map(Vec::len)));
        assert_eq!(
            (&open["receivable"], &open["payable"]),
            (&total["receivable"], &total["payable"])
        );
        assert_eq!((&open["receivable"], &open["payable"]), (&json!(7_000), &json!(2_500)));
        let bank = of(&todo, "bank").expect("the bank account");
        assert_eq!(
            (&bank["statement"], &bank["difference"], &bank["gap"]),
            (&Value::Null, &Value::Null, &json!(false))
        );
        assert!(
            bank["href"]
                .as_str()
                .is_some_and(|href| href.starts_with("/te-verwerken?rekening="))
        );
    }
    // Concepten are the own drafts of whoever books.
    let pen = todo(&app, &cast, &cast.pen).await;
    assert_eq!(of(&pen, "concepten").map(|item| &item["count"]), Some(&json!(1)));
    assert_eq!(of(&todo(&app, &cast, &cast.aspirant).await, "concepten"), None);

    Ok(())
}

#[laravel::test]
async fn a_bestuurslid_sees_only_the_lines_whose_list_it_opens(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    open_books(&app, &cast).await?;

    let shown = todo(&app, &cast, &cast.bestuurslid).await;
    assert_eq!(kinds(&shown), ["uitbetalen", "openPosten"]);
    for item in &shown {
        let href = item["href"].as_str().expect("a link");
        get(&app, cast.id, &cast.bestuurslid, href).await.assert_ok();
    }
    get(&app, cast.id, &cast.bestuurslid, "/declaraties/beoordelen")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn another_vereniging_sees_none_of_the_open_work(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let a = Cast::new(&app, "A").await?;
    open_books(&app, &a).await?;
    let b = Cast::new(&app, "B").await?;

    assert_eq!(todo(&app, &b, &b.pen).await, Vec::<Value>::new());

    Ok(())
}

#[laravel::test]
async fn an_ended_boekjaar_that_is_not_closed_shows_with_its_due_date(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let boekjaar = cast.id.scope(async || Boekjaar::query().first_or_fail().await).await?;
    let due = cast
        .id
        .scope(async || Ok(JaarstukkenTerm::of(&boekjaar).await?.due))
        .await?;
    assert_eq!(of(&todo(&app, &cast, &cast.pen).await, "boekjaar"), None);

    app.travel_to(boekjaar.ends_on.tomorrow()?.at(12, 0, 0, 0).in_tz("Europe/Amsterdam")?);
    for user in [&cast.pen, &cast.aspirant, &cast.bestuurslid] {
        let todo = todo(&app, &cast, user).await;
        assert_eq!(
            of(&todo, "boekjaar"),
            Some(&json!({
                "href": format!("/jaarafsluiting?boekjaar={}", boekjaar.id),
                "kind": "boekjaar",
                "label": boekjaar.label(),
                "due": due,
            }))
        );
    }

    Ok(())
}

#[laravel::test]
async fn the_handover_dialogs_show_the_open_work_and_the_bestuur_gets_no_concepten(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    open_books(&app, &cast).await?;

    let own = prop(&get(&app, cast.id, &cast.pen, "/account/passkeys").await, "openWork");
    let own = own.as_array().cloned().unwrap_or_default();
    assert_eq!(
        own,
        todo(&app, &cast, &cast.pen).await,
        "the outgoing person sees what Overzicht shows"
    );
    assert!(of(&own, "concepten").is_some());

    let users = prop(
        &get(&app, cast.id, &cast.bestuurslid, "/settings/users").await,
        "openWork",
    );
    let users = users.as_array().cloned().unwrap_or_default();
    assert_eq!(kinds(&users), ["uitbetalen", "openPosten"]);
    let aspirant = prop(&get(&app, cast.id, &cast.aspirant, "/settings/users").await, "openWork");
    assert_eq!(aspirant, json!([]), "only who may hand the account over gets the lines");

    Ok(())
}

#[laravel::test]
async fn a_boekjaar_without_entries_still_shows_what_is_open(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    submit(&app, cast.id, &cast.lid, 3_495, 7).await.assert_redirect();

    let ledger = prop(&get(&app, cast.id, &cast.pen, "/home").await, "ledger");
    assert_eq!(ledger["entries"], json!([]), "the boekjaar has no entries yet");
    let todo = ledger["todo"].as_array().cloned().unwrap_or_default();
    assert_eq!(of(&todo, "beoordelen").map(|item| &item["count"]), Some(&json!(1)));

    Ok(())
}

#[laravel::test]
async fn the_documents_line_counts_exactly_the_documents_its_list_shows(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _queue = queue::fake();
    let cast = Cast::new(&app, "A").await?;
    // The receipt of an approved declaratie has an entry, a waiting one stays out of Documenten.
    open_books(&app, &cast).await?;
    for name in ["bon-1.pdf", "bon-2.pdf"] {
        app.post("/documenten")
            .acting_as(&cast.pen)
            .with_session(session(cast.id))
            .attach("files[]", Attachment::from_data(pdf(), name))
            .await
            .assert_redirect();
    }

    for user in [&cast.pen, &cast.aspirant] {
        let todo = todo(&app, &cast, user).await;
        let line = of(&todo, "documenten").expect("the documents line");
        let href = line["href"].as_str().expect("a link");
        let inbox = prop(&get(&app, cast.id, user, href).await, "inbox");
        let mut names: Vec<_> = inbox
            .as_array()
            .expect("the documents to link")
            .iter()
            .filter_map(|document| document["name"].as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["bon-1.pdf", "bon-2.pdf"]);
        assert_eq!(line["count"], json!(names.len()));
    }

    Ok(())
}
