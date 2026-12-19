// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::num::{NonZeroI64, NonZeroU32};

use opencash_money::{Amount, Balance, Cents, NegativeAmount, Overflow, Side, Signed};

fn cents(value: i64) -> Cents {
    Cents::new(value).unwrap()
}

fn amount(value: i64) -> Amount {
    Amount::new(value).unwrap()
}

fn divided(value: i64, divisor: i64) -> i64 {
    cents(value)
        .div_round_half_away_from_zero(NonZeroI64::new(divisor).unwrap())
        .unwrap()
        .get()
}

fn split(value: i64, parts: u32) -> Vec<i64> {
    cents(value)
        .split(NonZeroU32::new(parts).unwrap())
        .map(Cents::get)
        .collect()
}

#[test]
fn refuses_i64_min() {
    assert_eq!(Cents::new(i64::MIN), Err(Overflow));
    assert_eq!(Cents::MIN.get(), -i64::MAX);
}

#[test]
fn refuses_a_sum_beyond_the_range() {
    assert_eq!(Cents::MAX.checked_add(cents(1)), Err(Overflow));
    assert_eq!(Cents::MIN.checked_sub(cents(1)), Err(Overflow));
    assert_eq!(Cents::MIN.checked_add(cents(-1)), Err(Overflow));
    assert_eq!(cents(-1).checked_sub(Cents::MAX), Err(Overflow));
    assert_eq!(Cents::ZERO.checked_sub(Cents::MAX), Ok(Cents::MIN));
}

#[test]
fn rounds_a_half_cent_away_from_zero() {
    assert_eq!(divided(250, 100), 3);
    assert_eq!(divided(-250, 100), -3);
    assert_eq!(divided(250, -100), -3);
    assert_eq!(divided(-250, -100), 3);
    assert_eq!(divided(249, 100), 2);
    assert_eq!(divided(251, 100), 3);
    assert_eq!(divided(-249, 100), -2);
    assert_eq!(divided(5, 3), 2);
    assert_eq!(divided(4, 3), 1);
    assert_eq!(divided(i64::MAX, 2), 4_611_686_018_427_387_904);
    assert_eq!(divided(-i64::MAX, 1), -i64::MAX);
    assert_eq!(divided(i64::MAX, -1), -i64::MAX);
    assert_eq!(divided(i64::MAX, i64::MAX), 1);
    assert_eq!(divided(9_223_372_036_854_775_806, i64::MAX), 1);
    assert_eq!(divided(4_611_686_018_427_387_903, i64::MAX), 0);
}

#[test]
fn gives_the_remainder_to_the_first_parts() {
    assert_eq!(split(100, 3), [34, 33, 33]);
    assert_eq!(split(-100, 3), [-34, -33, -33]);
    assert_eq!(split(2, 3), [1, 1, 0]);
    assert_eq!(split(0, 2), [0, 0]);
    assert_eq!(split(7, 1), [7]);
    assert_eq!(
        split(i64::MAX, 2),
        [4_611_686_018_427_387_904, 4_611_686_018_427_387_903]
    );
}

#[test]
fn refuses_a_negative_amount() {
    assert_eq!(Amount::new(-1), Err(NegativeAmount));
    assert_eq!(Amount::new(i64::MIN), Err(NegativeAmount));
    assert_eq!(Amount::try_from(cents(-1)), Err(NegativeAmount));
    assert_eq!(Amount::try_from(cents(0)), Ok(Amount::ZERO));
}

#[test]
fn books_debit_positive_and_credit_negative() {
    assert_eq!(Signed::new(Side::Debit, amount(500)).cents(), cents(500));
    assert_eq!(Signed::new(Side::Credit, amount(500)).cents(), cents(-500));
    assert_eq!(Side::Debit.opposite(), Side::Credit);
    assert_eq!(Side::Credit.opposite(), Side::Debit);
}

#[test]
fn balances_when_debits_equal_credits() {
    let balance = [
        Signed::new(Side::Debit, amount(1_000)),
        Signed::new(Side::Credit, amount(600)),
        Signed::new(Side::Credit, amount(400)),
    ]
    .into_iter()
    .try_fold(Balance::ZERO, Balance::checked_post)
    .unwrap();
    assert!(balance.is_zero());
    assert_eq!(balance.side(), None);
}

#[test]
fn reports_the_side_and_size_of_a_balance() {
    let debit = Balance::ZERO
        .checked_post(Signed::new(Side::Debit, amount(300)))
        .unwrap();
    assert_eq!((debit.side(), debit.amount()), (Some(Side::Debit), amount(300)));
    let credit = debit.checked_post(Signed::new(Side::Credit, amount(500))).unwrap();
    assert_eq!((credit.side(), credit.amount()), (Some(Side::Credit), amount(200)));
    assert_eq!(credit.cents(), cents(-200));
}

#[test]
fn refuses_a_balance_beyond_the_range() {
    let full = Balance::ZERO
        .checked_post(Signed::new(Side::Credit, amount(i64::MAX)))
        .unwrap();
    assert_eq!(full.amount(), amount(i64::MAX));
    assert_eq!(full.checked_post(Signed::new(Side::Credit, amount(1))), Err(Overflow));
}

#[test]
fn cents_become_exact_decimal_euros() {
    assert_eq!(cents(0).decimal(), "0.00");
    assert_eq!(cents(5).decimal(), "0.05");
    assert_eq!(cents(-5).decimal(), "-0.05");
    assert_eq!(cents(123_456).decimal(), "1234.56");
    assert_eq!(Cents::MIN.decimal(), "-92233720368547758.07");
    assert_eq!(Cents::MAX.decimal(), "92233720368547758.07");
}

#[test]
fn groups_the_euro_digits_by_three() {
    assert_eq!(cents(123_456_789).grouped(Some('.'), ','), "1.234.567,89");
    assert_eq!(cents(-5).grouped(Some('.'), ','), "-0,05");
    assert_eq!(cents(100_000).grouped(Some(','), '.'), "1,000.00");
    assert_eq!(cents(99_900).grouped(Some(','), '.'), "999.00");
}

// NOTE: docs/ARCHITECTURE.md 5.1 "Afronden en aftrekbare btw": half a cent away from zero. The
// Mollie settlement and the Congressus invoices rounded with two copies; these are both their cases.
#[test]
fn rounds_ten_thousandths_half_a_cent_away_from_zero() {
    for (ten_thousandths, expected) in [
        (31_460, 315),
        (31_449, 314),
        (31_450, 315),
        (-31_450, -315),
        (-31_449, -314),
        (0, 0),
        (49, 0),
        (50, 1),
        (-50, -1),
        (i64::MAX, 92_233_720_368_547_758),
        (i64::MIN, -92_233_720_368_547_758),
    ] {
        assert_eq!(
            Cents::from_ten_thousandths(ten_thousandths).get(),
            expected,
            "{ten_thousandths}"
        );
    }
}

#[test]
fn reads_digits_at_a_scale_exactly() {
    use opencash_money::scaled;

    assert_eq!(scaled("12", "5", 4), Some(125_000));
    assert_eq!(scaled("", "05", 2), Some(5));
    assert_eq!(scaled("0", "", 2), Some(0));
    assert_eq!(scaled("922337203685477", "5807", 4), Some(i64::MAX));
    assert_eq!(scaled("922337203685477", "5808", 4), None, "beyond i64");
    assert_eq!(scaled("1", "123", 2), None, "a fraction longer than the scale");
    assert_eq!(scaled("1a", "", 2), None);
    assert_eq!(scaled("-1", "", 2), None, "the sign is the caller's");
}
