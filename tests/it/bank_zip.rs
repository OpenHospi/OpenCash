// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::storage;
use laravel::testing::prelude::*;
use opencash_bank::MAX_FILE_BYTES;
use serde_json::json;

use super::bank_import::{LINES, Line, by_iban, camt, iban, imported, kept, lines, number, upload_as, zipped};
use super::documents::{session, stored as files};
use super::verenigingen::vereniging;

// NOTE: BVN IG camt.053 v2.0 section 7, Rabobank CAMT.053 v1.5.4 section 1.1 and ASN Bank's web
// download: a bank may deliver its statement files in one ZIP file; each is read, and the ZIP file
// is kept as it came.
#[laravel::test]
async fn a_zip_file_of_statements_reads_each_and_is_kept_whole(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let account = by_iban(&iban(1));
    let next = [Line(2_000, "REF-0003", "Synthetisch Lid", 2, "Borrel")];
    let archive = zipped(&[
        (
            "afschriften/1.xml",
            &camt(&account, 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
        ),
        (
            "afschriften/2.xml",
            &camt(&account, 108_450, "2026-10-01", "2026-10-02", &next, "EUR"),
        ),
    ]);
    upload_as(&app, a, &pen, archive.clone(), "Afschriften.ZIP")
        .await
        .assert_redirect();
    assert_eq!(
        lines(a).await?.iter().map(|line| line.cents.get()).collect::<Vec<_>>(),
        [12_500, -4_050, 2_000],
        "the statement read before adds nothing, the new one its line"
    );
    let kept = kept(a).await?;
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1].original().await?, archive, "the ZIP file is kept byte for byte");
    assert_eq!(
        (kept[1].starts_on.to_string(), kept[1].ends_on.to_string()),
        ("2026-09-30".into(), "2026-10-02".into())
    );
    assert_eq!(files(&disk).await?.len(), 2);

    Ok(())
}

// NOTE: ASN Bank's camt.053 web download is a ZIP file ("Pak het zip-bestand uit", asnbank.nl,
// read 2026-12-15); its statement reads as the ASN description states it (#38).
#[laravel::test]
async fn the_asn_web_download_zip_reads(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let asn = include_bytes!("../../crates/opencash-bank/tests/fixtures/profiles/volksbank/asn-daily.xml");
    let (a, pen) = vereniging(&app, "A").await?;
    let bank = number(a, "1100").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": bank, "iban": "NL16ASNB0000000001", "own": true }))
        .await
        .assert_redirect();
    upload_as(&app, a, &pen, zipped(&[("camt053.xml", asn)]), "camt053.zip")
        .await
        .assert_redirect();
    assert_eq!(
        lines(a).await?.iter().map(|line| line.cents.get()).collect::<Vec<_>>(),
        [12_500, -4_050, -3_800]
    );

    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.2, 5.2.3, 5.2.5 and 5.3.3: an archive is refused whole, naming the entry
// at fault, and nothing of it is stored or kept.
#[laravel::test]
async fn a_zip_file_with_a_refused_entry_is_refused_whole_by_name(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");
    let mut encrypted = zipped(&[("1.xml", &statement)]);
    // NOTE: APPNOTE.TXT 4.4.4: bit 0 of the general purpose flag marks an encrypted entry.
    for (signature, offset) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let at = encrypted
            .windows(4)
            .position(|window| window == signature)
            .expect("a header");
        encrypted[at + offset] |= 1;
    }
    let names = (0..=1_000).map(|n| format!("{n}.xml")).collect::<Vec<_>>();
    let crowded = names.iter().map(|name| (name.as_str(), &b""[..])).collect::<Vec<_>>();
    let cases = [
        (
            zipped(&[("1.xml", &statement), ("leesmij.txt", b"tekst")]),
            "bankZipNotStatement|leesmij.txt",
        ),
        (
            zipped(&[("1.xml", &zipped(&[("2.xml", &statement)]))]),
            "bankZipNested|1.xml",
        ),
        (zipped(&[("binnen.zip", b"PK")]), "bankZipNested|binnen.zip"),
        (encrypted, "bankZipEncrypted|1.xml"),
        (zipped(&[("../1.xml", &statement)]), "bankZipPath|../1.xml"),
        (zipped(&crowded), "bankZipEntries"),
        (zipped(&[("1.xml", &vec![b' '; 65 * 1024 * 1024])]), "bankZipSize"),
        (
            zipped(&[("1.xml", &vec![b' '; MAX_FILE_BYTES + 1])]),
            "bankEntrySize|1.xml",
        ),
        (zipped(&[]), "bankZipEmpty"),
        (b"PK\x03\x04 kapot".to_vec(), "bankZipDamaged"),
        (
            zipped(&[("1.xml", &statement), ("2.xml", b"<html/>")]),
            "bankEntryUnreadable|2.xml",
        ),
    ];
    for (archive, message) in cases {
        upload_as(&app, a, &pen, archive, "afschriften.zip")
            .await
            .assert_invalid_messages(&[("file", message)]);
    }
    assert_eq!(lines(a).await?.len(), 2, "a refused ZIP file stores nothing");
    assert_eq!(kept(a).await?.len(), 1, "nor is it kept");
    assert_eq!(files(&disk).await?.len(), 1);

    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.2: the extension matches the contents, so a ZIP file goes in only under a
// .zip name and a statement only under an .xml name.
#[laravel::test]
async fn a_zip_file_goes_in_only_under_its_own_extension(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");
    upload_as(&app, a, &pen, zipped(&[("1.xml", &statement)]), "afschrift.xml")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);
    upload_as(&app, a, &pen, statement, "afschriften.zip")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);
    upload_as(&app, a, &pen, b"tekst".to_vec(), "afschrift.txt")
        .await
        .assert_invalid_messages(&[("file", "bankKind")]);

    Ok(())
}
