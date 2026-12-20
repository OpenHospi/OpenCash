// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The structure of XAF 3.2, as its functional specification states it.
//!
//! No official copy of the 3.2 XSD is published any more, so the reader holds the message as
//! code instead: every element in its order, how often it occurs, and the format of its value.
// NOTE: the source is "XML Auditfile Financieel 3.2" of 1 September 2017, the struck text of
// XMLAuditfileXAF_4.0_met_revisie_naar_XAF_3.2.pdf in the ODB package 4.0.3. "V" is required and
// "F" optional; "an..n" is text of at most n characters, "a n" exactly n letters, "n..n" digits,
// "n..n,m" a decimal with m decimals. Where a "Nadere specificatie 2017: Lengte restrictie" is
// shorter than the format, the shorter one holds.

use super::{Base, Content, Element, SchemaError, SimpleType, pattern};

/// The namespace of an XAF 3.2 file.
pub const NAMESPACE_3_2: &str = "http://www.auditfiles.nl/XAF/3.2";

const ONE: (u32, u32) = (1, 1);
const OPTIONAL: (u32, u32) = (0, 1);
const ANY: (u32, u32) = (0, u32::MAX);

/// Returns the `auditfile` of XAF 3.2.
pub(super) fn auditfile() -> Result<Element, SchemaError> {
    Ok(group(
        "auditfile",
        ONE,
        vec![
            group(
                "header",
                ONE,
                vec![
                    // "Aanduiding van het boekjaar (EEJJ) [...] EEJJ-EEJJ".
                    text("fiscalYear", ONE, with_pattern(an(9), r"\d{4}|\d{4}-\d{4}")?),
                    text("startDate", ONE, date()),
                    text("endDate", ONE, date()),
                    text("curCode", ONE, letters(3)?),
                    text("dateCreated", ONE, date()),
                    text("softwareDesc", OPTIONAL, an(50)),
                    text("softwareVersion", OPTIONAL, an(20)),
                ],
            ),
            company()?,
        ],
    ))
}

fn company() -> Result<Element, SchemaError> {
    Ok(group(
        "company",
        ONE,
        vec![
            text("companyIdent", OPTIONAL, an(35)),
            text("companyName", ONE, an(255)),
            text("taxRegistrationCountry", ONE, letters(2)?),
            text("taxRegIdent", ONE, an(30)),
            group("streetAddress", ANY, address()?),
            group("postalAddress", ANY, address()?),
            group(
                "customersSuppliers",
                OPTIONAL,
                vec![group("customerSupplier", ANY, customer_supplier(false)?)],
            ),
            general_ledger(),
            group(
                "vatCodes",
                OPTIONAL,
                vec![group(
                    "vatCode",
                    ANY,
                    vec![
                        text("vatID", ONE, an(35)),
                        text("vatDesc", ONE, an(100)),
                        text("vatToPayAccID", OPTIONAL, an(35)),
                        text("vatToClaimAccID", OPTIONAL, an(35)),
                    ],
                )],
            ),
            group(
                "periods",
                OPTIONAL,
                vec![group(
                    "period",
                    ANY,
                    vec![
                        text("periodNumber", ONE, digits(3)),
                        text("periodDesc", OPTIONAL, an(50)),
                        text("startDatePeriod", ONE, date()),
                        text("startTimePeriod", OPTIONAL, time()?),
                        text("endDatePeriod", ONE, date()),
                        text("endTimePeriod", OPTIONAL, time()?),
                    ],
                )],
            ),
            opening_balance()?,
            transactions()?,
        ],
    ))
}

fn address() -> Result<Vec<Element>, SchemaError> {
    Ok(vec![
        text("streetname", OPTIONAL, an(100)),
        text("number", OPTIONAL, an(15)),
        text("numberExtension", OPTIONAL, an(50)),
        text("property", OPTIONAL, an(50)),
        text("city", OPTIONAL, an(50)),
        text("postalCode", OPTIONAL, an(10)),
        text("region", OPTIONAL, an(50)),
        text("country", OPTIONAL, letters(2)?),
    ])
}

fn change_info() -> Element {
    group(
        "changeInfo",
        OPTIONAL,
        vec![
            text("userID", OPTIONAL, an(35)),
            text("changeDateTime", OPTIONAL, an(24)),
            text("changeDescription", OPTIONAL, an(999)),
        ],
    )
}

/// A `customerSupplier`, or one of its history, where only the code and the bank account
/// number are optional.
fn customer_supplier(history: bool) -> Result<Vec<Element>, SchemaError> {
    let required = if history { OPTIONAL } else { ONE };
    let mut elements = vec![
        text("custSupID", required, an(35)),
        text("custSupName", OPTIONAL, an(50)),
        text("contact", OPTIONAL, an(50)),
        text("telephone", OPTIONAL, an(30)),
        text("fax", OPTIONAL, an(30)),
        text("eMail", OPTIONAL, an(255)),
        text("website", OPTIONAL, an(255)),
        text("commerceNr", OPTIONAL, an(100)),
        text("taxRegistrationCountry", OPTIONAL, letters(2)?),
        text("taxRegIdent", OPTIONAL, an(30)),
        text("relationshipID", OPTIONAL, an(35)),
        text(
            "custSupTp",
            OPTIONAL,
            code("Customer Supplier Code", &["B", "C", "O", "S"]),
        ),
        text("custSupGrpID", OPTIONAL, an(35)),
        text("custCreditLimit", OPTIONAL, amount()),
        text("supplierLimit", OPTIONAL, amount()),
        group("streetAddress", ANY, address()?),
        group("postalAddress", ANY, address()?),
        group(
            "bankAccount",
            ANY,
            vec![text("bankAccNr", required, an(35)), text("bankIdCd", OPTIONAL, an(35))],
        ),
        change_info(),
    ];
    if !history {
        elements.push(group(
            "customerSupplierHistory",
            OPTIONAL,
            vec![group("customerSupplier", ANY, customer_supplier(true)?)],
        ));
    }

    Ok(elements)
}

/// The account fields of a `ledgerAccount` and of a `glAccount` of its history.
fn account(required: (u32, u32)) -> Vec<Element> {
    vec![
        text("accID", required, an(35)),
        text("accDesc", required, an(255)),
        text("accTp", required, code("Accounttype", &["B", "M", "P"])),
        text("leadCode", OPTIONAL, an(999)),
        text("leadDescription", OPTIONAL, an(999)),
        text("leadReference", OPTIONAL, an(999)),
        text("leadCrossRef", OPTIONAL, an(999)),
    ]
}

fn general_ledger() -> Element {
    let mut ledger_account = account(ONE);
    ledger_account.extend([
        group(
            "taxonomy",
            ANY,
            vec![
                text("taxoRef", ONE, an(255)),
                group(
                    "entryPoint",
                    ANY,
                    vec![
                        text("entryPointRef", ONE, an(255)),
                        text("conceptRef", ONE, an(255)),
                        group("domainMember", ANY, vec![text("domainMemberRef", ONE, an(255))]),
                    ],
                ),
            ],
        ),
        change_info(),
        group(
            "glAccountHistory",
            OPTIONAL,
            vec![group("glAccount", ANY, {
                let mut history = account(OPTIONAL);
                history.push(change_info());
                history
            })],
        ),
    ]);

    group(
        "generalLedger",
        OPTIONAL,
        vec![
            group("ledgerAccount", (1, u32::MAX), ledger_account),
            group(
                "basics",
                OPTIONAL,
                vec![group(
                    "basic",
                    ANY,
                    vec![
                        text(
                            "basicType",
                            ONE,
                            code("Basic Type", &["02", "03", "04", "05", "12", "14", "23", "29", "30"]),
                        ),
                        text("basicID", ONE, an(35)),
                        text("basicDesc", ONE, an(9999)),
                    ],
                )],
            ),
        ],
    )
}

/// The `linesCount`, `totalDebit` and `totalCredit` that open the opening balance, the
/// transactions and each subledger.
fn totals() -> [Element; 3] {
    [
        text("linesCount", ONE, digits(10)),
        text("totalDebit", ONE, amount()),
        text("totalCredit", ONE, amount()),
    ]
}

/// The fields of a subledger line that follow its amount type.
fn subledger_line_tail() -> Result<Vec<Element>, SchemaError> {
    Ok(vec![
        text("docRef", OPTIONAL, an(255)),
        text("recRef", OPTIONAL, an(255)),
        text("matchKeyID", OPTIONAL, an(35)),
        text("custSupID", OPTIONAL, an(35)),
        text("invRef", OPTIONAL, an(255)),
        text("invPurSalTp", OPTIONAL, code("PurchaseSales", &["P", "S"])),
        text("invTp", OPTIONAL, debit_credit()),
        text("invDt", OPTIONAL, date()),
        text("invDueDt", OPTIONAL, date()),
        text("mutTp", OPTIONAL, code("Mutation Type", &["I", "P", "Z"])),
        text("costID", OPTIONAL, an(35)),
        text("prodID", OPTIONAL, an(35)),
        text("projID", OPTIONAL, an(35)),
        text("artGrpID", OPTIONAL, an(35)),
        text("qntityID", OPTIONAL, an(35)),
        text("qntity", OPTIONAL, digits(10)),
    ])
}

fn subledger(name: &str, line: Element) -> Element {
    let mut fields = vec![
        text("sbType", ONE, code("Subledger Type", &["CS", "CU", "SU", "ZZ"])),
        text("sbDesc", OPTIONAL, an(9999)),
    ];
    fields.extend(totals());
    fields.push(line);
    group(name, ANY, fields)
}

fn opening_balance() -> Result<Element, SchemaError> {
    let mut fields = vec![text("opBalDate", ONE, date()), text("opBalDesc", OPTIONAL, an(100))];
    fields.extend(totals());
    fields.push(group(
        "obLine",
        ANY,
        vec![
            text("nr", ONE, an(35)),
            text("accID", ONE, an(35)),
            text("amnt", ONE, amount()),
            text("amntTp", ONE, debit_credit()),
        ],
    ));
    let mut line = vec![
        text("nr", ONE, an(35)),
        text("obLineNr", ONE, an(35)),
        text("desc", OPTIONAL, an(9999)),
        text("amnt", ONE, amount()),
        text("amntTp", ONE, debit_credit()),
    ];
    line.extend(subledger_line_tail()?);
    fields.push(group(
        "obSubledgers",
        OPTIONAL,
        vec![subledger("obSubledger", group("obSbLine", ANY, line))],
    ));

    Ok(group("openingBalance", OPTIONAL, fields))
}

fn vat_and_currency() -> Result<[Element; 2], SchemaError> {
    Ok([
        group(
            "vat",
            (0, 99),
            vec![
                text("vatID", ONE, an(35)),
                text("vatPerc", ONE, percentage()),
                text("vatAmnt", ONE, amount()),
                text("vatAmntTp", ONE, debit_credit()),
            ],
        ),
        group(
            "currency",
            OPTIONAL,
            vec![text("curCode", ONE, letters(3)?), text("curAmnt", ONE, amount())],
        ),
    ])
}

fn transactions() -> Result<Element, SchemaError> {
    let mut line = vec![
        text("nr", ONE, an(35)),
        text("accID", ONE, an(35)),
        text("docRef", ONE, an(255)),
        text("effDate", ONE, date()),
        text("desc", OPTIONAL, an(9999)),
        text("amnt", ONE, amount()),
        text("amntTp", ONE, debit_credit()),
        text("recRef", OPTIONAL, an(255)),
        text("matchKeyID", OPTIONAL, an(35)),
        text("custSupID", OPTIONAL, an(35)),
        text("invRef", OPTIONAL, an(255)),
        text("orderRef", OPTIONAL, an(255)),
        text("receivingDocRef", OPTIONAL, an(255)),
        text("shipDocRef", OPTIONAL, an(255)),
        text("costID", OPTIONAL, an(35)),
        text("prodID", OPTIONAL, an(35)),
        text("projID", OPTIONAL, an(35)),
        text("artGrpID", OPTIONAL, an(35)),
        text("workCostArrRef", OPTIONAL, an(255)),
        text("qntityID", OPTIONAL, an(35)),
        text("qntity", OPTIONAL, digits(10)),
        text("bankAccNr", OPTIONAL, an(35)),
        text("bankIdCd", OPTIONAL, an(35)),
    ];
    line.extend(vat_and_currency()?);
    let transaction = group(
        "transaction",
        ANY,
        vec![
            text("nr", ONE, an(35)),
            text("desc", OPTIONAL, an(9999)),
            text("periodNumber", ONE, digits(3)),
            text("trDt", ONE, date()),
            text("amnt", OPTIONAL, amount()),
            text("amntTp", OPTIONAL, debit_credit()),
            text("sourceID", OPTIONAL, an(35)),
            text("userID", OPTIONAL, an(35)),
            group("trLine", ANY, line),
        ],
    );
    let journal = group(
        "journal",
        ANY,
        vec![
            text("jrnID", ONE, an(35)),
            text("desc", ONE, an(9999)),
            text(
                "jrnTp",
                OPTIONAL,
                code("Journal type", &["B", "C", "G", "M", "O", "P", "S", "T", "Y", "Z"]),
            ),
            text("offsetAccID", OPTIONAL, an(35)),
            text("bankAccNr", OPTIONAL, an(35)),
            transaction,
        ],
    );
    let mut sb_line = vec![
        text("nr", ONE, an(35)),
        text("jrnID", ONE, an(35)),
        text("trNr", ONE, an(35)),
        text("trLineNr", ONE, an(35)),
        text("desc", OPTIONAL, an(9999)),
        text("amnt", ONE, amount()),
        text("amntTp", ONE, debit_credit()),
    ];
    sb_line.extend(subledger_line_tail()?);
    sb_line.extend(vat_and_currency()?);
    let mut fields = Vec::from(totals());
    fields.push(journal);
    fields.push(group(
        "subledgers",
        OPTIONAL,
        vec![subledger("subledger", group("sbLine", ANY, sb_line))],
    ));

    Ok(group("transactions", OPTIONAL, fields))
}

fn group(name: &str, (min, max): (u32, u32), children: Vec<Element>) -> Element {
    Element {
        name: name.to_owned(),
        min,
        max,
        content: Content::Sequence(children),
    }
}

fn text(name: &str, (min, max): (u32, u32), simple: SimpleType) -> Element {
    Element {
        name: name.to_owned(),
        min,
        max,
        content: Content::Simple(simple),
    }
}

/// `an..n`: text of at most `max` characters.
fn an(max: usize) -> SimpleType {
    SimpleType {
        max_length: Some(max),
        ..SimpleType::builtin(&format!("an..{max}"), Base::String)
    }
}

/// `a n`: exactly `length` characters that are no digits, as the code lists ISO 3166 and
/// ISO 4217 are.
fn letters(length: usize) -> Result<SimpleType, SchemaError> {
    with_pattern(
        SimpleType {
            length: Some(length),
            ..SimpleType::builtin(&format!("a{length}"), Base::String)
        },
        r"\D*",
    )
}

/// `n..n`: a whole number of at most `max` digits.
fn digits(max: usize) -> SimpleType {
    SimpleType {
        total_digits: Some(max),
        ..SimpleType::builtin(&format!("n..{max}"), Base::NonNegativeInteger)
    }
}

/// `n..20,2`: an amount in cents.
fn amount() -> SimpleType {
    SimpleType {
        total_digits: Some(20),
        fraction_digits: Some(2),
        ..SimpleType::builtin("n..20,2", Base::Decimal)
    }
}

/// `n..8,3`: a btw percentage, never below zero.
fn percentage() -> SimpleType {
    SimpleType {
        total_digits: Some(8),
        fraction_digits: Some(3),
        non_negative: true,
        ..SimpleType::builtin("n..8,3", Base::Decimal)
    }
}

/// A "W3C date datatype".
fn date() -> SimpleType {
    SimpleType::builtin("xsd:date", Base::Date)
}

/// `n..14`, a "W3C time datatype" such as 08:00:00.
fn time() -> Result<SimpleType, SchemaError> {
    with_pattern(
        SimpleType {
            max_length: Some(14),
            ..SimpleType::builtin("n..14", Base::String)
        },
        r"([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d+)?(Z|[+\-]\d{2}:\d{2})?",
    )
}

fn debit_credit() -> SimpleType {
    code("DebitCredit", &["C", "D"])
}

/// A value of the code list `list`.
fn code(list: &str, values: &[&str]) -> SimpleType {
    SimpleType {
        enumeration: values.iter().map(|value| (*value).to_owned()).collect(),
        ..SimpleType::builtin(&format!("code list {list}"), Base::String)
    }
}

fn with_pattern(mut simple: SimpleType, xsd: &str) -> Result<SimpleType, SchemaError> {
    simple.patterns.push(pattern(xsd)?);
    Ok(simple)
}
