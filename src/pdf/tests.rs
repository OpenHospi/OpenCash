// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::time::{Duration, Instant};

use printpdf::PdfDocument;

use super::*;

// NOTE: ASVS 5.0 15.2.2: cutting a cell takes one pass over its text, however long.
#[test]
fn a_long_cell_is_cut_in_one_pass() {
    let mut document = PdfDocument::new("cut");
    let kind = Type::new(&mut document).expect("the fonts");
    let text = "Contributie ".repeat(10_000);
    let started = Instant::now();
    let line = kind.line(Face::Regular, &text, 9.0, 200.0);
    assert!(started.elapsed() < Duration::from_millis(250));
    let word = &line.lines[0][0];
    assert!(word.width <= 200.0);
    assert!(word.parts[0].1.starts_with("Contributie "));
    assert!(word.parts[0].1.ends_with('…'));
    let short = kind.line(Face::Regular, "Borrel", 9.0, 200.0);
    assert_eq!(short.lines[0][0].parts[0].1, "Borrel");
}
