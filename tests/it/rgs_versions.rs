// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use app::models::{
    Account, AccountId, Boekjaar, BoekjaarId, Grant, Length, NewAccount, RgsChoice, Role, User, VerenigingId,
};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::documents::session;
use super::verenigingen::{assert_forbidden, give_role, member, vereniging};
use super::year_end::close_ticked;

/// A synthetic release after RGS 3.9, which exists only in these tests.
const NEXT: &str = "99.0";

/// Loads [`NEXT`] as the tables' owner, as a migration loads a release: every RGS 3.9 code and two new ones, with a
/// mapping that renames WBedHuiBeh (account 4000), splits BEivBerBer (0510 and 0520) in two and gives
/// BEivOreRvh (0590) no code.
async fn load_next_release() -> laravel::Result<()> {
    let codes = format!(
        "{}WBedHuiBex,WBedHui,4,D,,t,Betaalde zaalhuur\nBEivBerBex,BEivBer,4,C,,t,Bestemmingsreserve, apart\n",
        include_str!("../../database/rgs/rgs-3.9.csv")
    );
    let mut mapping = String::new();
    for line in codes.lines().filter(|line| !line.starts_with('#')) {
        let code = line.split(',').next().unwrap_or_default();
        match code {
            "WBedHuiBeh" => mapping.push_str("WBedHuiBeh,WBedHuiBex\n"),
            "BEivBerBer" => mapping.push_str("BEivBerBer,BEivBerBer\nBEivBerBer,BEivBerBex\n"),
            "BEivOreRvh" | "WBedHuiBex" | "BEivBerBex" => {}
            _ => mapping.push_str(&format!("{code},{code}\n")),
        }
    }
    db::query!("SET LOCAL ROLE opencash_owner").statement().await?;
    db::query!("SELECT load_rgs_release('3.9', {NEXT}, {codes}, {mapping})")
        .statement()
        .await?;
    db::query!("SET LOCAL ROLE opencash").statement().await.map(drop)
}

async fn account(number: &str) -> laravel::Result<Account> {
    Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await
}

async fn version_of(boekjaar: BoekjaarId) -> laravel::Result<String> {
    Ok(Boekjaar::find_or_fail(boekjaar).await?.rgs_version)
}

async fn kept_code(boekjaar: BoekjaarId, number: &str) -> laravel::Result<Option<String>> {
    db::query!(
        "SELECT k.rgs_code FROM boekjaar_accounts k JOIN accounts a ON a.vereniging_id = k.vereniging_id AND a.id = k.account_id
         WHERE k.boekjaar_id = {boekjaar} AND a.number = {number}"
    )
    .scalar::<String>()
    .await
}

#[laravel::test]
async fn the_rgs_3_9_mapping_comes_from_the_release_workbook(_app: Application) -> laravel::Result<()> {
    let rows = db::query!("SELECT count(*) FROM rgs_mappings WHERE from_version = '3.8' AND to_version = '3.9'")
        .scalar::<i64>()
        .await?;
    // NOTE: RGS 3.9 workbook, sheet RGS3.9def-versus-RGS3.8: 5,386 codes, of which 116 are new.
    assert_eq!(rows, Some(5270));
    let targets = async |code: &str| -> laravel::Result<Vec<String>> {
        db::query!(
            "SELECT to_code FROM rgs_mappings WHERE from_version = '3.8' AND from_code = {code} ORDER BY to_code"
        )
        .select_as::<String>()
        .await
    };
    assert_eq!(targets("BIvaAIk").await?, ["BIvaAlk"], "renamed");
    assert_eq!(targets("WBedHuiBeh").await?, ["WBedHuiBeh"], "unchanged");
    assert_eq!(
        targets("WAfsAivLks").await?,
        ["WAfsAivElb", "WAfsAivIks", "WAfsAivLks", "WAfsAivOks"],
        "split"
    );

    let inserted = db::query!("INSERT INTO rgs_mappings VALUES ('3.8', 'BX', '3.9', 'B')")
        .insert()
        .await;
    assert!(inserted.unwrap_err().to_string().contains("row-level security"));
    let loads =
        db::query!("SELECT has_function_privilege('opencash', 'load_rgs_release(text, text, text, text)', 'EXECUTE')")
            .scalar::<bool>()
            .await?;
    assert_eq!(loads, Some(false), "only the owner loads a release");

    Ok(())
}

/// The accounts the move reports, as (number, targets).
fn reported(choices: Vec<RgsChoice>) -> Vec<(String, Vec<String>)> {
    choices
        .into_iter()
        .map(|RgsChoice { number, targets, .. }| (number, targets))
        .collect()
}

fn codes(codes: &[&str]) -> Vec<String> {
    codes.iter().map(|code| (*code).to_owned()).collect()
}

/// The penningmeester's choices for the three accounts [`NEXT`] leaves open.
async fn choices() -> laravel::Result<HashMap<AccountId, String>> {
    Ok(HashMap::from([
        (account("0510").await?.id, "BEivBerBex".to_owned()),
        (account("0520").await?.id, "BEivBerBer".to_owned()),
        (account("0590").await?.id, "BEivOreRvh".to_owned()),
    ]))
}

async fn confirmed(vereniging: VerenigingId) -> laravel::Result<bool> {
    Ok(Account::rgs_move(vereniging)
        .await?
        .is_some_and(|proposal| proposal.confirmed))
}

// NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #515): a new RGS release applies from the
// next boekjaar, and an open boekjaar keeps the codes it started with.
#[laravel::test]
async fn the_move_waits_for_the_next_boekjaar_and_an_open_boekjaar_keeps_its_codes(
    app: Application,
) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;
    let (other, _) = vereniging(&app, "Elders").await?;
    load_next_release().await?;
    let theirs: AccountId = other.scope(async || Ok(account("0510").await?.id)).await?;

    let current = id
        .scope(async || {
            let current = Boekjaar::query().first_or_fail().await?.id;
            assert_eq!(
                reported(Account::confirm_rgs_move(&pen, NEXT, &HashMap::new()).await?),
                [
                    ("0510".to_owned(), codes(&["BEivBerBer", "BEivBerBex"])),
                    ("0520".to_owned(), codes(&["BEivBerBer", "BEivBerBex"])),
                    ("0590".to_owned(), vec![]),
                ],
                "a split code and a code without a mapping are reported, never guessed"
            );
            assert!(!confirmed(id).await?, "nothing is confirmed before every code is known");

            let mut chosen = choices().await?;
            chosen.insert(theirs, "BEivBerBex".to_owned());
            assert!(Account::confirm_rgs_move(&pen, NEXT, &chosen).await?.is_empty());
            assert!(confirmed(id).await?);
            assert_eq!(
                account("4000").await?.rgs_version,
                "3.9",
                "a confirmed move waits for the next boekjaar"
            );
            assert_eq!(version_of(current).await?, "3.9");

            Ok(current)
        })
        .await?;

    id.scope(async || {
        let next = Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        assert_eq!(next.rgs_version, NEXT, "the next boekjaar opens on the new release");
        let zaalhuur = account("4000").await?;
        assert_eq!(
            (zaalhuur.rgs_version.as_str(), zaalhuur.rgs_code.as_str()),
            (NEXT, "WBedHuiBex")
        );
        assert_eq!(account("0510").await?.rgs_code, "BEivBerBex");
        assert_eq!(account("0590").await?.rgs_code, "BEivOreRvh");
        assert_eq!(Account::rgs_move(id).await?.map(|proposal| proposal.version), None);

        assert_eq!(version_of(current).await?, "3.9", "the open boekjaar keeps its release");
        assert_eq!(kept_code(current, "4000").await?.as_deref(), Some("WBedHuiBeh"));
        close_ticked(&pen, current).await?;
        assert_eq!(kept_code(current, "4000").await?.as_deref(), Some("WBedHuiBeh"));
        Boekjaar::reopen(&pen, current, "Late bon").await?;
        assert_eq!(
            version_of(current).await?,
            "3.9",
            "a reopened boekjaar keeps its release"
        );
        assert_eq!(kept_code(current, "4000").await?.as_deref(), Some("WBedHuiBeh"));

        let added = Account::add(
            &pen,
            NewAccount {
                number: "4060".to_owned(),
                name: "Huur".to_owned(),
                name_en: "Rent".to_owned(),
                rgs_code: "WBedHuiBex".to_owned(),
                kostenplaats_id: None,
            },
        )
        .await?;
        assert_eq!(added.rgs_version, NEXT, "a new account takes the vereniging's release");

        Ok(())
    })
    .await?;

    // A memoriaal line in the boekjaar that kept RGS 3.9 takes a mutatie code under 0510's 3.9 code.
    let (lustrum, result) = id
        .scope(async || Ok((account("0510").await?.id, account("0590").await?.id)))
        .await?;
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(id))
        .json(
            json!({ "kind": "memoriaal", "date": "2026-10-05", "description": "Lustrum", "lines": [
            { "account": lustrum.to_string(), "debit": null, "credit": "60000", "rgs_mutatie": "BEivBerBerTad" },
            { "account": result.to_string(), "debit": "60000", "credit": null },
        ] }),
        )
        .await
        .assert_redirect_to("/boekingen");
    let posted = id
        .scope(async || {
            db::query!("SELECT rgs_version FROM journal_lines WHERE account_id = {lustrum}")
                .scalar::<String>()
                .await
        })
        .await?;
    assert_eq!(posted.as_deref(), Some("3.9"));

    other
        .scope(async || {
            let elders = account("0510").await?;
            assert_eq!(
                (elders.rgs_version.as_str(), elders.rgs_code.as_str()),
                ("3.9", "BEivBerBer")
            );
            assert!(!confirmed(other).await?);
            Ok(())
        })
        .await
}

#[laravel::test]
async fn an_account_added_after_the_confirmation_follows_one_code_or_the_move_waits(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    load_next_release().await?;
    let add = async |pen: &User, number: &str, rgs_code: &str| {
        Account::add(
            pen,
            NewAccount {
                number: number.to_owned(),
                name: "Synthetisch".to_owned(),
                name_en: "Synthetic".to_owned(),
                rgs_code: rgs_code.to_owned(),
                kostenplaats_id: None,
            },
        )
        .await
    };

    a.scope(async || {
        Account::confirm_rgs_move(&pen_a, NEXT, &choices().await?).await?;
        add(&pen_a, "4060", "WBedHuiBeh").await?;
        assert_eq!(
            Boekjaar::open_next(&pen_a, Length::TwelveMonths).await?.rgs_version,
            NEXT
        );
        assert_eq!(account("4060").await?.rgs_code, "WBedHuiBex", "one code moves it along");
        Ok(())
    })
    .await?;

    b.scope(async || {
        Account::confirm_rgs_move(&pen_b, NEXT, &choices().await?).await?;
        add(&pen_b, "0525", "BEivBerBer").await?;
        let next = Boekjaar::open_next(&pen_b, Length::TwelveMonths).await?;
        assert_eq!(
            next.rgs_version, "3.9",
            "a split code without a choice holds the move back"
        );
        assert_eq!(account("4000").await?.rgs_version, "3.9");
        let proposal = Account::rgs_move(b).await?.expect("the move still waits");
        assert!(!proposal.confirmed);
        let open: Vec<_> = proposal
            .choices
            .iter()
            .filter(|choice| choice.chosen.is_none())
            .map(|choice| choice.number.as_str())
            .collect();
        assert_eq!(open, ["0525"]);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_chosen_code_must_be_bookable_in_the_release_on_the_account_s_side(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;
    load_next_release().await?;

    id.scope(async || {
        let lustrum = account("0510").await?.id;
        for wrong in ["BNope", "BEivBer", "WBedHuiBex"] {
            let mut chosen = choices().await?;
            chosen.insert(lustrum, wrong.to_owned());
            let refused = Account::confirm_rgs_move(&pen, NEXT, &chosen).await;
            assert_eq!(refused.unwrap_err().status(), 422, "{wrong} is refused");
        }
        assert!(!confirmed(id).await?);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_boekjaar_never_changes_its_rgs_version(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;
    load_next_release().await?;

    let (open, closed) = id
        .scope(async || {
            let closed = Boekjaar::query().first_or_fail().await?.id;
            let open = Boekjaar::open_next(&pen, Length::TwelveMonths).await?.id;
            close_ticked(&pen, closed).await?;
            Ok((open, closed))
        })
        .await?;
    for boekjaar in [open, closed] {
        let changed = id
            .scope(async || {
                db::query!("UPDATE boekjaren SET rgs_version = {NEXT} WHERE id = {boekjaar}")
                    .update()
                    .await
            })
            .await;
        assert!(changed.unwrap_err().to_string().contains("cannot change"));
    }

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_confirms_and_only_to_a_mapped_release(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        let lid = member("lid").await?;
        let aspirant = member("aspirant").await?;
        give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
        let bestuurslid = member("bestuurslid").await?;
        give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
        Role::set_may_book(&pen, bestuurslid.id, true).await?;
        for user in [&lid, &aspirant, &bestuurslid] {
            assert_forbidden(Account::confirm_rgs_move(user, NEXT, &HashMap::new()).await);
        }
        let unknown = Account::confirm_rgs_move(&pen, NEXT, &HashMap::new()).await;
        assert_eq!(
            unknown.unwrap_err().status(),
            404,
            "no mapping leads to a release not loaded"
        );
        assert!(Account::rgs_move(id).await?.is_none(), "no later release, no notice");

        Ok(())
    })
    .await
}

/// Posts the penningmeester's codes for the move to [`NEXT`].
async fn confirm(app: &Application, vereniging: VerenigingId, user: &User, codes: Value) -> TestResponse {
    app.post("/settings/rekeningschema/overstap")
        .acting_as(user)
        .with_session(session(vereniging))
        .json(json!({ "version": NEXT, "codes": codes }))
        .await
}

#[laravel::test]
async fn the_rekeningschema_shows_the_move_and_only_the_penningmeester_confirms_it(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    load_next_release().await?;
    let (readers, others) = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, bestuurslid.id, true).await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            Ok((vec![bestuurslid, aspirant], vec![kas, member("lid").await?]))
        })
        .await?;
    let (lustrum, reserve) = a
        .scope(async || Ok((account("0510").await?.id, account("0520").await?.id)))
        .await?;
    let all = a
        .scope(async || {
            let chosen = choices().await?;
            Ok(json!(
                chosen
                    .into_iter()
                    .map(|(id, code)| (id.to_string(), code))
                    .collect::<HashMap<_, _>>()
            ))
        })
        .await?;

    app.get("/settings/rekeningschema")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .component("Settings/Rekeningschema")
        .equals("rgsMove.version", NEXT)
        .equals("rgsMove.confirmed", false)
        .has_count("rgsMove.choices", 3)
        .equals("rgsMove.choices.0.number", "0510")
        .equals(
            "rgsMove.choices.0.options",
            json!([
                { "code": "BEivBerBer", "description": "Bestemmingsreserve" },
                { "code": "BEivBerBex", "description": "Bestemmingsreserve, apart" },
            ]),
        )
        .equals("rgsMove.choices.2.number", "0590")
        .equals("canEdit", true);
    for reader in &readers {
        app.get("/settings/rekeningschema")
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .has_count("rgsMove.choices", 3)
            .equals("canEdit", false);
    }
    for user in readers.iter().chain(&others) {
        confirm(&app, a, user, all.clone()).await.assert_forbidden();
    }
    for user in &others {
        app.get("/settings/rekeningschema")
            .acting_as(user)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    assert!(!a.scope(async || confirmed(a).await).await?);

    confirm(&app, a, &pen, json!({ lustrum.to_string(): "BEivBerBex" }))
        .await
        .assert_invalid(&[format!("codes.{reserve}").as_str()]);
    confirm(&app, a, &pen, all).await.assert_redirect();
    app.get("/settings/rekeningschema")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("rgsMove.confirmed", true)
        .equals("rgsMove.choices.0.chosen", "BEivBerBex");

    Ok(())
}

#[laravel::test]
async fn another_vereniging_confirms_nothing_of_a(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    load_next_release().await?;
    let theirs = a
        .scope(async || {
            let chosen = choices().await?;
            Ok(json!(
                chosen
                    .into_iter()
                    .map(|(id, code)| (id.to_string(), code))
                    .collect::<HashMap<_, _>>()
            ))
        })
        .await?;

    let lustrum = b.scope(async || Ok(account("0510").await?.id)).await?;
    confirm(&app, b, &pen_b, theirs)
        .await
        .assert_invalid(&[format!("codes.{lustrum}").as_str()]);
    app.get("/settings/rekeningschema")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("rgsMove.choices", 3)
        .equals("rgsMove.confirmed", false);
    assert!(!a.scope(async || confirmed(a).await).await?);
    assert!(!b.scope(async || confirmed(b).await).await?);

    Ok(())
}
