// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Any input reads to a bank file or a typed refusal, never a panic; a file
//! that reads holds balanced statements and line keys that round-trip.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencash_bank::{BalanceKind, LineKey, read_camt053};

fuzz_target!(|data: &[u8]| {
    let Ok(file) = read_camt053(data) else { return };
    for statement in &file.statements {
        let booked = |kinds: &[BalanceKind]| {
            statement
                .balances
                .iter()
                .find(|b| kinds.contains(&b.kind))
                .map(|b| b.amount.cents().get())
        };
        let opening = booked(&[BalanceKind::OpeningBooked, BalanceKind::PreviouslyClosedBooked]).unwrap();
        let closing = booked(&[BalanceKind::ClosingBooked]).unwrap();
        let moved: i128 = statement
            .transactions
            .iter()
            .map(|t| i128::from(t.amount.cents().get()))
            .sum();
        assert_eq!(i128::from(opening) + moved, i128::from(closing));
        for transaction in &statement.transactions {
            assert_eq!(
                LineKey::from_stored(&transaction.key.to_stored()).as_ref(),
                Ok(&transaction.key)
            );
        }
    }
});
