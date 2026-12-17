// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use opencash_bank::{Iban, IbanError, MaskedIban};

// Synthetic IBANs: the bank code TEST exists at no bank.
const VALID: &str = "NL69TEST0000000001";

#[test]
fn takes_an_iban_with_a_valid_check() {
    let iban = Iban::parse(VALID).unwrap();
    assert_eq!(iban.as_str(), VALID);
    assert_eq!(
        Iban::parse("DE09000000000000000001").unwrap().as_str(),
        "DE09000000000000000001"
    );
}

#[test]
fn takes_lower_case_letters_after_the_check_digits_as_the_schema_pattern_does() {
    assert_eq!(Iban::parse("NL69test0000000001").unwrap().as_str(), VALID);
}

#[test]
fn refuses_a_wrong_check_digit() {
    assert!(matches!(
        Iban::parse("NL68TEST0000000001"),
        Err(IbanError::CheckDigits(_))
    ));
    assert!(matches!(
        Iban::parse("NL69TEST0000000002"),
        Err(IbanError::CheckDigits(_))
    ));
}

#[test]
fn refuses_check_digits_outside_02_to_98() {
    // NOTE: ISO 13616-1 clause 6: 98 minus a remainder gives 02 to 98 only.
    // 00, 01 and 99 are never valid, whatever the rest.
    for digits in ["00", "01", "99"] {
        let text = format!("NL{digits}TEST0000000001");
        assert!(
            matches!(Iban::parse(&text), Err(IbanError::CheckDigits(_))),
            "check digits {digits}"
        );
    }
}

#[test]
fn refuses_a_wrong_length() {
    assert!(matches!(Iban::parse("NL69"), Err(IbanError::Length(_))));
    assert!(matches!(
        Iban::parse(&format!("NL69{}", "1".repeat(31))),
        Err(IbanError::Length(_))
    ));
}

#[test]
fn refuses_text_outside_the_electronic_format() {
    for (index, text) in [
        "NL69 TEST 0000 0000 01",
        "nl69TEST0000000001",
        "NLA9TEST0000000001",
        "NL69TEST00000000-1",
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            matches!(Iban::parse(text), Err(IbanError::Format(_) | IbanError::Length(_))),
            "case {index}"
        );
    }
}

#[test]
fn a_refusal_shows_only_the_last_four_characters() {
    let error = Iban::parse("NL68TEST0000000001").unwrap_err();
    let message = error.to_string();
    assert!(message.contains("…0001"), "{message}");
    assert!(!message.contains("NL68") && !message.contains("TEST"), "{message}");
    assert_eq!(MaskedIban::of("NL68 TEST 0000 0000 01").to_string(), "…0?01");
}

#[test]
fn debug_output_shows_only_the_last_four_characters() {
    let shown = format!("{:?}", Iban::parse(VALID).unwrap());
    assert_eq!(shown, "Iban(…0001)");
}
