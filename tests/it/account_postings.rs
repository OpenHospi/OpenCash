// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::{Account, AccountChange, Boekjaar, JournalEntry, JournalLine, Length, NewEntry, User};
use laravel::testing::prelude::*;
use laravel::validation::Sometimes;
use opencash_money::Side;

use super::journal::{ON, SOURCE, account, line, zaalhuur};
use super::verenigingen::vereniging;
use super::year_end::close_ticked;

/// Changes the account numbered `number` as the penningmeester.
async fn change_account(pen: &User, number: &str, change: AccountChange) -> laravel::Result<()> {
    let mut account = Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?;
    Account::change(pen, &mut account, change).await
}

fn disable() -> AccountChange {
    AccountChange {
        enabled: Sometimes::Present(false),
        ..AccountChange::default()
    }
}

fn move_to(rgs_code: &str) -> AccountChange {
    AccountChange {
        rgs_code: Sometimes::Present(rgs_code.to_owned()),
        ..AccountChange::default()
    }
}

fn refused_with(result: laravel::Result<()>, message: &str) {
    let error = result.unwrap_err().to_string();
    assert!(error.contains(message), "{error}");
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: postings stay readable on their account.
#[laravel::test]
async fn an_account_with_postings_is_never_deleted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;

    let deleted = a
        .scope(async || Account::query().filter(Account::number.eq("4000")).delete().await)
        .await
        .map(drop);
    refused_with(deleted, "has postings and is never deleted");
    let kept = a
        .scope(async || Account::query().filter(Account::number.eq("4000")).exists().await)
        .await?;
    assert!(kept);

    Ok(())
}

#[laravel::test]
async fn an_account_with_postings_keeps_its_side(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        // Without postings the penningmeester moves an account freely.
        change_account(&pen, "4010", move_to("BLimKasKas")).await?;
        change_account(&pen, "4010", move_to("WBedKanDru")).await?;
        JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await
    })
    .await?;

    for (number, rgs_code, side) in [("4000", "BLimKasKas", "W"), ("1000", "WBedKanDru", "B")] {
        let moved = a
            .scope(async || change_account(&pen, number, move_to(rgs_code)).await)
            .await;
        refused_with(moved, &format!("has postings and stays on the {side} side"));
    }
    a.scope(async || change_account(&pen, "4000", move_to("WBedKanDru")).await)
        .await
}

// NOTE: no specification governs this: our own design. A merge is a transfer entry, so the
// postings stay on the account they were made on.
#[laravel::test]
async fn an_account_is_disabled_only_without_a_balance_in_an_open_boekjaar(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await)
        .await?;
    let disabled = a.scope(async || change_account(&pen, "4000", disable()).await).await;
    refused_with(disabled, "has a balance in an open boekjaar");

    a.scope(async || {
        // Merging 4000 into 4010: one entry moves the balance, then 4000 is disabled.
        let merge = NewEntry::new(
            ON,
            "Samenvoegen 4000 in 4010".to_owned(),
            vec![
                line(account("4010").await?, Side::Debit, 1_000),
                line(account("4000").await?, Side::Credit, 1_000),
            ],
        )?;
        JournalEntry::post(&pen, SOURCE, merge).await?;
        change_account(&pen, "4000", disable()).await?;
        assert_eq!(lines_of_account("4000").await?, 2, "the postings stay on 4000");

        let first = Boekjaar::query().first_or_fail().await?.id;
        Boekjaar::open_next(&pen, Length::TwelveMonths).await?;
        close_ticked(&pen, first).await
    })
    .await?;

    // A balans account carries its balance into the next boekjaar; a result account does not.
    let disabled = a.scope(async || change_account(&pen, "1000", disable()).await).await;
    refused_with(disabled, "has a balance in an open boekjaar");
    a.scope(async || change_account(&pen, "4010", disable()).await).await
}

async fn lines_of_account(number: &str) -> laravel::Result<u64> {
    let account = account(number).await?;
    JournalLine::query()
        .filter(JournalLine::account_id.eq(account))
        .count()
        .await
}

// NOTE: BW 2:374 lid 1, second sentence: a voorziening may spread the costs of groot onderhoud
// over the boekjaren before it; 0600 and 4710 are off by default and one change turns them on.
#[laravel::test]
async fn the_voorziening_groot_onderhoud_can_be_enabled(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let enable = || AccountChange {
            enabled: Sometimes::Present(true),
            ..AccountChange::default()
        };
        for number in ["0600", "4710"] {
            let account = Account::query()
                .filter(Account::number.eq(number))
                .first_or_fail()
                .await?;
            assert!(!account.enabled, "{number} starts off");
            change_account(&pen, number, enable()).await?;
        }
        let dotatie = NewEntry::new(
            ON,
            "Dotatie groot onderhoud".to_owned(),
            vec![
                line(account("4710").await?, Side::Debit, 50_000),
                line(account("0600").await?, Side::Credit, 50_000),
            ],
        )?;
        JournalEntry::post(&pen, SOURCE, dotatie).await?;
        assert_eq!(lines_of_account("0600").await?, 1);

        Ok(())
    })
    .await
}
