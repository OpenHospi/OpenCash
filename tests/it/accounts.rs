// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{
    Account, AccountChange, AuditAction, AuditRecord, Grant, Kostenplaats, NewAccount, Role, ShowWhen, Vereniging,
};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::validation::Sometimes;
use serde::Deserialize;

use crate::database::check_now;
use crate::verenigingen::{assert_forbidden, give_role, member, vereniging};

#[derive(Deserialize)]
struct DefaultRow {
    #[serde(rename = "Nummer")]
    number: String,
    #[serde(rename = "Naam (NL)")]
    name: String,
    #[serde(rename = "Name (EN)")]
    name_en: String,
    #[serde(rename = "RGS code")]
    rgs_code: String,
    #[serde(rename = "B/W")]
    side: String,
    #[serde(rename = "D/C")]
    debit_credit: String,
    #[serde(rename = "Voorwaarde")]
    show_when: ShowWhen,
    #[serde(rename = "Standaard aan")]
    on: String,
}

fn default_rows() -> Vec<DefaultRow> {
    csv::Reader::from_reader(include_str!("../../docs/research/default-chart-of-accounts.csv").as_bytes())
        .into_deserialize()
        .collect::<Result<_, _>>()
        .expect("the default list parses")
}

fn new_account(number: &str, rgs_code: &str) -> NewAccount {
    NewAccount {
        number: number.to_owned(),
        name: "Eigen rekening".to_owned(),
        name_en: "Own account".to_owned(),
        rgs_code: rgs_code.to_owned(),
        kostenplaats_id: None,
    }
}

async fn account(number: &str) -> laravel::Result<Account> {
    Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await
}

async fn numbers() -> laravel::Result<Vec<String>> {
    Account::query().order_by(Account::number).pluck(Account::number).await
}

fn is_check_violation(error: &laravel::Error) -> bool {
    error.to_string().contains("check constraint")
}

#[laravel::test]
async fn a_new_vereniging_gets_the_default_chart(app: Application) -> laravel::Result<()> {
    let (id, _) = vereniging(&app, "Synthetica").await?;
    let rows = default_rows();

    id.scope(async || {
        let accounts = Account::query().order_by(Account::number).get().await?;
        assert_eq!(accounts.len(), 86);
        assert_eq!(accounts.iter().filter(|account| account.enabled).count(), 73);
        for (account, row) in accounts.iter().zip(&rows) {
            let (name, name_en) = account.names().await?;
            assert_eq!(
                (&account.number, &name, &name_en, &account.rgs_code),
                (&row.number, &row.name, &row.name_en, &row.rgs_code)
            );
            assert_eq!(account.show_when, row.show_when, "{}", row.number);
            assert_eq!(account.enabled, row.on == "ja", "{}", row.number);
            assert_eq!(account.rgs_version, "3.9");
        }

        Ok(())
    })
    .await
}

// NOTE: the same rules as scripts/rgs/check-default-chart.py, against the codes loaded from the
// RGS 3.9 workbook: the code is active and bookable, and D/C and the side match the sheet.
#[laravel::test]
async fn every_default_row_matches_the_rgs_sheet(_app: Application) -> laravel::Result<()> {
    for row in default_rows() {
        let code = &row.rgs_code;
        let found =
            db::query!("SELECT debit_credit::text FROM rgs_codes WHERE version = '3.9' AND code = {code} AND bookable")
                .scalar::<String>()
                .await?;
        assert_eq!(found.as_ref(), Some(&row.debit_credit), "{}", row.number);
        assert!(code.starts_with(&row.side), "{}", row.number);
        assert!(["ja", "nee"].contains(&row.on.as_str()), "{}", row.number);
    }

    Ok(())
}

// NOTE: the decimal rubrieken of docs/ARCHITECTURE.md 4.8: rubriek 7 holds only inkoopwaarde.
#[laravel::test]
async fn the_default_list_follows_the_rubrieken(app: Application) -> laravel::Result<()> {
    let (id, _) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        for account in Account::query().get().await? {
            assert!(
                Account::fits_side(&account.number, &account.rgs_code),
                "{}",
                account.number
            );
            if account.number.starts_with('7') {
                assert!(account.rgs_code.starts_with("WKpr"), "{}", account.number);
            }
        }

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_full_rgs_sheet_is_loaded_and_read_only(_app: Application) -> laravel::Result<()> {
    let total = db::query!("SELECT count(*) FROM rgs_codes WHERE version = '3.9'")
        .scalar::<i64>()
        .await?;
    assert_eq!(total, Some(5386));
    // Contributie, donaties, sponsoring, subsidies and bestemmingsreserves are not in the MKB sheet.
    for code in [
        "WOvbSgbBvlBvl",
        "WOvbSgbBvdBvd",
        "WOvbSpdSpd",
        "WOvbOrsOsuSoo",
        "BEivBerBer",
    ] {
        let found = db::query!("SELECT bookable FROM rgs_codes WHERE code = {code}")
            .scalar::<bool>()
            .await?;
        assert_eq!(found, Some(true), "{code}");
    }
    for (code, omslag) in [
        ("BVorTusTon", "BSchTusTon"),
        ("BVorOvrRcb", "BSchOvsRcb"),
        ("WFbeRlmRlm", "WFbeOrlRkb"),
    ] {
        let found = db::query!("SELECT omslagcode FROM rgs_codes WHERE code = {code}")
            .scalar::<String>()
            .await?;
        assert_eq!(found.as_deref(), Some(omslag), "{code}");
    }
    // Every code carries the workbook's Omschrijving, whole when it holds a comma.
    let undescribed = db::query!("SELECT count(*) FROM rgs_codes WHERE description = ''")
        .scalar::<i64>()
        .await?;
    assert_eq!(undescribed, Some(0));
    let description = db::query!("SELECT description FROM rgs_codes WHERE code = 'WBedHuiGwe'")
        .scalar::<String>()
        .await?;
    assert_eq!(description.as_deref(), Some("Gas,water en elektra (algemeen)"));
    let parent = db::query!("SELECT parent FROM rgs_codes WHERE code = 'BLimBanRbaBg10'")
        .scalar::<String>()
        .await?;
    assert_eq!(parent.as_deref(), Some("BLimBanRba"));

    let written = db::query!("UPDATE rgs_codes SET bookable = true WHERE code = 'BIva'")
        .update()
        .await?;
    assert_eq!(written, 0);
    let inserted = db::query!("INSERT INTO rgs_codes (version, code, level, bookable) VALUES ('3.9', 'BX', 2, true)")
        .insert()
        .await;
    assert!(inserted.unwrap_err().to_string().contains("row-level security"));

    Ok(())
}

#[laravel::test]
async fn an_account_needs_a_bookable_rgs_code(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        // A group, an unknown code, an inactive code and a W code with children.
        for code in ["BIva", "BNope", "BIvaKouCuh", "WBedHuiOhv"] {
            let added = id
                .scope(async || Account::add(&pen, new_account("4060", code)).await)
                .await;
            assert!(db::is_foreign_key_violation(&added.unwrap_err()), "{code}");
        }
        let added = Account::add(&pen, new_account("4060", "WBedHuiOhvOhv")).await?;
        assert!(added.enabled);
        assert_eq!(added.show_when, ShowWhen::Always);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn an_account_number_is_digits_of_one_length_and_unique(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        // 1120 Depositorekening is off by default and still holds its number.
        assert!(!account("1120").await?.enabled);
        for number in ["8000", "1120"] {
            let added = id
                .scope(async || Account::add(&pen, new_account(number, "BLimKasKas")).await)
                .await;
            assert!(db::is_unique_violation(&added.unwrap_err()), "{number}");
        }
        for number in ["A100", "100", "10000", "80.1", "", "１０００"] {
            let added = id
                .scope(async || Account::add(&pen, new_account(number, "BLimKasKas")).await)
                .await;
            assert!(is_check_violation(&added.unwrap_err()), "{number}");
        }
        Account::add(&pen, new_account("1010", "BLimKasKas")).await?;

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_longer_length_renumbers_every_account(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;

    a.scope(async || {
        for length in [3, 7] {
            let refused = Vereniging::lengthen_account_numbers(&pen, length).await;
            assert_eq!(refused.unwrap_err().status(), 422, "{length}");
        }
        let kas = account("1000").await?.id;
        Vereniging::lengthen_account_numbers(&pen, 6).await?;
        assert_eq!(Account::find_or_fail(kas).await?.number, "100000");
        assert!(numbers().await?.iter().all(|number| number.len() == 6));
        assert_eq!(
            Vereniging::lengthen_account_numbers(&pen, 5)
                .await
                .unwrap_err()
                .status(),
            422,
            "shorter numbers could collide"
        );
        let added = a
            .scope(async || Account::add(&pen, new_account("1010", "BLimKasKas")).await)
            .await;
        assert!(is_check_violation(&added.unwrap_err()));
        Account::add(&pen, new_account("101000", "BLimKasKas")).await?;

        Ok(())
    })
    .await?;

    // The numbers and the vereniging's length only change together.
    for accounts_only in [true, false] {
        let committed = b
            .scope(async || {
                if accounts_only {
                    db::query!("UPDATE accounts SET number = number || '0', number_length = 5")
                        .update()
                        .await?;
                } else {
                    db::query!("UPDATE verenigingen SET account_number_length = 5")
                        .update()
                        .await?;
                }
                check_now().await
            })
            .await;
        assert!(db::is_foreign_key_violation(&committed.unwrap_err()), "{accounts_only}");
    }

    b.scope(async || {
        assert!(numbers().await?.iter().all(|number| number.len() == 4));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_penningmeester_renames_translates_renumbers_and_disables(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        let mut almanak = account("4310").await?;
        let taken = id
            .scope(async || {
                let change = AccountChange {
                    number: Sometimes::Present("4320".to_owned()),
                    ..AccountChange::default()
                };
                Account::change(&pen, &mut almanak, change).await
            })
            .await
            .unwrap_err();
        assert!(db::is_unique_violation(&taken), "4320 is taken");
        let mut almanak = Account::find_or_fail(almanak.id).await?;
        Account::change(
            &pen,
            &mut almanak,
            AccountChange {
                number: Sometimes::Present("4315".to_owned()),
                name: Sometimes::Present("Jaarboek".to_owned()),
                name_en: Sometimes::Present("Yearbook".to_owned()),
                rgs_code: Sometimes::Present("WBedKanDru".to_owned()),
                enabled: Sometimes::Present(false),
                ..AccountChange::default()
            },
        )
        .await?;
        let stored = Account::find_or_fail(almanak.id).await?;
        let (name, name_en) = stored.names().await?;
        assert_eq!(
            (stored.number.as_str(), name.as_str(), name_en.as_str(), stored.enabled),
            ("4315", "Jaarboek", "Yearbook", false)
        );
        let changes = AuditRecord::query()
            .filter(AuditRecord::action.eq(AuditAction::AccountChanged))
            .filter(AuditRecord::subject_id.eq(i64::from(almanak.id)))
            .count()
            .await?;
        assert_eq!(changes, 1, "the change is in the audit log, the refused one is not");

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: a kostenplaats's own kas or bank account is an account of the
// vereniging linked to the kostenplaats.
#[laravel::test]
async fn only_a_kas_or_bank_account_belongs_to_a_kostenplaats(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    let feest_b = b.scope(async || Kostenplaats::seed(b, 200, "Feest").await).await?.id;

    a.scope(async || {
        let feest = Kostenplaats::seed(a, 200, "Feest").await?.id;
        let barkas = Account::add(
            &pen,
            NewAccount {
                kostenplaats_id: Some(feest),
                ..new_account("1010", "BLimKasKas")
            },
        )
        .await?;
        assert_eq!(barkas.kostenplaats_id, Some(feest));

        let cost = a
            .scope(async || {
                let account = NewAccount {
                    kostenplaats_id: Some(feest),
                    ..new_account("4060", "WBedAlkOal")
                };
                Account::add(&pen, account).await
            })
            .await;
        assert!(is_check_violation(&cost.unwrap_err()));
        let foreign = a
            .scope(async || {
                let account = NewAccount {
                    kostenplaats_id: Some(feest_b),
                    ..new_account("1020", "BLimKasKas")
                };
                Account::add(&pen, account).await
            })
            .await;
        assert!(db::is_foreign_key_violation(&foreign.unwrap_err()));

        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.8: the rubrieken are a custom without a norm, so a mismatch warns.
#[laravel::test]
async fn a_first_digit_off_its_side_is_stored_with_a_warning(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        for (number, code) in [("1990", "WBedAlkOal"), ("4990", "BLimKasKas")] {
            let odd = Account::add(&pen, new_account(number, code)).await?;
            assert!(!Account::fits_side(&odd.number, &odd.rgs_code), "{number}");
        }
        let kas = account("1000").await?;
        assert!(Account::fits_side(&kas.number, &kas.rgs_code));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_the_penningmeester_changes_the_chart(app: Application) -> laravel::Result<()> {
    let (id, pen) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        let mut kas = account("1000").await?;
        let booking = member("booking").await?;
        give_role(&pen, booking.id, Grant::Bestuur).await?;
        Role::set_may_book(&pen, booking.id, true).await?;
        assert_forbidden(Account::add(&booking, new_account("1010", "BLimKasKas")).await);
        assert_forbidden(Account::change(&booking, &mut kas, AccountChange::default()).await);
        assert_forbidden(Vereniging::lengthen_account_numbers(&booking, 5).await);
        for (name, grant) in [
            ("bestuurslid", Grant::Bestuur),
            (
                "kascommissie",
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            ),
            ("aspirant", Grant::AspirantPenningmeester),
        ] {
            let holder = member(name).await?;
            give_role(&pen, holder.id, grant).await?;
            assert_forbidden(Account::add(&holder, new_account("1010", "BLimKasKas")).await);
            assert_forbidden(Account::change(&holder, &mut kas, AccountChange::default()).await);
            assert_forbidden(Vereniging::lengthen_account_numbers(&holder, 5).await);
        }
        assert_forbidden(Account::add(&member("nobody").await?, new_account("1010", "BLimKasKas")).await);
        assert_eq!(numbers().await?.len(), 86);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_vereniging_cannot_reach_the_accounts_of_another(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, _) = vereniging(&app, "B").await?;
    let mut kas_b = b.scope(async || account("1000").await).await?;

    a.scope(async || {
        assert!(Account::find(kas_b.id).await?.is_none());
        let refused = Account::change(
            &pen_a,
            &mut kas_b,
            AccountChange {
                name: Sometimes::Present("Changed".to_owned()),
                ..AccountChange::default()
            },
        )
        .await;
        assert_eq!(refused.unwrap_err().status(), 404);
        Vereniging::lengthen_account_numbers(&pen_a, 5).await?;

        Ok(())
    })
    .await?;

    b.scope(async || {
        let kas = account("1000").await?;
        assert_eq!(kas.names().await?.0, "Kas");
        assert_eq!(Account::query().count().await?, 86);

        Ok(())
    })
    .await
}

/// A name can hold a person's name (a loan to a member), so it is stored encrypted and bound to its
/// row: a name moved to another account no longer decrypts.
#[laravel::test]
async fn account_names_are_stored_encrypted_under_the_vereniging_key(app: Application) -> laravel::Result<()> {
    let (id, _) = vereniging(&app, "Synthetica").await?;

    id.scope(async || {
        let plaintext = db::query!(
            "SELECT count(*) FROM accounts
             WHERE position(convert_to('Kas', 'UTF8') IN name) > 0
                OR position(convert_to('Cash', 'UTF8') IN name_en) > 0"
        )
        .scalar::<i64>()
        .await?;
        assert_eq!(plaintext, Some(0));

        let kas = account("1000").await?;
        assert_eq!(kas.names().await?, ("Kas".to_owned(), "Cash".to_owned()));
        let mut bank = account("1100").await?;
        bank.name = kas.name;
        assert!(bank.names().await.is_err(), "a name is bound to its account");

        Ok(())
    })
    .await
}
