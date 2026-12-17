// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::fs;

use app::rules::btw_tarieven::{ROUNDING_SINCE, SOURCES};
use app::rules::{BtwTarief, BtwTariefKind};
use aws_lc_rs::digest::{SHA256, digest};
use laravel::time::civil::date;
use opencash_money::Amount;

fn btw(kind: BtwTariefKind, incl: i64) -> i64 {
    BtwTarief::on(kind, date(2026, 10, 1))
        .expect("a tariff in 2026")
        .btw_in(Amount::new(incl).expect("a positive amount"))
        .expect("no overflow")
        .get()
}

// NOTE: Wet OB 1968 art. 9: 21 percent, and 9 percent for tabel I, both since 2019-01-01 in the
// vendored toestand 2026-01-01.
#[test]
fn the_tariffs_hold_from_2019_on() {
    assert_eq!(
        BtwTarief::on(BtwTariefKind::Hoog, date(2019, 1, 1)).map(|t| t.percent),
        Some(21)
    );
    assert_eq!(
        BtwTarief::on(BtwTariefKind::Laag, date(2027, 6, 30)).map(|t| t.percent),
        Some(9)
    );
    assert!(
        BtwTarief::on(BtwTariefKind::Laag, date(2018, 12, 31)).is_none(),
        "the 6 percent of before"
    );
    assert_eq!(ROUNDING_SINCE, date(2004, 7, 1));
}

// NOTE: Uitvoeringsbesluit OB 1968 art. 5a: rounded arithmetically to cents, a third decimal of 5
// or more up. Each value below is worked out by hand: incl × percent / (100 + percent).
#[test]
fn the_btw_in_an_amount_rounds_to_whole_cents() {
    assert_eq!(btw(BtwTariefKind::Hoog, 12_100), 2_100, "121.00 holds exactly 21.00");
    assert_eq!(btw(BtwTariefKind::Hoog, 1_000), 174, "173.553 cents rounds up");
    assert_eq!(btw(BtwTariefKind::Hoog, 100), 17, "17.355 cents rounds down");
    assert_eq!(btw(BtwTariefKind::Hoog, 6), 1, "1.041 cents rounds down to 1");
    assert_eq!(btw(BtwTariefKind::Hoog, 2), 0, "0.347 cents rounds to nothing");
    assert_eq!(btw(BtwTariefKind::Laag, 10_900), 900, "109.00 holds exactly 9.00");
    assert_eq!(btw(BtwTariefKind::Laag, 1_000), 83, "82.568 cents rounds up");
    assert_eq!(btw(BtwTariefKind::Laag, 3_495), 289, "288.578 cents rounds up");
    assert!(
        BtwTarief::on(BtwTariefKind::Hoog, date(2026, 1, 1))
            .expect("a tariff")
            .btw_in(Amount::new(i64::MAX).expect("positive"))
            .is_err(),
        "an amount too large to multiply"
    );
}

// A changed vendored law fails here until `python3 -I scripts/rules/btw-tarieven.py` regenerates
// the module.
#[test]
fn the_generated_tariffs_match_the_vendored_laws() {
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
