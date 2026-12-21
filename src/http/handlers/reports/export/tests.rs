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
fn a_footer_label_takes_the_page_and_the_count() {
    assert_eq!(numbered("Pagina :page van :pages", 2, 12), "Pagina 2 van 12");
    assert_eq!(numbered("Page :page of :pages", 12, 12), "Page 12 of 12");
}

fn webp(side: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(side, side, image::Rgba([24, 56, 240, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::WebP)
        .expect("a WebP");
    bytes
}

// NOTE: ASVS 5.0 15.2.2: only a stored logo's own size is decoded into a PDF.
#[test]
fn a_logo_of_another_size_is_refused() {
    use crate::models::vereniging_logo::SIDE;

    let logo = pdf::raw_image(&webp(SIDE)).expect("a stored logo decodes");
    assert_eq!((logo.width, logo.height), (SIDE as usize, SIDE as usize));
    assert!(pdf::raw_image(&webp(64)).is_err());
    assert!(pdf::raw_image(&webp(SIDE + 1)).is_err());
    assert!(pdf::raw_image(b"no image").is_err());
}
