// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use app::models::{Account, AccountId, Boekjaar, BoekjaarId, Grant, Length, NewAccount, Unmapped};
use laravel::db;
use laravel::testing::prelude::*;

use super::verenigingen::{assert_forbidden, give_role, member, vereniging};

/// A synthetic release after RGS 3.9, which exists only in these tests.
const NEXT: &str = "99.0";

/// Loads [`NEXT`] as the tables' owner, as a migration loads a release: every RGS 3.9 code and two new ones, with a
/// mapping that renames WBedHuiBeh (account 4000), splits BEivBerBer (0510 and 0520) in two and gives
/// BEivOreRvh (0590) no code.
async fn load_next_release() -> laravel::Result<()> {
    let codes = format!(
        "{}WBedHuiBex,WBedHui,4,D,,t\nBEivBerBex,BEivBer,4,C,,t\n",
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

#[laravel::test]
async fn an_open_boekjaar_moves_to_the_next_release_and_a_closed_one_keeps_its_codes(
    app: Application,
) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;
    let (other, _) = vereniging(&app, "Elders").await?;
    load_next_release().await?;
    let theirs: AccountId = other.scope(async || Ok(account("0510").await?.id)).await?;

    let open = id
        .scope(async || {
            let closed = Boekjaar::query().first_or_fail().await?.id;
            let open = Boekjaar::open_next(&pen, Length::TwelveMonths).await?.id;
            Boekjaar::close(&pen, closed).await?;

            let reported = Account::move_to_rgs(&pen, NEXT, &HashMap::new()).await?;
            let reported: Vec<_> = reported
                .into_iter()
                .map(|Unmapped { number, targets, .. }| (number, targets))
                .collect();
            assert_eq!(
                reported,
                [
                    (
                        "0510".to_owned(),
                        vec!["BEivBerBer".to_owned(), "BEivBerBex".to_owned()]
                    ),
                    (
                        "0520".to_owned(),
                        vec!["BEivBerBer".to_owned(), "BEivBerBex".to_owned()]
                    ),
                    ("0590".to_owned(), vec![]),
                ],
                "a split code and a code without a mapping are reported, never guessed"
            );
            assert_eq!(
                account("4000").await?.rgs_version,
                "3.9",
                "nothing moves before every code is known"
            );
            assert_eq!(version_of(open).await?, "3.9");

            Ok(open)
        })
        .await?;

    // A code the release cannot book refuses the whole move, 0510's chosen code included.
    let refused = id
        .scope(async || {
            let wrong = HashMap::from([
                (account("0510").await?.id, "BEivBerBer".to_owned()),
                (account("0520").await?.id, "BEivBerBer".to_owned()),
                (account("0590").await?.id, "BNope".to_owned()),
            ]);
            Account::move_to_rgs(&pen, NEXT, &wrong).await
        })
        .await;
    assert!(db::is_foreign_key_violation(&refused.unwrap_err()));

    id.scope(async || {
        let closed = Boekjaar::query()
            .order_by(Boekjaar::starts_on)
            .first_or_fail()
            .await?
            .id;
        assert_eq!(
            account("0510").await?.rgs_version,
            "3.9",
            "the refused move left nothing"
        );

        // An account of the other vereniging among the choices stays where it is.
        let chosen = HashMap::from([
            (theirs, "BEivBerBex".to_owned()),
            (account("0510").await?.id, "BEivBerBex".to_owned()),
            (account("0520").await?.id, "BEivBerBer".to_owned()),
            (account("0590").await?.id, "BEivOreRvh".to_owned()),
        ]);
        assert!(Account::move_to_rgs(&pen, NEXT, &chosen).await?.is_empty());
        let zaalhuur = account("4000").await?;
        assert_eq!(
            (zaalhuur.rgs_version.as_str(), zaalhuur.rgs_code.as_str()),
            (NEXT, "WBedHuiBex")
        );
        assert_eq!(account("0510").await?.rgs_code, "BEivBerBex");
        assert_eq!(version_of(open).await?, NEXT);
        assert_eq!(version_of(closed).await?, "3.9");
        assert_eq!(kept_code(closed, "4000").await?.as_deref(), Some("WBedHuiBeh"));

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
        let next = Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        assert_eq!(next.rgs_version, NEXT);

        Boekjaar::reopen(&pen, closed, "Late bon").await?;
        assert_eq!(
            version_of(closed).await?,
            NEXT,
            "a reopened boekjaar follows its accounts again"
        );
        Boekjaar::close(&pen, closed).await?;
        assert_eq!(kept_code(closed, "4000").await?.as_deref(), Some("WBedHuiBex"));

        Ok(())
    })
    .await?;

    other
        .scope(async || {
            let elders = account("4000").await?;
            assert_eq!(
                (elders.rgs_version.as_str(), elders.rgs_code.as_str()),
                ("3.9", "WBedHuiBeh")
            );
            Ok(())
        })
        .await
}

#[laravel::test]
async fn a_closed_boekjaar_never_changes_its_rgs_version(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    let closed = id
        .scope(async || {
            let closed = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::close(&pen, closed).await?;
            Ok(closed)
        })
        .await?;
    let changed = id
        .scope(async || {
            db::query!("UPDATE boekjaren SET rgs_version = {NEXT} WHERE id = {closed}")
                .update()
                .await
        })
        .await;
    assert!(changed.unwrap_err().to_string().contains("cannot change"));

    Ok(())
}

#[laravel::test]
async fn only_who_books_moves_the_accounts_and_only_to_a_mapped_release(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        let lid = member("lid").await?;
        let aspirant = member("aspirant").await?;
        give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
        for user in [&lid, &aspirant] {
            assert_forbidden(Account::move_to_rgs(user, NEXT, &HashMap::new()).await);
        }
        let unknown = Account::move_to_rgs(&pen, NEXT, &HashMap::new()).await;
        assert_eq!(
            unknown.unwrap_err().status(),
            404,
            "no mapping leads to a release not loaded"
        );

        Ok(())
    })
    .await
}
