// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The verwerkersovereenkomst and the gebruiksvoorwaarden as the PDFs the acceptance mail attaches.

use app::models::LegalText;

/// The text of every page of `pdf`, with its whitespace collapsed so a wrapped line reads on.
fn text_of(pdf: &[u8]) -> (usize, String) {
    let document = lopdf::Document::load_mem(pdf).expect("the PDF parses");
    let pages: Vec<u32> = document.get_pages().keys().copied().collect();
    let text = document.extract_text(&pages).expect("the text extracts");

    (pages.len(), text.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[test]
fn each_legal_text_is_a_pdf_with_its_title_version_and_footer() {
    for (document, title) in [
        (LegalText::Verwerkersovereenkomst, "Verwerkersovereenkomst OpenCash"),
        (LegalText::Gebruiksvoorwaarden, "Gebruiksvoorwaarden OpenCash"),
    ] {
        let version = document.version().expect("a version");
        let pdf = document.pdf(&version.label).expect("the PDF renders");
        assert!(pdf.starts_with(b"%PDF-"), "{title} is no PDF");

        let (pages, text) = text_of(&pdf);
        assert!(text.contains(title), "{title} lacks its title");
        assert!(
            text.contains(&format!("Versie {} van", version.label)),
            "{title} lacks its version line"
        );
        assert!(
            text.contains(&format!("{title} · versie {}", version.label)),
            "{title} lacks its footer"
        );
        assert!(
            text.contains(&format!("Pagina {pages} van {pages}")),
            "{title} lacks its page count"
        );
    }
}

#[test]
fn the_verwerkersovereenkomst_keeps_its_headings_lists_and_tables() {
    let pdf = LegalText::Verwerkersovereenkomst.pdf("1.0").expect("the PDF renders");
    let (pages, text) = text_of(&pdf);

    assert!(pages > 1);
    for expected in [
        "1. Wie zijn wij en wie zijn jullie",
        "Bijlage IV: de bedrijven die ons helpen",
        "Hetzner Online GmbH",
        "Buiten Europa?",
        "als wij jullie aanmelding afwijzen",
    ] {
        assert!(text.contains(expected), "the PDF lacks {expected:?}");
    }
    assert!(
        !text.contains("**") && !text.contains("|---"),
        "Markdown leaks into the PDF"
    );
}
