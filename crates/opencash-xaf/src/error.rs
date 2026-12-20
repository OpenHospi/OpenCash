// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Why an audit file is refused, and where.

pub use opencash_xml::Location;
use thiserror::Error;

/// A refused audit file: what is wrong and where. The message names elements
/// and lines only, never a value from the file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} ({location})")]
pub struct XafError {
    /// Where in the file.
    pub location: Location,
    /// What is wrong.
    pub kind: ErrorKind,
}

/// What makes a file unreadable: first the XML, then the XSD, then the rules
/// of the functional specification and of OpenCash.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorKind {
    /// The file is larger than the reader takes.
    #[error("the file is larger than {0} bytes")]
    TooLarge(usize),
    /// The bytes are not in UTF-8 or ISO-8859-1, the two character sets XAF allows.
    #[error("the file is not UTF-8 or ISO-8859-1")]
    Encoding,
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
    /// A text longer than the reader takes.
    #[error("a text longer than {0} characters")]
    TooLong(usize),
    /// The root is not the `auditfile` of XAF 4.0 or 3.2.
    #[error("not an XML Auditfile Financieel 4.0 or 3.2")]
    NotXaf,
    /// An `auditfile` in a namespace of an XAF version before 4.0 that the reader does not
    /// read, which that namespace names.
    #[error("an XML Auditfile Financieel {0}, which the reader does not read")]
    OlderVersion(String),
    /// An element outside the namespace of its `auditfile`.
    #[error("an element outside the namespace of the auditfile")]
    Namespace,
    /// An attribute the XSD does not declare.
    #[error("the attribute {0}, which the XSD does not declare")]
    UnexpectedAttribute(String),
    /// An element the XSD does not allow here.
    #[error("the element {0}, which the XSD does not allow here")]
    UnexpectedElement(String),
    /// An element the XSD requires is missing.
    #[error("the element {0} is missing")]
    MissingElement(String),
    /// Text inside an element that only holds elements.
    #[error("text where the XSD allows only elements")]
    UnexpectedText,
    /// A value the XSD type of its element refuses.
    #[error("a value its XSD type {0} refuses")]
    InvalidValue(String),
    /// A value that occurs twice where it must be unique.
    #[error("a value that is not unique")]
    Duplicate,
    /// A reference to an account the file does not define.
    #[error("an account the general ledger does not define")]
    UnknownAccount,
    /// A count or total that does not match its lines.
    #[error("a count or total that does not match the lines")]
    TotalMismatch,
    /// The opening balance or the transactions have more debit than credit or the other way round.
    #[error("the debit and credit totals differ")]
    Unbalanced,
    /// A transaction has more debit than credit or the other way round.
    #[error("the transaction does not balance")]
    TransactionUnbalanced,
    /// A transaction line names a btw code the `vatCodes` of the general ledger do not define.
    #[error("a btw code the general ledger does not define")]
    UnknownVatCode,
    /// A transaction line carries more than one btw code, where OpenCash keeps one per line.
    #[error("a second btw code on one line")]
    SecondVatCode,
    /// An account of `accTp` M (mixed) whose RGS code does not say whether it is a balans or a
    /// result account.
    #[error("a mixed account without an RGS code that names its side")]
    MixedAccount,
    /// An `obSbLine` whose `obLineNr` names no `obLine` of the opening balance.
    #[error("an opening balance line the opening balance does not hold")]
    UnknownOpeningLine,
    /// An XAF 3.2 file that holds its opening balance both in `openingBalance` and as
    /// transactions of period 0.
    #[error("a second opening balance")]
    SecondOpeningBalance,
    /// The administration is kept in another currency than the euro.
    #[error("an administration in another currency than EUR")]
    Currency,
    /// A date outside the range OpenCash keeps.
    #[error("a date outside the range OpenCash keeps")]
    DateRange,
    /// An amount outside the range OpenCash keeps.
    #[error("an amount outside the range OpenCash keeps")]
    AmountRange,
}

impl From<opencash_xml::Error> for XafError {
    fn from(error: opencash_xml::Error) -> Self {
        use opencash_xml::ErrorKind as Xml;

        let kind = match error.kind {
            Xml::Encoding => ErrorKind::Encoding,
            Xml::XmlVersion => ErrorKind::XmlVersion,
            Xml::IllegalCharacter => ErrorKind::IllegalCharacter,
            Xml::DocumentType => ErrorKind::DocumentType,
            Xml::UndeclaredEntity => ErrorKind::UndeclaredEntity,
            Xml::Malformed(message) => ErrorKind::Malformed(message),
            Xml::TooDeep(depth) => ErrorKind::TooDeep(depth),
            Xml::TooManyElements(count) => ErrorKind::TooManyElements(count),
            Xml::TooLong(chars) => ErrorKind::TooLong(chars),
            Xml::Namespace => ErrorKind::Namespace,
            Xml::MixedContent => ErrorKind::UnexpectedText,
            Xml::UnexpectedAttribute(name) => ErrorKind::UnexpectedAttribute(name),
        };

        Self {
            location: error.location,
            kind,
        }
    }
}
