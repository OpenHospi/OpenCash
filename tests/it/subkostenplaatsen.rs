// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::middleware::SignedIn;
use app::models::{
    Account, AccountId, Boekjaar, Figures, Grant, JournalEntry, JournalLine, Kostenplaats, KostenplaatsId, NewEntry,
    NewLine, Role, Subkostenplaats, Vereniging,
};
use app::models::{User, VerenigingId};
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::json;

use super::verenigingen::{assert_forbidden, give_role, member, vereniging};
use opencash_money::Cents;

const ON: Date = date(2026, 10, 1);
const SOURCE: &str = "subkostenplaatsen-test";

async fn account(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

fn line(
    account: AccountId,
    side: Side,
    cents: i64,
    kostenplaats: Option<KostenplaatsId>,
    subkostenplaats: Option<Subkostenplaats>,
) -> NewLine {
    NewLine {
        account,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats,
        subkostenplaats: subkostenplaats.map(|sub| sub.id),
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    }
}

/// Posts one entry of two lines: `cents` on `result` (debit for a cost) against the kas.
async fn post(
    pen: &app::models::User,
    result: &str,
    side: Side,
    cents: i64,
    kostenplaats: Option<KostenplaatsId>,
    subkostenplaats: Option<Subkostenplaats>,
) -> laravel::Result<JournalEntry> {
    let other = if side == Side::Debit { Side::Credit } else { Side::Debit };
    let lines = vec![
        line(account(result).await?, side, cents, kostenplaats, subkostenplaats),
        line(account("1000").await?, other, cents, None, None),
    ];
    JournalEntry::post(pen, SOURCE, NewEntry::new(ON, "Borrel".to_owned(), lines)?).await
}

fn status<T: std::fmt::Debug>(result: laravel::Result<T>) -> u16 {
    result.unwrap_err().status().into()
}

// NOTE: owner decision 2026-12-16 (docs/ARCHITECTURE.md 4.5): two digits, the next free number
// under the kostenplaats, unique there, shown as "210.01".
#[laravel::test]
async fn a_subkostenplaats_takes_the_next_free_number_under_its_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
        let bar = Kostenplaats::seed(a, 220, "Bar").await?;
        let november = Subkostenplaats::add(&pen, borrel.id, "Borrel november").await?;
        let mut december = Subkostenplaats::add(&pen, borrel.id, "Borrel december").await?;
        let tap = Subkostenplaats::add(&pen, bar.id, "Borrel november").await?;
        assert_eq!((november.number, december.number, tap.number), (1, 2, 1));
        assert_eq!(november.code(&borrel), "210.01");
        assert_eq!(november.decrypt_name().await?, "Borrel november");
        assert!(november.active);

        december.renumber(&pen, 5).await?;
        assert_eq!(december.code(&borrel), "210.05");
        let third = Subkostenplaats::add(&pen, borrel.id, "Borrel januari").await?;
        assert_eq!(third.number, 2, "the first free number");

        let mut found = Subkostenplaats::of(&pen, december.id).await?;
        assert_eq!(status(found.renumber(&pen, 1).await), 422, "taken");
        assert_eq!(status(found.renumber(&pen, 100).await), 422, "three digits");
        assert_eq!(status(found.renumber(&pen, 0).await), 422, "zero");
        assert_eq!(
            status(Subkostenplaats::add(&pen, borrel.id, " borrel NOVEMBER ").await),
            422,
            "a name the kostenplaats holds"
        );
        assert_eq!(status(found.rename(&pen, "Borrel november").await), 422);
        found.rename(&pen, "Borrel kerst").await?;
        assert_eq!(found.decrypt_name().await?, "Borrel kerst");

        Ok(())
    })
    .await?;

    let duplicate = a
        .scope(async || {
            let borrel = Kostenplaats::query()
                .filter(Kostenplaats::number.eq(210))
                .first_or_fail()
                .await?;
            let name = vec![1_u8; 30];
            let id = borrel.id;
            db::query!("INSERT INTO subkostenplaatsen (kostenplaats_id, number, name) VALUES ({id}, 1, {name})")
                .insert()
                .await
        })
        .await;
    assert!(db::is_unique_violation(&duplicate.unwrap_err()));
    let out_of_range = a
        .scope(async || {
            let borrel = Kostenplaats::query()
                .filter(Kostenplaats::number.eq(210))
                .first_or_fail()
                .await?;
            let name = vec![1_u8; 30];
            let id = borrel.id;
            db::query!("INSERT INTO subkostenplaatsen (kostenplaats_id, number, name) VALUES ({id}, 100, {name})")
                .insert()
                .await
        })
        .await;
    assert!(db::is_check_violation(&out_of_range.unwrap_err()));

    Ok(())
}

#[laravel::test]
async fn a_line_carries_only_a_subkostenplaats_of_its_own_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (borrel, bar, november) = a
        .scope(async || {
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
            let bar = Kostenplaats::seed(a, 220, "Bar").await?;
            let november = Subkostenplaats::add(&pen, borrel.id, "Borrel november").await?;
            let posted = post(
                &pen,
                "4010",
                Side::Debit,
                1_000,
                Some(borrel.id),
                Some(november.clone()),
            )
            .await?;
            let lines = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(posted.id))
                .order_by(JournalLine::id)
                .get()
                .await?;
            assert_eq!(lines[0].subkostenplaats_id, Some(november.id));
            assert_eq!(lines[1].subkostenplaats_id, None);

            // A reversal keeps the subkostenplaats of each line.
            let reversal = JournalEntry::reverse(&pen, SOURCE, posted.id, ON, "Terug".to_owned()).await?;
            let reversed = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(reversal.id))
                .order_by(JournalLine::id)
                .get()
                .await?;
            assert_eq!(reversed[0].subkostenplaats_id, Some(november.id));

            Ok((borrel.id, bar.id, november))
        })
        .await?;

    let other = a
        .scope(async || post(&pen, "4010", Side::Debit, 1_000, Some(bar), Some(november.clone())).await)
        .await;
    assert!(
        db::is_foreign_key_violation(&other.unwrap_err()),
        "another kostenplaats"
    );
    let without = a
        .scope(async || post(&pen, "1100", Side::Debit, 1_000, None, Some(november.clone())).await)
        .await;
    let without = without.unwrap_err();
    assert!(db::is_check_violation(&without), "{without}");
    assert!(
        without.to_string().contains("journal_lines_subkostenplaats_check"),
        "{without}"
    );
    let moved = a
        .scope(async || {
            let only = Subkostenplaats::query().filter(Subkostenplaats::id.eq(november.id));
            update!(only { kostenplaats_id: bar }).await
        })
        .await;
    assert!(
        db::is_foreign_key_violation(&moved.unwrap_err()),
        "a used one stays put"
    );
    let deleted = a
        .scope(async || {
            Subkostenplaats::query()
                .filter(Subkostenplaats::id.eq(november.id))
                .delete()
                .await
        })
        .await;
    assert!(db::is_foreign_key_violation(&deleted.unwrap_err()), "a used one stays");

    a.scope(async || {
        let used = Subkostenplaats::of(&pen, november.id).await?;
        assert!(used.used().await?);
        assert_eq!(status(used.remove(&pen).await), 422);
        let mut used = Subkostenplaats::of(&pen, november.id).await?;
        used.set_active(&pen, false).await?;
        assert!(!Subkostenplaats::of(&pen, november.id).await?.active);
        used.set_active(&pen, true).await?;

        let unused = Subkostenplaats::add(&pen, borrel, "Borrel december").await?;
        let id = unused.id;
        unused.remove(&pen).await?;
        assert!(Subkostenplaats::find(id).await?.is_none());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_vereniging_cannot_reach_the_subkostenplaatsen_of_another(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (feest_b, gala_b) = b
        .scope(async || {
            let feest = Kostenplaats::seed(b, 210, "Feest").await?;
            Ok((feest.id, Subkostenplaats::add(&pen_b, feest.id, "Gala").await?))
        })
        .await?;

    a.scope(async || {
        assert!(Subkostenplaats::find(gala_b.id).await?.is_none());
        assert_eq!(status(Subkostenplaats::of(&pen_a, gala_b.id).await), 404);
        assert_eq!(status(Subkostenplaats::add(&pen_a, feest_b, "Gala").await), 404);
        let boekjaar = Boekjaar::query().first_or_fail().await?.id;
        assert!(Subkostenplaats::figures(a, feest_b, boekjaar).await?.is_empty());

        Ok(())
    })
    .await?;
    let smuggled = a
        .scope(async || post(&pen_a, "4010", Side::Debit, 1_000, Some(feest_b), Some(gala_b.clone())).await)
        .await;
    assert!(smuggled.is_err(), "a line of A on a subkostenplaats of B");

    Ok(())
}

#[laravel::test]
async fn only_who_may_book_manages_subkostenplaatsen(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
        let november = Subkostenplaats::add(&pen, borrel, "Borrel november").await?;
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
            let holder = member(name).await?;
            give_role(&pen, holder.id, grant).await?;
            assert_forbidden(Subkostenplaats::add(&holder, borrel, "Borrel december").await);
            let mut found = Subkostenplaats::of(&holder, november.id).await?;
            assert_forbidden(found.rename(&holder, "Borrel kerst").await);
            assert_forbidden(found.renumber(&holder, 7).await);
            assert_forbidden(found.set_active(&holder, false).await);
            assert_forbidden(found.remove(&holder).await);
        }
        let nobody = member("nobody").await?;
        assert_forbidden(Subkostenplaats::add(&nobody, borrel, "Borrel december").await);

        // A bestuurslid the bestuur lets book creates them too.
        let booker = member("booker").await?;
        give_role(&pen, booker.id, Grant::Bestuur).await?;
        Role::set_may_book(&pen, booker.id, true).await?;
        assert_eq!(
            Subkostenplaats::add(&booker, borrel, "Borrel december").await?.number,
            2
        );

        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-16: off by default, only the penningmeester turns it on.
#[laravel::test]
async fn only_the_penningmeester_turns_the_subkostenplaatsen_on(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        assert!(!Vereniging::subkostenplaatsen(a).await?);
        let booker = member("booker").await?;
        give_role(&pen, booker.id, Grant::Bestuur).await?;
        Role::set_may_book(&pen, booker.id, true).await?;
        assert_forbidden(Vereniging::set_subkostenplaatsen(&booker, true).await);
        let aspirant = member("aspirant").await?;
        give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
        assert_forbidden(Vereniging::set_subkostenplaatsen(&aspirant, true).await);

        Vereniging::set_subkostenplaatsen(&pen, true).await?;
        assert!(Vereniging::subkostenplaatsen(a).await?);
        Vereniging::set_subkostenplaatsen(&pen, false).await?;
        assert!(!Vereniging::subkostenplaatsen(a).await?);

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: the rows per subkostenplaats, inactive ones and "Zonder
// subkostenplaats" included, add up to the kostenplaats.
#[laravel::test]
async fn the_figures_per_subkostenplaats_add_up_to_the_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
        let bar = Kostenplaats::seed(a, 220, "Bar").await?.id;
        let november = Subkostenplaats::add(&pen, borrel, "Borrel november").await?;
        let mut december = Subkostenplaats::add(&pen, borrel, "Borrel december").await?;
        // 8100 Deelnemersbijdragen is a baat, 4010 Eten en drinken a last.
        post(&pen, "8100", Side::Credit, 12_000, Some(borrel), Some(november.clone())).await?;
        post(&pen, "4010", Side::Debit, 28_000, Some(borrel), Some(november.clone())).await?;
        post(&pen, "4010", Side::Credit, 1_000, Some(borrel), Some(november.clone())).await?;
        post(&pen, "8100", Side::Credit, 9_500, Some(borrel), Some(december.clone())).await?;
        post(&pen, "4010", Side::Debit, 3_000, Some(borrel), None).await?;
        post(&pen, "4010", Side::Debit, 7_000, Some(bar), None).await?;
        december.set_active(&pen, false).await?;

        let boekjaar = Boekjaar::query().first_or_fail().await?.id;
        let mut figures = Subkostenplaats::figures(a, borrel, boekjaar).await?;
        let cents = |cents| Cents::new(cents).expect("cents");
        figures.sort_by_key(|row| row.subkostenplaats_id.map(i64::from));
        assert_eq!(
            figures,
            vec![
                Figures {
                    subkostenplaats_id: None,
                    baten: cents(0),
                    lasten: cents(3_000),
                    saldo: cents(-3_000)
                },
                Figures {
                    subkostenplaats_id: Some(november.id),
                    baten: cents(12_000),
                    lasten: cents(27_000),
                    saldo: cents(-15_000)
                },
                Figures {
                    subkostenplaats_id: Some(december.id),
                    baten: cents(9_500),
                    lasten: cents(0),
                    saldo: cents(9_500)
                },
            ]
        );
        let total: i64 = figures.iter().map(|row| row.saldo.get()).sum();
        assert_eq!(total, 12_000 - 28_000 + 1_000 + 9_500 - 3_000);

        Ok(())
    })
    .await
}

/// The session of a user signed in to `vereniging` just now.
fn session(vereniging: VerenigingId) -> serde_json::Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn with_role(pen: &User, name: &str, grant: Grant) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;

    Ok(holder)
}

#[laravel::test]
async fn the_settings_list_the_subkostenplaatsen_per_role(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (kas, nobody) = a
        .scope(async || {
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?;
            Subkostenplaats::add(&pen, borrel.id, "Borrel november").await?;
            Vereniging::set_subkostenplaatsen(&pen, true).await?;
            let kas = with_role(
                &pen,
                "kas",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok((kas, member("nobody").await?))
        })
        .await?;

    app.get("/settings/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Kostenplaatsen")
        .has_count("kostenplaatsen", 2)
        .equals("kostenplaatsen.1.name", "Borrel")
        .equals("subkostenplaatsen.on", true)
        .equals("subkostenplaatsen.list.0.kostenplaats", "210")
        .equals("subkostenplaatsen.list.0.number", "01")
        .equals("subkostenplaatsen.list.0.name", "Borrel november")
        .equals("subkostenplaatsen.list.0.used", false)
        .equals("canBook", true)
        .equals("canConfigure", true);
    app.get("/settings/kostenplaatsen")
        .acting_as(&kas)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canBook", false)
        .equals("canConfigure", false);
    app.get("/settings/kostenplaatsen")
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_forms_add_change_and_remove_a_subkostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let gala_b = b
        .scope(async || {
            let feest = Kostenplaats::seed(b, 210, "Feest").await?;
            Subkostenplaats::add(&pen_b, feest.id, "Gala").await
        })
        .await?;
    let (borrel, bestuurslid) = a
        .scope(async || {
            let borrel = Kostenplaats::seed(a, 210, "Borrel").await?.id;
            Ok((borrel, with_role(&pen, "bestuurslid", Grant::Bestuur).await?))
        })
        .await?;
    let borrel_field = borrel.to_string();

    app.put("/settings/subkostenplaatsen")
        .acting_as(&bestuurslid)
        .with_session(session(a))
        .json(json!({ "on": true }))
        .await
        .assert_forbidden();
    app.put("/settings/subkostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "on": true }))
        .await
        .assert_redirect();
    app.post("/subkostenplaatsen")
        .acting_as(&bestuurslid)
        .with_session(session(a))
        .form([("kostenplaats_id", borrel_field.as_str()), ("name", "Borrel november")])
        .await
        .assert_forbidden();
    app.post("/subkostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .form([("kostenplaats_id", borrel_field.as_str()), ("name", "Borrel november")])
        .await
        .assert_redirect();
    app.post("/subkostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .form([("kostenplaats_id", borrel_field.as_str()), ("name", "borrel november")])
        .await
        .assert_invalid(&["name"]);

    let november = a
        .scope(async || {
            assert!(Vereniging::subkostenplaatsen(a).await?);
            Subkostenplaats::query().first_or_fail().await
        })
        .await?;
    let path = format!("/subkostenplaatsen/{}", november.id);
    app.patch(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Borrel kerst", "number": 7, "active": false }))
        .await
        .assert_redirect();
    a.scope(async || {
        let changed = Subkostenplaats::of(&pen, november.id).await?;
        assert_eq!(changed.decrypt_name().await?, "Borrel kerst");
        assert_eq!((changed.number, changed.active), (7, false));
        post(&pen, "4010", Side::Debit, 1_000, Some(borrel), Some(changed)).await?;

        Ok(())
    })
    .await?;
    app.patch(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "number": 100 }))
        .await
        .assert_invalid(&["number"]);
    app.delete(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_invalid(&["subkostenplaats"]);
    app.delete(format!("/subkostenplaatsen/{}", gala_b.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_not_found();
    app.patch(format!("/subkostenplaatsen/{}", gala_b.id))
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Overgenomen" }))
        .await
        .assert_not_found();
    a.scope(async || {
        assert!(Subkostenplaats::find(november.id).await?.is_some());
        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(
            Subkostenplaats::of(&pen_b, gala_b.id).await?.decrypt_name().await?,
            "Gala"
        );
        Ok(())
    })
    .await
}
