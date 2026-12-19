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
fn a_spreadsheet_cell_holds_the_decimal_euros() {
    assert_eq!(format!("{:.2}", euros(-123_456)), "-1234.56");
}

#[test]
fn long_text_is_cut_with_an_ellipsis() {
    assert_eq!(shortened("Borrel", 6), "Borrel");
    assert_eq!(shortened("Borrel november", 6), "Borre…");
}

#[test]
fn a_note_wraps_at_the_words_and_keeps_its_paragraphs() {
    assert_eq!(
        wrapped("Activa tegen verkrijgingsprijs\nVorderingen", 18),
        ["Activa tegen", "verkrijgingsprijs", "Vorderingen"]
    );
    assert_eq!(
        wrapped("een overlangwoordzonderspatie", 6),
        ["een", "overlangwoordzonderspatie"]
    );
}
