// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The RGS releases OpenCash loads, and the codes it names itself, which every release it loads
//! must still carry (docs/ARCHITECTURE.md 4.8).

use std::collections::BTreeSet;

use laravel::db;
use laravel::prelude::*;

use crate::models::report::{BALANS_CATEGORIES, CATEGORIES};

/// The RGS codes OpenCash's own code and migrations name, besides the categories of the reports
/// and the codes of the default chart of accounts. tests/it/rgs_named.rs checks that the source
/// names no code missing here.
pub const NAMED: [&str; 29] = [
    "BIva",
    "BMva",
    "WAfsAiv",
    "WAfsAmv",
    "WAfsRvi",
    "WAfsRvm",
    "BEivOreRvh",
    "BEivOvrAlr",
    "BEivOreRvhAll",
    "BEivOvrAlrAvh",
    "BEivOvrAlrOve",
    "BEivOvrCorOve",
    "BEivOvrCorToe",
    "BEivOvrCorOnt",
    "BEivBerBerAvh",
    "BEivBerBerTad",
    "BEivBerBerOad",
    "BEivBefBefDot",
    "BEivBefBefOnt",
    "BLimBan",
    "BLimKas",
    "BSchBepBoo",
    "BSchBepBtw",
    "BSchCre",
    "BSchOvsLed",
    "BVorDeb",
    "BVorOvrLek",
    "BVorTusTovTvp",
    "WOvbSgbBvlBvl",
];

/// A loaded RGS release lacks a code OpenCash names.
#[derive(Debug, thiserror::Error)]
pub enum RgsError {
    #[error(
        "RGS {release} lacks or no longer books {codes:?}, which OpenCash names; move OpenCash to their new codes first"
    )]
    NamedCodesMissing { release: String, codes: Vec<String> },
}

/// Returns every code OpenCash names: [`NAMED`], the categories of the balans and the staat, and
/// the codes of the default chart of accounts.
///
/// # Errors
///
/// Returns the parser's error when the default chart is malformed.
pub fn named() -> laravel::Result<BTreeSet<String>> {
    let mut codes: BTreeSet<String> = NAMED
        .iter()
        .chain(BALANS_CATEGORIES.iter().map(|(code, ..)| code))
        .chain(CATEGORIES.iter().map(|(code, ..)| code))
        .map(|code| (*code).to_owned())
        .collect();
    let chart = include_str!("../../docs/research/default-chart-of-accounts.csv");
    for row in csv::Reader::from_reader(chart.as_bytes()).records() {
        codes.insert(row?.get(3).or_abort(500)?.to_owned());
    }

    Ok(codes)
}

/// Loads RGS release `release` as its migration does: its codes and the mapping from `previous`
/// (`load_rgs_release`). It then refuses the release when a code OpenCash names is gone from it,
/// or was bookable in `previous` and is not in `release`, unless the mapping moves that code only
/// to codes OpenCash names as well, which it then handles beside the old one.
///
/// # Errors
///
/// Returns [`RgsError::NamedCodesMissing`] and the database's error, either of which fails the
/// migration and leaves the release unloaded.
// NOTE: RGS 3.9 workbook, sheets Recap and RGS3.9def-versus-RGS3.8: RGS marks a retired code
// Inactief (generate-codes.py writes it as not bookable) and maps a renamed one to its new code.
pub async fn load_release(previous: &str, release: &str, codes: &str, mapping: &str) -> laravel::Result<()> {
    db::query!("SELECT load_rgs_release({previous}, {release}, {codes}, {mapping})")
        .statement()
        .await?;
    let named = named()?.into_iter().collect::<Vec<_>>().join(",");
    let missing = db::query!(
        "SELECT n.code FROM unnest(string_to_array({named}, ',')) AS n (code)
           LEFT JOIN rgs_codes p ON p.version = {previous} AND p.code = n.code
           LEFT JOIN rgs_codes r ON r.version = {release} AND r.code = n.code
          WHERE (r.code IS NULL OR (p.bookable AND NOT r.bookable))
            AND NOT (EXISTS (SELECT FROM rgs_mappings m
                              WHERE m.from_version = {previous} AND m.from_code = n.code
                                AND m.to_version = {release} AND m.to_code <> n.code)
                     AND NOT EXISTS (SELECT FROM rgs_mappings m
                                      WHERE m.from_version = {previous} AND m.from_code = n.code
                                        AND m.to_version = {release} AND m.to_code <> n.code
                                        AND m.to_code <> ALL (string_to_array({named}, ','))))
          ORDER BY n.code"
    )
    .select_as::<String>()
    .await?;
    if !missing.is_empty() {
        return Err(RgsError::NamedCodesMissing {
            release: release.to_owned(),
            codes: missing,
        }
        .into());
    }

    Ok(())
}
