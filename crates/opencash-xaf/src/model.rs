// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The parts of an audit file OpenCash writes and reads.

use jiff::civil::Date;
use opencash_money::Cents;
use thiserror::Error;

/// Why a boekjaar has no `fiscalYear` in XAF 4.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FiscalYearError {
    /// The boekjaar ends before it starts.
    #[error("the boekjaar ends before it starts")]
    EndsBeforeStart,
    /// The boekjaar reaches into three or more calendar years, which `EEJJ-EEJJ` cannot name.
    #[error("the boekjaar reaches into more than two calendar years")]
    ThreeCalendarYears,
}

/// A boekjaar as XAF 4.0 names it: `EEJJ`, or `EEJJ-EEJJ` for one that crosses a new year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FiscalYear {
    starts_on: Date,
    ends_on: Date,
}

impl FiscalYear {
    /// Returns the boekjaar from `starts_on` to `ends_on`.
    ///
    /// # Errors
    ///
    /// Returns a [`FiscalYearError`] for a boekjaar that ends before it starts or reaches into
    /// three calendar years.
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, header/fiscalYear: "Aanduiding van het boekjaar
    // (EEJJ) [...] Bij een gebroken boekjaar [...] EEJJ-EEJJ", with the pattern
    // \d{4}|(\d{4}\-\d{4}) of TypeString9 in the XSD.
    pub fn new(starts_on: Date, ends_on: Date) -> Result<Self, FiscalYearError> {
        if ends_on < starts_on {
            return Err(FiscalYearError::EndsBeforeStart);
        }
        if i32::from(ends_on.year()) > i32::from(starts_on.year()).saturating_add(1) {
            return Err(FiscalYearError::ThreeCalendarYears);
        }
        Ok(Self { starts_on, ends_on })
    }

    /// Returns the first day.
    pub const fn starts_on(self) -> Date {
        self.starts_on
    }

    /// Returns the last day.
    pub const fn ends_on(self) -> Date {
        self.ends_on
    }

    /// Returns the `fiscalYear` of the header.
    pub fn label(self) -> String {
        let (from, to) = (self.starts_on.year(), self.ends_on.year());
        if from == to {
            format!("{from:04}")
        } else {
            format!("{from:04}-{to:04}")
        }
    }

    /// Returns the periods: each calendar month in the boekjaar, numbered from 1, with its first
    /// and last day in the boekjaar.
    pub fn periods(self) -> Vec<(u16, Date, Date)> {
        let mut periods = Vec::new();
        let mut from = self.starts_on;
        let mut number = 1_u16;
        while from <= self.ends_on {
            let to = from.last_of_month().min(self.ends_on);
            periods.push((number, from, to));
            number = number.saturating_add(1);
            match to.tomorrow() {
                Ok(next) => from = next,
                Err(_) => break,
            }
        }
        periods
    }

    /// Returns the number of the period that holds `date`.
    pub fn period_of(self, date: Date) -> Option<u16> {
        self.periods()
            .into_iter()
            .find(|(_, from, to)| (*from..=*to).contains(&date))
            .map(|(number, _, _)| number)
    }
}

/// Whether an account belongs to the balans or to the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    /// A balance account, `B`.
    Balance,
    /// A profit and loss account, `P`.
    ProfitAndLoss,
}

/// A `ledgerAccount`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerAccount {
    /// The `accID`, the account number.
    pub id: String,
    /// The `accDesc`, the account name.
    pub description: String,
    /// The `accTp`.
    pub kind: AccountKind,
    /// The `RGScode`.
    pub rgs_code: Option<String>,
}

/// An `obLine`: the saldo of one account at the start of the boekjaar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningLine {
    /// The `accID`.
    pub account: String,
    /// The saldo, debit positive and credit negative.
    pub cents: Cents,
}

/// A `transaction`: one journal entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// The `nr`, unique in its journal.
    pub nr: String,
    /// The `desc`.
    pub description: String,
    /// The `trDt`, the date the entry is booked on.
    pub booked_on: Date,
    /// The `User` who posted it.
    pub user: String,
    /// The `docRef` of every line: the source documents, or the entry's own number.
    pub doc_ref: String,
    /// The lines.
    pub lines: Vec<TransactionLine>,
}

/// A `trLine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLine {
    /// The `accID`.
    pub account: String,
    /// The amount, debit positive and credit negative.
    pub cents: Cents,
    /// The `cost`, the kostenplaats.
    pub cost: Option<String>,
    /// The `project`, the subkostenplaats.
    pub project: Option<String>,
}

/// A `vatCode` of the general ledger: a btw code of the package the file comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VatCode {
    /// The `vatID`.
    pub id: String,
    /// The `vatDesc`.
    pub description: String,
    /// The `vatToPayAccID`, the account of the btw owed.
    pub to_pay: Option<String>,
    /// The `vatToClaimAccID`, the account of the voorbelasting.
    pub to_claim: Option<String>,
}

/// A `trLine` as it goes into OpenCash's history of the years before the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryLine {
    /// The `jrnID` of its journal.
    pub journal: String,
    /// The `nr` of its transaction.
    pub transaction: String,
    /// The `trDt` of its transaction.
    pub booked_on: Date,
    /// The `desc` of the line, or else of its transaction.
    pub description: String,
    /// The `accID`.
    pub account: String,
    /// The amount, debit positive and credit negative.
    pub cents: Cents,
    /// The `cost`.
    pub cost: Option<String>,
    /// The `project`.
    pub project: Option<String>,
    /// The `vatID` of its `vat`, or for a line on the btw account of a code used in the same
    /// transaction, that code.
    pub vat: Option<String>,
    /// The `custSupID`, the relatie the line is for.
    pub relatie: Option<String>,
}

/// A `customerSupplier`: a debiteur or crediteur of the administration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerSupplier {
    /// The `custSupID`.
    pub id: String,
    /// The `custSupName`.
    pub name: Option<String>,
    /// A `custSupTp` of S, a supplier only.
    pub supplier: bool,
    /// The `bankAccNr` of its first `bankAccount`, which XAF 3.2 holds and XAF 4.0 does not.
    pub bank_account: Option<String>,
}

/// What a relatie had open at the start of the boekjaar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatieOpening {
    /// The `custSupID`.
    pub relatie: String,
    /// The `accID` it is open on, which XAF 4.0 does not name.
    pub account: Option<String>,
    /// The amount, debit positive and credit negative.
    pub cents: Cents,
}
