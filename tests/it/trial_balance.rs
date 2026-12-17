// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use app::models::{AccountId, JournalEntry, NewEntry, NewLine};
use laravel::db;
use laravel::testing::prelude::*;
use opencash_money::Side;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

use super::database::check_now;
use super::journal::{ON, SOURCE, account, line};
use super::verenigingen::vereniging;

/// Random entries: lines on four accounts, and whether to add the line that balances them.
fn random_lines() -> impl Strategy<Value = (Vec<(usize, i64)>, usize, bool)> {
    let cents = prop_oneof![-1_000_000_000_i64..=-1, 1..=1_000_000_000_i64];

    (
        prop::collection::vec((0..4_usize, cents), 1..6),
        0..4_usize,
        any::<bool>(),
    )
}

/// Turns random lines into lines of `accounts`, with the balancing line when `balance` asks.
fn new_lines(accounts: &[AccountId; 4], (lines, last, balance): &(Vec<(usize, i64)>, usize, bool)) -> Vec<NewLine> {
    let mut lines = lines.clone();
    let total: i64 = lines.iter().map(|(_, cents)| cents).sum();
    if *balance && total != 0 {
        lines.push((*last, -total));
    }
    lines
        .into_iter()
        .map(|(at, cents)| {
            let side = if cents > 0 { Side::Debit } else { Side::Credit };
            line(accounts[at], side, cents.abs())
        })
        .collect()
}

proptest! {
    #[test]
    fn an_entry_is_accepted_exactly_when_it_balances(lines in random_lines()) {
        let accounts = ["1", "2", "3", "4"].map(|id| id.parse().expect("an id"));
        let lines = new_lines(&accounts, &lines);
        let total: i64 = lines.iter().map(|l| l.booking.cents().get()).sum();

        prop_assert_eq!(NewEntry::new(ON, "x".to_owned(), lines).is_ok(), total == 0);
    }
}

/// Posts random entries and reads the trial balance back from the database.
#[laravel::test]
async fn the_trial_balance_always_sums_to_zero(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut runner = TestRunner::default();

    a.scope(async || {
        let accounts = [
            account("1000").await?,
            account("1100").await?,
            account("4000").await?,
            account("4010").await?,
        ];
        let mut expected = HashMap::<AccountId, i64>::new();
        for _ in 0..32 {
            let sample = random_lines().new_tree(&mut runner).expect("a sample").current();
            let lines = new_lines(&accounts, &sample);
            let Ok(entry) = NewEntry::new(ON, "Willekeurig".to_owned(), lines.clone()) else {
                assert!(!sample.2, "a balanced entry is accepted");
                continue;
            };
            JournalEntry::post(&pen, SOURCE, entry).await?;
            for l in &lines {
                *expected.entry(l.account).or_default() += l.booking.cents().get();
            }
        }
        check_now().await?;

        let trial = db::query!("SELECT account_id, sum(amount)::bigint FROM journal_lines GROUP BY account_id")
            .select_as::<(AccountId, i64)>()
            .await?;
        let trial: HashMap<_, _> = trial.into_iter().filter(|(_, total)| *total != 0).collect();
        expected.retain(|_, total| *total != 0);
        assert_eq!(trial, expected);
        assert_eq!(trial.values().sum::<i64>(), 0);

        Ok(())
    })
    .await
}
