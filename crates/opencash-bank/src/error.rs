// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Why a bank statement file is refused, and where.

use thiserror::Error;

pub use opencash_xml::Location;

use crate::IbanError;

/// A refused bank statement file: what is wrong and where. The message
/// names elements and lines only, never a value from the file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} ({location})")]
pub struct ReadError {
    /// Where in the file.
    pub location: Location,
    /// What is wrong.
    pub kind: ErrorKind,
}

/// What makes a file unreadable.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorKind {
    /// The file is larger than the reader takes.
    #[error("the file is larger than {0} bytes")]
    TooLarge(usize),
    /// The bytes are not UTF-8, or the declaration names another encoding.
    #[error("the file is not UTF-8")]
    NotUtf8,
    /// The declaration names an XML version other than 1.0.
    #[error("the file is not XML 1.0")]
    XmlVersion,
    /// A character XML 1.0 section 2.2 does not allow.
    #[error("a character XML 1.0 does not allow")]
    IllegalCharacter,
    /// A document type declaration, which also carries entity definitions.
    #[error("a document type declaration")]
    DocumentType,
    /// A reference to an entity other than the five XML predefines.
    #[error("a reference to an undeclared entity")]
    UndeclaredEntity,
    /// The XML is not well-formed.
    #[error("malformed XML: {0}")]
    Malformed(String),
    /// Elements nest deeper than the reader takes.
    #[error("elements nest deeper than {0}")]
    TooDeep(usize),
    /// More elements than the reader takes.
    #[error("more than {0} elements")]
    TooManyElements(usize),
    /// A value is longer than the schema or the reader allows.
    #[error("a value longer than {0} characters")]
    TooLong(usize),
    /// Text next to child elements.
    #[error("text next to child elements")]
    MixedContent,
    /// An element outside the namespace of the root.
    #[error("an element outside the camt.053 namespace")]
    Namespace,
    /// The root element is not a camt.053.001.02 or .001.08 `Document`.
    #[error("not a camt.053.001.02 or camt.053.001.08 document")]
    UnknownMessage,
    /// An attribute the schema does not define here.
    #[error("an unexpected attribute {0}")]
    UnexpectedAttribute(String),
    /// An element the schema does not allow here.
    #[error("an unexpected element")]
    UnexpectedElement,
    /// An element before one the schema puts ahead of it.
    #[error("an element out of the schema's order")]
    OutOfOrder,
    /// An element repeated more often than the schema allows.
    #[error("an element repeated more often than the schema allows")]
    Repeated,
    /// A required element is missing.
    #[error("the required element {0} is missing")]
    Missing(&'static str),
    /// A value the schema's type refuses.
    #[error("a value the schema refuses")]
    InvalidValue,
    /// An IBAN that fails its check.
    #[error(transparent)]
    Iban(#[from] IbanError),
    /// A currency other than the euro.
    #[error("an amount or account not in euro")]
    NotEuro,
    /// An amount with more than two non-zero decimals, which euro cents
    /// cannot hold.
    #[error("an amount with more than two decimals")]
    SubCent,
    /// A sum outside the range of the money types.
    #[error("a sum outside the range of i64 cents")]
    Overflow,
    /// An entry whose status is not `BOOK`.
    #[error("an entry that is not booked")]
    NotBooked,
    /// An entry without a booking date.
    #[error("an entry without a booking date")]
    NoBookingDate,
    /// The booked balances are missing, doubled or do not fit the
    /// pagination.
    #[error("the opening and closing booked balances are missing, doubled or wrongly typed")]
    Balances,
    /// The opening balance plus the entries is not the closing balance.
    #[error("the opening balance plus the entries is not the closing balance")]
    BalanceMismatch,
    /// The transactions summary does not match the entries.
    #[error("the transactions summary does not match the entries")]
    SummaryMismatch,
    /// A batch whose count, total, direction or currency does not match.
    #[error("a batch whose count, total or currency does not match its entry")]
    BatchMismatch,
}

impl From<opencash_xml::Error> for ReadError {
    fn from(error: opencash_xml::Error) -> Self {
        use opencash_xml::ErrorKind as Xml;

        let kind = match error.kind {
            Xml::Encoding => ErrorKind::NotUtf8,
            Xml::XmlVersion => ErrorKind::XmlVersion,
            Xml::IllegalCharacter => ErrorKind::IllegalCharacter,
            Xml::DocumentType => ErrorKind::DocumentType,
            Xml::UndeclaredEntity => ErrorKind::UndeclaredEntity,
            Xml::Malformed(message) => ErrorKind::Malformed(message),
            Xml::TooDeep(depth) => ErrorKind::TooDeep(depth),
            Xml::TooManyElements(count) => ErrorKind::TooManyElements(count),
            Xml::TooLong(chars) => ErrorKind::TooLong(chars),
            Xml::Namespace => ErrorKind::Namespace,
            Xml::MixedContent => ErrorKind::MixedContent,
            Xml::UnexpectedAttribute(name) => ErrorKind::UnexpectedAttribute(name),
        };

        Self {
            location: error.location,
            kind,
        }
    }
}
