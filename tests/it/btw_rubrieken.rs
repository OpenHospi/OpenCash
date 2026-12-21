// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::fs;

use app::rules::btw_rubrieken::{FORMS, ROUNDING_SOURCE};
use app::rules::{BtwForm, BtwRubriek};
use aws_lc_rs::digest::{SHA256, digest};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Cents, Overflow};

const RUBRIEKEN: [&str; 13] = [
    "1a", "1b", "1c", "1d", "1e", "2a", "3a", "3b", "3c", "4a", "4b", "5a", "5b",
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn each_form_version_has_the_rubrieken_of_the_aangifte() {
    let packages: Vec<&str> = FORMS.iter().map(|form| form.package).collect();
    assert_eq!(
        packages,
        [
            "Omzetbelasting-Aangifte-2026-NT20_20251210-v09",
            "Omzetbelasting-Aangifte-2027-NT21_20261209-v03",
        ]
    );
    for form in FORMS {
        let codes: Vec<&str> = form.rubrieken().map(|rubriek| rubriek.code).collect();
        assert_eq!(codes, RUBRIEKEN, "{}", form.package);
        let one_a = form.rubrieken().next();
        assert_eq!(one_a.map(|r| (r.omzet, r.btw)), Some((Some(509_382), Some(509_383))));
    }
}

#[test]
fn a_form_serves_the_tijdvakken_of_its_year() {
    assert_eq!(
        BtwForm::on(date(2026, 12, 31)).map(|form| form.package),
        Some("Omzetbelasting-Aangifte-2026-NT20_20251210-v09")
    );
    assert_eq!(
        BtwForm::on(date(2027, 1, 1)).map(|form| form.package),
        Some("Omzetbelasting-Aangifte-2027-NT21_20261209-v03")
    );
    assert!(BtwForm::on(date(2025, 12, 31)).is_none());
}

// A re-vendored page fails here until the generator has read its rounding sentence again.
#[test]
fn the_rounding_rule_matches_its_vendored_page() {
    let (path, sha256) = ROUNDING_SOURCE;
    let bytes = fs::read(format!("docs/specs/belastingdienst/{path}")).unwrap();
    assert_eq!(hex(digest(&SHA256, &bytes).as_ref()), sha256);
}

// A changed vendored package, or labels the UI no longer matches, fail here until
// `python3 -I scripts/rules/btw-rubrieken.py` regenerates both modules.
#[test]
fn the_generated_modules_match_the_vendored_sources() {
    let labels = fs::read_to_string("resources/js/lib/btw-rubrieken.ts").unwrap();
    for form in FORMS {
        for (path, sha256) in form.sources {
            let bytes = fs::read(format!("docs/specs/belastingdienst/odb/{path}")).unwrap();
            assert_eq!(hex(digest(&SHA256, &bytes).as_ref()), *sha256, "{path}");
            assert!(labels.contains(sha256), "the UI labels predate {path}");
        }
        for rubriek in form.rubrieken() {
            assert!(
                labels.contains(&format!("'{}': '{}'", rubriek.code, rubriek.label)),
                "{}",
                rubriek.code
            );
        }
    }
}

fn rubriek(code: &str) -> &'static BtwRubriek {
    FORMS[0].rubrieken().find(|rubriek| rubriek.code == code).unwrap()
}

fn rounded(round: impl Fn(Cents) -> Result<Cents, Overflow>, cents: i64) -> i64 {
    round(Cents::new(cents).unwrap()).unwrap().get()
}

// NOTE: Belastingdienst, "Invullen rubrieken": the aangifte takes whole euros, rounded in the
// favour of the vereniging, so omzet and btw owed go down, also below zero.
#[test]
fn the_aangifte_rounds_omzet_and_btw_owed_down_to_whole_euros() {
    for code in ["1a", "1e", "2a", "3a", "4b"] {
        let rubriek = rubriek(code);
        for (cents, euros) in [
            (10_000, 10_000),
            (10_001, 10_000),
            (10_049, 10_000),
            (10_050, 10_000),
            (10_051, 10_000),
            (10_099, 10_000),
            (49, 0),
            (0, 0),
            (-1, -100),
            (-10_049, -10_100),
            (-10_050, -10_100),
            (-10_099, -10_100),
            (-10_000, -10_000),
        ] {
            assert_eq!(
                rounded(|c| rubriek.aangifte_omzet(c), cents),
                euros,
                "{code} omzet {cents}"
            );
            assert_eq!(rounded(|c| rubriek.aangifte_btw(c), cents), euros, "{code} btw {cents}");
        }
    }
}

#[test]
fn the_aangifte_rounds_the_voorbelasting_up_to_whole_euros() {
    let voorbelasting = rubriek("5b");
    for (cents, euros) in [
        (10_000, 10_000),
        (10_001, 10_100),
        (10_049, 10_100),
        (10_050, 10_100),
        (10_051, 10_100),
        (10_099, 10_100),
        (0, 0),
        (-1, 0),
        (-10_049, -10_000),
        (-10_050, -10_000),
        (-10_099, -10_000),
        (-10_100, -10_100),
    ] {
        assert_eq!(rounded(|c| voorbelasting.aangifte_btw(c), cents), euros, "{cents}");
    }
}

#[test]
fn an_amount_whose_whole_euros_leave_the_range_is_an_overflow() {
    assert_eq!(rubriek("1a").aangifte_btw(Cents::MIN), Err(Overflow));
    assert_eq!(rubriek("5b").aangifte_btw(Cents::MAX), Err(Overflow));
}

// NOTE: GSP OB aangifte & Suppletie 2025_3: 5a sums the btw of 1a to 4b, so no line carries it;
// every other rubriek of every generated form has its btw-code.
#[laravel::test]
async fn every_rubriek_a_line_can_carry_has_a_btw_code(app: Application) -> laravel::Result<()> {
    let (a, _) = super::verenigingen::vereniging(&app, "A").await?;
    let codes = a
        .scope(async || {
            laravel::db::query!("SELECT rubriek FROM btw_codes WHERE code = rubriek ORDER BY code")
                .select_as::<String>()
                .await
        })
        .await?;
    for form in FORMS {
        let rubrieken: Vec<&str> = form
            .rubrieken()
            .map(|rubriek| rubriek.code)
            .filter(|code| *code != "5a")
            .collect();
        assert_eq!(codes, rubrieken, "{}", form.package);
    }

    Ok(())
}
