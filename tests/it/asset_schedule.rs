// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::models::asset::schedule::{Kept, Straight, retention};
use laravel::time::civil::{Date, date};

fn straight(depreciable: i64, before: i64, in_use_on: Date, booked_on: Date, years: i16) -> Straight {
    Straight::new(depreciable, before, in_use_on, booked_on, years).unwrap()
}

// NOTE: BW 2:386 lid 4: straight-line over the expected life. The month of ingebruikname counts in
// full and the running total rounds half up, so the years add up to the depreciable amount exactly.
#[test]
fn straight_line_rounds_the_running_total_and_adds_up_to_the_whole() {
    let asset = straight(100_000, 0, date(2026, 10, 5), date(2026, 10, 5), 3);
    let first = asset.accumulated(date(2027, 8, 31)).unwrap();
    let second = asset.accumulated(date(2028, 8, 31)).unwrap();
    let third = asset.accumulated(date(2029, 8, 31)).unwrap();
    let last = asset.accumulated(date(2029, 9, 30)).unwrap();
    // Eleven months of 36: 30 555.56 rounds up; 23 months: 63 888.89.
    assert_eq!((first, second - first, third - second), (30_556, 33_333, 33_333));
    assert_eq!(last, 100_000);
    assert_eq!(asset.accumulated(date(2040, 1, 1)).unwrap(), 100_000);
    assert_eq!(asset.accumulated(date(2026, 9, 30)).unwrap(), 0);
}

#[test]
fn half_a_cent_rounds_up_and_less_rounds_down() {
    // 6 cents over 12 months: half a cent after the first month, a cent and a half after the third.
    let asset = straight(6, 0, date(2026, 1, 1), date(2026, 1, 1), 1);
    assert_eq!(asset.accumulated(date(2026, 1, 31)).unwrap(), 1);
    assert_eq!(asset.accumulated(date(2026, 3, 1)).unwrap(), 2);
    // 5 cents over 12 months: 0.42 after one month rounds down.
    let asset = straight(5, 0, date(2026, 1, 1), date(2026, 1, 1), 1);
    assert_eq!(asset.accumulated(date(2026, 1, 31)).unwrap(), 0);
}

#[test]
fn an_asset_from_the_beginbalans_depreciates_what_is_left_over_the_months_left() {
    // Taken into use 2024-09, five years; 24 months are gone at the beginbalans of 2026-09-01.
    let asset = straight(180_000, 72_000, date(2024, 9, 15), date(2026, 9, 1), 5);
    assert_eq!(asset.accumulated(date(2027, 8, 31)).unwrap(), 72_000 + 36_000);
    assert_eq!(asset.accumulated(date(2029, 8, 31)).unwrap(), 180_000);
    // A life that ended before the beginbalans writes off what is left in its first month.
    let asset = straight(50_000, 40_000, date(2015, 1, 1), date(2026, 9, 1), 5);
    assert_eq!(asset.accumulated(date(2026, 9, 30)).unwrap(), 50_000);
}

// NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 (seven years after the boekjaar) and Wet OB 1968 art. 34a
// (nine years after the year of ingebruikname for an onroerende zaak of a btw-ondernemer).
#[test]
fn a_document_is_kept_until_the_latest_of_its_terms() {
    let boekjaar_end = date(2027, 8, 31);
    let kept = |onroerend, ondernemer, left_in| Kept {
        onroerend,
        ondernemer,
        in_use_on: date(2026, 10, 5),
        left_in,
    };
    assert_eq!(retention(boekjaar_end, &[]).unwrap(), Some(date(2034, 8, 31)));
    // While the asset is on the balance sheet the document stays current.
    assert_eq!(retention(boekjaar_end, &[kept(false, false, None)]).unwrap(), None);
    // Disposed in the boekjaar ending 2029-08-31: seven years after that.
    let left = Some(date(2029, 8, 31));
    assert_eq!(
        retention(boekjaar_end, &[kept(false, true, left)]).unwrap(),
        Some(date(2036, 8, 31))
    );
    // An onroerende zaak taken into use in 2026 by a btw-ondernemer: the end of 2035 at least.
    let early = Some(date(2027, 8, 31));
    assert_eq!(
        retention(boekjaar_end, &[kept(true, true, early)]).unwrap(),
        Some(date(2035, 12, 31))
    );
    assert_eq!(
        retention(boekjaar_end, &[kept(true, false, early)]).unwrap(),
        Some(date(2034, 8, 31))
    );
    // Disposed late, the seven years after the disposal outlast the nine of art. 34a.
    assert_eq!(
        retention(boekjaar_end, &[kept(true, true, left)]).unwrap(),
        Some(date(2036, 8, 31))
    );
}
