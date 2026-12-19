// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Matching a bank line to the Congressus sale invoices it collects by direct debit or returns as
//! a storno (#698).

use laravel::time::civil::Date;

/// A booked invoice a bank line may collect or return.
#[derive(Debug)]
pub struct Candidate {
    pub number: Option<String>,
    /// The amount incl. btw in cents.
    pub receivable: i64,
    /// What bank lines collected of it so far, storno subtracted, in cents.
    pub collected: i64,
    /// Whether Congressus collects it by direct debit.
    pub direct_debit: bool,
    /// The day and cents of each payment Congressus recorded on it.
    pub payments: Vec<(Date, i64)>,
}

impl Candidate {
    fn open(&self) -> i64 {
        self.receivable.saturating_sub(self.collected)
    }
}

/// A waiting bank line: its amount, credit positive, its date and its texts.
#[derive(Debug)]
pub struct Line<'a> {
    pub cents: i64,
    pub booked_on: Date,
    /// The remittance and the end-to-end ids.
    pub texts: &'a [&'a str],
    /// Whether the bank marks the line as a reversal or gives a return reason.
    pub returned: bool,
}

/// Whether a line collects invoices or returns them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Collection,
    Storno,
}

/// The invoices a line collects or returns, by their index in the candidates, with the cents of
/// each, and what the line differs from their sum. Only a match without a difference is booked.
#[derive(Debug, PartialEq, Eq)]
pub struct Matched {
    pub kind: Kind,
    pub parts: Vec<(usize, i64)>,
    pub difference: i64,
}

/// Whether `text` names `number` as a whole: no letter or digit right before or after it.
#[must_use]
pub fn mentions(text: &str, number: &str) -> bool {
    if number.trim().is_empty() {
        return false;
    }
    text.match_indices(number).any(|(at, _)| {
        let before = text.get(..at).and_then(|head| head.chars().next_back());
        let after = text.get(at + number.len()..).and_then(|tail| tail.chars().next());
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Matches `line` to the invoices it pays or returns.
///
/// Money in that names invoices by number collects what they have open; money in that names none
/// collects the direct-debit invoices whose payments of one day before the line sum to it exactly,
/// when one day does. Money out that the bank marks as returned and names invoices returns what was
/// collected of them.
#[must_use]
pub fn match_line(line: &Line<'_>, candidates: &[Candidate]) -> Option<Matched> {
    let named = |candidate: &Candidate| {
        candidate
            .number
            .as_deref()
            .is_some_and(|number| line.texts.iter().any(|text| mentions(text, number)))
    };
    let (kind, parts): (Kind, Vec<(usize, i64)>) = if line.cents > 0 && !line.returned {
        let parts: Vec<_> = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.open() > 0 && named(candidate))
            .map(|(index, candidate)| (index, candidate.open()))
            .collect();
        if parts.is_empty() {
            return batch(line, candidates);
        }
        (Kind::Collection, parts)
    } else if line.cents < 0 && line.returned {
        let parts: Vec<_> = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.collected > 0 && named(candidate))
            .map(|(index, candidate)| (index, candidate.collected))
            .collect();
        if parts.is_empty() {
            return None;
        }
        (Kind::Storno, parts)
    } else {
        return None;
    };
    let total = parts
        .iter()
        .try_fold(0_i64, |sum, (_, cents)| sum.checked_add(*cents))?;

    Some(Matched {
        kind,
        parts,
        difference: line.cents.checked_abs()?.checked_sub(total)?,
    })
}

/// A batch the bank books as one amount: the direct-debit payments of the one day before the line
/// whose sum is the line's amount.
fn batch(line: &Line<'_>, candidates: &[Candidate]) -> Option<Matched> {
    let mut days: Vec<Date> = candidates
        .iter()
        .filter(|candidate| candidate.direct_debit && candidate.open() > 0)
        .flat_map(|candidate| candidate.payments.iter().map(|(day, _)| *day))
        .filter(|day| *day <= line.booked_on)
        .collect();
    days.sort_unstable();
    days.dedup();
    let mut found = days.into_iter().filter_map(|day| {
        let parts: Vec<(usize, i64)> = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.direct_debit && candidate.open() > 0)
            .filter_map(|(index, candidate)| {
                let paid = candidate
                    .payments
                    .iter()
                    .filter(|(on, cents)| *on == day && *cents > 0)
                    .try_fold(0_i64, |sum, (_, cents)| sum.checked_add(*cents))?;
                (paid > 0 && paid <= candidate.open()).then_some((index, paid))
            })
            .collect();
        let total = parts
            .iter()
            .try_fold(0_i64, |sum, (_, cents)| sum.checked_add(*cents))?;
        (total == line.cents).then_some(parts)
    });
    let parts = found.next()?;
    if found.next().is_some() {
        return None;
    }

    Some(Matched {
        kind: Kind::Collection,
        parts,
        difference: 0,
    })
}
