// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A booked transaction as Ponto Connect lists it, read into the bank line OpenCash stores.

use jiff::Timestamp;
use jiff::civil::Date;
use opencash_bank::{
    AccountNumber, BankAmount, BankTransaction, BankTransactionCode, CreditDebit, CreditorReference, DomainCode, Iban,
    LineKey, Party, Payment, PaymentReferences, ProprietaryCode, Remittance,
};
use opencash_money::Amount;
use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;

use super::PontoError;

/// A line of a Ponto account as OpenCash stores it.
#[derive(Debug)]
pub enum PontoLine {
    Euro(BankTransaction),
    /// A line in another currency, which OpenCash never turns into euros.
    Foreign(ForeignTransaction),
}

/// A transaction in another currency than the euro, as Ponto gave it.
#[derive(Debug)]
pub struct ForeignTransaction {
    pub key: LineKey,
    pub booked_on: Date,
    /// The ISO 4217 code.
    pub currency: String,
    /// The amount in `currency`, credit positive, as the exact decimal Ponto gave, without trailing
    /// zeros.
    pub amount: String,
    pub counterparty: Option<String>,
    /// The counterparty's account, an IBAN or another number.
    pub account: Option<String>,
    pub description: String,
}

/// A booked transaction of an account (Ponto Connect v2 API reference, "Transaction").
#[derive(Debug, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub attributes: TransactionAttributes,
}

/// The attributes of a [`Transaction`] OpenCash reads.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionAttributes {
    /// Positive for money in, a JSON number read exactly by [`cents`].
    pub amount: Box<RawValue>,
    pub currency: String,
    /// When the bank recorded the transaction, as a timestamp.
    pub execution_date: String,
    #[serde(default)]
    pub value_date: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Ponto documents a string; anything else is read as absent.
    #[serde(default)]
    pub counterpart_name: Option<Value>,
    /// The counterparty's account, an IBAN or another number.
    #[serde(default)]
    pub counterpart_reference: Option<String>,
    #[serde(default)]
    pub remittance_information: Option<String>,
    /// `structured` or `unstructured`.
    #[serde(default)]
    pub remittance_information_type: Option<String>,
    #[serde(default)]
    pub end_to_end_id: Option<String>,
    #[serde(default)]
    pub mandate_id: Option<String>,
    /// The ISO 20022 code as domain, family and subfamily joined by `-`.
    #[serde(default)]
    pub bank_transaction_code: Option<String>,
    #[serde(default)]
    pub proprietary_bank_transaction_code: Option<String>,
    #[serde(default)]
    pub additional_information: Option<String>,
    #[serde(default)]
    pub internal_reference: Option<String>,
}

/// Reads a JSON number of euros as cents, exactly: a minus sign, the digits, and at most two
/// decimals that are not zero. An exponent, or a third decimal that is not zero, is refused, never
/// rounded.
///
/// # Errors
///
/// Returns [`PontoError::Unreadable`] naming `what` for any other number.
// NOTE: RFC 8259 section 6: a JSON number is `-? int frac? exp?`, and an implementation may read
// it with any precision, so OpenCash reads the text and never a float (reliability.md, Money).
pub fn cents(number: &RawValue, what: &'static str) -> Result<i64, PontoError> {
    let text = number.get();
    let (negative, unsigned) = text.strip_prefix('-').map_or((false, text), |rest| (true, rest));
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let fraction = fraction.trim_end_matches('0');
    let canonical = !whole.is_empty() && (whole == "0" || !whole.starts_with('0'));
    let value = canonical
        .then(|| opencash_money::scaled(whole, fraction, 2))
        .flatten()
        .ok_or(PontoError::Unreadable(what))?;

    Ok(if negative { -value } else { value })
}

/// Reads a JSON number in another currency exactly, as its decimal text without trailing zeros, or
/// `None` for zero. An exponent, a leading zero, more than 18 digits before the point or more than
/// 9 after it is refused, never rounded.
// NOTE: RFC 8259 section 6, as for [`cents`]; ISO 4217 gives no currency more than 4 minor digits.
fn decimal(number: &RawValue) -> Result<Option<String>, PontoError> {
    let text = number.get();
    let (sign, unsigned) = text.strip_prefix('-').map_or(("", text), |rest| ("-", rest));
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let fraction = fraction.trim_end_matches('0');
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let readable = (1..=18).contains(&whole.len())
        && (whole == "0" || !whole.starts_with('0'))
        && digits(whole)
        && fraction.len() <= 9
        && digits(fraction);
    if !readable {
        return Err(PontoError::Unreadable("amount"));
    }

    Ok(match (whole, fraction) {
        ("0", "") => None,
        (whole, "") => Some(format!("{sign}{whole}")),
        (whole, fraction) => Some(format!("{sign}{whole}.{fraction}")),
    })
}

impl Transaction {
    /// Turns the transaction into a line keyed by its Ponto id: a line of the bank crate in euro,
    /// a [`ForeignTransaction`] in another currency, or `None` for an amount of zero, which moves
    /// no money.
    ///
    /// # Errors
    ///
    /// Returns [`PontoError::Unreadable`] naming the field Ponto gave in a form the reference does
    /// not describe.
    // NOTE: Ponto Connect v2 API reference, "Transaction": `amount` is positive for money in,
    // `currency` is its ISO 4217 code, `executionDate` is when the bank recorded it,
    // `bankTransactionCode` the ISO 20022 code.
    pub fn to_line(&self) -> Result<Option<PontoLine>, PontoError> {
        let attributes = &self.attributes;
        let key = LineKey::ponto(&self.id).ok_or(PontoError::Unreadable("transaction id"))?;
        let booking_date = bank_day(&attributes.execution_date, "executionDate")?;
        let counterpart_name = attributes
            .counterpart_name
            .as_ref()
            .and_then(Value::as_str)
            .map(str::to_owned);
        if attributes.currency != "EUR" {
            let iso =
                attributes.currency.len() == 3 && attributes.currency.bytes().all(|byte| byte.is_ascii_uppercase());
            if !iso {
                return Err(PontoError::Unreadable("currency"));
            }
            let Some(amount) = decimal(&attributes.amount)? else {
                return Ok(None);
            };
            let mut texts: Vec<&str> = [
                &attributes.remittance_information,
                &attributes.description,
                &attributes.additional_information,
            ]
            .into_iter()
            .filter_map(Option::as_deref)
            .filter(|text| !text.is_empty())
            .collect();
            texts.dedup();

            return Ok(Some(PontoLine::Foreign(ForeignTransaction {
                key,
                booked_on: booking_date,
                currency: attributes.currency.clone(),
                amount,
                counterparty: counterpart_name,
                account: attributes.counterpart_reference.clone(),
                description: texts.join(" "),
            })));
        }
        let cents = cents(&attributes.amount, "amount")?;
        let Some(amount) = Amount::new(cents.saturating_abs())
            .ok()
            .filter(|amount| amount.get() > 0)
        else {
            return Ok(None);
        };
        let direction = if cents > 0 {
            CreditDebit::Credit
        } else {
            CreditDebit::Debit
        };
        let value_date = attributes
            .value_date
            .as_deref()
            .map(|at| bank_day(at, "valueDate"))
            .transpose()?;
        let counterparty = Party {
            name: counterpart_name,
            account: attributes.counterpart_reference.as_deref().map(|reference| {
                Iban::parse(reference).map_or_else(
                    |_| AccountNumber::Other {
                        id: reference.to_owned(),
                        scheme: None,
                    },
                    AccountNumber::Iban,
                )
            }),
            bic: None,
        };
        let (debtor, creditor) = match direction {
            CreditDebit::Credit => (Some(counterparty), None),
            CreditDebit::Debit => (None, Some(counterparty)),
        };
        let mut remittance = Remittance::default();
        if let Some(text) = attributes
            .remittance_information
            .clone()
            .filter(|text| !text.is_empty())
        {
            if attributes.remittance_information_type.as_deref() == Some("structured") {
                remittance.structured.push(CreditorReference {
                    reference: text,
                    kind: None,
                    issuer: None,
                });
            } else {
                remittance.unstructured.push(text);
            }
        }
        let description = attributes
            .description
            .clone()
            .filter(|text| !text.is_empty() && attributes.remittance_information.as_ref() != Some(text));

        Ok(Some(PontoLine::Euro(BankTransaction {
            key,
            first_version_key: None,
            amount: BankAmount { amount, direction },
            reversal: false,
            booking_date,
            value_date,
            account_servicer_reference: attributes.internal_reference.clone(),
            entry_reference: None,
            code: code(
                attributes.bank_transaction_code.as_deref(),
                attributes.proprietary_bank_transaction_code.as_deref(),
            ),
            batches: Vec::new(),
            payments: vec![Payment {
                references: PaymentReferences {
                    end_to_end_id: attributes.end_to_end_id.clone(),
                    mandate_id: attributes.mandate_id.clone(),
                    ..PaymentReferences::default()
                },
                debtor,
                creditor,
                remittance,
                additional_info: description,
                ..Payment::default()
            }],
            additional_info: attributes.additional_information.clone(),
        })))
    }
}

/// Reads a timestamp of Ponto as the day it falls on in the Netherlands.
// NOTE: Ponto Connect v2 API reference, "Transaction": `executionDate` and `valueDate` are ISO 8601
// timestamps; a bank day Ponto stores as midnight in Brussels is the previous day in UTC, and
// Brussels keeps the time of Amsterdam, so the Dutch day is the bank's day.
fn bank_day(at: &str, what: &'static str) -> Result<Date, PontoError> {
    let at: Timestamp = at.parse().map_err(|_| PontoError::Unreadable(what))?;

    Ok(at
        .in_tz("Europe/Amsterdam")
        .map_err(|_| PontoError::Unreadable(what))?
        .date())
}

/// Reads `PMNT-RCDT-ESCT` as the ISO 20022 domain, family and subfamily, with the bank's own code
/// next to it.
fn code(iso: Option<&str>, proprietary: Option<&str>) -> BankTransactionCode {
    let domain = iso.and_then(|code| {
        let mut parts = code.split('-');
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(domain), Some(family), Some(sub_family), None) => Some(DomainCode {
                domain: domain.to_owned(),
                family: family.to_owned(),
                sub_family: sub_family.to_owned(),
            }),
            _ => None,
        }
    });

    BankTransactionCode {
        domain,
        proprietary: proprietary.filter(|code| !code.is_empty()).map(|code| ProprietaryCode {
            code: code.to_owned(),
            issuer: None,
        }),
    }
}
