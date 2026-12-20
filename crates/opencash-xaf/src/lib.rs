// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XML Auditfile Financieel 4.0 (XAF) of the Belastingdienst's ODB package 4.0.3.
//!
//! [`Auditfile::to_xml`] writes a boekjaar and validates the result against the vendored XSD.
//! [`read`] validates a file against that XSD, or against the structure of XAF 3.2 its functional
//! specification states, and reads its chart of accounts, its
//! beginbalans and its transaction lines, for a vereniging that switches to OpenCash; [`join`]
//! puts a file split over continuation files back together first. The crate has no clock, no floats and
//! no user-facing text: a refusal is an [`XafError`] the application turns into its own message.

mod error;
mod model;
mod read;
mod schema;
mod split;
mod tree;
mod write;

pub use error::{ErrorKind, Location, XafError};
pub use model::{
    AccountKind, CustomerSupplier, FiscalYear, FiscalYearError, HistoryLine, LedgerAccount, OpeningLine,
    RelatieOpening, Transaction, TransactionLine, VatCode,
};
pub use read::{Imported, read};
pub use schema::{NAMESPACE, NAMESPACE_3_2, Schema, SchemaError, XSD};
pub use split::{SplitError, join};
pub use tree::MAX_FILE_BYTES;
pub use write::Auditfile;
