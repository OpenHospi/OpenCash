// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::path::Path;

use app::models::rgs::{self, RgsError};
use laravel::db;
use laravel::testing::prelude::*;

/// Every RGS code a quoted literal in `text` names, as `'BLimKas%'` or `"BSchOvsLed"` write one: B or
/// W, then one or more groups of a capital and two small letters.
fn literals(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    for (start, quote) in text.match_indices(['\'', '"']) {
        let from = start + quote.len();
        if !matches!(bytes.get(from), Some(b'B' | b'W')) {
            continue;
        }
        let mut end = from + 1;
        while bytes.get(end).is_some_and(u8::is_ascii_uppercase)
            && bytes.get(end + 1).is_some_and(u8::is_ascii_lowercase)
            && bytes.get(end + 2).is_some_and(u8::is_ascii_lowercase)
        {
            end += 3;
        }
        if end > from + 1 && matches!(bytes.get(end), Some(b'\'' | b'"' | b'%')) {
            found.push(&text[from..end]);
        }
    }
    found
}

fn scan(dir: &Path, codes: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("a source entry").path();
        // The design preview's synthetic screens name codes for show only.
        if path.ends_with("src/http/handlers/fixtures") {
            continue;
        }
        if path.is_dir() {
            scan(&path, codes);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            for code in literals(&text) {
                codes.push((code.to_owned(), path.display().to_string()));
            }
        }
    }
}

#[test]
fn every_rgs_code_the_source_names_is_checked_at_each_release() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut codes = Vec::new();
    scan(&root.join("src"), &mut codes);
    scan(&root.join("database/migrations"), &mut codes);
    assert!(codes.iter().any(|(code, _)| code == "BLimKas"), "the scan finds codes");
    let named = rgs::named().expect("the default chart parses");
    let unchecked: Vec<_> = codes.iter().filter(|(code, _)| !named.contains(code)).collect();
    assert!(unchecked.is_empty(), "add these to rgs::NAMED: {unchecked:?}");
}

/// The RGS 3.9 codes as a release, each mapped onto itself, after `change` dropped or changed
/// lines, with WOvbSgbBvlBvl renamed to `renamed` when one is given.
fn copy_of_3_9(change: impl Fn(&str) -> Option<String>, renamed: Option<&str>) -> (String, String) {
    let sheet = include_str!("../../database/rgs/rgs-3.9.csv");
    let (mut codes, mut mapping) = (String::new(), String::new());
    for line in sheet.lines() {
        if line.starts_with('#') {
            continue;
        }
        let code = line.split(',').next().unwrap_or_default();
        if let (Some(renamed), "WOvbSgbBvlBvl") = (renamed, code) {
            mapping.push_str(&format!("{code},{renamed}\n"));
            if !sheet.contains(&format!("\n{renamed},")) {
                codes.push_str(&line.replacen(code, renamed, 1));
                codes.push('\n');
            }
            continue;
        }
        let Some(line) = change(line) else {
            continue;
        };
        mapping.push_str(&format!("{code},{code}\n"));
        codes.push_str(&line);
        codes.push('\n');
    }
    (codes, mapping)
}

async fn load(release: &str, codes: &str, mapping: &str) -> laravel::Result<()> {
    db::query!("SET LOCAL ROLE opencash_owner").statement().await?;
    let loaded = rgs::load_release("3.9", release, codes, mapping).await;
    db::query!("SET LOCAL ROLE opencash").statement().await?;
    loaded
}

// NOTE: RGS 3.9 workbook, sheets Recap and RGS3.9def-versus-RGS3.8: a release marks a retired code
// Inactief and maps a renamed one, so a named code that turns unbookable, or is renamed to a code
// OpenCash does not name, refuses the release.
#[laravel::test]
async fn a_release_without_a_code_opencash_names_is_refused(_app: Application) -> laravel::Result<()> {
    let (codes, mapping) = copy_of_3_9(|line| Some(line.to_owned()), None);
    load("97.0", &codes, &mapping).await?;
    // A named code renamed to another named code passes: OpenCash handles both names.
    let (codes, mapping) = copy_of_3_9(|line| Some(line.to_owned()), Some("BEivOreRvh"));
    load("98.0", &codes, &mapping).await?;

    let (codes, mapping) = copy_of_3_9(
        |line| match line.split(',').next() {
            Some("BSchOvsLed") => Some(line.replacen(",t,", ",f,", 1)),
            _ => Some(line.to_owned()),
        },
        Some("WOvbSgbBvlBvx"),
    );
    let refused = load("99.0", &codes, &mapping).await.unwrap_err();
    match refused.downcast_ref::<RgsError>() {
        Some(RgsError::NamedCodesMissing { release, codes }) => {
            assert_eq!(release, "99.0");
            assert_eq!(codes, &["BSchOvsLed", "WOvbSgbBvlBvl"]);
        }
        None => panic!("expected the named codes to be refused, got {refused:?}"),
    }

    Ok(())
}

#[laravel::test]
async fn rgs_3_9_carries_every_code_opencash_names(_app: Application) -> laravel::Result<()> {
    let named = rgs::named()?.into_iter().collect::<Vec<_>>().join(",");
    let missing = db::query!(
        "SELECT count(*) FROM unnest(string_to_array({named}, ',')) AS n (code)
          WHERE NOT EXISTS (SELECT FROM rgs_codes WHERE version = '3.9' AND code = n.code)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(missing, Some(0));

    Ok(())
}
