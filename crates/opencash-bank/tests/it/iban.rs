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

#[test]
fn refuses_a_dutch_iban_that_is_not_18_long_even_with_valid_check_digits() {
    for text in ["NL80TEST000000001", "NL50TEST00000000012"] {
        assert!(matches!(Iban::parse(text), Err(IbanError::Length(_))), "{text}");
    }
}

#[test]
fn refuses_a_dutch_bban_outside_four_letters_and_ten_digits_even_with_valid_check_digits() {
    for text in ["NL62TES10000000001", "NL07TEST000000000A"] {
        assert!(matches!(Iban::parse(text), Err(IbanError::Format(_))), "{text}");
    }
}

/// The NL entry of the SWIFT IBAN Registry TXT in the local cache, as
/// (data element, value) pairs; `None` where no copy is cached, since the
/// registry is never committed (`docs/specs/iban-registry/PROVENANCE.md`).
fn cached_registry_nl_entry() -> Option<Vec<(String, String)>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.vendor-cache/iban-registry");
    let file = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "txt"))?;
    let text = String::from_utf8_lossy(&std::fs::read(file.path()).unwrap()).into_owned();
    let rows = text
        .lines()
        .map(|line| {
            line.trim_end_matches('\r')
                .split('\t')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let codes = rows
        .iter()
        .find(|row| row[0] == "IBAN prefix country code (ISO 3166)")
        .unwrap();
    let column = codes.iter().position(|code| code == "NL").unwrap();
    Some(
        rows.iter()
            .filter_map(|row| Some((row.first()?.clone(), row.get(column)?.clone())))
            .collect(),
    )
}

#[test]
fn the_dutch_rule_matches_the_cached_registry_entry() {
    let Some(entry) = cached_registry_nl_entry() else {
        eprintln!("no SWIFT IBAN Registry in .vendor-cache/iban-registry; skipped");
        return;
    };
    let value = |element: &str| {
        entry
            .iter()
            .find(|(name, _)| name == element)
            .map(|(_, value)| value.as_str())
            .unwrap()
    };
    assert_eq!(value("IBAN length"), "18");
    assert_eq!(value("BBAN structure"), "4!a10!n");
    assert_eq!(value("IBAN structure"), "NL2!n4!a10!n");
    let example = value("IBAN electronic format example");
    assert_eq!(Iban::parse(example).unwrap().as_str(), example);
}

#[test]
fn gives_the_bank_code_of_a_dutch_iban_only() {
    assert_eq!(Iban::parse(VALID).unwrap().dutch_bank_code(), Some("TEST"));
    assert_eq!(Iban::parse("DE09000000000000000001").unwrap().dutch_bank_code(), None);
}
