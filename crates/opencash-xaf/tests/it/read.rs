// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The rules of the functional specification on the chart and the opening balance, and the
//! exact reading of amounts.

use opencash_money::Cents;
use opencash_xaf::{AccountKind, ErrorKind, read};

use super::{ODB_PUBLISHED, ODB_TEST, edit, refusal, refused_at};

/// The ODB test file with its two opening lines of `first` and `second`, and totals to match.
fn opening(first: (&str, &str), second: (&str, &str), totals: (&str, &str)) -> String {
    let xml = edit(
        &ODB_TEST,
        "<amnt>11111.11</amnt>\n\t\t\t\t<amntTp>D</amntTp>",
        &format!("<amnt>{}</amnt>\n\t\t\t\t<amntTp>{}</amntTp>", first.0, first.1),
    );
    let xml = edit(
        &xml,
        "<amnt>11111.11</amnt>\n\t\t\t\t<amntTp>C</amntTp>",
        &format!("<amnt>{}</amnt>\n\t\t\t\t<amntTp>{}</amntTp>", second.0, second.1),
    );
    let xml = edit(
        &xml,
        "<totalDebit>11111.11</totalDebit>",
        &format!("<totalDebit>{}</totalDebit>", totals.0),
    );
    edit(
        &xml,
        "<totalCredit>11111.11</totalCredit>",
        &format!("<totalCredit>{}</totalCredit>", totals.1),
    )
}

#[test]
fn reads_amounts_as_exact_cents() {
    for (written, cents) in [("0.10", 10), ("+5", 500), ("1.5", 150), ("007.05", 705), (".99", 99)] {
        let xml = opening((written, "D"), (written, "C"), (written, written));

        let imported = read(xml.as_bytes()).unwrap();

        assert_eq!(imported.opening[0].cents, Cents::new(cents).unwrap(), "{written}");
        assert_eq!(imported.opening[1].cents, Cents::new(-cents).unwrap(), "{written}");
    }
}

#[test]
fn reads_a_negative_debit_as_a_credit() {
    let xml = opening(("-25.00", "D"), ("-25.00", "C"), ("-25.00", "-25.00"));

    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.opening[0].cents, Cents::new(-2_500).unwrap());
    assert_eq!(imported.opening[1].cents, Cents::new(2_500).unwrap());
}

#[test]
fn refuses_an_unbalanced_opening_balance_whole() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, rule [0006]: totalDebit equals totalCredit.
    let xml = opening(("100.00", "D"), ("99.99", "C"), ("100.00", "99.99"));

    refused_at(&xml, ErrorKind::Unbalanced, "company/openingBalance");
}

#[test]
fn refuses_an_opening_total_that_is_not_the_sum_of_its_lines() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, rules [0004] and [0005].
    let xml = opening(("100.00", "D"), ("100.00", "C"), ("100.01", "100.00"));

    refused_at(&xml, ErrorKind::TotalMismatch, "openingBalance/totalDebit");

    let xml = opening(("100.00", "D"), ("100.00", "C"), ("100.00", "99.00"));

    refused_at(&xml, ErrorKind::TotalMismatch, "openingBalance/totalCredit");
}

#[test]
fn refuses_a_lines_count_that_is_not_the_number_of_lines() {
    let xml = edit(&ODB_TEST, "<linesCount>2</linesCount>", "<linesCount>3</linesCount>");

    refused_at(&xml, ErrorKind::TotalMismatch, "openingBalance/linesCount");
}

#[test]
fn refuses_an_opening_line_on_an_account_the_ledger_does_not_define() {
    let xml = edit(
        &ODB_TEST,
        "<nr>2</nr>\n\t\t\t\t<accID>2000</accID>",
        "<nr>2</nr>\n\t\t\t\t<accID>3000</accID>",
    );

    refused_at(&xml, ErrorKind::UnknownAccount, "obLine[2]/accID");
}

#[test]
fn refuses_an_account_number_twice() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, rule [0002]: accID is unique.
    let xml = edit(
        &ODB_TEST,
        "<accID>2000</accID>\n\t\t\t\t<accDesc>BANK</accDesc>",
        "<accID>1000</accID>\n\t\t\t\t<accDesc>BANK</accDesc>",
    );

    refused_at(&xml, ErrorKind::Duplicate, "ledgerAccount[2]/accID");
}

#[test]
fn reads_an_rgs_code_that_two_accounts_share() {
    let xml = edit(&ODB_TEST, "<RGScode>0002</RGScode>", "<RGScode>0001</RGScode>");

    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.accounts[1].rgs_code.as_deref(), Some("0001"));
    assert_eq!(imported.accounts[1].kind, AccountKind::Balance);
}

#[test]
fn refuses_an_opening_line_number_twice() {
    let xml = edit(
        &ODB_TEST,
        "<nr>2</nr>\n\t\t\t\t<accID>2000</accID>",
        "<nr>1</nr>\n\t\t\t\t<accID>2000</accID>",
    );

    refused_at(&xml, ErrorKind::Duplicate, "obLine[2]/nr");
}

#[test]
fn refuses_an_administration_in_another_currency() {
    let xml = edit(&ODB_TEST, "<curCode>EUR</curCode>", "<curCode>USD</curCode>");

    refused_at(&xml, ErrorKind::Currency, "header/curCode");
}

#[test]
fn refuses_an_amount_beyond_the_range_of_cents() {
    let huge = "99999999999999999.99";
    let xml = opening((huge, "D"), (huge, "C"), (huge, huge));

    assert_eq!(refusal(&xml).kind, ErrorKind::AmountRange);
}

#[test]
fn reads_a_file_without_an_opening_balance() {
    let start = ODB_TEST.find("<openingBalance>").unwrap();
    let end = ODB_TEST.find("</openingBalance>").unwrap() + "</openingBalance>".len();
    let xml = format!("{}{}", &ODB_TEST[..start], &ODB_TEST[end..]);

    let imported = read(xml.as_bytes()).unwrap();

    assert!(imported.opening.is_empty());
    assert_eq!(imported.accounts.len(), 2);
}

#[test]
fn reads_a_date_with_a_time_zone_as_its_day() {
    let xml = edit(
        &ODB_TEST,
        "<startDate>2024-01-01</startDate>",
        "<startDate>2024-01-01+14:00</startDate>",
    );

    assert_eq!(read(xml.as_bytes()).unwrap().starts_on, jiff::civil::date(2024, 1, 1));
}

#[test]
fn refuses_a_date_before_year_one() {
    let xml = edit(
        &ODB_TEST,
        "<startDate>2024-01-01</startDate>",
        "<startDate>-0001-01-01</startDate>",
    );

    refused_at(&xml, ErrorKind::DateRange, "header/startDate");
}

/// The totals of the transactions in the ODB test file, which come right before its journal.
const TRANSACTION_TOTALS: &str =
    "<totalDebit>11111.11</totalDebit>\n\t\t\t<totalCredit>11111.11</totalCredit>\n\t\t\t<journal>";

#[test]
fn reads_what_the_transactions_moved_on_each_account() {
    let imported = read(ODB_TEST.as_bytes()).unwrap();

    let movements: Vec<_> = imported
        .movements
        .iter()
        .map(|line| (line.account.as_str(), line.cents.get()))
        .collect();
    assert_eq!(movements, [("1000", 1_111_111), ("2000", -1_111_111)]);
}

#[test]
fn refuses_a_transaction_that_does_not_balance() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, rule [0010]: the debit lines of a transaction sum to
    // its credit lines.
    let xml = edit(
        &ODB_TEST,
        "<amnt>11111.11</amnt>\n\t\t\t\t\t\t<amntTp>C</amntTp>",
        "<amnt>11111.10</amnt>\n\t\t\t\t\t\t<amntTp>C</amntTp>",
    );

    refused_at(&xml, ErrorKind::TransactionUnbalanced, "journal/transaction");
}

#[test]
fn refuses_transaction_totals_that_are_not_the_sums_of_the_lines() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, rules [0007] and [0008].
    let xml = edit(
        &ODB_TEST,
        TRANSACTION_TOTALS,
        "<totalDebit>11111.12</totalDebit>\n\t\t\t<totalCredit>11111.11</totalCredit>\n\t\t\t<journal>",
    );

    refused_at(&xml, ErrorKind::TotalMismatch, "transactions/totalDebit");
}

#[test]
fn refuses_a_transaction_lines_count_that_is_not_the_number_of_lines() {
    let xml = edit(
        &ODB_TEST,
        &format!("<linesCount>2</linesCount>\n\t\t\t{TRANSACTION_TOTALS}"),
        &format!("<linesCount>3</linesCount>\n\t\t\t{TRANSACTION_TOTALS}"),
    );

    refused_at(&xml, ErrorKind::TotalMismatch, "transactions/linesCount");
}

#[test]
fn refuses_a_transaction_line_on_an_account_the_ledger_does_not_define() {
    let xml = edit(
        &ODB_TEST,
        "\t\t\t\t\t\t<accID>2000</accID>",
        "\t\t\t\t\t\t<accID>3000</accID>",
    );

    refused_at(&xml, ErrorKind::UnknownAccount, "trLine[2]/accID");
}

#[test]
fn refuses_a_line_number_twice_in_one_transaction() {
    let xml = edit(
        &ODB_TEST,
        "<nr>2</nr>\n\t\t\t\t\t\t<accID>2000</accID>",
        "<nr>1</nr>\n\t\t\t\t\t\t<accID>2000</accID>",
    );

    refused_at(&xml, ErrorKind::Duplicate, "trLine[2]/nr");
}

#[test]
fn refuses_a_transaction_number_twice_in_one_journal() {
    let xml = ODB_TEST.replace("\r\n", "\n");
    let start = xml.find("\t\t\t\t<transaction>").unwrap();
    let end = xml.find("</transaction>").unwrap() + "</transaction>\n".len();
    let twice = format!("{}{}{}", &xml[..end], &xml[start..end], &xml[end..]);
    let twice = edit(
        &twice,
        &format!("<linesCount>2</linesCount>\n\t\t\t{TRANSACTION_TOTALS}"),
        "<linesCount>4</linesCount>\n\t\t\t<totalDebit>22222.22</totalDebit>\n\t\t\t<totalCredit>22222.22</totalCredit>\n\t\t\t<journal>",
    );

    refused_at(&twice, ErrorKind::Duplicate, "transaction[2]/nr");
}

#[test]
fn reads_every_transaction_line_with_its_date_codes_and_btw_code() {
    let imported = read(ODB_TEST.as_bytes()).unwrap();

    let codes: Vec<_> = imported
        .vat_codes
        .iter()
        .map(|code| (code.id.as_str(), code.to_pay.as_deref(), code.to_claim.as_deref()))
        .collect();
    assert_eq!(
        codes,
        [
            ("VatID01", Some("1800"), Some("1600")),
            ("VatID02", Some("1801"), Some("1601"))
        ]
    );
    let lines: Vec<_> = imported
        .history
        .iter()
        .map(|line| {
            (
                line.journal.as_str(),
                line.transaction.as_str(),
                line.booked_on.to_string(),
                line.description.as_str(),
                line.account.as_str(),
                line.cents.get(),
                line.cost.as_deref(),
                line.project.as_deref(),
                line.vat.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            (
                "MEMO",
                "20240001",
                "2024-01-15".to_owned(),
                "Overboeking",
                "1000",
                1_111_111,
                Some("cost001"),
                Some("proj001"),
                None
            ),
            (
                "MEMO",
                "20240001",
                "2024-01-15".to_owned(),
                "Overboeking",
                "2000",
                -1_111_111,
                Some("cost001"),
                Some("proj001"),
                Some("VatID01")
            ),
        ]
    );
}

#[test]
fn a_line_without_its_own_description_takes_that_of_its_transaction() {
    let xml = edit(&ODB_TEST, "<desc>Overboeking</desc>\n", "");

    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.history[0].description, "transactionDescription 20240001");
    assert_eq!(imported.history[1].description, "Overboeking");
}

// NOTE: XAF 4.0 XSD, vatCode/vatToPayAccID: the line on the btw account of a code that another line
// of the same transaction carries gets that code, so the btw overview counts its btw.
#[test]
fn a_line_on_the_btw_account_of_a_code_in_its_transaction_takes_that_code() {
    let xml = edit(
        &ODB_TEST,
        "<vatToPayAccID>1800</vatToPayAccID>",
        "<vatToPayAccID>1000</vatToPayAccID>",
    );

    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.history[0].vat.as_deref(), Some("VatID01"));
}

#[test]
fn refuses_a_btw_code_the_ledger_does_not_define() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, trLine/vat/vatID: "Verwijzing naar de gedefinieerde
    // VAT code". The test file of the ODB package itself names VatID, which it does not define.
    refused_at(ODB_PUBLISHED, ErrorKind::UnknownVatCode, "trLine[2]/vat/vatID");
}

#[test]
fn refuses_a_second_btw_code_on_one_line() {
    let second = "<vat>\n\t\t\t\t\t\t\t<vatID>VatID01</vatID>";
    let xml = edit(
        &ODB_TEST,
        second,
        &format!(
            "<vat><vatID>VatID01</vatID><vatPerc>21</vatPerc><vatAmnt>0.00</vatAmnt><vatAmntTp>D</vatAmntTp></vat>\n\t\t\t\t\t\t{}",
            second.replace("VatID01", "VatID02")
        ),
    );

    refused_at(&xml, ErrorKind::SecondVatCode, "trLine[2]/vat[2]/vatID");
}

#[test]
fn refuses_a_journal_id_twice() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, journal/jrnID: "Unieke dagboekcode".
    let xml = ODB_TEST.replace("\r\n", "\n");
    let journal = &xml[xml.find("<journal>").unwrap()..xml.find("</journal>").unwrap() + "</journal>".len()];
    let xml = edit(&xml, journal, &format!("{journal}\n{journal}"));

    refused_at(&xml, ErrorKind::Duplicate, "journal[2]/jrnID");
}

#[test]
fn reads_the_relaties_and_their_opening_without_an_account() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie customerSupplier: opBalDesc is the "Openstaand
    // bedrag [...] bij StartDateBookingperiod", opBalTp its side; neither names an account.
    let imported = read(ODB_TEST.as_bytes()).unwrap();

    assert_eq!(imported.relaties.len(), 1);
    let relatie = &imported.relaties[0];
    assert_eq!(relatie.id, "custSup01");
    assert_eq!(relatie.name.as_deref(), Some("CustSupName"));
    assert!(!relatie.supplier);
    assert_eq!(relatie.bank_account, None);
    assert_eq!(imported.relatie_opening.len(), 1);
    let opening = &imported.relatie_opening[0];
    assert_eq!(
        (opening.relatie.as_str(), opening.account.as_deref()),
        ("custSup01", None)
    );
    assert_eq!(opening.cents, Cents::new(33_333).unwrap());
    assert!(
        imported
            .history
            .iter()
            .any(|line| line.relatie.as_deref() == Some("custSup01"))
    );
}

#[test]
fn reads_a_credit_opening_of_a_relatie_as_negative() {
    let xml = edit(&ODB_TEST, "<opBalTp>D</opBalTp>", "<opBalTp>C</opBalTp>");

    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.relatie_opening[0].cents, Cents::new(-33_333).unwrap());
}

#[test]
fn refuses_an_opening_of_a_relatie_without_its_side() {
    let xml = edit(&ODB_TEST, "<opBalTp>D</opBalTp>", "");

    refused_at(
        &xml,
        ErrorKind::MissingElement("opBalTp".into()),
        "customersSuppliers/customerSupplier",
    );
}

#[test]
fn refuses_a_relatie_id_twice() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie customerSupplier, rule [0001]: custSupID is unique.
    let start = ODB_TEST.find("<customerSupplier>").unwrap();
    let end = ODB_TEST.find("</customerSupplier>").unwrap() + "</customerSupplier>".len();
    let twice = format!("{}{}", &ODB_TEST[start..end], &ODB_TEST[start..end]);
    let xml = edit(&ODB_TEST, &ODB_TEST[start..end], &twice);

    refused_at(&xml, ErrorKind::Duplicate, "customerSupplier[2]/custSupID");
}
