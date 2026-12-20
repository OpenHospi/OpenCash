// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XSD of XAF 4.0 as the reader enforces it: the ODB test file passes, and each kind of
//! violation is refused at its element.

use opencash_money::Cents;
use opencash_xaf::{ErrorKind, MAX_FILE_BYTES, Schema, read};

use super::{ODB_TEST, edit, refusal, refused_at};

#[test]
fn the_vendored_xsd_loads() {
    assert!(Schema::xaf().is_ok());
}

#[test]
fn the_test_file_of_the_odb_package_validates_and_reads() {
    let imported = read(ODB_TEST.as_bytes()).unwrap();

    assert_eq!(imported.fiscal_year, "2024");
    assert_eq!(imported.rgs_version.as_deref(), Some("RGS-1"));
    assert_eq!(imported.accounts.len(), 2);
    assert_eq!(imported.accounts[0].id, "1000");
    assert_eq!(imported.accounts[0].rgs_code.as_deref(), Some("0001"));
    assert_eq!(imported.opening.len(), 2);
    assert_eq!(imported.opening[0].cents, Cents::new(1_111_111).unwrap());
    assert_eq!(imported.opening[1].cents, Cents::new(-1_111_111).unwrap());
}

#[test]
fn refuses_an_element_out_of_the_order_of_the_sequence() {
    let xml = edit(
        &ODB_TEST,
        "<accDesc>KAS</accDesc>\n\t\t\t\t<accTp>B</accTp>",
        "<accTp>B</accTp>\n\t\t\t\t<accDesc>KAS</accDesc>",
    );

    refused_at(
        &xml,
        ErrorKind::MissingElement("accDesc".into()),
        "generalLedger/ledgerAccount[1]",
    );
}

#[test]
fn refuses_a_missing_required_element() {
    let xml = edit(&ODB_TEST, "<companyName>Company</companyName>", "");

    refused_at(
        &xml,
        ErrorKind::MissingElement("companyName".into()),
        "auditfile/company",
    );
}

#[test]
fn refuses_an_element_the_xsd_does_not_declare() {
    let xml = edit(
        &ODB_TEST,
        "<RGScode>0001</RGScode>",
        "<RGScode>0001</RGScode><rgsLevel>5</rgsLevel>",
    );

    refused_at(
        &xml,
        ErrorKind::UnexpectedElement("rgsLevel".into()),
        "ledgerAccount[1]/rgsLevel",
    );
}

#[test]
fn refuses_a_value_outside_an_enumeration() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp>X</accTp>");

    refused_at(&xml, ErrorKind::InvalidValue("accTp".into()), "ledgerAccount[1]/accTp");
}

#[test]
fn refuses_a_fiscal_year_outside_its_pattern() {
    for year in ["24", "2024-25", "2024/2025", "20245"] {
        let xml = edit(
            &ODB_TEST,
            "<fiscalYear>2024</fiscalYear>",
            &format!("<fiscalYear>{year}</fiscalYear>"),
        );

        refused_at(&xml, ErrorKind::InvalidValue("TypeString9".into()), "header/fiscalYear");
    }
}

#[test]
fn refuses_a_string_over_its_maximum_length() {
    let long = "x".repeat(36);
    let xml = edit(&ODB_TEST, "<accID>1000</accID>", &format!("<accID>{long}</accID>"));

    refused_at(
        &xml,
        ErrorKind::InvalidValue("TypeIdentificationString35".into()),
        "accID",
    );
}

#[test]
fn counts_the_length_of_a_string_in_characters() {
    let long = "é".repeat(35);
    let xml = edit(&ODB_TEST, "<accID>1000</accID>", &format!("<accID>{long}</accID>"));
    let xml = edit(&xml, "<accID>1000</accID>", &format!("<accID>{long}</accID>"));
    let xml = edit(&xml, "<accID>1000</accID>", &format!("<accID>{long}</accID>"));

    assert!(read(xml.as_bytes()).is_ok());
}

#[test]
fn refuses_an_amount_with_more_than_two_decimals() {
    let xml = edit(
        &ODB_TEST,
        "<totalDebit>11111.11</totalDebit>",
        "<totalDebit>11111.111</totalDebit>",
    );

    refused_at(
        &xml,
        ErrorKind::InvalidValue("TypeAmount2decimals".into()),
        "openingBalance/totalDebit",
    );
}

#[test]
fn takes_trailing_zeros_and_surrounding_spaces_in_an_amount() {
    // NOTE: XML Schema Part 2 (Second Edition) 3.2.3 and 4.3.12: fractionDigits counts the value,
    // so 11111.110 has two, and a decimal collapses its whitespace.
    let xml = edit(
        &ODB_TEST,
        "<totalDebit>11111.11</totalDebit>",
        "<totalDebit> 11111.110 </totalDebit>",
    );

    assert!(read(xml.as_bytes()).is_ok());
}

#[test]
fn refuses_an_amount_that_is_no_decimal() {
    for amount in ["11.111,11", "1e3", "+ 12", "", "."] {
        let xml = edit(&ODB_TEST, "<amnt>11111.11</amnt>", &format!("<amnt>{amount}</amnt>"));

        refused_at(
            &xml,
            ErrorKind::InvalidValue("TypeAmount2decimals".into()),
            "obLine[1]/amnt",
        );
    }
}

#[test]
fn refuses_a_period_number_over_three_digits() {
    let xml = edit(
        &ODB_TEST,
        "<periodNumber>1</periodNumber>",
        "<periodNumber>1000</periodNumber>",
    );

    refused_at(
        &xml,
        ErrorKind::InvalidValue("TypeNonnegativeinteger3".into()),
        "period[1]/periodNumber",
    );
}

#[test]
fn refuses_a_negative_lines_count() {
    let xml = edit(&ODB_TEST, "<linesCount>2</linesCount>", "<linesCount>-2</linesCount>");

    refused_at(
        &xml,
        ErrorKind::InvalidValue("TypeNonnegativeinteger10".into()),
        "openingBalance/linesCount",
    );
}

#[test]
fn refuses_a_day_its_month_does_not_have() {
    for date in [
        "2024-02-30",
        "2023-02-29",
        "2024-13-01",
        "0000-01-01",
        "2024-1-01",
        "2024-01-01T00:00:00",
    ] {
        let xml = edit(
            &ODB_TEST,
            "<startDate>2024-01-01</startDate>",
            &format!("<startDate>{date}</startDate>"),
        );

        refused_at(&xml, ErrorKind::InvalidValue("xsd:date".into()), "header/startDate");
    }
}

#[test]
fn takes_the_leap_day_of_a_leap_year() {
    let xml = edit(
        &ODB_TEST,
        "<dateCreated>2025-03-01</dateCreated>",
        "<dateCreated>2000-02-29</dateCreated>",
    );

    assert!(read(xml.as_bytes()).is_ok());
}

#[test]
fn refuses_an_attribute_the_xsd_does_not_declare() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp kind=\"x\">B</accTp>");

    refused_at(
        &xml,
        ErrorKind::UnexpectedAttribute("kind".into()),
        "ledgerAccount[1]/accTp",
    );
}

// NOTE: XML 1.0 Fifth Edition section 4.1, WFC Legal Character: a character reference in an
// attribute value must name a Char too.
#[test]
fn refuses_a_character_reference_xml_does_not_allow_in_an_attribute() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp kind=\"&#1;\">B</accTp>");

    assert_eq!(refusal(&xml).kind, ErrorKind::IllegalCharacter);
}

#[test]
fn refuses_an_element_outside_the_namespace() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp xmlns=\"urn:other\">B</accTp>");

    refused_at(&xml, ErrorKind::Namespace, "ledgerAccount[1]/accTp");
}

#[test]
fn refuses_text_between_the_elements_of_a_sequence() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp>B</accTp>loose text");

    refused_at(&xml, ErrorKind::UnexpectedText, "generalLedger/ledgerAccount[1]");
}

#[test]
fn refuses_an_element_inside_a_value() {
    let xml = edit(&ODB_TEST, "<accTp>B</accTp>", "<accTp><b>B</b></accTp>");

    refused_at(&xml, ErrorKind::UnexpectedElement("b".into()), "accTp/b");
}

#[test]
fn names_the_version_of_an_older_file() {
    let xml = ODB_TEST.replace("XmlauditfileXAF_4.0", "XmlauditfileXAF_3.2");

    assert_eq!(refusal(&xml).kind, ErrorKind::OlderVersion("3.2".into()));
}

/// The root of an audit file in the namespace that ends in `version`, as packages that export
/// XAF 3.2, 3.1 or 2.0 write it.
fn older(version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<auditfile xmlns=\"http://www.auditfiles.nl/XAF/{version}\">\n\t<header>\n\t\t<fiscalYear>2026</fiscalYear>\n\t</header>\n</auditfile>\n"
    )
}

#[test]
fn names_each_version_before_four_but_3_2() {
    for version in ["3.1", "2.0"] {
        let error = refusal(&older(version));

        assert_eq!(error.kind, ErrorKind::OlderVersion(version.into()), "{version}");
        assert_eq!(error.location.path, "auditfile");
    }
}

#[test]
fn checks_a_root_in_the_namespace_of_3_2_against_the_structure_of_3_2() {
    refused_at(
        &older("3.2"),
        ErrorKind::MissingElement("startDate".into()),
        "auditfile/header",
    );
}

#[test]
fn refuses_a_root_that_is_no_auditfile_or_names_no_older_version() {
    let other_root = older("3.2").replace("auditfile", "auditFile");
    let newer = older("5.0");
    let no_version = older("3.2").replace("XAF/3.2", "XAF");
    let toelichting = ODB_TEST.replace(
        "http://www.odb.belastingdienst.nl/Belastingdienst/BCPP/1.1/structures/XmlauditfileXAF_4.0",
        "http://www.odb.belastingdienst.nl/XAF/4.0",
    );

    for xml in [other_root, newer, no_version, toelichting] {
        assert_eq!(refusal(&xml).kind, ErrorKind::NotXaf);
    }
}

// NOTE: OWASP ASVS 5.0 5.2.3: a file under the size limit may still hold too many elements.
#[test]
fn refuses_more_elements_than_the_limit() {
    let limit = MAX_FILE_BYTES / 16;
    let xml = edit(&ODB_TEST, "<header>", &format!("<header>{}", "<x/>".repeat(limit)));
    assert!(xml.len() < MAX_FILE_BYTES);

    refused_at(&xml, ErrorKind::TooManyElements(limit), "header");
}

#[test]
fn refuses_a_document_type_declaration() {
    let xml = edit(
        &ODB_TEST,
        "<auditfile ",
        "<!DOCTYPE auditfile [<!ENTITY x \"y\">]>\n<auditfile ",
    );

    assert_eq!(refusal(&xml).kind, ErrorKind::DocumentType);
}

#[test]
fn refuses_an_undeclared_entity() {
    let xml = edit(&ODB_TEST, "<accDesc>KAS</accDesc>", "<accDesc>&kas;</accDesc>");

    assert_eq!(refusal(&xml).kind, ErrorKind::UndeclaredEntity);
}

#[test]
fn reads_iso_8859_1_when_the_declaration_names_it() {
    // NOTE: XMLAuditfileFinancieelVersie_4.0_Toelichting section 3.3 allows UTF-8 and ISO-8859-1.
    let xml = edit(&ODB_TEST, "encoding=\"UTF-8\"", "encoding=\"ISO-8859-1\"");
    let mut bytes = Vec::new();
    for part in xml.split("<accDesc>KAS</accDesc>").enumerate() {
        if part.0 > 0 {
            bytes.extend_from_slice(b"<accDesc>Caf\xe9</accDesc>");
        }
        bytes.extend_from_slice(part.1.as_bytes());
    }

    let imported = read(&bytes).unwrap();

    assert_eq!(imported.accounts[0].description, "Café");
}

#[test]
fn refuses_another_character_set() {
    let xml = edit(&ODB_TEST, "encoding=\"UTF-8\"", "encoding=\"UTF-16\"");

    assert_eq!(refusal(&xml).kind, ErrorKind::Encoding);
}

#[test]
fn refuses_bytes_that_are_not_utf_8() {
    let mut bytes = ODB_TEST.as_bytes().to_vec();
    let at = ODB_TEST.find("KAS").unwrap();
    bytes[at] = 0xff;

    assert_eq!(read(&bytes).unwrap_err().kind, ErrorKind::Encoding);
}
