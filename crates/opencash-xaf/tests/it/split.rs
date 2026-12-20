// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! An audit file split over continuation files (Toelichting XML Auditfile Financieel 4.0, 1.4).

use opencash_xaf::{MAX_FILE_BYTES, SplitError, join, read};

use super::v3_2::FILE;

/// [`FILE`] cut before the memoriaal journal and before its transaction, as three parts.
fn parts() -> [String; 3] {
    let journal = FILE.find("<journal>\n\t\t\t\t<jrnID>MEM").unwrap();
    let (transaction, _) = FILE
        .match_indices("<transaction>")
        .find(|(at, _)| *at > journal)
        .unwrap();
    [
        FILE[..journal].to_owned(),
        format!("<!-- Vervolgbestand 2 van 3 -->\n{}", &FILE[journal..transaction]),
        format!("<!-- Vervolgbestand 3 van 3 -->\n{}", &FILE[transaction..]),
    ]
}

fn joined(parts: &[&str]) -> Result<Vec<u8>, SplitError> {
    let bytes: Vec<&[u8]> = parts.iter().map(|part| part.as_bytes()).collect();
    join(&bytes).map(|joined| joined.into_owned())
}

#[test]
fn joins_the_continuation_files_in_the_order_of_their_numbers() {
    let [first, second, third] = parts();

    let whole = joined(&[&third, &first, &second]).unwrap();

    assert_eq!(whole, FILE.as_bytes());
    assert_eq!(read(&whole).unwrap().history.len(), 5);
}

#[test]
fn takes_one_file_as_it_is() {
    assert_eq!(joined(&[FILE]).unwrap(), FILE.as_bytes());
}

#[test]
fn reads_the_comment_after_a_byte_order_mark_and_spaces() {
    let [first, second, third] = parts();
    let second = format!("\u{feff}  {}", second.replace("<!-- ", "<!--"));

    assert_eq!(joined(&[&first, &second, &third]).unwrap(), FILE.as_bytes());
}

#[test]
fn refuses_a_missing_continuation_file_with_its_number() {
    let [first, _, third] = parts();

    assert_eq!(joined(&[&first, &third]), Err(SplitError::Missing(2)));
}

#[test]
fn refuses_a_continuation_file_given_twice_with_its_number() {
    let [first, second, third] = parts();

    assert_eq!(joined(&[&first, &second, &second, &third]), Err(SplitError::Twice(2)));
}

#[test]
fn refuses_parts_that_are_not_one_first_file_and_its_continuations() {
    let [first, second, third] = parts();

    assert_eq!(joined(&[&second, &third]), Err(SplitError::NoFirst));
    assert_eq!(joined(&[&first, &first, &second, &third]), Err(SplitError::TwoFirst));
    let other_total = third.replace("3 van 3", "3 van 4");
    assert_eq!(joined(&[&first, &second, &other_total]), Err(SplitError::Totals));
    // NOTE: Toelichting 4.0, 1.4: the continuation files count from 2.
    let one = second.replace("2 van 3", "1 van 3");
    assert_eq!(joined(&[&first, &one, &third]), Err(SplitError::OutOfRange(1)));
}

#[test]
fn refuses_parts_together_larger_than_the_reader_takes() {
    let [first, second, _] = parts();
    let large = format!("<!-- Vervolgbestand 3 van 3 -->\n{}", " ".repeat(MAX_FILE_BYTES));

    assert_eq!(
        joined(&[&first, &second, &large]),
        Err(SplitError::TooLarge(MAX_FILE_BYTES))
    );
}
