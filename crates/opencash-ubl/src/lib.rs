// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reads a received e-invoice in UBL 2.1, as SI-UBL 2.0 (NLCIUS) and Peppol BIS Billing 3.0 bind
//! EN 16931, into what a purchase booking needs: the supplier, the number, the dates, the totals
//! and the VAT breakdown per category and rate.
//!
//! [`read`] refuses a file that is no EN 16931 invoice or credit note in UBL, an amount in another
//! currency than the euro, and totals that break the calculation rules of EN 16931 (BR-CO-10 to
//! BR-CO-17), as the CEN/TC 434 Schematron vendored with SI-UBL 2.0 states them
//! (`docs/specs/si-ubl/schematron/si-ubl-2.0/CenPC434/`). The crate has no clock, no floats and no
//! user-facing text: a refusal is an [`UblError`] naming the element and its business term.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::Date;
use opencash_money::{Cents, scaled};
use opencash_xml::{El, Options, Tree};
use thiserror::Error;

pub use opencash_xml::Location;

/// The largest file the reader takes, as an upload of a document may be.
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// The most markup a file may hold, counted as its `<` characters: every start tag, end tag,
/// comment and declaration opens with one, so this bounds the elements the tree keeps.
pub const MAX_MARKUP: usize = 100_000;

const INVOICE: &str = "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2";
const CREDIT_NOTE: &str = "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2";
const CBC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
const CAC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";
/// The customization of every CIUS of EN 16931 opens with the standard's own identifier.
// NOTE: EN 16931 BT-24 "Specification identifier"; SI-UBL 2.0 names
// `urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0` and Peppol BIS Billing 3.0
// `urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0`.
const EN16931: &str = "urn:cen.eu:en16931:2017";

const OPTIONS: Options = Options {
    // An invoice nests about ten levels; UBL extensions a few more.
    max_depth: 32,
    // An embedded PDF (BT-125) is one base64 text; the file size bounds it anyway.
    max_text_chars: MAX_FILE_BYTES,
    encodings: &["UTF-8"],
    // UBL spreads its elements over the cbc and cac namespaces.
    one_namespace: false,
    mixed_content: false,
};

/// Whether the document is an invoice or a credit note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A commercial invoice (`Invoice`).
    Invoice,
    /// A credit note (`CreditNote`): its amounts reduce what the buyer owes.
    CreditNote,
}

/// The VAT category of a breakdown (BT-118), from the subset of UNCL5305 EN 16931 allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VatCategory {
    /// `S`, standard rate.
    Standard,
    /// `Z`, zero rated goods.
    Zero,
    /// `E`, exempt from VAT.
    Exempt,
    /// `AE`, VAT reverse charge.
    ReverseCharge,
    /// `K`, intra-community supply.
    IntraCommunity,
    /// `G`, export outside the EU.
    Export,
    /// `O`, outside the scope of VAT.
    OutsideScope,
    /// `L`, the Canary Islands general indirect tax.
    CanaryIslands,
    /// `M`, the tax for production, services and importation in Ceuta and Melilla.
    CeutaMelilla,
    /// `B`, transferred VAT in Italy.
    Transferred,
}

/// One VAT breakdown (BG-23): the amounts of one category and rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VatBreakdown {
    /// BT-118.
    pub category: VatCategory,
    /// BT-119, in ten-thousandths of a percent: 21 % is `210_000`.
    pub percent: i64,
    /// BT-116, the taxable amount.
    pub taxable: Cents,
    /// BT-117, the VAT the invoice states for the category.
    pub tax: Cents,
}

/// The seller (BG-4) as a purchase booking names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seller {
    /// BT-27, the registration name.
    pub name: String,
    /// BT-31, the VAT identifier.
    pub vat_id: Option<String>,
    /// BT-30, the legal registration identifier, such as a KvK number.
    pub legal_id: Option<String>,
    /// BT-84 of the first payment instruction, the account to pay to.
    pub account: Option<String>,
}

/// A read e-invoice whose totals agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invoice {
    /// The document kind.
    pub kind: Kind,
    /// BT-1, the invoice number.
    pub number: String,
    /// BT-2, the issue date.
    pub issued_on: Date,
    /// BT-9, the payment due date of an invoice.
    pub due_on: Option<Date>,
    /// The seller.
    pub seller: Seller,
    /// BT-109, the total without VAT.
    pub net: Cents,
    /// BT-110, the total VAT.
    pub vat: Cents,
    /// BT-112, the total with VAT.
    pub gross: Cents,
    /// BT-113, the amount paid in advance, or zero.
    pub prepaid: Cents,
    /// BT-114, the amount added to round the amount due, or zero.
    pub rounding: Cents,
    /// BT-115, the amount due for payment: BT-112 − BT-113 + BT-114 (BR-CO-16).
    pub payable: Cents,
    /// BG-23, one breakdown per VAT category and rate.
    pub breakdown: Vec<VatBreakdown>,
    /// BT-125 of the first attachment that is a PDF, decoded: the invoice as people read it.
    pub pdf: Option<Vec<u8>>,
}

/// A refused file: what is wrong and where. The message names elements and business terms only,
/// never a value from the file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} ({location})")]
pub struct UblError {
    /// Where in the file.
    pub location: Location,
    /// What is wrong.
    pub kind: ErrorKind,
}

/// A business term of EN 16931: its id and the UBL element that carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Term {
    /// The id, such as `BT-112`.
    pub id: &'static str,
    /// The local name of the UBL element, such as `TaxInclusiveAmount`.
    pub element: &'static str,
}

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorKind {
    /// The file is larger than [`MAX_FILE_BYTES`].
    #[error("the file is larger than {0} bytes")]
    TooLarge(usize),
    /// The file holds more markup than [`MAX_MARKUP`].
    #[error("the file holds more than {0} tags")]
    TooMuchMarkup(usize),
    /// The file is no well-formed XML within the reader's limits.
    #[error("{0}")]
    Xml(opencash_xml::ErrorKind),
    /// The root is no UBL 2.1 `Invoice` or `CreditNote`.
    #[error("the root is no UBL Invoice or CreditNote")]
    NotUbl,
    /// The specification identifier names no CIUS of EN 16931.
    #[error("the customization is no CIUS of EN 16931")]
    NotEn16931,
    /// A mandatory business term is missing.
    #[error("{} ({}) is missing", .0.element, .0.id)]
    Missing(Term),
    /// A business term holds a value its type does not allow.
    #[error("{} ({}) is not readable", .0.element, .0.id)]
    Unreadable(Term),
    /// An amount or the document is in a currency other than the euro.
    #[error("{} ({}) is not in euro", .0.element, .0.id)]
    Currency(Term),
    /// Totals that break a calculation rule of EN 16931.
    #[error("{} ({}) breaks {rule}", .term.element, .term.id)]
    Unbalanced {
        /// The rule, such as `BR-CO-15`.
        rule: &'static str,
        /// The term the rule computes.
        term: Term,
    },
}

const NUMBER: Term = Term {
    id: "BT-1",
    element: "ID",
};
const ISSUE_DATE: Term = Term {
    id: "BT-2",
    element: "IssueDate",
};
const CURRENCY: Term = Term {
    id: "BT-5",
    element: "DocumentCurrencyCode",
};
const TAX_CURRENCY: Term = Term {
    id: "BT-6",
    element: "TaxCurrencyCode",
};
const DUE_DATE: Term = Term {
    id: "BT-9",
    element: "DueDate",
};
const CUSTOMIZATION: Term = Term {
    id: "BT-24",
    element: "CustomizationID",
};
const SELLER_NAME: Term = Term {
    id: "BT-27",
    element: "RegistrationName",
};
const ALLOWANCE: Term = Term {
    id: "BT-92",
    element: "Amount",
};
const CHARGE_INDICATOR: Term = Term {
    id: "BG-20",
    element: "ChargeIndicator",
};
const LINES_NET: Term = Term {
    id: "BT-106",
    element: "LineExtensionAmount",
};
const ALLOWANCES: Term = Term {
    id: "BT-107",
    element: "AllowanceTotalAmount",
};
const CHARGES: Term = Term {
    id: "BT-108",
    element: "ChargeTotalAmount",
};
const NET: Term = Term {
    id: "BT-109",
    element: "TaxExclusiveAmount",
};
const VAT: Term = Term {
    id: "BT-110",
    element: "TaxAmount",
};
const GROSS: Term = Term {
    id: "BT-112",
    element: "TaxInclusiveAmount",
};
const PREPAID: Term = Term {
    id: "BT-113",
    element: "PrepaidAmount",
};
const ROUNDING: Term = Term {
    id: "BT-114",
    element: "PayableRoundingAmount",
};
const PAYABLE: Term = Term {
    id: "BT-115",
    element: "PayableAmount",
};
const TAXABLE: Term = Term {
    id: "BT-116",
    element: "TaxableAmount",
};
const CATEGORY_TAX: Term = Term {
    id: "BT-117",
    element: "TaxAmount",
};
const CATEGORY: Term = Term {
    id: "BT-118",
    element: "ID",
};
const PERCENT: Term = Term {
    id: "BT-119",
    element: "Percent",
};
const ATTACHMENT: Term = Term {
    id: "BT-125",
    element: "EmbeddedDocumentBinaryObject",
};
const LINE_NET: Term = Term {
    id: "BT-131",
    element: "LineExtensionAmount",
};
const TOTALS: Term = Term {
    id: "BG-22",
    element: "LegalMonetaryTotal",
};
const BREAKDOWN: Term = Term {
    id: "BG-23",
    element: "TaxSubtotal",
};
const LINE: Term = Term {
    id: "BG-25",
    element: "InvoiceLine",
};
const SELLER: Term = Term {
    id: "BG-4",
    element: "AccountingSupplierParty",
};

/// Reads a UBL 2.1 invoice or credit note that a CIUS of EN 16931 binds.
///
/// # Errors
///
/// Refuses a file over [`MAX_FILE_BYTES`] or [`MAX_MARKUP`], XML the bounded tree refuses (a
/// document type declaration and with it every entity definition, an undeclared entity, another
/// encoding than UTF-8), a root other than a UBL `Invoice` or `CreditNote`, another specification
/// than EN 16931, a missing or unreadable mandatory term, an amount in another currency than the
/// euro, and totals that break BR-CO-10 to BR-CO-17.
pub fn read(input: &[u8]) -> Result<Invoice, UblError> {
    let start = Location {
        line: 1,
        path: String::new(),
    };
    if input.len() > MAX_FILE_BYTES {
        return Err(UblError {
            location: start,
            kind: ErrorKind::TooLarge(MAX_FILE_BYTES),
        });
    }
    if input.iter().filter(|&&byte| byte == b'<').count() > MAX_MARKUP {
        return Err(UblError {
            location: start,
            kind: ErrorKind::TooMuchMarkup(MAX_MARKUP),
        });
    }
    let text = std::str::from_utf8(input).map_err(|_| UblError {
        location: start.clone(),
        kind: ErrorKind::Xml(opencash_xml::ErrorKind::Encoding),
    })?;
    let tree = Tree::parse(text, &OPTIONS).map_err(|error| UblError {
        location: error.location,
        kind: ErrorKind::Xml(error.kind),
    })?;
    let root = tree.root().ok_or(UblError {
        location: start,
        kind: ErrorKind::NotUbl,
    })?;
    let (kind, line_name) = match (root.namespace(), root.name()) {
        (Some(INVOICE), "Invoice") => (Kind::Invoice, "InvoiceLine"),
        (Some(CREDIT_NOTE), "CreditNote") => (Kind::CreditNote, "CreditNoteLine"),
        _ => return Err(at(root, ErrorKind::NotUbl)),
    };
    let customization = required(root, CBC, CUSTOMIZATION)?;
    if !customization.text().trim().starts_with(EN16931) {
        return Err(at(customization, ErrorKind::NotEn16931));
    }
    euro_code(required(root, CBC, CURRENCY)?, CURRENCY)?;
    if let Some(code) = child(root, CBC, TAX_CURRENCY.element) {
        euro_code(code, TAX_CURRENCY)?;
    }
    let number = text_of(required(root, CBC, NUMBER)?, NUMBER)?;
    let issued_on = date(required(root, CBC, ISSUE_DATE)?, ISSUE_DATE)?;
    let due_on = match (kind, child(root, CBC, DUE_DATE.element)) {
        (Kind::Invoice, Some(due)) => Some(date(due, DUE_DATE)?),
        _ => None,
    };
    let seller = seller(root)?;
    let totals = Totals::of(root)?;
    let (vat, breakdown) = breakdown(root)?;
    let lines = children(root, CAC, line_name)
        .map(|line| amount(required(line, CBC, LINE_NET)?, LINE_NET))
        .collect::<Result<Vec<_>, _>>()?;
    if lines.is_empty() {
        let term = Term {
            element: line_name,
            ..LINE
        };
        return Err(at(root, ErrorKind::Missing(term)));
    }
    let mut allowances = Vec::new();
    let mut charges = Vec::new();
    for allowance in children(root, CAC, "AllowanceCharge") {
        let indicator = required(allowance, CBC, CHARGE_INDICATOR)?;
        let value = amount(required(allowance, CBC, ALLOWANCE)?, ALLOWANCE)?;
        match indicator.text().trim() {
            "true" => charges.push(value),
            "false" => allowances.push(value),
            _ => return Err(at(indicator, ErrorKind::Unreadable(CHARGE_INDICATOR))),
        }
    }
    let invoice = Invoice {
        kind,
        number,
        issued_on,
        due_on,
        seller,
        net: totals.net.1,
        vat: vat.1,
        gross: totals.gross.1,
        prepaid: totals.prepaid.map_or(Cents::ZERO, |(_, cents)| cents),
        rounding: totals.rounding.map_or(Cents::ZERO, |(_, cents)| cents),
        payable: totals.payable.1,
        breakdown: breakdown.iter().map(|(_, row)| row.clone()).collect(),
        pdf: pdf(root)?,
    };
    totals.check(root, vat, &breakdown, &lines, &allowances, &charges)?;

    Ok(invoice)
}

/// Whether a file that names no type of its own opens with the root element of a UBL invoice or
/// credit note, so it is read as one: the XML declaration is optional, and a byte order mark,
/// white space, comments and processing instructions may come before the root.
// NOTE: XML 1.0 (Fifth Edition) section 2.8, `prolog ::= XMLDecl? Misc* (doctypedecl Misc*)?` with
// `Misc ::= Comment | PI | S`; a document type declaration is refused by [`read`] anyway, so its
// presence ends the look here. Only the name is looked at; [`read`] checks the namespace.
#[must_use]
pub fn opens_as_ubl(head: &[u8]) -> bool {
    let mut rest = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    loop {
        rest = rest.trim_ascii_start();
        let close: &[u8] = if rest.starts_with(b"<!--") {
            b"-->"
        } else if rest.starts_with(b"<?") {
            b"?>"
        } else {
            break;
        };
        let Some(end) = rest.windows(close.len()).position(|window| window == close) else {
            return false;
        };
        rest = rest.get(end.saturating_add(close.len())..).unwrap_or_default();
    }
    let Some(tag) = rest.strip_prefix(b"<") else {
        return false;
    };
    let name_end = tag
        .iter()
        .position(|byte| byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/'))
        .unwrap_or(tag.len());
    let name = tag.get(..name_end).unwrap_or_default();
    let local = name.rsplit(|byte| *byte == b':').next().unwrap_or_default();
    // The name must end within what was read, or it may go on beyond it.
    name_end < tag.len() && matches!(local, b"Invoice" | b"CreditNote")
}

/// The document totals (BG-22), each with the element that holds it.
struct Totals<'t> {
    lines_net: (El<'t>, Cents),
    allowances: Option<(El<'t>, Cents)>,
    charges: Option<(El<'t>, Cents)>,
    net: (El<'t>, Cents),
    gross: (El<'t>, Cents),
    prepaid: Option<(El<'t>, Cents)>,
    rounding: Option<(El<'t>, Cents)>,
    payable: (El<'t>, Cents),
}

impl<'t> Totals<'t> {
    fn of(root: El<'t>) -> Result<Self, UblError> {
        let totals = required(root, CAC, TOTALS)?;
        let get = |term: Term| -> Result<(El<'t>, Cents), UblError> {
            let element = required(totals, CBC, term)?;
            Ok((element, amount(element, term)?))
        };
        let optional = |term: Term| -> Result<Option<(El<'t>, Cents)>, UblError> {
            child(totals, CBC, term.element)
                .map(|element| Ok((element, amount(element, term)?)))
                .transpose()
        };

        Ok(Self {
            lines_net: get(LINES_NET)?,
            allowances: optional(ALLOWANCES)?,
            charges: optional(CHARGES)?,
            net: get(NET)?,
            gross: get(GROSS)?,
            prepaid: optional(PREPAID)?,
            rounding: optional(ROUNDING)?,
            payable: get(PAYABLE)?,
        })
    }

    /// Checks the calculation rules of EN 16931 on the totals, in the order the amounts build on
    /// each other, so the first refusal names the term that is off.
    // NOTE: CEN/TC 434 Schematron (docs/specs/si-ubl/schematron/si-ubl-2.0/CenPC434/UBL/
    // EN16931-UBL-model.sch), BR-CO-10 to BR-CO-17. Every amount has at most two decimals
    // (BR-DEC-01 to BR-DEC-23), so the rules' rounding to two decimals is exact in cents.
    fn check(
        &self,
        root: El<'_>,
        vat: (El<'_>, Cents),
        breakdown: &[(El<'_>, VatBreakdown)],
        lines: &[Cents],
        allowances: &[Cents],
        charges: &[Cents],
    ) -> Result<(), UblError> {
        let lines_net = sum(lines.iter().copied(), self.lines_net.0, LINES_NET, "BR-CO-10")?;
        holds(self.lines_net, lines_net, LINES_NET, "BR-CO-10")?;
        let allowed = sum(allowances.iter().copied(), root, ALLOWANCES, "BR-CO-11")?;
        let charged = sum(charges.iter().copied(), root, CHARGES, "BR-CO-12")?;
        check_optional(root, self.allowances, allowed, ALLOWANCES, "BR-CO-11")?;
        check_optional(root, self.charges, charged, CHARGES, "BR-CO-12")?;
        let off = |term, rule| move |_| at(root, ErrorKind::Unbalanced { rule, term });
        let net = self
            .lines_net
            .1
            .checked_sub(self.allowances.map_or(Cents::ZERO, |(_, cents)| cents))
            .and_then(|net| net.checked_add(self.charges.map_or(Cents::ZERO, |(_, cents)| cents)))
            .map_err(off(NET, "BR-CO-13"))?;
        holds(self.net, net, NET, "BR-CO-13")?;
        let category_tax = sum(breakdown.iter().map(|(_, row)| row.tax), vat.0, VAT, "BR-CO-14")?;
        holds(vat, category_tax, VAT, "BR-CO-14")?;
        // NOTE: BR-S-08, BR-Z-08, BR-E-08, BR-AE-08, BR-IC-08, BR-G-08 and BR-O-08 make the taxable
        // amount of each category the sum of its lines and document level allowances and charges,
        // so the categories together hold the total without VAT.
        let taxable = sum(breakdown.iter().map(|(_, row)| row.taxable), vat.0, TAXABLE, "BR-S-08")?;
        if taxable != self.net.1 {
            let first = breakdown.first().map_or(vat.0, |(element, _)| *element);
            return Err(at(
                first,
                ErrorKind::Unbalanced {
                    rule: "BR-S-08",
                    term: TAXABLE,
                },
            ));
        }
        let gross = self.net.1.checked_add(vat.1).map_err(off(GROSS, "BR-CO-15"))?;
        holds(self.gross, gross, GROSS, "BR-CO-15")?;
        let payable = self
            .gross
            .1
            .checked_sub(self.prepaid.map_or(Cents::ZERO, |(_, cents)| cents))
            .and_then(|due| due.checked_add(self.rounding.map_or(Cents::ZERO, |(_, cents)| cents)))
            .map_err(off(PAYABLE, "BR-CO-16"))?;
        holds(self.payable, payable, PAYABLE, "BR-CO-16")?;
        for (element, row) in breakdown {
            if !tax_agrees(row) {
                return Err(at(
                    *element,
                    ErrorKind::Unbalanced {
                        rule: "BR-CO-17",
                        term: CATEGORY_TAX,
                    },
                ));
            }
        }

        Ok(())
    }
}

/// Whether the VAT of a breakdown is its taxable amount times its rate, within the margin the
/// CEN/TC 434 Schematron allows.
// NOTE: BR-CO-17 in EN16931-UBL-model.sch: with a rate that rounds to 0 the tax rounds to 0; else
// abs(tax) - 1 < round(abs(taxable) * rate / 100, 2) < abs(tax) + 1, one euro either way.
// XPath round() goes half up, which on these positive values rounds half away from zero.
fn tax_agrees(row: &VatBreakdown) -> bool {
    let rounds_to_zero = |value: i128, unit: i128| {
        let doubled = value.saturating_mul(2);
        doubled >= unit.saturating_neg() && doubled < unit
    };
    let tax = i128::from(row.tax.get());
    if rounds_to_zero(i128::from(row.percent), 10_000) {
        return rounds_to_zero(tax, 100);
    }
    // Cents times ten-thousandths of a percent, over 100 percent: 1 000 000 units a cent.
    let product = i128::from(row.taxable.get())
        .saturating_abs()
        .saturating_mul(i128::from(row.percent));
    let computed = product.saturating_add(500_000) / 1_000_000;
    let tax = tax.saturating_abs();
    tax.saturating_sub(100) < computed && tax.saturating_add(100) > computed
}

/// Adds amounts up, refusing a sum beyond the range of cents under `rule`.
fn sum(
    mut amounts: impl Iterator<Item = Cents>,
    element: El<'_>,
    term: Term,
    rule: &'static str,
) -> Result<Cents, UblError> {
    amounts.try_fold(Cents::ZERO, |total, cents| {
        total
            .checked_add(cents)
            .map_err(|_| at(element, ErrorKind::Unbalanced { rule, term }))
    })
}

/// Refuses `found` unless it is `expected`, naming `term` and `rule`.
fn holds(found: (El<'_>, Cents), expected: Cents, term: Term, rule: &'static str) -> Result<(), UblError> {
    if found.1 == expected {
        Ok(())
    } else {
        Err(at(found.0, ErrorKind::Unbalanced { rule, term }))
    }
}

/// Checks an optional total: when absent, nothing may add up to it.
fn check_optional(
    root: El<'_>,
    found: Option<(El<'_>, Cents)>,
    expected: Cents,
    term: Term,
    rule: &'static str,
) -> Result<(), UblError> {
    match found {
        Some(found) => holds(found, expected, term, rule),
        None if expected == Cents::ZERO => Ok(()),
        None => Err(at(root, ErrorKind::Unbalanced { rule, term })),
    }
}

/// Reads the seller (BG-4): its registration name, VAT identifier, legal identifier and the
/// account of the first payment instruction.
fn seller(root: El<'_>) -> Result<Seller, UblError> {
    let party = required(
        required(root, CAC, SELLER)?,
        CAC,
        Term {
            element: "Party",
            ..SELLER
        },
    )?;
    let legal = required(
        party,
        CAC,
        Term {
            element: "PartyLegalEntity",
            ..SELLER_NAME
        },
    )?;
    let name = text_of(required(legal, CBC, SELLER_NAME)?, SELLER_NAME)?;
    let vat_id = children(party, CAC, "PartyTaxScheme")
        .find(|scheme| {
            child(*scheme, CAC, "TaxScheme")
                .and_then(|tax| child(tax, CBC, "ID"))
                .is_some_and(|id| id.text().trim().eq_ignore_ascii_case("VAT"))
        })
        .and_then(|scheme| child(scheme, CBC, "CompanyID"))
        .and_then(present);
    let legal_id = child(legal, CBC, "CompanyID").and_then(present);
    let account = children(root, CAC, "PaymentMeans")
        .find_map(|means| child(means, CAC, "PayeeFinancialAccount"))
        .and_then(|account| child(account, CBC, "ID"))
        .and_then(present);

    Ok(Seller {
        name,
        vat_id,
        legal_id,
        account,
    })
}

/// The VAT total (BT-110) and the breakdown rows (BG-23), each with its element.
type Breakdown<'t> = ((El<'t>, Cents), Vec<(El<'t>, VatBreakdown)>);

/// Reads the VAT total in euro (BT-110) and its breakdown (BG-23).
// NOTE: BR-CO-15 takes the one TaxTotal whose TaxAmount is in the document currency; a second one
// in the VAT accounting currency (BT-111) cannot occur, as both currencies must be the euro here.
fn breakdown(root: El<'_>) -> Result<Breakdown<'_>, UblError> {
    let mut totals = children(root, CAC, "TaxTotal");
    let total = totals.next().ok_or_else(|| {
        at(
            root,
            ErrorKind::Missing(Term {
                element: "TaxTotal",
                ..VAT
            }),
        )
    })?;
    if let Some(second) = totals.next() {
        return Err(at(second, ErrorKind::Currency(VAT)));
    }
    let tax = required(total, CBC, VAT)?;
    let vat = (tax, amount(tax, VAT)?);
    let mut rows = Vec::new();
    for subtotal in children(total, CAC, BREAKDOWN.element) {
        let category = required(
            subtotal,
            CAC,
            Term {
                element: "TaxCategory",
                ..BREAKDOWN
            },
        )?;
        let code = required(category, CBC, CATEGORY)?;
        let category_code = match code.text().trim() {
            "S" => VatCategory::Standard,
            "Z" => VatCategory::Zero,
            "E" => VatCategory::Exempt,
            "AE" => VatCategory::ReverseCharge,
            "K" => VatCategory::IntraCommunity,
            "G" => VatCategory::Export,
            "O" => VatCategory::OutsideScope,
            "L" => VatCategory::CanaryIslands,
            "M" => VatCategory::CeutaMelilla,
            "B" => VatCategory::Transferred,
            _ => return Err(at(code, ErrorKind::Unreadable(CATEGORY))),
        };
        // NOTE: BR-O-05: category O carries no rate; it counts as 0 here.
        let percent = match child(category, CBC, PERCENT.element) {
            Some(percent) => decimal(percent, 4)
                .filter(|units| *units >= 0)
                .ok_or_else(|| at(percent, ErrorKind::Unreadable(PERCENT)))?,
            None if category_code == VatCategory::OutsideScope => 0,
            None => return Err(at(category, ErrorKind::Missing(PERCENT))),
        };
        rows.push((
            subtotal,
            VatBreakdown {
                category: category_code,
                percent,
                taxable: amount(required(subtotal, CBC, TAXABLE)?, TAXABLE)?,
                tax: amount(required(subtotal, CBC, CATEGORY_TAX)?, CATEGORY_TAX)?,
            },
        ));
    }
    if rows.is_empty() {
        return Err(at(total, ErrorKind::Missing(BREAKDOWN)));
    }

    Ok((vat, rows))
}

/// Decodes the first attachment (BG-24) that is a PDF.
fn pdf(root: El<'_>) -> Result<Option<Vec<u8>>, UblError> {
    let Some(object) = children(root, CAC, "AdditionalDocumentReference")
        .filter_map(|reference| child(reference, CAC, "Attachment"))
        .filter_map(|attachment| child(attachment, CBC, ATTACHMENT.element))
        .find(|object| object.attribute("mimeCode") == Some("application/pdf"))
    else {
        return Ok(None);
    };
    let compact: Vec<u8> = object
        .text()
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    STANDARD
        .decode(compact)
        .map(Some)
        .map_err(|_| at(object, ErrorKind::Unreadable(ATTACHMENT)))
}

/// Reads an amount: an `xs:decimal` of at most two decimals, in euro.
// NOTE: BR-DEC-01 to BR-DEC-23 allow at most two decimals on every amount; the currencyID of each
// amount is the document currency (BR-CL-03, BR-53), here the euro.
fn amount(element: El<'_>, term: Term) -> Result<Cents, UblError> {
    if element.attribute("currencyID") != Some("EUR") {
        return Err(at(element, ErrorKind::Currency(term)));
    }
    decimal(element, 2)
        .and_then(|cents| Cents::new(cents).ok())
        .ok_or_else(|| at(element, ErrorKind::Unreadable(term)))
}

/// Reads an `xs:decimal` as a whole number of units of 10<sup>-places</sup>.
fn decimal(element: El<'_>, places: usize) -> Option<i64> {
    let text = element.text().trim();
    let (negative, unsigned) = match text.as_bytes().first() {
        Some(b'-') => (true, text.get(1..)?),
        Some(b'+') => (false, text.get(1..)?),
        _ => (false, text),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let value = scaled(whole, fraction, places)?;
    if negative { value.checked_neg() } else { Some(value) }
}

/// Reads an `xs:date`, `YYYY-MM-DD` without a time zone.
fn date(element: El<'_>, term: Term) -> Result<Date, UblError> {
    let text = element.text().trim();
    let well_formed = text.len() == 10
        && text.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    well_formed
        .then(|| text.parse::<Date>().ok())
        .flatten()
        .ok_or_else(|| at(element, ErrorKind::Unreadable(term)))
}

/// Refuses a currency code other than `EUR`.
fn euro_code(element: El<'_>, term: Term) -> Result<(), UblError> {
    if element.text().trim() == "EUR" {
        Ok(())
    } else {
        Err(at(element, ErrorKind::Currency(term)))
    }
}

/// The trimmed text of a mandatory term, refused when empty.
fn text_of(element: El<'_>, term: Term) -> Result<String, UblError> {
    present(element).ok_or_else(|| at(element, ErrorKind::Missing(term)))
}

/// The trimmed text of an element, or `None` when it is empty.
fn present(element: El<'_>) -> Option<String> {
    let text = element.text().trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn required<'t>(parent: El<'t>, namespace: &str, term: Term) -> Result<El<'t>, UblError> {
    child(parent, namespace, term.element).ok_or_else(|| at(parent, ErrorKind::Missing(term)))
}

fn child<'t>(parent: El<'t>, namespace: &str, name: &str) -> Option<El<'t>> {
    children(parent, namespace, name).next()
}

fn children<'t>(parent: El<'t>, namespace: &str, name: &str) -> std::vec::IntoIter<El<'t>> {
    parent
        .children()
        .filter(|element| element.namespace() == Some(namespace) && element.name() == name)
        .collect::<Vec<_>>()
        .into_iter()
}

fn at(element: El<'_>, kind: ErrorKind) -> UblError {
    UblError {
        location: element.location(),
        kind,
    }
}
