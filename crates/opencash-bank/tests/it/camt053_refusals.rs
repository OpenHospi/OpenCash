// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Every refusal of the reader, each named where it happened.

use opencash_bank::{ErrorKind, IbanError, MAX_FILE_BYTES, read_camt053};

use crate::{DAILY, EMPTY_DAY, MULTI_ACCOUNT, PAGE_1, PAGE_2, edit, refusal, refused_at};

const ROOT: &str = r#"<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02""#;

#[test]
fn refuses_a_document_type_declaration() {
    // NOTE: a DTD carries entity definitions; XML 1.0 section 2.8.
    let xml = edit(EMPTY_DAY, ROOT, &format!("<!DOCTYPE Document>{ROOT}"));
    assert_eq!(refusal(&xml).kind, ErrorKind::DocumentType);
}

#[test]
fn refuses_entity_expansion() {
    let bomb = r#"<!DOCTYPE Document [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>"#;
    let xml = edit(EMPTY_DAY, ROOT, &format!("{bomb}{ROOT}"));
    let xml = edit(&xml, "MSG-SYNTH-0201", "&b;");
    assert_eq!(refusal(&xml).kind, ErrorKind::DocumentType);
}

#[test]
fn refuses_an_external_entity() {
    let external = r#"<!DOCTYPE Document [<!ENTITY x SYSTEM "file:///etc/passwd">]>"#;
    let xml = edit(EMPTY_DAY, ROOT, &format!("{external}{ROOT}"));
    let xml = edit(&xml, "MSG-SYNTH-0201", "&x;");
    assert_eq!(refusal(&xml).kind, ErrorKind::DocumentType);
}

#[test]
fn refuses_a_reference_to_an_undeclared_entity() {
    // NOTE: XML 1.0 section 4.1, WFC Entity Declared.
    let xml = edit(EMPTY_DAY, "MSG-SYNTH-0201", "MSG&nbsp;0201");
    refused_at(&xml, ErrorKind::UndeclaredEntity, "GrpHdr/MsgId");
}

#[test]
fn refuses_an_illegal_xml_character() {
    // NOTE: XML 1.0 section 2.2, production [2] Char excludes U+0001.
    let xml = edit(EMPTY_DAY, "MSG-SYNTH-0201", "MSG\u{1}0201");
    let error = refusal(&xml);
    assert_eq!(error.kind, ErrorKind::IllegalCharacter);
    assert_eq!(error.location.line, 8);
    let referenced = edit(EMPTY_DAY, "MSG-SYNTH-0201", "MSG&#1;0201");
    refused_at(&referenced, ErrorKind::IllegalCharacter, "GrpHdr/MsgId");
}

#[test]
fn refuses_bytes_that_are_not_utf8_and_another_declared_encoding() {
    let mut bytes = EMPTY_DAY.as_bytes().to_vec();
    let at = EMPTY_DAY.find("MSG-SYNTH").unwrap();
    bytes[at] = 0xff;
    assert_eq!(read_camt053(&bytes).unwrap_err().kind, ErrorKind::NotUtf8);
    let latin = edit(EMPTY_DAY, r#"encoding="UTF-8""#, r#"encoding="ISO-8859-1""#);
    assert_eq!(refusal(&latin).kind, ErrorKind::NotUtf8);
}

#[test]
fn refuses_a_file_over_the_size_limit() {
    let mut bytes = EMPTY_DAY.as_bytes().to_vec();
    bytes.resize(MAX_FILE_BYTES + 1, b' ');
    assert_eq!(
        read_camt053(&bytes).unwrap_err().kind,
        ErrorKind::TooLarge(MAX_FILE_BYTES)
    );
}

#[test]
fn refuses_nesting_deeper_than_the_limit() {
    let deep = format!("{}{}", "<AddtlInf>".repeat(50), "</AddtlInf>".repeat(50));
    let xml = edit(EMPTY_DAY, "</GrpHdr>", &format!("{deep}</GrpHdr>"));
    assert_eq!(refusal(&xml).kind, ErrorKind::TooDeep(40));
}

// NOTE: OWASP ASVS 5.0 5.2.3: a file under the size limit may still hold too many elements.
#[test]
fn refuses_more_elements_than_the_limit() {
    let limit = MAX_FILE_BYTES / 16;
    let xml = edit(EMPTY_DAY, "</GrpHdr>", &format!("{}</GrpHdr>", "<X/>".repeat(limit)));
    assert!(xml.len() < MAX_FILE_BYTES);
    refused_at(&xml, ErrorKind::TooManyElements(limit), "GrpHdr");
}

#[test]
fn refuses_an_over_long_value() {
    let xml = edit(
        DAILY,
        "<AcctSvcrRef>0000000000000001</AcctSvcrRef>",
        &format!("<AcctSvcrRef>{}</AcctSvcrRef>", "1".repeat(36)),
    );
    refused_at(&xml, ErrorKind::TooLong(35), "Stmt/Ntry[1]/AcctSvcrRef");
    let info = edit(
        EMPTY_DAY,
        "</Stmt>",
        &format!("<AddtlStmtInf>{}</AddtlStmtInf></Stmt>", "x".repeat(501)),
    );
    refused_at(&info, ErrorKind::TooLong(500), "Stmt/AddtlStmtInf");
}

#[test]
fn refuses_a_repeated_element_that_may_occur_once() {
    let xml = edit(
        DAILY,
        "<CdtDbtInd>DBIT</CdtDbtInd>\r\n        <Sts>",
        "<CdtDbtInd>DBIT</CdtDbtInd><CdtDbtInd>DBIT</CdtDbtInd><Sts>",
    );
    refused_at(&xml, ErrorKind::Repeated, "Ntry[2]/CdtDbtInd[2]");
}

#[test]
fn refuses_an_element_out_of_order_unknown_or_missing() {
    let swapped = edit(
        DAILY,
        "<Sts>BOOK</Sts>\r\n        <BookgDt>\r\n          <Dt>2026-03-02</Dt>\r\n        </BookgDt>",
        "<BookgDt><Dt>2026-03-02</Dt></BookgDt><Sts>BOOK</Sts>",
    );
    refused_at(&swapped, ErrorKind::OutOfOrder, "Ntry[1]/Sts");
    let unknown = edit(DAILY, "<Sts>BOOK</Sts>", "<Sts>BOOK</Sts><Foo/>");
    refused_at(&unknown, ErrorKind::UnexpectedElement, "Ntry[1]/Foo");
    let missing = edit(DAILY, "<Sts>BOOK</Sts>", "");
    refused_at(&missing, ErrorKind::Missing("Sts"), "Stmt/Ntry[1]");
}

#[test]
fn refuses_text_next_to_child_elements() {
    let xml = edit(EMPTY_DAY, "<GrpHdr>", "<GrpHdr>loose text");
    assert_eq!(refusal(&xml).kind, ErrorKind::MixedContent);
}

#[test]
fn refuses_another_message_or_namespace() {
    let other = EMPTY_DAY.replace("camt.053.001.02", "camt.052.001.02");
    assert_eq!(refusal(&other).kind, ErrorKind::UnknownMessage);
    let foreign = edit(EMPTY_DAY, "<MsgId>", r#"<MsgId xmlns="urn:example:other">"#);
    assert_eq!(refusal(&foreign).kind, ErrorKind::Namespace);
}

#[test]
fn refuses_an_entry_that_is_not_booked() {
    // NOTE: ABN AMRO addendum v1.5 section 1.4: only entered transactions.
    let xml = edit(
        DAILY,
        "<Sts>BOOK</Sts>\r\n        <BookgDt>\r\n          <DtTm>",
        "<Sts>PDNG</Sts>\r\n        <BookgDt>\r\n          <DtTm>",
    );
    let error = refused_at(&xml, ErrorKind::NotBooked, "Stmt/Ntry[2]");
    assert!(error.to_string().contains("Ntry[2]"), "{error}");
}

#[test]
fn refuses_an_entry_without_a_booking_date() {
    let xml = edit(
        MULTI_ACCOUNT,
        "<BookgDt>\n          <Dt>2026-03-03</Dt>\n        </BookgDt>",
        "",
    );
    refused_at(&xml, ErrorKind::NoBookingDate, "Stmt[2]/Ntry");
}

#[test]
fn refuses_inconsistent_balances() {
    let closing = edit(
        DAILY,
        r#"<Amt Ccy="EUR">774.75</Amt>"#,
        r#"<Amt Ccy="EUR">774.76</Amt>"#,
    );
    refused_at(&closing, ErrorKind::BalanceMismatch, "BkToCstmrStmt/Stmt");
    let opening = edit(
        MULTI_ACCOUNT,
        r#"<Amt Ccy="EUR">500.00</Amt>"#,
        r#"<Amt Ccy="EUR">500.01</Amt>"#,
    );
    refused_at(&opening, ErrorKind::BalanceMismatch, "Stmt[1]");
    let no_opening = edit(EMPTY_DAY, "<Cd>PRCD</Cd>", "<Cd>OPAV</Cd>");
    refused_at(&no_opening, ErrorKind::Balances, "Stmt");
    let two_closings = edit(DAILY, "<Cd>CLAV</Cd>", "<Cd>CLBD</Cd>");
    refused_at(&two_closings, ErrorKind::Balances, "Stmt");
    let two_openings = edit(DAILY, "<Cd>FWAV</Cd>", "<Cd>OPBD</Cd>");
    refused_at(&two_openings, ErrorKind::Balances, "Stmt");
}

#[test]
fn refuses_a_page_break_without_interim_balances() {
    let first = edit(PAGE_1, "<Cd>INTM</Cd>", "<Cd>XXXX</Cd>");
    refused_at(&first, ErrorKind::Balances, "Stmt");
    let last = edit(PAGE_2, "<Cd>INTM</Cd>", "<Cd>XXXX</Cd>");
    refused_at(&last, ErrorKind::Balances, "Stmt");
    let unfinished = edit(PAGE_2, "<LastPgInd>true</LastPgInd>", "<LastPgInd>false</LastPgInd>");
    refused_at(&unfinished, ErrorKind::Balances, "Stmt");
}

#[test]
fn refuses_a_batch_whose_count_total_or_currency_does_not_match() {
    let count = edit(DAILY, "<NbOfTxs>2</NbOfTxs>", "<NbOfTxs>3</NbOfTxs>");
    refused_at(&count, ErrorKind::BatchMismatch, "Ntry[3]/NtryDtls/Btch");
    let total = edit(
        DAILY,
        r#"<TtlAmt Ccy="EUR">300.00</TtlAmt>"#,
        r#"<TtlAmt Ccy="EUR">299.00</TtlAmt>"#,
    );
    refused_at(&total, ErrorKind::BatchMismatch, "Ntry[3]/NtryDtls/Btch");
    let entry = edit(
        DAILY,
        r#"<TtlAmt Ccy="EUR">50.00</TtlAmt>"#,
        r#"<TtlAmt Ccy="EUR">49.00</TtlAmt>"#,
    );
    refused_at(&entry, ErrorKind::BatchMismatch, "Stmt/Ntry[4]");
    let currency = edit(
        DAILY,
        r#"<TtlAmt Ccy="EUR">300.00</TtlAmt>"#,
        r#"<TtlAmt Ccy="USD">300.00</TtlAmt>"#,
    );
    refused_at(&currency, ErrorKind::BatchMismatch, "Btch/TtlAmt");
}

#[test]
fn refuses_a_summary_that_does_not_match_the_entries() {
    for (from, to) in [
        ("<NbOfNtries>7</NbOfNtries>", "<NbOfNtries>8</NbOfNtries>"),
        ("<Sum>585.75</Sum>", "<Sum>585.70</Sum>"),
        (
            "<TtlNetNtryAmt>225.25</TtlNetNtryAmt>",
            "<TtlNetNtryAmt>225.20</TtlNetNtryAmt>",
        ),
        ("<Sum>180.25</Sum>", "<Sum>180.00</Sum>"),
        ("<NbOfNtries>4</NbOfNtries>", "<NbOfNtries>3</NbOfNtries>"),
    ] {
        refused_at(&edit(DAILY, from, to), ErrorKind::SummaryMismatch, "Stmt/TxsSummry");
    }
}

#[test]
fn refuses_an_amount_the_schema_or_euro_cents_cannot_hold() {
    let amount = r#"<Amt Ccy="EUR">125.00</Amt>"#;
    refused_at(
        &edit(DAILY, amount, r#"<Amt Ccy="USD">125.00</Amt>"#),
        ErrorKind::NotEuro,
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, amount, r#"<Amt Ccy="EUR">125.001</Amt>"#),
        ErrorKind::SubCent,
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, amount, r#"<Amt Ccy="EUR">-125.00</Amt>"#),
        ErrorKind::InvalidValue,
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, amount, r#"<Amt Ccy="EUR">1,25</Amt>"#),
        ErrorKind::InvalidValue,
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, amount, r#"<Amt Ccy="EUR">125.000000</Amt>"#),
        ErrorKind::InvalidValue,
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, amount, r#"<Amt>125.00</Amt>"#),
        ErrorKind::Missing("Ccy"),
        "Ntry[1]/Amt",
    );
    refused_at(
        &edit(DAILY, "<Ccy>EUR</Ccy>", "<Ccy>USD</Ccy>"),
        ErrorKind::NotEuro,
        "Acct/Ccy",
    );
}

#[test]
fn takes_an_amount_with_trailing_zero_decimals_and_surrounding_space() {
    let xml = edit(
        DAILY,
        r#"<Amt Ccy="EUR">125.00</Amt>"#,
        r#"<Amt Ccy="EUR"> 125.00000 </Amt>"#,
    );
    assert_eq!(
        crate::read(&xml).statements[0].transactions[0].amount.amount.get(),
        12_500
    );
}

#[test]
fn refuses_a_date_the_schema_refuses() {
    for bad in ["2026-02-30", "2026-3-02", "02-03-2026", "2026-03-02T"] {
        let xml = edit(DAILY, "<Dt>2026-03-01</Dt>", &format!("<Dt>{bad}</Dt>"));
        refused_at(&xml, ErrorKind::InvalidValue, "Bal[1]/Dt/Dt");
    }
    let time = edit(
        DAILY,
        "<DtTm>2026-03-02T10:30:00+01:00</DtTm>",
        "<DtTm>2026-03-02T25:30:00</DtTm>",
    );
    refused_at(&time, ErrorKind::InvalidValue, "BookgDt/DtTm");
}

#[test]
fn refuses_an_account_iban_that_fails_its_check_showing_only_its_last_four_characters() {
    let xml = edit(
        DAILY,
        "<IBAN>NL69TEST0000000001</IBAN>",
        "<IBAN>NL68TEST0000000001</IBAN>",
    );
    let error = refused_at(
        &xml,
        ErrorKind::Iban(IbanError::CheckDigits(opencash_bank::MaskedIban::of("0001"))),
        "Acct/Id/IBAN",
    );
    assert!(!error.to_string().contains("NL68TEST"), "{error}");
}

#[test]
fn refuses_an_unexpected_attribute() {
    let xml = edit(DAILY, "<Sts>BOOK</Sts>", r#"<Sts kind="x">BOOK</Sts>"#);
    refused_at(&xml, ErrorKind::UnexpectedAttribute("kind".into()), "Ntry[1]/Sts");
}

#[test]
fn names_the_line_of_a_refusal() {
    let xml = edit(DAILY, "<Sts>BOOK</Sts>", "<Sts>INFO</Sts>");
    let error = refusal(&xml);
    let line = DAILY.lines().position(|l| l.contains("<Sts>BOOK</Sts>")).unwrap();
    let entry_line = DAILY
        .lines()
        .take(line)
        .collect::<Vec<_>>()
        .iter()
        .rposition(|l| l.contains("<Ntry>"))
        .unwrap();
    assert_eq!(usize::try_from(error.location.line).unwrap(), entry_line + 1);
}
