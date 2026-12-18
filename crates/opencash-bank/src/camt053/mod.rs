// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The camt.053 reader: the message, its statements and their balances.

mod entry;
mod value;

use std::collections::HashMap;

use opencash_money::{Amount, Cents};
use value::{
    account_number, bank_amount, boolean, code, date, date_choice, decimal, external_code, number, numeric, opt_text,
    text,
};

use crate::error::{ErrorKind, ReadError};
use crate::xml::{El, Element, Field, many, one, opt, parse};
use crate::{
    AccountNumber, BalanceKind, BankAccountKind, BankBalance, BankFile, BankStatement, BankTransaction, Camt053Version,
    CreditDebit, Page, StatementAccount,
};

const NAMESPACE_V02: &str = "urn:iso:std:iso:20022:tech:xsd:camt.053.001.02";
const NAMESPACE_V08: &str = "urn:iso:std:iso:20022:tech:xsd:camt.053.001.08";
const CD_PRTRY: &[Field] = &[opt("Cd"), opt("Prtry")];

const MESSAGE_V02: &[Field] = &[one("GrpHdr"), ("Stmt", 1, u32::MAX)];
const MESSAGE_V08: &[Field] = &[one("GrpHdr"), ("Stmt", 1, u32::MAX), many("SplmtryData")];
const HEADER_V02: &[Field] = &[
    one("MsgId"),
    one("CreDtTm"),
    opt("MsgRcpt"),
    opt("MsgPgntn"),
    opt("AddtlInf"),
];
const HEADER_V08: &[Field] = &[
    one("MsgId"),
    one("CreDtTm"),
    opt("MsgRcpt"),
    opt("MsgPgntn"),
    opt("OrgnlBizQry"),
    opt("AddtlInf"),
];
const STATEMENT_V02: &[Field] = &[
    one("Id"),
    opt("ElctrncSeqNb"),
    opt("LglSeqNb"),
    one("CreDtTm"),
    opt("FrToDt"),
    opt("CpyDplctInd"),
    opt("RptgSrc"),
    one("Acct"),
    opt("RltdAcct"),
    many("Intrst"),
    ("Bal", 1, u32::MAX),
    opt("TxsSummry"),
    many("Ntry"),
    opt("AddtlStmtInf"),
];
const STATEMENT_V08: &[Field] = &[
    one("Id"),
    opt("StmtPgntn"),
    opt("ElctrncSeqNb"),
    opt("RptgSeq"),
    opt("LglSeqNb"),
    opt("CreDtTm"),
    opt("FrToDt"),
    opt("CpyDplctInd"),
    opt("RptgSrc"),
    one("Acct"),
    opt("RltdAcct"),
    many("Intrst"),
    ("Bal", 1, u32::MAX),
    opt("TxsSummry"),
    many("Ntry"),
    opt("AddtlStmtInf"),
];
const ACCOUNT_V02: &[Field] = &[one("Id"), opt("Tp"), opt("Ccy"), opt("Nm"), opt("Ownr"), opt("Svcr")];
const ACCOUNT_V08: &[Field] = &[
    one("Id"),
    opt("Tp"),
    opt("Ccy"),
    opt("Nm"),
    opt("Prxy"),
    opt("Ownr"),
    opt("Svcr"),
];
const BALANCE_V02: &[Field] = &[
    one("Tp"),
    opt("CdtLine"),
    one("Amt"),
    one("CdtDbtInd"),
    one("Dt"),
    many("Avlbty"),
];
const BALANCE_V08: &[Field] = &[
    one("Tp"),
    many("CdtLine"),
    one("Amt"),
    one("CdtDbtInd"),
    one("Dt"),
    many("Avlbty"),
];
const SUMMARY: &[Field] = &[
    opt("TtlNtries"),
    opt("TtlCdtNtries"),
    opt("TtlDbtNtries"),
    many("TtlNtriesPerBkTxCd"),
];
const TOTAL_V02: &[Field] = &[opt("NbOfNtries"), opt("Sum"), opt("TtlNetNtryAmt"), opt("CdtDbtInd")];
const TOTAL_V08: &[Field] = &[opt("NbOfNtries"), opt("Sum"), opt("TtlNetNtry")];
const SIDE_TOTAL: &[Field] = &[opt("NbOfNtries"), opt("Sum")];
const BALANCE_CODES_V02: &[&str] = &[
    "XPCD", "OPAV", "ITAV", "CLAV", "FWAV", "CLBD", "ITBD", "OPBD", "PRCD", "INFO",
];
const ACCOUNT_KINDS_V02: &[&str] = &[
    "CASH", "CHAR", "COMM", "TAXE", "CISH", "TRAS", "SACC", "CACC", "SVGS", "ONDP", "MGLD", "NREX", "MOMA", "LOAN",
    "SLRY", "ODFT",
];

/// Reads a camt.053.001.02 or camt.053.001.08 bank statement file.
///
/// The reader checks the structure of every element it walks against the
/// schema of the version (order, occurrence and value types) and reads the
/// elements below it it does not use only as well-formed, bounded XML.
/// Every statement's opening booked balance plus its entries must give its
/// closing booked balance, and a transactions summary, where present, must
/// match the entries.
///
/// # Errors
///
/// Returns a [`ReadError`] that names the refusal and where it happened.
pub fn read_camt053(input: &[u8]) -> Result<BankFile, ReadError> {
    let tree = parse(input)?;
    let root = tree.root().ok_or_else(|| ReadError {
        location: Default::default(),
        kind: ErrorKind::UnknownMessage,
    })?;
    let version = match root.namespace().unwrap_or_default() {
        NAMESPACE_V02 => Camt053Version::V02,
        NAMESPACE_V08 => Camt053Version::V08,
        _ => return Err(root.error(ErrorKind::UnknownMessage)),
    };
    if root.name() != "Document" {
        return Err(root.error(ErrorKind::UnknownMessage));
    }
    let v08 = version == Camt053Version::V08;
    let message = root.fields(&[one("BkToCstmrStmt")])?.one("BkToCstmrStmt")?;
    let message = message.fields(if v08 { MESSAGE_V08 } else { MESSAGE_V02 })?;
    let header = message
        .one("GrpHdr")?
        .fields(if v08 { HEADER_V08 } else { HEADER_V02 })?;
    let message_id = text(header.one("MsgId")?, 35)?;
    date(header.one("CreDtTm")?)?;
    let message_page = header.opt("MsgPgntn").map(page).transpose()?;
    opt_text(header.opt("AddtlInf"), 500)?;
    let mut seen = HashMap::new();
    let statements = message
        .all("Stmt")
        .iter()
        .map(|&el| statement(el, version, &message_id, message_page, &mut seen))
        .collect::<Result<_, _>>()?;
    Ok(BankFile {
        version,
        message_id,
        statements,
    })
}

fn page(el: El<'_>) -> Result<Page, ReadError> {
    let fields = el.fields(&[one("PgNb"), one("LastPgInd")])?;
    let number = numeric(fields.one("PgNb")?, 5)?;
    Ok(Page {
        number: u32::try_from(number).map_err(|_| el.error(ErrorKind::InvalidValue))?,
        last: boolean(fields.one("LastPgInd")?)?,
    })
}

fn statement(
    el: El<'_>,
    version: Camt053Version,
    message_id: &str,
    message_page: Option<Page>,
    seen: &mut HashMap<AccountNumber, entry::Seen>,
) -> Result<BankStatement, ReadError> {
    let v08 = version == Camt053Version::V08;
    let fields = el.fields(if v08 { STATEMENT_V08 } else { STATEMENT_V02 })?;
    let page = fields.opt("StmtPgntn").map(page).transpose()?.or(message_page);
    if let Some(created) = fields.opt("CreDtTm") {
        date(created)?;
    }
    // NOTE: Triodos camt.053 description: FrToDt gives the booking day in UTC, from
    // 00:00:00.000Z to 23:59:59.999Z. The period only passes the schema's check; the
    // balances and booking dates carry the statement's days, so no time zone moves a line.
    if let Some(period) = fields.opt("FrToDt") {
        let period = period.fields(&[one("FrDtTm"), one("ToDtTm")])?;
        date(period.one("FrDtTm")?)?;
        date(period.one("ToDtTm")?)?;
    }
    let account = statement_account(fields.one("Acct")?, v08)?;
    let seen = seen.entry(account.number.clone()).or_default();
    let balances = fields
        .all("Bal")
        .iter()
        .map(|&balance| read_balance(balance, v08))
        .collect::<Result<Vec<_>, _>>()?;
    let transactions = fields
        .all("Ntry")
        .iter()
        .map(|&entry| entry::entry(entry, version, &account.number, seen))
        .collect::<Result<Vec<_>, _>>()?;
    check_balances(el, &balances, &transactions, page)?;
    if let Some(summary) = fields.opt("TxsSummry") {
        check_summary(summary, &transactions, v08)?;
    }
    opt_text(fields.opt("AddtlStmtInf"), 500)?;
    Ok(BankStatement {
        message_id: message_id.to_owned(),
        id: text(fields.one("Id")?, 35)?,
        page,
        electronic_sequence: fields.opt("ElctrncSeqNb").map(number).transpose()?,
        legal_sequence: fields.opt("LglSeqNb").map(number).transpose()?,
        account,
        balances,
        transactions,
    })
}

fn statement_account(el: El<'_>, v08: bool) -> Result<StatementAccount, ReadError> {
    let fields = el.fields(if v08 { ACCOUNT_V08 } else { ACCOUNT_V02 })?;
    if let Some(currency) = fields.opt("Ccy") {
        let value = currency.value()?;
        if value.len() != 3 || !value.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(currency.error(ErrorKind::InvalidValue));
        }
        if value != "EUR" {
            return Err(currency.error(ErrorKind::NotEuro));
        }
    }
    opt_text(fields.opt("Nm"), 70)?;
    let kind = match fields.opt("Tp") {
        Some(kind) => {
            let chosen = kind.choice(CD_PRTRY)?;
            let value = match (chosen.name(), v08) {
                ("Cd", false) => code(chosen, ACCOUNT_KINDS_V02)?.to_owned(),
                ("Cd", true) => external_code(chosen)?,
                _ => text(chosen, 35)?,
            };
            Some(match (chosen.name(), value.as_str()) {
                ("Cd", "CACC") => BankAccountKind::Current,
                ("Cd", "SVGS") => BankAccountKind::Savings,
                _ => BankAccountKind::Other(value),
            })
        }
        None => None,
    };
    Ok(StatementAccount {
        number: account_number(fields.one("Id")?)?,
        kind,
    })
}

fn read_balance(el: El<'_>, v08: bool) -> Result<BankBalance, ReadError> {
    let fields = el.fields(if v08 { BALANCE_V08 } else { BALANCE_V02 })?;
    let kind_fields = fields.one("Tp")?.fields(&[one("CdOrPrtry"), opt("SubTp")])?;
    let chosen = kind_fields.one("CdOrPrtry")?.choice(CD_PRTRY)?;
    let kind = if chosen.name() == "Cd" {
        let value = if v08 {
            external_code(chosen)?
        } else {
            code(chosen, BALANCE_CODES_V02)?.to_owned()
        };
        match value.as_str() {
            "OPBD" => BalanceKind::OpeningBooked,
            "PRCD" => BalanceKind::PreviouslyClosedBooked,
            "CLBD" => BalanceKind::ClosingBooked,
            "CLAV" => BalanceKind::ClosingAvailable,
            "FWAV" => BalanceKind::ForwardAvailable,
            _ => BalanceKind::Other(value),
        }
    } else {
        BalanceKind::Other(text(chosen, 35)?)
    };
    let sub_type = match kind_fields.opt("SubTp") {
        Some(sub_type) => {
            let chosen = sub_type.choice(CD_PRTRY)?;
            if chosen.name() == "Cd" {
                Some(external_code(chosen)?)
            } else {
                text(chosen, 35)?;
                None
            }
        }
        None => None,
    };
    Ok(BankBalance {
        kind,
        sub_type,
        amount: bank_amount(fields.one("Amt")?, fields.one("CdtDbtInd")?)?,
        date: date_choice(fields.one("Dt")?)?,
    })
}

/// Checks that the opening booked balance plus the entries is the closing
/// booked balance, and that a statement split over pages carries interim
/// balances at each page break.
fn check_balances(
    el: El<'_>,
    balances: &[BankBalance],
    transactions: &[BankTransaction],
    page: Option<Page>,
) -> Result<(), ReadError> {
    let mut openings = balances.iter().filter(|balance| {
        matches!(
            balance.kind,
            BalanceKind::OpeningBooked | BalanceKind::PreviouslyClosedBooked
        )
    });
    let opening = openings.next().ok_or_else(|| el.error(ErrorKind::Balances))?;
    // NOTE: Rabobank CAMT.053 v1.5.4 item 2.26 reports PRCD next to OPBD, with
    // the same balance.
    if openings.any(|other| other.amount != opening.amount || other.is_interim() != opening.is_interim()) {
        return Err(el.error(ErrorKind::Balances));
    }
    let mut closings = balances
        .iter()
        .filter(|balance| balance.kind == BalanceKind::ClosingBooked);
    let closing = match (closings.next(), closings.next()) {
        (Some(closing), None) => closing,
        _ => return Err(el.error(ErrorKind::Balances)),
    };
    // NOTE: ABN AMRO addendum v1.5 item 2.23: a page break closes with CLBD
    // INTM and the next page opens with PRCD INTM; CLAV and FWAV are never summed.
    if let Some(page) = page
        && (opening.is_interim() != (page.number > 1) || closing.is_interim() == page.last)
    {
        return Err(el.error(ErrorKind::Balances));
    }
    let moved = transactions
        .iter()
        .try_fold(opening.amount.cents(), |sum, transaction| {
            sum.checked_add(transaction.amount.cents())
        })
        .map_err(|_| el.error(ErrorKind::Overflow))?;
    if moved != closing.amount.cents() {
        return Err(el.error(ErrorKind::BalanceMismatch));
    }
    Ok(())
}

/// Checks a `TxsSummry` against the entries (BVN IG camt.053 v2.0 section 8,
/// item 2.43).
fn check_summary(el: El<'_>, transactions: &[BankTransaction], v08: bool) -> Result<(), ReadError> {
    let fields = el.fields(SUMMARY)?;
    let side = |direction: Option<CreditDebit>| {
        let chosen = transactions
            .iter()
            .filter(|t| direction.is_none_or(|d| t.amount.direction == d));
        let count = u64::try_from(chosen.clone().count()).unwrap_or(u64::MAX);
        let sum = chosen
            .map(|t| t.amount.amount)
            .try_fold(Cents::ZERO, |sum, amount: Amount| sum.checked_add(amount.cents()));
        (count, sum)
    };
    let mismatch = || el.error(ErrorKind::SummaryMismatch);
    let check_side = |total: El<'_>, sequence: &'static [Field], direction| -> Result<(), ReadError> {
        let total = total.fields(sequence)?;
        let (count, sum) = side(direction);
        let sum = sum.map_err(|_| el.error(ErrorKind::Overflow))?;
        if total
            .opt("NbOfNtries")
            .map(|n| numeric(n, 15))
            .transpose()?
            .is_some_and(|n| n != count)
            || total
                .opt("Sum")
                .map(|s| decimal(s, true))
                .transpose()?
                .is_some_and(|s| s != sum.get())
        {
            return Err(mismatch());
        }
        Ok(())
    };
    if let Some(all) = fields.opt("TtlNtries") {
        check_side(all, if v08 { TOTAL_V08 } else { TOTAL_V02 }, None)?;
        let net = transactions
            .iter()
            .try_fold(Cents::ZERO, |sum, t| sum.checked_add(t.amount.cents()))
            .map_err(|_| el.error(ErrorKind::Overflow))?;
        let all = all.fields(if v08 { TOTAL_V08 } else { TOTAL_V02 })?;
        let reported = if v08 {
            match all.opt("TtlNetNtry") {
                Some(total) => {
                    let total = total.fields(&[one("Amt"), one("CdtDbtInd")])?;
                    Some((decimal(total.one("Amt")?, false)?, Some(total.one("CdtDbtInd")?)))
                }
                None => None,
            }
        } else {
            all.opt("TtlNetNtryAmt")
                .map(|amount| decimal(amount, true))
                .transpose()?
                .map(|amount| (amount, all.opt("CdtDbtInd")))
        };
        if let Some((amount, direction)) = reported {
            let direction = direction.map(value::credit_debit).transpose()?;
            let signed = if direction == Some(CreditDebit::Debit) {
                amount.checked_neg()
            } else {
                Some(amount)
            };
            if signed != Some(net.get()) {
                return Err(mismatch());
            }
        }
    }
    if let Some(credits) = fields.opt("TtlCdtNtries") {
        check_side(credits, SIDE_TOTAL, Some(CreditDebit::Credit))?;
    }
    if let Some(debits) = fields.opt("TtlDbtNtries") {
        check_side(debits, SIDE_TOTAL, Some(CreditDebit::Debit))?;
    }
    Ok(())
}
