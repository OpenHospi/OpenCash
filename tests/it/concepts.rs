// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{Account, Concept, Grant, JournalEntry, Role, User, VerenigingId};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use super::database::check_now;
use super::verenigingen::{give_role, member, vereniging};

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn account(number: &str) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id
        .to_string())
}

/// A Geld uit form with only a description and one amount: not complete enough to post.
fn half_done(food: &str) -> Value {
    json!({ "kind": "uit", "description": "Taart bestuurswissel", "lines": [{ "account": food, "cents": "3495" }] })
}

async fn booker(pen: &User, name: &str) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, Grant::Bestuur).await?;
    Role::set_may_book(pen, holder.id, true).await?;

    Ok(holder)
}

// NOTE: owner decision 2026-12-16 on #124 (docs/ARCHITECTURE.md 4.12): a concept is not posted,
// has no number and no approval step, and only its author sees it.
#[laravel::test]
async fn the_author_saves_changes_and_deletes_a_concept_that_is_never_posted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let food = a.scope(async || account("4010").await).await?;

    app.post("/boekingen/concepten")
        .acting_as(&pen)
        .with_session(session(a))
        .json(half_done(&food))
        .await
        .assert_redirect_to("/boekingen/concepten");
    let concept = a
        .scope(async || {
            let concept = Concept::query().first_or_fail().await?;
            let stored = String::from_utf8_lossy(&concept.form).into_owned();
            assert!(!stored.contains("Taart"), "the form is encrypted");
            assert_eq!(JournalEntry::query().count().await?, 0, "a concept posts nothing");
            Ok(concept)
        })
        .await?;
    let path = format!("/boekingen/concepten/{}", concept.id);

    app.get("/boekingen/concepten")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Boekingen/Concepten")
        .has_count("concepts", 1)
        .equals("concepts.0.kind", "uit")
        .equals("concepts.0.description", "Taart bestuurswissel")
        .equals("concepts.0.cents", 3495)
        .equals("concepts.0.date", Value::Null);
    app.get("/home")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("shell.navigation.0.items.1.children.0.page", "concepten")
        .equals("shell.navigation.0.items.1.children.0.count", 1);

    let mut changed = half_done(&food);
    changed["description"] = json!("Taart en koffie");
    changed["date"] = json!("2026-10-04");
    app.put(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(changed)
        .await
        .assert_redirect_to("/boekingen/concepten");
    app.get(format!("/boekingen/nieuw?concept={}", concept.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("concept.id", i64::from(concept.id))
        .equals("concept.form.description", "Taart en koffie")
        .equals("concept.form.date", "2026-10-04");

    app.delete(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect_to("/boekingen/concepten");
    a.scope(async || {
        assert_eq!(Concept::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn boeken_posts_the_concept_as_an_entry_and_removes_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || Ok((account("1100").await?, account("4010").await?)))
        .await?;
    app.post("/boekingen/concepten")
        .acting_as(&pen)
        .with_session(session(a))
        .json(half_done(&food))
        .await
        .assert_redirect();
    let concept = a.scope(async || Concept::query().first_or_fail().await).await?;
    let booking = json!({
        "kind": "uit", "date": "2026-10-04", "description": "Taart bestuurswissel", "from": bank,
        "lines": [{ "account": food, "cents": "3495" }], "concept": concept.id.to_string(),
    });

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(booking)
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        assert_eq!(entry.number, 1, "the number comes with Boeken");
        assert_eq!(Concept::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn nobody_else_sees_or_changes_a_concept(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (other, kas, bank, food) = a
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
            Ok((
                booker(&pen, "other").await?,
                kas,
                account("1100").await?,
                account("4010").await?,
            ))
        })
        .await?;
    app.post("/boekingen/concepten")
        .acting_as(&pen)
        .with_session(session(a))
        .json(half_done(&food))
        .await
        .assert_redirect();
    let concept = a.scope(async || Concept::query().first_or_fail().await).await?;
    let path = format!("/boekingen/concepten/{}", concept.id);
    let booking = json!({
        "kind": "uit", "date": "2026-10-04", "description": "Overgenomen", "from": bank,
        "lines": [{ "account": food, "cents": "100" }], "concept": concept.id.to_string(),
    });

    // Another booker of the same vereniging.
    app.get("/boekingen/concepten")
        .acting_as(&other)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("concepts", 0);
    app.get(format!("/boekingen/nieuw?concept={}", concept.id))
        .acting_as(&other)
        .with_session(session(a))
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&other)
        .with_session(session(a))
        .json(half_done(&food))
        .await
        .assert_not_found();
    app.delete(&path)
        .acting_as(&other)
        .with_session(session(a))
        .await
        .assert_not_found();
    app.post("/boekingen")
        .acting_as(&other)
        .with_session(session(a))
        .json(booking)
        .await
        .assert_not_found();
    // A role that reads but never books.
    app.get("/boekingen/concepten")
        .acting_as(&kas)
        .with_session(session(a))
        .await
        .assert_forbidden();
    app.post("/boekingen/concepten")
        .acting_as(&kas)
        .with_session(session(a))
        .json(half_done(&food))
        .await
        .assert_forbidden();
    app.delete(&path)
        .acting_as(&kas)
        .with_session(session(a))
        .await
        .assert_forbidden();
    // Another vereniging.
    app.delete(&path)
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_not_found();
    app.get("/boekingen/concepten")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("concepts", 0);

    a.scope(async || {
        assert_eq!(Concept::query().count().await?, 1, "the concept stays");
        assert_eq!(JournalEntry::query().count().await?, 0);
        Ok(())
    })
    .await
}
