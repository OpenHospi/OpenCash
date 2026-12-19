// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Property tests of the money arithmetic against an `i128` reference.

use std::num::{NonZeroI64, NonZeroU32};

use opencash_money::{Amount, Balance, Cents, Overflow, Side, Signed};
use proptest::prelude::*;

fn cents() -> impl Strategy<Value = Cents> {
    prop_oneof![
        (-i64::MAX..=i64::MAX),
        (-1_000_000_i64..=1_000_000),
        Just(i64::MAX),
        Just(-i64::MAX),
    ]
    .prop_map(|value| Cents::new(value).unwrap())
}

fn divisor() -> impl Strategy<Value = NonZeroI64> {
    prop_oneof![any::<i64>(), -1_000_i64..=1_000]
        .prop_filter_map("non-zero", NonZeroI64::new)
        .prop_filter("has a positive counterpart", |d| d.get() != i64::MIN)
}

fn in_range(value: i128) -> Result<Cents, Overflow> {
    if value.abs() <= i128::from(i64::MAX) {
        Ok(Cents::new(i64::try_from(value).unwrap()).unwrap())
    } else {
        Err(Overflow)
    }
}

proptest! {
    #[test]
    fn adds_exactly_or_reports_overflow(a in cents(), b in cents()) {
        let expected = in_range(i128::from(a.get()) + i128::from(b.get()));
        prop_assert_eq!(a.checked_add(b), expected);
    }

    #[test]
    fn subtracts_exactly_or_reports_overflow(a in cents(), b in cents()) {
        let expected = in_range(i128::from(a.get()) - i128::from(b.get()));
        prop_assert_eq!(a.checked_sub(b), expected);
    }

    #[test]
    fn half_away_rounding_is_symmetric(value in cents(), divisor in divisor()) {
        let rounded = value.div_round_half_away_from_zero(divisor).unwrap();
        let negated_divisor = NonZeroI64::new(-divisor.get()).unwrap();
        prop_assert_eq!(
            value.negated().div_round_half_away_from_zero(divisor),
            Ok(rounded.negated())
        );
        prop_assert_eq!(
            value.div_round_half_away_from_zero(negated_divisor),
            Ok(rounded.negated())
        );
    }

    #[test]
    fn half_away_rounding_picks_the_nearest_cent(value in cents(), divisor in divisor()) {
        let rounded = i128::from(value.div_round_half_away_from_zero(divisor).unwrap().get());
        let (value, divisor) = (i128::from(value.get()), i128::from(divisor.get()));
        let error = (2 * (value - rounded * divisor)).abs();
        prop_assert!(error <= divisor.abs(), "{rounded} is not the nearest cent");
        if error == divisor.abs() {
            prop_assert!((rounded * divisor).abs() > value.abs(), "a half cent was not rounded away from zero");
        }
    }

    #[test]
    fn ten_thousandths_round_as_a_division_by_a_hundred(value in cents()) {
        let hundred = NonZeroI64::new(100).unwrap();
        prop_assert_eq!(
            Cents::from_ten_thousandths(value.get()),
            value.div_round_half_away_from_zero(hundred).unwrap()
        );
    }

    #[test]
    fn split_parts_sum_to_the_whole(value in cents(), parts in 1_u32..=500) {
        let split: Vec<i128> = value
            .split(NonZeroU32::new(parts).unwrap())
            .map(|part| i128::from(part.get()))
            .collect();
        prop_assert_eq!(split.len(), usize::try_from(parts).unwrap());
        prop_assert_eq!(split.iter().sum::<i128>(), i128::from(value.get()));
        let largest = split.iter().map(|part| part.abs()).max().unwrap();
        let smallest = split.iter().map(|part| part.abs()).min().unwrap();
        prop_assert!(largest - smallest <= 1);
        prop_assert!(split.windows(2).all(|pair| pair[0].abs() >= pair[1].abs()));
        prop_assert!(split.iter().all(|part| *part == 0 || part.signum() == value.get().signum().into()));
    }

    #[test]
    fn a_booking_and_its_opposite_balance(start in cents(), size in 0_i64..=i64::MAX, debit in any::<bool>()) {
        let side = if debit { Side::Debit } else { Side::Credit };
        let amount = Amount::new(size).unwrap();
        let start_side = if start.get() < 0 { Side::Credit } else { Side::Debit };
        let start_balance = Balance::ZERO
            .checked_post(Signed::new(start_side, start.magnitude()))
            .unwrap();
        prop_assert_eq!(start_balance.cents(), start);
        if let Ok(after) = start_balance.checked_post(Signed::new(side, amount)) {
            let back = after.checked_post(Signed::new(side.opposite(), amount)).unwrap();
            prop_assert_eq!(back, start_balance);
        }
    }

    #[test]
    fn the_magnitude_never_overflows(value in cents()) {
        prop_assert_eq!(i128::from(value.magnitude().get()), i128::from(value.get()).abs());
    }
}
