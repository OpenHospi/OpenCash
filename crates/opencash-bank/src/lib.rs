// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Bank statements: the IBAN, the statement records and the camt.053 reader.
//!
//! [`unpack_zip`] unpacks the statement files of a ZIP file a bank delivers.
//! [`read_camt053`] reads a camt.053.001.02 or camt.053.001.08 file into a
//! [`BankFile`]. The crate has no clock, no floats and no user-facing text:
//! a refusal is a [`ReadError`] the application turns into its own message.

mod archive;
mod camt053;
mod error;
mod iban;
mod line_key;
mod statement;
mod xml;

pub use archive::{ArchiveError, ArchivedFile, MAX_UNCOMPRESSED_BYTES, MAX_ZIP_ENTRIES, unpack_zip};
pub use camt053::read_camt053;
pub use error::{ErrorKind, Location, ReadError};
pub use iban::{Iban, IbanError, MaskedIban};
pub use line_key::{LINE_KEY_VERSION, LineKey, MalformedLineKey};
pub use statement::{
    AccountNumber, BalanceKind, BankAccountKind, BankAmount, BankBalance, BankFile, BankStatement, BankTransaction,
    BankTransactionCode, Batch, Camt053Version, CreditDebit, CreditorReference, DomainCode, Page, Party, Payment,
    PaymentReferences, ProprietaryCode, Remittance, StatementAccount,
};
pub use xml::MAX_FILE_BYTES;
