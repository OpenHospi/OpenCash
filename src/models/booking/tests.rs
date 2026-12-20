// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::BTreeSet;

use opencash_xml::{Options, Tree};

use super::*;

// NOTE: Richtlijn 2006/112/EG art. 215; the member states are the records of the Publications
// Office country table with a protocol order, each with its ISO 3166 alpha-2 and style-guide code.
#[test]
fn the_eu_prefixes_are_those_of_the_vendored_member_states() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/specs/eu-vocabularies/countries.xml");
    let text = std::fs::read_to_string(path).expect("the vendored country table");
    let options = Options {
        max_depth: 16,
        max_elements: 200_000,
        max_text_chars: 65_536,
        encodings: &["UTF-8"],
        one_namespace: false,
        mixed_content: false,
    };
    let tree = Tree::parse(&text, &options).expect("the country table parses");
    let root = tree.root().expect("a root element");

    let states: Vec<_> = root
        .all("record")
        .filter(|record| record.attribute("adm.status") == Some("current"))
        .filter(|record| {
            record
                .attribute("protocol.order")
                .is_some_and(|order| order.starts_with("EU-"))
        })
        .collect();
    assert_eq!(states.len(), 27, "the table lists 27 member states");

    let vendored: BTreeSet<&str> = states
        .iter()
        .flat_map(|record| ["code-3166-1-alpha-2", "op-styleguide"].map(|code| record.child(code).expect(code).text()))
        .collect();
    let code: BTreeSet<&str> = EU_PREFIXES.into_iter().collect();
    assert_eq!(code, vendored);
}
