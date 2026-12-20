// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use opencash_money::Cents;
use opencash_ubl::{ErrorKind, Kind, MAX_ELEMENTS, MAX_FILE_BYTES, VatBreakdown, VatCategory, opens_as_ubl, read};

use crate::{CREDIT_NOTE, INVOICE};

fn cents(value: i64) -> Cents {
    Cents::new(value).unwrap()
}

/// Reads `INVOICE` with `from` replaced by `to`, which must occur in it.
fn changed(from: &str, to: &str) -> Result<opencash_ubl::Invoice, opencash_ubl::UblError> {
    assert!(INVOICE.contains(from), "the fixture has no {from}");
    read(INVOICE.replacen(from, to, 1).as_bytes())
}

fn unbalanced(result: Result<opencash_ubl::Invoice, opencash_ubl::UblError>) -> (&'static str, &'static str) {
    match result.unwrap_err().kind {
        ErrorKind::Unbalanced { rule, term } => (rule, term.id),
        other => panic!("expected an unbalanced invoice, got {other}"),
    }
}

#[test]
fn reads_an_si_ubl_invoice_in_exact_cents_with_the_vat_per_rate() {
    let invoice = read(INVOICE.as_bytes()).unwrap();

    assert_eq!(invoice.kind, Kind::Invoice);
    assert_eq!(invoice.number, "F-2026-0042");
    assert_eq!(invoice.issued_on.to_string(), "2026-11-03");
    assert_eq!(
        invoice.due_on.map(|date| date.to_string()).as_deref(),
        Some("2026-12-03")
    );
    assert_eq!(invoice.seller.name, "Drukkerij Voorbeeld B.V.");
    assert_eq!(invoice.seller.vat_id.as_deref(), Some("NL000000000B01"));
    assert_eq!(invoice.seller.legal_id.as_deref(), Some("00000000"));
    assert_eq!(invoice.seller.account.as_deref(), Some("NL05TEST0417164300"));
    assert_eq!(
        (invoice.net, invoice.vat, invoice.gross, invoice.payable),
        (cents(19_667), cents(3_330), cents(22_997), cents(22_997))
    );
    assert_eq!(
        invoice.breakdown,
        [
            VatBreakdown {
                category: VatCategory::Standard,
                percent: 210_000,
                taxable: cents(13_000),
                tax: cents(2_730)
            },
            VatBreakdown {
                category: VatCategory::Standard,
                percent: 90_000,
                taxable: cents(6_667),
                tax: cents(600)
            },
        ]
    );
    assert_eq!(invoice.pdf.as_deref(), Some(&b"%PDF-Fake"[..]));
}

#[test]
fn reads_a_peppol_credit_note() {
    let note = read(CREDIT_NOTE.as_bytes()).unwrap();

    assert_eq!(note.kind, Kind::CreditNote);
    assert_eq!(note.number, "C-7");
    assert_eq!(note.due_on, None);
    assert_eq!(
        (note.net, note.vat, note.gross),
        (cents(1_000), cents(210), cents(1_210))
    );
    assert_eq!(note.pdf, None);
}

// NOTE: BR-CO-10 to BR-CO-16 (EN16931-UBL-model.sch): each refusal names the term the rule computes.
#[test]
fn refuses_totals_that_break_a_calculation_rule_naming_the_term() {
    let line_net = r#"<cbc:LineExtensionAmount currencyID="EUR">191.67</cbc:LineExtensionAmount>"#;
    assert_eq!(
        unbalanced(changed(
            line_net,
            r#"<cbc:LineExtensionAmount currencyID="EUR">191.68</cbc:LineExtensionAmount>"#
        )),
        ("BR-CO-10", "BT-106")
    );
    let charges = r#"<cbc:ChargeTotalAmount currencyID="EUR">5.00</cbc:ChargeTotalAmount>"#;
    assert_eq!(
        unbalanced(changed(
            charges,
            r#"<cbc:ChargeTotalAmount currencyID="EUR">5.01</cbc:ChargeTotalAmount>"#
        )),
        ("BR-CO-12", "BT-108")
    );
    assert_eq!(unbalanced(changed(charges, "")), ("BR-CO-12", "BT-108"));
    let net = r#"<cbc:TaxExclusiveAmount currencyID="EUR">196.67</cbc:TaxExclusiveAmount>"#;
    assert_eq!(
        unbalanced(changed(
            net,
            r#"<cbc:TaxExclusiveAmount currencyID="EUR">196.66</cbc:TaxExclusiveAmount>"#
        )),
        ("BR-CO-13", "BT-109")
    );
    assert_eq!(
        unbalanced(changed(
            r#"<cbc:TaxAmount currencyID="EUR">33.30</cbc:TaxAmount>"#,
            r#"<cbc:TaxAmount currencyID="EUR">33.31</cbc:TaxAmount>"#
        )),
        ("BR-CO-14", "BT-110")
    );
    assert_eq!(
        unbalanced(changed(
            r#"<cbc:TaxInclusiveAmount currencyID="EUR">229.97</cbc:TaxInclusiveAmount>"#,
            r#"<cbc:TaxInclusiveAmount currencyID="EUR">229.98</cbc:TaxInclusiveAmount>"#
        )),
        ("BR-CO-15", "BT-112")
    );
    assert_eq!(
        unbalanced(changed(
            r#"<cbc:PayableAmount currencyID="EUR">229.97</cbc:PayableAmount>"#,
            r#"<cbc:PayableAmount currencyID="EUR">200.00</cbc:PayableAmount>"#
        )),
        ("BR-CO-16", "BT-115")
    );
}

#[test]
fn takes_a_prepaid_and_a_rounding_amount_into_the_amount_due() {
    let payable = r#"<cbc:PayableAmount currencyID="EUR">229.97</cbc:PayableAmount>"#;
    let invoice = changed(
        payable,
        r#"<cbc:PrepaidAmount currencyID="EUR">100.00</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID="EUR">0.03</cbc:PayableRoundingAmount><cbc:PayableAmount currencyID="EUR">130.00</cbc:PayableAmount>"#,
    )
    .unwrap();

    assert_eq!((invoice.gross, invoice.payable), (cents(22_997), cents(13_000)));
    assert_eq!((invoice.prepaid, invoice.rounding), (cents(10_000), cents(3)));
    let plain = read(INVOICE.as_bytes()).unwrap();
    assert_eq!((plain.prepaid, plain.rounding), (Cents::ZERO, Cents::ZERO));
}

// NOTE: BR-S-08: the taxable amounts of the categories hold the total without VAT together.
#[test]
fn refuses_taxable_amounts_that_do_not_add_up_to_the_total_without_vat() {
    let result = changed(
        r#"<cbc:TaxableAmount currencyID="EUR">130.00</cbc:TaxableAmount>"#,
        r#"<cbc:TaxableAmount currencyID="EUR">129.00</cbc:TaxableAmount>"#,
    );

    assert_eq!(unbalanced(result), ("BR-S-08", "BT-116"));
}

// NOTE: BR-CO-17 allows the stated VAT within one euro of taxable amount times rate.
#[test]
fn takes_vat_within_a_euro_of_the_rate_and_refuses_it_beyond() {
    // 100.00 at 21 % is 21.00; the totals follow the stated tax.
    let note = |tax: &str, gross: &str| {
        CREDIT_NOTE
            .replace(">10.00<", ">100.00<")
            .replace(">2.10<", &format!(">{tax}<"))
            .replace(">12.10<", &format!(">{gross}<"))
    };

    assert!(read(note("21.99", "121.99").as_bytes()).is_ok());
    assert!(read(note("20.01", "120.01").as_bytes()).is_ok());
    assert_eq!(
        unbalanced(read(note("22.00", "122.00").as_bytes())),
        ("BR-CO-17", "BT-117")
    );
    assert_eq!(
        unbalanced(read(note("20.00", "120.00").as_bytes())),
        ("BR-CO-17", "BT-117")
    );
}

#[test]
fn refuses_an_amount_or_document_in_another_currency() {
    let usd = changed(
        r#"<cbc:PayableAmount currencyID="EUR">"#,
        r#"<cbc:PayableAmount currencyID="USD">"#,
    );
    assert!(matches!(usd.unwrap_err().kind, ErrorKind::Currency(term) if term.id == "BT-115"));
    let document = changed("<cbc:DocumentCurrencyCode>EUR", "<cbc:DocumentCurrencyCode>USD");
    assert!(matches!(document.unwrap_err().kind, ErrorKind::Currency(term) if term.id == "BT-5"));
}

// NOTE: BR-DEC-23: an amount has at most two decimals.
#[test]
fn refuses_an_amount_with_more_than_two_decimals() {
    let result = changed(
        r#"<cbc:PayableAmount currencyID="EUR">229.97</cbc:PayableAmount>"#,
        r#"<cbc:PayableAmount currencyID="EUR">229.970</cbc:PayableAmount>"#,
    );

    assert!(matches!(result.unwrap_err().kind, ErrorKind::Unreadable(term) if term.id == "BT-115"));
}

#[test]
fn refuses_a_missing_mandatory_term_naming_it() {
    let result = changed("<cbc:ID>F-2026-0042</cbc:ID>", "");
    assert!(matches!(result.unwrap_err().kind, ErrorKind::Missing(term) if term.id == "BT-1"));
    let result = changed(
        "<cbc:IssueDate>2026-11-03</cbc:IssueDate>",
        "<cbc:IssueDate>3-11-2026</cbc:IssueDate>",
    );
    assert!(matches!(result.unwrap_err().kind, ErrorKind::Unreadable(term) if term.id == "BT-2"));
}

#[test]
fn refuses_a_file_that_is_no_en_16931_invoice() {
    let result = changed(
        "urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0",
        "urn:www.simplerinvoicing.org:si:si-ubl:1.2",
    );
    assert_eq!(result.unwrap_err().kind, ErrorKind::NotEn16931);
    let statement =
        r#"<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"/>"#;
    assert_eq!(read(statement.as_bytes()).unwrap_err().kind, ErrorKind::NotUbl);
}

// NOTE: OWASP XML External Entity Prevention Cheat Sheet: a DTD carries entity definitions, so it
// is refused whole; that stops entity expansion and external entities alike.
#[test]
fn refuses_entity_expansion_and_external_entities() {
    let laughs = r#"<?xml version="1.0"?>
<!DOCTYPE Invoice [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">&b;</Invoice>"#;
    let external = r#"<?xml version="1.0"?>
<!DOCTYPE Invoice [<!ENTITY secret SYSTEM "file:///etc/passwd">]>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">&secret;</Invoice>"#;
    let undeclared = INVOICE.replacen("F-2026-0042</cbc:ID>", "&secret;</cbc:ID>", 1);

    for hostile in [laughs, external] {
        let kind = read(hostile.as_bytes()).unwrap_err().kind;
        assert_eq!(kind, ErrorKind::Xml(opencash_xml::ErrorKind::DocumentType));
    }
    let kind = read(undeclared.as_bytes()).unwrap_err().kind;
    assert_eq!(kind, ErrorKind::Xml(opencash_xml::ErrorKind::UndeclaredEntity));
}

#[test]
fn refuses_oversized_input_before_parsing_it() {
    let large = format!("{INVOICE}{}", " ".repeat(MAX_FILE_BYTES));
    assert_eq!(
        read(large.as_bytes()).unwrap_err().kind,
        ErrorKind::TooLarge(MAX_FILE_BYTES)
    );
    let flat = format!(
        "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\">{}</Invoice>",
        "<a/>".repeat(MAX_ELEMENTS)
    );
    assert_eq!(
        read(flat.as_bytes()).unwrap_err().kind,
        ErrorKind::Xml(opencash_xml::ErrorKind::TooManyElements(MAX_ELEMENTS))
    );
}

#[test]
fn refuses_text_that_is_no_utf8() {
    let latin = INVOICE.replace("encoding=\"UTF-8\"", "encoding=\"ISO-8859-1\"");
    assert_eq!(
        read(latin.as_bytes()).unwrap_err().kind,
        ErrorKind::Xml(opencash_xml::ErrorKind::Encoding)
    );
}

// NOTE: OWASP ASVS 5.0 5.2.3 asks for bounded processing of an uploaded file: a text of a million
// character references is counted once, not again for each reference.
#[test]
fn reads_a_text_of_many_references_in_linear_time() {
    let note = format!(
        "<cbc:Note>{}</cbc:Note><cbc:InvoiceTypeCode>",
        "&amp;".repeat(1_000_000)
    );
    let started = std::time::Instant::now();

    assert!(changed("<cbc:InvoiceTypeCode>", &note).is_ok());
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

/// The customization of SI-UBL 2.0 (NLCIUS) and of Peppol BIS Billing 3.0, which every receiver in
/// the Netherlands accepts alike.
// NOTE: PASR NL §6 (OpenPeppol, "Peppol Authority Specific Requirements" of the Netherlands; pinned
// as `openpeppol/nl-pasr.pdf` by scripts/vendor/cached-pages.sh, cache only): a receiver in the
// Netherlands is registered for NLCIUS, currently SI-UBL 2.0, next to Peppol BIS Billing 3.0.
const SI_UBL: &str = "urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0";
const PEPPOL_BIS: &str = "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0";

#[test]
fn reads_si_ubl_and_peppol_bis_invoices_alike() {
    for customization in [SI_UBL, PEPPOL_BIS] {
        let invoice = read(INVOICE.replacen(SI_UBL, customization, 1).as_bytes()).unwrap();

        assert_eq!(invoice.payable, cents(22_997), "{customization}");
        assert_eq!(invoice.breakdown.len(), 2, "{customization}");
    }
}

#[test]
fn refuses_unbalanced_si_ubl_and_peppol_bis_invoices_alike() {
    let gross = r#"<cbc:TaxInclusiveAmount currencyID="EUR">229.97</cbc:TaxInclusiveAmount>"#;
    for customization in [SI_UBL, PEPPOL_BIS] {
        let broken = INVOICE.replacen(SI_UBL, customization, 1).replacen(
            gross,
            r#"<cbc:TaxInclusiveAmount currencyID="EUR">229.98</cbc:TaxInclusiveAmount>"#,
            1,
        );

        assert_eq!(
            unbalanced(read(broken.as_bytes())),
            ("BR-CO-15", "BT-112"),
            "{customization}"
        );
    }
}

/// The fixture without its XML declaration.
fn undeclared() -> &'static str {
    INVOICE.split_once("?>\n").unwrap().1
}

// NOTE: XML 1.0 (Fifth Edition) section 2.8: the XML declaration is optional.
#[test]
fn reads_an_invoice_without_an_xml_declaration() {
    let invoice = read(undeclared().as_bytes()).unwrap();

    assert_eq!(invoice.payable, cents(22_997));
    assert!(opens_as_ubl(undeclared().as_bytes()));
}

#[test]
fn knows_a_ubl_root_past_a_byte_order_mark_comments_and_processing_instructions() {
    let credit_note = CREDIT_NOTE.split_once("?>\n").unwrap().1;
    let prefixed = format!(
        "<ubl:Invoice xmlns:ubl=\"{}\"/>",
        "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
    );
    for (index, head) in [
        format!("\u{feff}{}", undeclared()),
        format!("<!-- exported -->\n<?app note?>\r\n\t{}", undeclared()),
        credit_note.to_owned(),
        prefixed,
        INVOICE.to_owned(),
    ]
    .iter()
    .enumerate()
    {
        assert!(opens_as_ubl(head.as_bytes()), "case {index}");
    }
}

#[test]
fn knows_no_ubl_root_in_other_text_or_xml() {
    for (index, head) in [
        "<html><script>alert(1)</script></html>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>",
        "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.02\"/>",
        "<!DOCTYPE Invoice [<!ENTITY a \"b\">]><Invoice/>",
        "<!-- never closed <Invoice/>",
        "Invoice,Amount\n1,2",
        "<InvoiceLine/>",
        "<Invoice",
        "",
    ]
    .iter()
    .enumerate()
    {
        assert!(!opens_as_ubl(head.as_bytes()), "case {index}");
    }
}
