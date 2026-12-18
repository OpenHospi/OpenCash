// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The writer: a boekjaar comes out valid against the XSD and reads back.

use jiff::civil::date;
use opencash_money::Cents;
use opencash_xaf::{
    AccountKind, Auditfile, FiscalYear, FiscalYearError, LedgerAccount, OpeningLine, Transaction, TransactionLine, read,
};

fn cents(value: i64) -> Cents {
    Cents::new(value).unwrap()
}

fn account(id: &str, description: &str, kind: AccountKind, rgs_code: &str) -> LedgerAccount {
    LedgerAccount {
        id: id.into(),
        description: description.into(),
        kind,
        rgs_code: Some(rgs_code.into()),
    }
}

fn line(account: &str, value: i64, cost: Option<&str>, project: Option<&str>) -> TransactionLine {
    TransactionLine {
        account: account.into(),
        cents: cents(value),
        cost: cost.map(Into::into),
        project: project.map(Into::into),
    }
}

/// A broken boekjaar of a synthetic vereniging with a beginbalans and two entries.
fn auditfile() -> Auditfile {
    Auditfile {
        fiscal_year: FiscalYear::new(date(2025, 9, 1), date(2026, 8, 31)).unwrap(),
        created_on: date(2026, 9, 15),
        software_version: "0.2.0".into(),
        rgs_version: "3.9".into(),
        company_name: "Studievereniging <Test> & Co".into(),
        commerce_nr: None,
        tax_reg_ident: String::new(),
        accounts: vec![
            account("1000", "Kas", AccountKind::Balance, "BLimKas"),
            account("1100", "Bank", AccountKind::Balance, "BLimBan"),
            account("0500", "Algemene reserve", AccountKind::Balance, "BEivOreOre"),
            account("4210", "Activiteitskosten", AccountKind::ProfitAndLoss, "WBedOvpOvp"),
            account("4220", "Kosten borrels", AccountKind::ProfitAndLoss, "WBedOvpOvp"),
        ],
        opening: vec![
            OpeningLine {
                account: "1100".into(),
                cents: cents(150_000),
            },
            OpeningLine {
                account: "1000".into(),
                cents: cents(0),
            },
            OpeningLine {
                account: "0500".into(),
                cents: cents(-150_000),
            },
        ],
        transactions: vec![
            Transaction {
                nr: "2025-0001".into(),
                description: "Lunch \"almanakcommissie\"".into(),
                booked_on: date(2025, 9, 30),
                user: "7".into(),
                doc_ref: "D12 D13".into(),
                lines: vec![
                    line("4210", 4_250, Some("210"), Some("210.01")),
                    line("1100", -4_250, None, None),
                ],
            },
            Transaction {
                nr: "2025-0002".into(),
                description: "Borrel".into(),
                booked_on: date(2026, 2, 1),
                user: "7".into(),
                doc_ref: "2025-0002".into(),
                lines: vec![line("4220", 1_005, Some("300"), None), line("1000", -1_005, None, None)],
            },
        ],
    }
}

#[test]
fn writes_a_boekjaar_that_validates_and_reads_back_its_chart_and_beginbalans() {
    let file = auditfile();

    let xml = file.to_xml().unwrap();
    let imported = read(xml.as_bytes()).unwrap();

    assert_eq!(imported.fiscal_year, "2025-2026");
    assert_eq!(imported.starts_on, date(2025, 9, 1));
    assert_eq!(imported.ends_on, date(2026, 8, 31));
    assert_eq!(imported.rgs_version.as_deref(), Some("3.9"));
    assert_eq!(imported.company_name, "Studievereniging <Test> & Co");
    assert_eq!(imported.accounts, file.accounts);
    // A zero saldo has no line.
    assert_eq!(imported.opening, vec![file.opening[0].clone(), file.opening[2].clone()]);
}

#[test]
fn writes_the_kostenplaats_as_cost_and_the_subkostenplaats_as_project() {
    let xml = auditfile().to_xml().unwrap();

    assert!(xml.contains("<amnt>42.50</amnt><amntTp>D</amntTp><cost>210</cost><project>210.01</project></trLine>"));
    assert!(xml.contains("<amnt>42.50</amnt><amntTp>C</amntTp></trLine>"));
    assert!(xml.contains("<cost>300</cost></trLine>"));
}

#[test]
fn writes_totals_counts_and_periods_that_match_the_lines() {
    let xml = auditfile().to_xml().unwrap();

    assert!(xml.contains(
        "<openingBalance><linesCount>2</linesCount><totalDebit>1500.00</totalDebit><totalCredit>1500.00</totalCredit>"
    ));
    assert!(xml.contains(
        "<transactions><linesCount>4</linesCount><totalDebit>52.55</totalDebit><totalCredit>52.55</totalCredit>"
    ));
    assert!(xml.contains("<period><periodNumber>12</periodNumber><startDatePeriod>2026-08-01</startDatePeriod><endDatePeriod>2026-08-31</endDatePeriod></period>"));
    assert!(!xml.contains("<periodNumber>13</periodNumber>"));
    // September is period 1, February period 6.
    assert!(
        xml.contains("<nr>2025-0001</nr><desc>Lunch &quot;almanakcommissie&quot;</desc><periodNumber>1</periodNumber>")
    );
    assert!(xml.contains("<nr>2025-0002</nr><desc>Borrel</desc><periodNumber>6</periodNumber>"));
}

#[test]
fn shortens_a_name_to_the_255_characters_of_its_type() {
    let mut file = auditfile();
    file.company_name = "é".repeat(300);

    let imported = read(file.to_xml().unwrap().as_bytes()).unwrap();

    assert_eq!(imported.company_name, "é".repeat(255));
}

#[test]
fn refuses_to_write_a_name_with_a_character_xml_does_not_allow() {
    let mut file = auditfile();
    file.accounts[0].description = "Kas\u{1}".into();

    assert!(file.to_xml().is_err());
}

#[test]
fn names_a_calendar_year_and_a_broken_year_as_the_header_asks() {
    assert_eq!(
        FiscalYear::new(date(2026, 1, 1), date(2026, 12, 31)).unwrap().label(),
        "2026"
    );
    assert_eq!(
        FiscalYear::new(date(2026, 7, 1), date(2027, 6, 30)).unwrap().label(),
        "2026-2027"
    );
}

#[test]
fn has_no_fiscal_year_for_a_boekjaar_across_three_calendar_years() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, header/fiscalYear: EEJJ or EEJJ-EEJJ only.
    assert_eq!(
        FiscalYear::new(date(2025, 11, 1), date(2027, 1, 31)),
        Err(FiscalYearError::ThreeCalendarYears)
    );
    assert_eq!(
        FiscalYear::new(date(2026, 2, 1), date(2026, 1, 31)),
        Err(FiscalYearError::EndsBeforeStart)
    );
}

#[test]
fn numbers_the_months_of_a_transition_year_of_eighteen_months() {
    let year = FiscalYear::new(date(2025, 7, 1), date(2026, 12, 31)).unwrap();

    assert_eq!(year.periods().len(), 18);
    assert_eq!(year.period_of(date(2026, 12, 31)), Some(18));
    assert_eq!(year.period_of(date(2027, 1, 1)), None);
}
