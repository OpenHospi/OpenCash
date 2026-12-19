// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! How a Congressus sale invoice splits into the receivable, the btw per rate and the revenue per
//! rate, in cents (decisions 1 and 4 on #58).

use std::collections::BTreeMap;

use super::invoices::Item;
use super::money::Euros;

/// Ten-thousandths of a euro in a cent.
const PER_CENT: i128 = 100;
/// Ten-thousandths of a percent in a hundred percent.
const HUNDRED_PERCENT: i128 = 1_000_000;

/// Why an invoice cannot be proposed as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SplitError {
    #[error("the invoice has no lines")]
    NoItems,
    #[error("the lines add up to neither the price incl. nor the price excl. btw")]
    PricesDisagree,
    #[error("a line has a negative btw percentage")]
    NegativeRate,
    #[error("the amounts are too large to add up")]
    Overflow,
}

/// The part of an invoice at one btw percentage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    /// The percentage in ten-thousandths of a percent, as Congressus states it.
    pub percentage: Euros,
    pub btw: i64,
    pub revenue: i64,
}

/// An invoice in cents: the receivable equals the btw and the revenue of its rates together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub receivable: i64,
    pub rates: Vec<Rate>,
}

/// Splits an invoice.
///
/// The line prices include btw when quantity × price adds up to `price_inclusive_vat`, and
/// exclude it when they add up to `price_exclusive_vat`. The receivable is the price incl. btw in
/// cents. The btw of each rate is rounded once, half away from zero. Each rate's revenue is its net
/// amount rounded the same way, and the rate with the largest net amount takes what remains, so the
/// rates add up to the receivable exactly.
///
/// # Errors
///
/// Returns a [`SplitError`] for an invoice without lines, lines that match neither price, a
/// negative percentage, and amounts out of range.
// NOTE: Wet OB 1968 art. 8 lid 1 and art. 9: the btw is the tariff over the vergoeding, the price
// excl. btw; decision 4 on #58 (2026-12-18) rounds it once per rate and per invoice, and puts no
// difference on a rounding account.
pub fn split(items: &[Item], price_inclusive_vat: Euros, price_exclusive_vat: Euros) -> Result<Split, SplitError> {
    if items.is_empty() {
        return Err(SplitError::NoItems);
    }
    let mut sums: BTreeMap<i64, i128> = BTreeMap::new();
    for item in items {
        let percentage = item.vat_percentage.ten_thousandths();
        if percentage < 0 {
            return Err(SplitError::NegativeRate);
        }
        let amount = i128::from(item.quantity)
            .checked_mul(i128::from(item.price.ten_thousandths()))
            .ok_or(SplitError::Overflow)?;
        let sum = sums.entry(percentage).or_default();
        *sum = sum.checked_add(amount).ok_or(SplitError::Overflow)?;
    }
    let total = sums
        .values()
        .try_fold(0_i128, |total, sum| total.checked_add(*sum))
        .ok_or(SplitError::Overflow)?;
    let incl = i128::from(price_inclusive_vat.ten_thousandths());
    let excl = i128::from(price_exclusive_vat.ten_thousandths());
    let taxed = sums.iter().any(|(percentage, sum)| *percentage > 0 && *sum != 0);
    let inclusive = match (total == incl, total == excl) {
        (true, false) => true,
        (false, true) => false,
        // Without btw both prices are the same, and then no line may carry btw.
        (true, true) if !taxed => true,
        _ => return Err(SplitError::PricesDisagree),
    };

    // Each rate's btw and its net amount as a fraction of cents: (numerator, denominator).
    let mut parts = Vec::with_capacity(sums.len());
    for (percentage, sum) in sums {
        let rate = i128::from(percentage);
        let (btw, net) = if inclusive {
            let base = PER_CENT
                .checked_mul(HUNDRED_PERCENT + rate)
                .ok_or(SplitError::Overflow)?;
            (
                round(sum.checked_mul(rate).ok_or(SplitError::Overflow)?, base)?,
                round(sum.checked_mul(HUNDRED_PERCENT).ok_or(SplitError::Overflow)?, base)?,
            )
        } else {
            (
                round(
                    sum.checked_mul(rate).ok_or(SplitError::Overflow)?,
                    PER_CENT * HUNDRED_PERCENT,
                )?,
                round(sum, PER_CENT)?,
            )
        };
        parts.push((Euros::from_ten_thousandths(percentage), btw, net, sum.unsigned_abs()));
    }
    let receivable = round(incl, PER_CENT)?;
    let largest = parts
        .iter()
        .enumerate()
        .max_by_key(|(_, part)| part.3)
        .map(|(index, _)| index)
        .ok_or(SplitError::NoItems)?;
    let mut rest = receivable;
    for (index, (_, btw, net, _)) in parts.iter().enumerate() {
        rest = rest.checked_sub(*btw).ok_or(SplitError::Overflow)?;
        if index != largest {
            rest = rest.checked_sub(*net).ok_or(SplitError::Overflow)?;
        }
    }
    let rates = parts
        .into_iter()
        .enumerate()
        .map(|(index, (percentage, btw, net, _))| Rate {
            percentage,
            btw,
            revenue: if index == largest { rest } else { net },
        })
        .collect();

    Ok(Split { receivable, rates })
}

/// Divides by a positive `divisor` and rounds a half away from zero.
fn round(dividend: i128, divisor: i128) -> Result<i64, SplitError> {
    let magnitude = dividend
        .unsigned_abs()
        .checked_mul(2)
        .and_then(|twice| twice.checked_add(divisor.unsigned_abs()))
        .ok_or(SplitError::Overflow)?
        / (2 * divisor.unsigned_abs());
    let magnitude = i64::try_from(magnitude).map_err(|_| SplitError::Overflow)?;

    Ok(if dividend < 0 { -magnitude } else { magnitude })
}
