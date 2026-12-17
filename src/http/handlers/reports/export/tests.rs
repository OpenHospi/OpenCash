// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::*;

// NOTE: ASVS 5.0 1.2.10: each of these starts a formula in a spreadsheet.
#[test]
fn text_that_starts_a_formula_gets_a_quote() {
    for text in ["=SUM(A1)", "+31", "-2", "@cmd", "\tx", "\rx", "\0x"] {
        assert_eq!(neutralised(text), format!("'{text}"));
    }
    assert_eq!(neutralised("Borrel = gezellig"), "Borrel = gezellig");
    assert!(matches!(neutralised("Borrel"), Cow::Borrowed(_)));
}

#[test]
fn cents_become_exact_decimal_euros() {
    assert_eq!(decimal(0), "0.00");
    assert_eq!(decimal(5), "0.05");
    assert_eq!(decimal(-5), "-0.05");
    assert_eq!(decimal(123_456), "1234.56");
    assert_eq!(decimal(i64::MIN), "-92233720368547758.08");
    assert_eq!(format!("{:.2}", euros(-123_456)), "-1234.56");
}

#[test]
fn money_reads_as_the_language_writes_it() {
    assert_eq!(money(123_456_789, Locale::Nl), "€ 1.234.567,89");
    assert_eq!(money(-5, Locale::Nl), "-€ 0,05");
    assert_eq!(money(100_000, Locale::En), "€1,000.00");
    assert_eq!(money(99_900, Locale::En), "€999.00");
}

#[test]
fn long_text_is_cut_with_an_ellipsis() {
    assert_eq!(shortened("Borrel", 6), "Borrel");
    assert_eq!(shortened("Borrel november", 6), "Borre…");
}
