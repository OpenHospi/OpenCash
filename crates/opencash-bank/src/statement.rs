// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The records a bank statement file reads into.

use jiff::civil::Date;
use opencash_money::{Amount, Cents};

use crate::{Iban, LineKey};

/// The camt.053 message version, from the namespace of the root element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Camt053Version {
    /// `urn:iso:std:iso:20022:tech:xsd:camt.053.001.02`.
    V02,
    /// `urn:iso:std:iso:20022:tech:xsd:camt.053.001.08`.
    V08,
}

/// The direction of an amount as the bank reports it, from the account
/// holder's side: a credit adds to the balance, a debit takes from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreditDebit {
    /// `CRDT`.
    Credit,
    /// `DBIT`.
    Debit,
}

/// A euro amount with its direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BankAmount {
    /// The size of the amount.
    pub amount: Amount,
    /// Whether it adds to or takes from the balance.
    pub direction: CreditDebit,
}

impl BankAmount {
    /// Returns the amount as cents, credit positive and debit negative.
    pub const fn cents(self) -> Cents {
        match self.direction {
            CreditDebit::Credit => self.amount.cents(),
            CreditDebit::Debit => self.amount.cents().negated(),
        }
    }
}

/// The identification of an account.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AccountNumber {
    /// An IBAN.
    Iban(Iban),
    /// Another identification, with its scheme code where the bank names one.
    Other {
        /// The identification.
        id: String,
        /// The scheme, such as `BBAN`.
        scheme: Option<String>,
    },
}

/// The kind of account the statement reports on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BankAccountKind {
    /// `CACC`, a current account.
    Current,
    /// `SVGS`, a savings account.
    Savings,
    /// Any other code, or the bank's proprietary kind.
    Other(String),
}

/// The account a statement reports on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementAccount {
    /// The account's identification.
    pub number: AccountNumber,
    /// The kind of account, where the bank names it.
    pub kind: Option<BankAccountKind>,
}

/// The type code of a balance.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BalanceKind {
    /// `OPBD`, the booked balance at the start of the period.
    OpeningBooked,
    /// `PRCD`, the closing booked balance of the previous statement.
    PreviouslyClosedBooked,
    /// `CLBD`, the booked balance at the end of the period.
    ClosingBooked,
    /// `CLAV`, the available balance at the end of the period.
    ClosingAvailable,
    /// `FWAV`, the available balance on a later date.
    ForwardAvailable,
    /// Any other code (`OPAV`, `ITBD`, `ITAV`, `XPCD`, `INFO`, an external
    /// code of .001.08) or the bank's proprietary type.
    Other(String),
}

/// One balance of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankBalance {
    /// The type of balance.
    pub kind: BalanceKind,
    /// The subtype code, such as `INTM` for an interim balance of a
    /// statement split over pages.
    pub sub_type: Option<String>,
    /// The balance; a credit is money the account holder has.
    pub amount: BankAmount,
    /// The date of the balance.
    pub date: Date,
}

impl BankBalance {
    /// Returns whether the subtype is `INTM`.
    pub fn is_interim(&self) -> bool {
        self.sub_type.as_deref() == Some("INTM")
    }
}

/// The page of a statement split over several messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// The page number, from 1.
    pub number: u32,
    /// Whether this is the last page.
    pub last: bool,
}

/// The bank transaction code: the ISO domain, family and subfamily, the
/// bank's own code, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct BankTransactionCode {
    /// The ISO domain, family and subfamily codes.
    pub domain: Option<DomainCode>,
    /// The bank's proprietary code.
    pub proprietary: Option<ProprietaryCode>,
}

/// The ISO 20022 bank transaction code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DomainCode {
    /// The domain, such as `PMNT`.
    pub domain: String,
    /// The family, such as `RCDT`.
    pub family: String,
    /// The subfamily, such as `ESCT`.
    pub sub_family: String,
}

/// A proprietary bank transaction code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProprietaryCode {
    /// The code.
    pub code: String,
    /// Who issued the code, such as `ABNAMRO`.
    pub issuer: Option<String>,
}

/// The remittance information of a payment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remittance {
    /// The unstructured lines.
    pub unstructured: Vec<String>,
    /// The creditor references of the structured parts.
    pub structured: Vec<CreditorReference>,
}

/// A creditor reference, such as a Dutch payment reference (betalingskenmerk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditorReference {
    /// The reference.
    pub reference: String,
    /// The reference type code or proprietary type, such as `SCOR`.
    pub kind: Option<String>,
    /// Who issued the reference type, such as `CUR`.
    pub issuer: Option<String>,
}

/// A party of a payment with its account and its bank.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Party {
    /// The name.
    pub name: Option<String>,
    /// The account.
    pub account: Option<AccountNumber>,
    /// The BIC of the party's bank.
    pub bic: Option<String>,
}

/// The references of a payment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaymentReferences {
    /// The bank's reference of the payment.
    pub account_servicer_reference: Option<String>,
    /// The payment information id of the initiating batch.
    pub payment_information_id: Option<String>,
    /// The instruction id.
    pub instruction_id: Option<String>,
    /// The end-to-end id the initiating party gave.
    pub end_to_end_id: Option<String>,
    /// The mandate id of a direct debit.
    pub mandate_id: Option<String>,
}

/// One payment of an entry: the only one of a single payment, or one of a
/// batch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Payment {
    /// The references.
    pub references: PaymentReferences,
    /// The amount of this payment, where the bank gives it.
    pub amount: Option<BankAmount>,
    /// The bank transaction code of this payment, where it differs.
    pub code: Option<BankTransactionCode>,
    /// The debtor.
    pub debtor: Option<Party>,
    /// The ultimate debtor.
    pub ultimate_debtor: Option<Party>,
    /// The creditor.
    pub creditor: Option<Party>,
    /// The ultimate creditor.
    pub ultimate_creditor: Option<Party>,
    /// The remittance information.
    pub remittance: Remittance,
    /// The reason code of a reject, return or refund.
    pub return_reason: Option<String>,
    /// The bank's additional text.
    pub additional_info: Option<String>,
}

impl Payment {
    /// Returns the other side of the payment for an entry in `direction`:
    /// the debtor of money in, the creditor of money out, and the reverse for
    /// a reversal, which reports the parties of the original payment.
    pub fn counterparty(&self, direction: CreditDebit, reversal: bool) -> Option<&Party> {
        match (direction, reversal) {
            (CreditDebit::Credit, false) | (CreditDebit::Debit, true) => self.debtor.as_ref(),
            (CreditDebit::Debit, false) | (CreditDebit::Credit, true) => self.creditor.as_ref(),
        }
    }
}

/// The batch an entry books as one amount.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    /// The message id of the initiating file.
    pub message_id: Option<String>,
    /// The payment information id of the initiating batch.
    pub payment_information_id: Option<String>,
    /// The number of payments.
    pub count: Option<u64>,
    /// The total amount.
    pub total: Option<BankAmount>,
}

/// One booked entry on the account: a line of the statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankTransaction {
    /// The key a line is stored and refused twice under.
    pub key: LineKey,
    /// The derived key as key version 1 built it, for a line with a derived
    /// key, so a line stored under that key is refused too.
    pub first_version_key: Option<LineKey>,
    /// The amount booked.
    pub amount: BankAmount,
    /// Whether the entry reverses an earlier one (a return, a refund, a
    /// reject or a correction).
    pub reversal: bool,
    /// The booking date.
    pub booking_date: Date,
    /// The value date.
    pub value_date: Option<Date>,
    /// The bank's own reference (`AcctSvcrRef`).
    pub account_servicer_reference: Option<String>,
    /// The entry reference (`NtryRef`).
    pub entry_reference: Option<String>,
    /// The bank transaction code.
    pub code: BankTransactionCode,
    /// The batches the entry books, one per entry detail that names one.
    pub batches: Vec<Batch>,
    /// The payments the entry consists of, where the bank reports them.
    pub payments: Vec<Payment>,
    /// The bank's additional text for the entry.
    pub additional_info: Option<String>,
}

/// The statement of one account for one period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankStatement {
    /// The message id of the file the statement came in.
    pub message_id: String,
    /// The statement id.
    pub id: String,
    /// The page, from the statement's own pagination or else the message's.
    pub page: Option<Page>,
    /// The electronic sequence number.
    pub electronic_sequence: Option<u64>,
    /// The legal sequence number.
    pub legal_sequence: Option<u64>,
    /// The account.
    pub account: StatementAccount,
    /// The balances, in the order the bank gives them.
    pub balances: Vec<BankBalance>,
    /// The booked entries, in the order the bank gives them.
    pub transactions: Vec<BankTransaction>,
}

/// One camt.053 file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankFile {
    /// The message version.
    pub version: Camt053Version,
    /// The message id.
    pub message_id: String,
    /// The statements, one or more per account.
    pub statements: Vec<BankStatement>,
}
