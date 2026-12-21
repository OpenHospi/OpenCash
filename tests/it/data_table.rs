// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The order every data table sorts text in.

use app::http::table::natural;

#[test]
fn text_sorts_as_a_person_reads_it() {
    let mut names = vec![
        "Voorbeeld 12",
        "voorbeeld 4",
        "Zeilvereniging",
        "École",
        "Voorbeeld 040",
        "eetclub",
        "Voorbeeld 4a",
        "2026-0100",
        "2026-0099",
    ];
    names.sort_by_cached_key(|name| natural(name));
    assert_eq!(
        names,
        [
            "2026-0099",
            "2026-0100",
            "École",
            "eetclub",
            "voorbeeld 4",
            "Voorbeeld 4a",
            "Voorbeeld 12",
            "Voorbeeld 040",
            "Zeilvereniging",
        ]
    );
    assert_eq!(natural("Voorbeeld 004"), natural("voorbeeld 4"));
}
