// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The simple types of the camt.053 schemas the reader reads.

use jiff::civil::Date;
use opencash_money::Amount;

use crate::error::{ErrorKind, ReadError};
use crate::xml::{El, Element};
use crate::{AccountNumber, BankAmount, CreditDebit, Iban};

/// Returns the text of a `MaxNText` element: 1 to `max` characters, white
/// space kept as the schema's `string` base keeps it.
pub fn text(el: El<'_>, max: usize) -> Result<String, ReadError> {
    let value = el.value()?;
    match value.chars().count() {
        0 => Err(el.error(ErrorKind::InvalidValue)),
        n if n > max => Err(el.error(ErrorKind::TooLong(max))),
        _ => Ok(value.to_owned()),
    }
}

/// Returns the optional text of a `MaxNText` element.
pub fn opt_text(el: Option<El<'_>>, max: usize) -> Result<Option<String>, ReadError> {
    el.map(|el| text(el, max)).transpose()
}

/// Returns the value of a code element that must be one of `codes`.
pub fn code<'t>(el: El<'t>, codes: &[&str]) -> Result<&'t str, ReadError> {
    let value = el.value()?;
    if codes.contains(&value) {
        Ok(value)
    } else {
        Err(el.error(ErrorKind::InvalidValue))
    }
}

/// Returns the value of an external code: 1 to 4 characters.
pub fn external_code(el: El<'_>) -> Result<String, ReadError> {
    text(el, 4)
}

/// Returns a `CreditDebitCode`.
pub fn credit_debit(el: El<'_>) -> Result<CreditDebit, ReadError> {
    match code(el, &["CRDT", "DBIT"])? {
        "CRDT" => Ok(CreditDebit::Credit),
        _ => Ok(CreditDebit::Debit),
    }
}

/// Returns an `xs:boolean`, after the schema's white-space collapse.
pub fn boolean(el: El<'_>) -> Result<bool, ReadError> {
    match collapse(el.value()?) {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(el.error(ErrorKind::InvalidValue)),
    }
}

/// Returns a `Max5NumericText` or `Max15NumericText`: 1 to `max` digits.
pub fn numeric(el: El<'_>, max: usize) -> Result<u64, ReadError> {
    let value = el.value()?;
    if !(1..=max).contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(el.error(ErrorKind::InvalidValue));
    }
    value.parse().map_err(|_| el.error(ErrorKind::InvalidValue))
}

/// Returns a `Number` (`xs:decimal` without fraction digits) that is not
/// negative.
pub fn number(el: El<'_>) -> Result<u64, ReadError> {
    let cents = decimal_cents(collapse(el.value()?), 0, false).map_err(|kind| el.error(kind))?;
    u64::try_from(cents / 100).map_err(|_| el.error(ErrorKind::InvalidValue))
}

/// Returns a euro amount of type `ActiveOrHistoricCurrencyAndAmount`.
///
/// # Errors
///
/// Refuses a currency other than `EUR`, and an amount the type or euro
/// cents cannot hold.
pub fn euro_amount(el: El<'_>) -> Result<Amount, ReadError> {
    let (currency, amount) = currency_amount(el)?;
    if currency != "EUR" {
        return Err(el.error(ErrorKind::NotEuro));
    }
    Ok(amount)
}

/// Returns the currency code and the amount of an
/// `ActiveOrHistoricCurrencyAndAmount`.
pub fn currency_amount(el: El<'_>) -> Result<(&str, Amount), ReadError> {
    let value = el.value_with(&["Ccy"])?;
    let currency = el.attribute("Ccy").ok_or_else(|| el.error(ErrorKind::Missing("Ccy")))?;
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(el.error(ErrorKind::InvalidValue));
    }
    // NOTE: ISO 4217 gives the euro two minor digits; the schema allows five.
    let cents = decimal_cents(collapse(value), 5, false).map_err(|kind| el.error(kind))?;
    let amount = Amount::new(cents).map_err(|_| el.error(ErrorKind::InvalidValue))?;
    Ok((currency, amount))
}

/// Returns a `DecimalNumber` (17 fraction digits allowed) as cents.
pub fn decimal(el: El<'_>, negative: bool) -> Result<i64, ReadError> {
    decimal_cents(collapse(el.value()?), 17, negative).map_err(|kind| el.error(kind))
}

/// Returns the amount and direction of an amount element and a
/// `CreditDebitCode` element.
pub fn bank_amount(amount: El<'_>, direction: El<'_>) -> Result<BankAmount, ReadError> {
    Ok(BankAmount {
        amount: euro_amount(amount)?,
        direction: credit_debit(direction)?,
    })
}

/// Parses an `xs:decimal` with at most `fraction` fraction digits and 18
/// digits in all into cents.
fn decimal_cents(value: &str, fraction: usize, negative: bool) -> Result<i64, ErrorKind> {
    let (minus, unsigned) = match value.as_bytes().first() {
        Some(b'-') => (true, value.get(1..).unwrap_or_default()),
        Some(b'+') => (false, value.get(1..).unwrap_or_default()),
        _ => (false, value),
    };
    let (whole, part) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    if whole.len().saturating_add(part.len()) == 0 || !digits(whole) || !digits(part) || part.len() > fraction {
        return Err(ErrorKind::InvalidValue);
    }
    let significant = whole
        .trim_start_matches('0')
        .len()
        .saturating_add(part.trim_end_matches('0').len());
    if significant > 18 {
        return Err(ErrorKind::InvalidValue);
    }
    if part.bytes().skip(2).any(|b| b != b'0') {
        return Err(ErrorKind::SubCent);
    }
    let cents_text = format!("{whole}{:0<2}", part.get(..2.min(part.len())).unwrap_or_default());
    let cents = cents_text.trim_start_matches('0');
    let cents: i64 = if cents.is_empty() {
        0
    } else {
        cents.parse().map_err(|_| ErrorKind::Overflow)?
    };
    match (minus, cents) {
        (_, 0) | (false, _) => Ok(cents),
        (true, _) if negative => Ok(cents.checked_neg().ok_or(ErrorKind::Overflow)?),
        (true, _) => Err(ErrorKind::InvalidValue),
    }
}

/// Returns the date of an `ISODate` or the date part of an `ISODateTime`.
pub fn date(el: El<'_>) -> Result<Date, ReadError> {
    let value = collapse(el.value()?);
    let parsed = match el.name() {
        "DtTm" | "CreDtTm" | "FrDtTm" | "ToDtTm" => date_time(value),
        _ => date_only(value),
    };
    parsed.ok_or_else(|| el.error(ErrorKind::InvalidValue))
}

/// Returns the date of a `DateAndDateTimeChoice`.
pub fn date_choice(el: El<'_>) -> Result<Date, ReadError> {
    date(el.choice(&[crate::xml::opt("Dt"), crate::xml::opt("DtTm")])?)
}

/// Parses `YYYY-MM-DD` with an optional time zone, as `xs:date` allows.
fn date_only(value: &str) -> Option<Date> {
    let (day, zone) = (value.get(..10)?, value.get(10..)?);
    time_zone(zone)?;
    calendar_date(day)
}

/// Parses `YYYY-MM-DDThh:mm:ss[.s+][zone]`, as `xs:dateTime` allows with a
/// four-digit year, and returns its date.
fn date_time(value: &str) -> Option<Date> {
    let (day, rest) = value.split_once('T')?;
    let time = rest.get(..8)?;
    let mut rest = rest.get(8..)?;
    let shape = time.bytes().enumerate().all(|(i, b)| {
        if i == 2 || i == 5 {
            b == b':'
        } else {
            b.is_ascii_digit()
        }
    });
    if !shape {
        return None;
    }
    let (hour, minute, second) = (time.get(..2)?, time.get(3..5)?, time.get(6..8)?);
    if hour > "23" || minute > "59" || second > "59" {
        return None;
    }
    if let Some(fraction) = rest.strip_prefix('.') {
        let end = fraction.find(|c: char| !c.is_ascii_digit()).unwrap_or(fraction.len());
        if end == 0 {
            return None;
        }
        rest = fraction.get(end..)?;
    }
    time_zone(rest)?;
    calendar_date(day)
}

fn calendar_date(day: &str) -> Option<Date> {
    let shape = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape {
        return None;
    }
    let year = day.get(..4)?.parse().ok()?;
    let month = day.get(5..7)?.parse().ok()?;
    let day = day.get(8..)?.parse().ok()?;
    Date::new(year, month, day).ok()
}

/// Accepts nothing, `Z`, or `+hh:mm` and `-hh:mm` up to 14:00.
fn time_zone(zone: &str) -> Option<()> {
    if zone.is_empty() || zone == "Z" {
        return Some(());
    }
    let bytes = zone.as_bytes();
    let shape = bytes.len() == 6
        && matches!(bytes.first(), Some(b'+' | b'-'))
        && bytes.get(3) == Some(&b':')
        && [1, 2, 4, 5]
            .iter()
            .all(|&i| bytes.get(i).is_some_and(u8::is_ascii_digit));
    let (hours, minutes) = (zone.get(1..3)?, zone.get(4..6)?);
    (shape && minutes <= "59" && (hours < "14" || (hours == "14" && minutes == "00"))).then_some(())
}

/// Strips the white space an `xs:decimal`, `xs:date` or `xs:boolean` value
/// may carry (XML Schema 1.0 part 2, `whiteSpace` collapse).
fn collapse(value: &str) -> &str {
    value.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

/// Returns an `AccountIdentification4Choice`: an IBAN, or another id with
/// its scheme.
pub fn account_number(el: El<'_>) -> Result<AccountNumber, ReadError> {
    use crate::xml::{one, opt};
    let chosen = el.choice(&[opt("IBAN"), opt("Othr")])?;
    if chosen.name() == "IBAN" {
        return Iban::parse(chosen.value()?)
            .map(AccountNumber::Iban)
            .map_err(|error| chosen.error(error.into()));
    }
    let other = chosen.fields(&[one("Id"), opt("SchmeNm"), opt("Issr")])?;
    let scheme = match other.opt("SchmeNm") {
        Some(scheme) => {
            let chosen = scheme.choice(&[opt("Cd"), opt("Prtry")])?;
            Some(if chosen.name() == "Cd" {
                external_code(chosen)?
            } else {
                text(chosen, 35)?
            })
        }
        None => None,
    };
    opt_text(other.opt("Issr"), 35)?;
    Ok(AccountNumber::Other {
        id: text(other.one("Id")?, 34)?,
        scheme,
    })
}

/// Checks a BIC against the pattern of the message version's type.
pub fn bic(el: El<'_>, v08: bool) -> Result<String, ReadError> {
    let value = el.value()?;
    let b = value.as_bytes();
    let class = |i: usize, f: fn(&u8) -> bool| b.get(i).is_some_and(f);
    let upper_or_digit = |c: &u8| c.is_ascii_uppercase() || c.is_ascii_digit();
    let fits = matches!(b.len(), 8 | 11)
        && (8..b.len()).all(|i| class(i, upper_or_digit))
        && if v08 {
            // BICFIDec2014Identifier: [A-Z0-9]{4}[A-Z]{2}[A-Z0-9]{2}([A-Z0-9]{3})?
            (0..4).all(|i| class(i, upper_or_digit))
                && (4..6).all(|i| class(i, u8::is_ascii_uppercase))
                && (6..8).all(|i| class(i, upper_or_digit))
        } else {
            // BICIdentifier: [A-Z]{6}[A-Z2-9][A-NP-Z0-9]([A-Z0-9]{3})?
            (0..6).all(|i| class(i, u8::is_ascii_uppercase))
                && class(6, |c| c.is_ascii_uppercase() || (b'2'..=b'9').contains(c))
                && class(7, |c| (c.is_ascii_uppercase() && *c != b'O') || c.is_ascii_digit())
        };
    if fits {
        Ok(value.to_owned())
    } else {
        Err(el.error(ErrorKind::InvalidValue))
    }
}
