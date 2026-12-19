// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::BTreeMap;

use app::http::middleware::SignedIn;
use app::models::{
    Account, AccountId, AuditAction, AuditRecord, Grant, JournalEntry, Kostenplaats, KostenplaatsId, Kostenplaatsgroep,
    NewEntry, NewLine, Role, Subkostenplaats, User, VerenigingId,
};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::json;

use super::verenigingen::{assert_forbidden, give_role, member, vereniging};

fn status<T: std::fmt::Debug>(result: laravel::Result<T>) -> u16 {
    result.unwrap_err().status().into()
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

async fn audited(action: AuditAction, id: KostenplaatsId) -> laravel::Result<u64> {
    AuditRecord::query()
        .filter(AuditRecord::action.eq(action))
        .filter(AuditRecord::subject_id.eq(i64::from(id)))
        .count()
        .await
}

/// Posts a cost of 10 euro on 4010 Eten en drinken under `kostenplaats`, against the kas.
async fn spend(pen: &User, kostenplaats: KostenplaatsId) -> laravel::Result<JournalEntry> {
    let account = |number: &'static str| async move {
        Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await
            .map(|account| account.id)
    };
    let amount = Amount::new(1_000).expect("a positive amount");
    let lines = vec![
        NewLine {
            account: account("4010").await?,
            booking: Signed::new(Side::Debit, amount),
            kostenplaats: Some(kostenplaats),
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        },
        NewLine {
            account: account("1000").await?,
            booking: Signed::new(Side::Credit, amount),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        },
    ];
    JournalEntry::post(
        pen,
        "kostenplaatsen-test",
        NewEntry::new(date(2026, 10, 1), "Borrel".to_owned(), lines)?,
    )
    .await
}

// NOTE: owner decision 2026-12-16 (docs/ARCHITECTURE.md 4.5): a new kostenplaats gets the next
// free ten in its group, or the next ten after the highest number without groups.
#[test]
fn a_new_kostenplaats_takes_the_next_free_ten() {
    let taken = [100, 110, 210, 220, 310];
    assert_eq!(Kostenplaats::next_number(&taken, Some(200)), Some(230));
    assert_eq!(Kostenplaats::next_number(&taken, Some(300)), Some(320));
    assert_eq!(Kostenplaats::next_number(&taken, Some(500)), Some(510));
    assert_eq!(Kostenplaats::next_number(&taken, Some(100)), Some(120));
    assert_eq!(Kostenplaats::next_number(&taken, None), Some(320));
    assert_eq!(Kostenplaats::next_number(&[100], None), Some(110));

    let tens: Vec<i32> = (100..200).step_by(10).collect();
    assert_eq!(
        Kostenplaats::next_number(&tens, Some(100)),
        Some(101),
        "the tens are full"
    );
    let hundred: Vec<i32> = (100..200).collect();
    assert_eq!(
        Kostenplaats::next_number(&hundred, Some(100)),
        None,
        "the hundred is full"
    );
    assert_eq!(
        Kostenplaats::next_number(&[100, 990], None),
        Some(110),
        "past 999 the first free ten"
    );
}

#[laravel::test]
async fn the_penningmeester_adds_and_changes_a_kostenplaats_with_an_audit_record(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let added = Kostenplaats::add(&pen, 210, " Borrel ").await?;
        assert_eq!((added.number, added.active, added.is_commissie), (210, true, false));
        assert_eq!(added.decrypt_name().await?, "Borrel");
        assert_eq!(audited(AuditAction::KostenplaatsAdded, added.id).await?, 1);

        assert_eq!(status(Kostenplaats::add(&pen, 210, "Bar").await), 422, "taken");
        assert_eq!(status(Kostenplaats::add(&pen, 99, "Bar").await), 422, "two digits");
        assert_eq!(status(Kostenplaats::add(&pen, 1000, "Bar").await), 422, "four digits");
        assert_eq!(status(Kostenplaats::add(&pen, 220, "  ").await), 422, "blank");

        let mut borrel = Kostenplaats::of(&pen, added.id).await?;
        borrel.rename(&pen, "Borrelcommissie").await?;
        borrel.renumber(&pen, 310).await?;
        borrel.set_commissie(&pen, true).await?;
        borrel.set_active(&pen, false).await?;
        let stored = Kostenplaats::of(&pen, added.id).await?;
        assert_eq!(stored.decrypt_name().await?, "Borrelcommissie");
        assert_eq!((stored.number, stored.is_commissie, stored.active), (310, true, false));
        assert_eq!(audited(AuditAction::KostenplaatsChanged, added.id).await?, 4);

        let mut algemeen = Kostenplaats::query()
            .filter(Kostenplaats::standard.eq(true))
            .first_or_fail()
            .await?;
        assert_eq!(status(borrel.renumber(&pen, 100).await), 422, "Algemeen has 100");
        assert_eq!(status(algemeen.set_active(&pen, false).await), 422);
        algemeen.rename(&pen, "Vereniging").await?;
        assert_eq!(algemeen.decrypt_name().await?, "Vereniging");

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: once a line uses a kostenplaats it is never deleted, only made
// inactive; Algemeen is neither deleted nor made inactive.
#[laravel::test]
async fn a_used_kostenplaats_and_algemeen_are_never_removed(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let borrel = a
        .scope(async || {
            let borrel = Kostenplaats::add(&pen, 210, "Borrel").await?;
            spend(&pen, borrel.id).await?;
            assert!(borrel.used().await?);
            assert_eq!(status(Kostenplaats::of(&pen, borrel.id).await?.remove(&pen).await), 422);
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?;
            assert_eq!(status(algemeen.remove(&pen).await), 422);

            let bar = Kostenplaats::add(&pen, 220, "Bar").await?;
            Subkostenplaats::add(&pen, bar.id, "Tap").await?;
            assert_eq!(
                status(Kostenplaats::of(&pen, bar.id).await?.remove(&pen).await),
                422,
                "a subkostenplaats"
            );

            let gala = Kostenplaats::add(&pen, 230, "Gala").await?;
            assert!(!gala.used().await?);
            let id = gala.id;
            gala.remove(&pen).await?;
            assert!(Kostenplaats::find(id).await?.is_none());
            assert_eq!(audited(AuditAction::KostenplaatsRemoved, id).await?, 1);

            Ok(borrel.id)
        })
        .await?;

    let deleted = a
        .scope(async || Kostenplaats::query().filter(Kostenplaats::id.eq(borrel)).delete().await)
        .await;
    assert!(
        db::is_foreign_key_violation(&deleted.unwrap_err()),
        "the database refuses it too"
    );

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5: the penningmeester renumbers the kostenplaatsen, as she keeps
// the chart of accounts (4.8); a bestuurslid the bestuur lets book only books on them.
#[laravel::test]
async fn only_the_penningmeester_manages_kostenplaatsen(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let borrel = Kostenplaats::add(&pen, 210, "Borrel").await?.id;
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
            let holder = with_role(&pen, name, grant).await?;
            assert_forbidden(Kostenplaats::add(&holder, 220, "Bar").await);
            let mut found = Kostenplaats::of(&holder, borrel).await?;
            assert_forbidden(found.rename(&holder, "Bar").await);
            assert_forbidden(found.renumber(&holder, 230).await);
            assert_forbidden(found.set_active(&holder, false).await);
            assert_forbidden(found.set_commissie(&holder, true).await);
            assert_forbidden(found.own_accounts(&holder, &[]).await);
            assert_forbidden(found.remove(&holder).await);
            assert_forbidden(Kostenplaatsgroep::name_all(&holder, &BTreeMap::new()).await);
        }
        let nobody = member("nobody").await?;
        assert_forbidden(Kostenplaats::add(&nobody, 220, "Bar").await);

        let booker = with_role(&pen, "booker", Grant::Bestuur).await?;
        Role::set_may_book(&pen, booker.id, true).await?;
        assert_forbidden(Kostenplaats::add(&booker, 220, "Bar").await);
        let mut found = Kostenplaats::of(&booker, borrel).await?;
        assert_forbidden(found.rename(&booker, "Bar").await);
        assert_forbidden(found.renumber(&booker, 230).await);
        assert_forbidden(found.set_active(&booker, false).await);
        assert_forbidden(found.set_commissie(&booker, true).await);
        assert_forbidden(found.own_accounts(&booker, &[]).await);
        assert_forbidden(found.remove(&booker).await);
        assert_forbidden(Kostenplaatsgroep::name_all(&booker, &BTreeMap::new()).await);

        Ok(())
    })
    .await
}

// NOTE: owner decision 2026-12-16 (docs/ARCHITECTURE.md 4.5): "Is een commissie" is display only
// and grants no role, access or right.
#[laravel::test]
async fn is_een_commissie_grants_no_access(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (reis, nobody, bestuurslid) = a
        .scope(async || {
            let mut reis = Kostenplaats::add(&pen, 320, "Reiscommissie").await?;
            reis.set_commissie(&pen, true).await?;
            let bestuurslid = with_role(&pen, "bestuurslid", Grant::Bestuur).await?;
            Ok((reis.id, member("nobody").await?, bestuurslid))
        })
        .await?;
    let path = format!("/kostenplaatsen/{reis}");

    for user in [&nobody, &bestuurslid] {
        app.patch(&path)
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "name": "Reis" }))
            .await
            .assert_forbidden();
        app.delete(&path)
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    app.get("/settings/kostenplaatsen")
        .acting_as(&nobody)
        .with_session(session(a))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_vereniging_cannot_reach_the_kostenplaatsen_of_another(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let feest_b = b
        .scope(async || Ok(Kostenplaats::add(&pen_b, 210, "Feest").await?.id))
        .await?;

    a.scope(async || {
        assert_eq!(status(Kostenplaats::of(&pen_a, feest_b).await), 404);
        // A takes the same number, which only B holds.
        assert_eq!(Kostenplaats::add(&pen_a, 210, "Borrel").await?.number, 210);

        Ok(())
    })
    .await?;
    let path = format!("/kostenplaatsen/{feest_b}");
    app.patch(&path)
        .acting_as(&pen_a)
        .with_session(session(a))
        .json(json!({ "active": false }))
        .await
        .assert_not_found();
    app.delete(&path)
        .acting_as(&pen_a)
        .with_session(session(a))
        .await
        .assert_not_found();
    b.scope(async || {
        let feest = Kostenplaats::of(&pen_b, feest_b).await?;
        assert!(feest.active);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_forms_add_change_and_remove_a_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    app.put("/settings/kostenplaatsgroepen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "names": { "200": "Overige activiteiten", "300": " Commissies ", "400": "" } }))
        .await
        .assert_redirect();
    app.put("/settings/kostenplaatsgroepen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "names": { "250": "Half" } }))
        .await
        .assert_invalid(&["names"]);
    app.post("/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Borrel", "number": 210 }))
        .await
        .assert_redirect();
    app.post("/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Bar", "number": 210 }))
        .await
        .assert_invalid(&["number"]);

    app.get("/settings/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Kostenplaatsen")
        .has_count("kostenplaatsen", 2)
        .equals("kostenplaatsen.1.number", "210")
        .equals("kostenplaatsen.1.name", "Borrel")
        .equals("kostenplaatsen.1.used", false)
        .has_count("groups", 9)
        .equals("groups.0.name", serde_json::Value::Null)
        .equals("groups.1.name", "Overige activiteiten")
        .equals("groups.1.next", "220")
        .equals("groups.2.name", "Commissies")
        .equals("groups.2.next", "310")
        .equals("groups.3.name", serde_json::Value::Null)
        .equals("next", "220");

    let borrel = a
        .scope(async || {
            Kostenplaats::query()
                .filter(Kostenplaats::number.eq(210))
                .first_or_fail()
                .await
        })
        .await?;
    let path = format!("/kostenplaatsen/{}", borrel.id);
    app.patch(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "name": "Borrel en bar", "number": 220, "commissie": true, "active": false }))
        .await
        .assert_redirect();
    app.patch(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "number": 42 }))
        .await
        .assert_invalid(&["number"]);
    a.scope(async || {
        let stored = Kostenplaats::of(&pen, borrel.id).await?;
        assert_eq!(stored.decrypt_name().await?, "Borrel en bar");
        assert_eq!((stored.number, stored.is_commissie, stored.active), (220, true, false));

        Ok(())
    })
    .await?;
    app.delete(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_redirect();
    a.scope(async || {
        assert!(Kostenplaats::find(borrel.id).await?.is_none());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_penningmeester_names_and_clears_the_groups(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;

    a.scope(async || {
        let names = BTreeMap::from([(100, "Algemeen".to_owned()), (300, "Commissies".to_owned())]);
        Kostenplaatsgroep::name_all(&pen, &names).await?;
        let names = BTreeMap::from([
            (300, "Commissies en clubs".to_owned()),
            (900, "Buitengewoon".to_owned()),
        ]);
        Kostenplaatsgroep::name_all(&pen, &names).await?;
        let stored = Kostenplaatsgroep::names(a).await?;
        assert_eq!(
            stored.into_iter().collect::<Vec<_>>(),
            vec![
                (300, "Commissies en clubs".to_owned()),
                (900, "Buitengewoon".to_owned())
            ]
        );
        let named = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::KostenplaatsgroepenNamed))
            .count()
            .await?;
        assert_eq!(named, 2);

        Ok(())
    })
    .await?;
    b.scope(async || {
        assert!(Kostenplaatsgroep::names(b).await?.is_empty());
        assert_eq!(Kostenplaatsgroep::query().count().await?, 0, "row-level security");

        Ok(())
    })
    .await?;
    let out_of_range = a
        .scope(async || {
            let name = vec![1_u8; 30];
            db::query!("INSERT INTO kostenplaatsgroepen (start, name) VALUES (250, {name})")
                .insert()
                .await
        })
        .await;
    assert!(db::is_check_violation(&out_of_range.unwrap_err()));

    Ok(())
}

async fn account_id(number: &str) -> laravel::Result<AccountId> {
    Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await
        .map(|account| account.id)
}

async fn owner_of(account: AccountId) -> laravel::Result<Option<KostenplaatsId>> {
    Ok(Account::find_or_fail(account).await?.kostenplaats_id)
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): a kostenplaats may have its own kas or bank
// account, which stays an account of the vereniging; RGS 3.9 BLimKas and BLimBan are those.
#[laravel::test]
async fn the_penningmeester_links_and_unlinks_own_kas_and_bank_accounts(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let almanak = Kostenplaats::add(&pen, 310, "Almanakcommissie").await?;
        let (kas, bank, spaar) = (
            account_id("1000").await?,
            account_id("1100").await?,
            account_id("1110").await?,
        );
        almanak.own_accounts(&pen, &[kas, bank]).await?;
        assert_eq!(owner_of(kas).await?, Some(almanak.id));
        assert_eq!(owner_of(bank).await?, Some(almanak.id));
        assert_eq!(owner_of(spaar).await?, None);
        let changed = |account: AccountId| async move {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AccountChanged))
                .filter(AuditRecord::subject_id.eq(i64::from(account)))
                .count()
                .await
        };
        assert_eq!(changed(kas).await?, 1);

        almanak.own_accounts(&pen, &[bank, spaar]).await?;
        assert_eq!(owner_of(kas).await?, None, "left out, so unlinked");
        assert_eq!(owner_of(spaar).await?, Some(almanak.id));
        assert_eq!(
            (changed(kas).await?, changed(bank).await?),
            (2, 1),
            "bank stays as it was"
        );

        let cost = account_id("4010").await?;
        assert_eq!(status(almanak.own_accounts(&pen, &[cost]).await), 422, "no kas or bank");
        let reis = Kostenplaats::add(&pen, 320, "Reiscommissie").await?;
        assert_eq!(status(reis.own_accounts(&pen, &[bank]).await), 422, "another's own");
        assert_eq!(owner_of(bank).await?, Some(almanak.id));

        let linked = Kostenplaats::of(&pen, almanak.id).await?;
        assert_eq!(status(linked.remove(&pen).await), 422, "linked");
        almanak.own_accounts(&pen, &[]).await?;
        assert_eq!((owner_of(bank).await?, owner_of(spaar).await?), (None, None));
        Kostenplaats::of(&pen, almanak.id).await?.remove(&pen).await?;

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_kostenplaats_never_takes_an_account_of_another_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let (bank_b, feest_b) = b
        .scope(async || {
            Ok((
                account_id("1100").await?,
                Kostenplaats::add(&pen_b, 210, "Feest").await?.id,
            ))
        })
        .await?;

    let almanak = a
        .scope(async || {
            let almanak = Kostenplaats::add(&pen_a, 310, "Almanakcommissie").await?;
            assert_eq!(status(almanak.own_accounts(&pen_a, &[bank_b]).await), 422);

            Ok(almanak.id)
        })
        .await?;
    app.put(format!("/kostenplaatsen/{almanak}/rekeningen"))
        .acting_as(&pen_a)
        .with_session(session(a))
        .json(json!({ "accounts": [bank_b] }))
        .await
        .assert_invalid(&["accounts"]);
    app.put(format!("/kostenplaatsen/{feest_b}/rekeningen"))
        .acting_as(&pen_a)
        .with_session(session(a))
        .json(json!({ "accounts": [] }))
        .await
        .assert_not_found();
    b.scope(async || {
        assert_eq!(owner_of(bank_b).await?, None);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_kostenplaats_form_links_its_own_accounts(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (almanak, kas, cost) = a
        .scope(async || {
            Ok((
                Kostenplaats::add(&pen, 310, "Almanakcommissie").await?.id,
                account_id("1000").await?,
                account_id("4010").await?,
            ))
        })
        .await?;
    let path = format!("/kostenplaatsen/{almanak}/rekeningen");

    app.put(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "accounts": [kas] }))
        .await
        .assert_redirect();
    app.put(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "accounts": [cost] }))
        .await
        .assert_invalid(&["accounts"]);
    app.get("/settings/kostenplaatsen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("kostenplaatsen.1.accounts.0.number", "1000")
        .equals("kostenplaatsen.1.accounts.0.name", "Kas")
        .has_count("kostenplaatsen.0.accounts", 0)
        .equals("moneyAccounts.0.number", "1000")
        .equals("moneyAccounts.0.kostenplaatsId", json!(almanak))
        .equals("moneyAccounts.1.kostenplaatsId", serde_json::Value::Null);

    let (bestuurslid, booker, kascommissie, aspirant, nobody) = a
        .scope(async || {
            let booker = with_role(&pen, "booker", Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            let kascommissie = with_role(
                &pen,
                "kascommissie",
                Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                },
            )
            .await?;
            Ok((
                with_role(&pen, "bestuurslid", Grant::Bestuur).await?,
                booker,
                kascommissie,
                with_role(&pen, "aspirant", Grant::AspirantPenningmeester).await?,
                member("nobody").await?,
            ))
        })
        .await?;
    for user in [&bestuurslid, &booker, &kascommissie, &aspirant, &nobody] {
        app.put(&path)
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "accounts": [] }))
            .await
            .assert_forbidden();
        app.post("/kostenplaatsen")
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "name": "Bar", "number": 220 }))
            .await
            .assert_forbidden();
        app.patch(format!("/kostenplaatsen/{almanak}"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "active": false }))
            .await
            .assert_forbidden();
        app.delete(format!("/kostenplaatsen/{almanak}"))
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    a.scope(async || {
        assert_eq!(owner_of(kas).await?, Some(almanak));
        assert!(Kostenplaats::of(&pen, almanak).await?.active);

        Ok(())
    })
    .await
}
