// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::fs;

use app::rules::vrijwilligersregeling::SOURCES;
use app::rules::{Uurnorm, VrijwilligersGrenzen};
use aws_lc_rs::digest::{SHA256, digest};

// NOTE: Wet LB 1964 art. 2 lid 6 in the toestanden of 2024-01-01, 2025-01-01 and 2026-01-01:
// € 210 and € 2.100 in 2024 and 2025, € 220 and € 2.200 in 2026.
#[test]
fn the_limits_hold_per_calendar_year_from_2024_on() {
    let limits = |year| VrijwilligersGrenzen::of(year).map(|g| (g.month_cents, g.year_cents));

    assert_eq!(limits(2024), Some((21_000, 210_000)));
    assert_eq!(limits(2025), Some((21_000, 210_000)));
    assert_eq!(limits(2026), Some((22_000, 220_000)));
    assert_eq!(limits(2023), None, "support starts at tax year 2024");
    assert_eq!(
        limits(2027),
        None,
        "a year without published limits is unknown, never guessed"
    );
}

// NOTE: Belastingdienst, "Vrijwilligersregeling" of 2024, 2025 and 2026: € 5,50 and € 3,25,
// € 5,60 and € 3,30, € 5,75 and € 3,40.
#[test]
fn the_hourly_norms_hold_per_calendar_year() {
    let norms = |year| Uurnorm::of(year).map(|n| (n.adult_cents, n.young_cents));

    assert_eq!(norms(2024), Some((550, 325)));
    assert_eq!(norms(2025), Some((560, 330)));
    assert_eq!(norms(2026), Some((575, 340)));
    assert_eq!(norms(2027), None);
}

// A changed vendored source fails here until `python3 -I scripts/rules/vrijwilligersregeling.py`
// regenerates the module.
#[test]
fn the_generated_limits_match_the_vendored_sources() {
    for (path, sha256) in SOURCES {
        let bytes = fs::read(path).unwrap();
        let hex: String = digest(&SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex, *sha256, "{path}");
    }
}
