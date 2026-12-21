// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::Cursor;
use std::pin::Pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, Decoding, Document, Grant, JournalEntry, MAX_KEPT_BYTES, MAX_READ_TIME,
    MAX_SLOT_WAIT, NewEntry, NewLine, User, VerenigingId,
};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};

use super::database::{check_now, with_own_database};
use super::verenigingen::{give_role, member, vereniging};

pub(crate) fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

/// A synthetic photo of a receipt, larger than OpenCash keeps it.
pub(crate) fn photo() -> Vec<u8> {
    let image = RgbImage::from_fn(3000, 1500, |x, y| {
        if (x / 40 + y / 40) % 2 == 0 {
            Rgb([250, 250, 245])
        } else {
            Rgb([20, 20, 20])
        }
    });
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(image)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .expect("a PNG encodes");
    png
}

/// A synthetic one-page PDF with one line of text.
pub(crate) fn pdf() -> Vec<u8> {
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", b"BT /F1 24 Tf 40 100 Td (Bon synthetisch 12,34) Tj ET"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    assemble(&objects, "")
}

/// A synthetic one-page PDF that repeats its text outside the page: a form field value, the
/// replacement text of its structure tree, an outline entry, an embedded file and a script in
/// its name tree, the XMP metadata and the document information.
pub(crate) fn form_pdf() -> Vec<u8> {
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> /StructTreeRoot 6 0 R /Metadata 7 0 R /Outlines 9 0 R /Names 12 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 8 0 R >> >> /Annots [5 0 R] /StructParents 0 >>".to_vec(),
        stream("", b"BT /F1 24 Tf 40 100 Td (Bon synthetisch 12,34) Tj ET"),
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (naam) /V (Veld synthetisch) /Rect [40 40 200 60] /P 3 0 R >>".to_vec(),
        b"<< /Type /StructTreeRoot /K << /S /P /Pg 3 0 R /ActualText (Tag synthetisch) /Alt (Alt synthetisch) >> >>".to_vec(),
        stream("/Type /Metadata /Subtype /XML", b"<x:xmpmeta xmlns:x='adobe:ns:meta/'>Xmp synthetisch</x:xmpmeta>"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Outlines /First 10 0 R /Last 10 0 R /Count 1 >>".to_vec(),
        b"<< /Title (Kop synthetisch) /Parent 9 0 R /Dest [3 0 R /Fit] >>".to_vec(),
        b"<< /Author (Auteur synthetisch) /Title (Titel synthetisch) >>".to_vec(),
        b"<< /EmbeddedFiles << /Names [(bijlage.txt) 13 0 R] >> /JavaScript << /Names [(js) 14 0 R] >> >>".to_vec(),
        b"<< /Type /Filespec /F (bijlage.txt) /EF << /F 15 0 R >> >>".to_vec(),
        b"<< /S /JavaScript /JS (app.alert('Script synthetisch')) >>".to_vec(),
        stream("/Type /EmbeddedFile", b"Bijlage synthetisch"),
    ];
    assemble(&objects, "/Info 11 0 R")
}

/// A synthetic PDF of `count` pages, page `n` holding "Pagina n synthetisch". The pages are thin
/// strips, so twenty previews draw well within the read time of a debug build.
pub(crate) fn long_pdf(count: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..count).map(|index| format!("{} 0 R", 4 + 2 * index)).collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{}] /Count {count} >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    for index in 0..count {
        let contents = 5 + 2 * index;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 3] /Contents {contents} 0 R /Resources << /Font << /F1 3 0 R >> >> >>"
            )
            .into_bytes(),
        );
        objects.push(stream(
            "",
            format!("BT /F1 2 Tf 4 0 Td (Pagina {} synthetisch) Tj ET", index + 1).as_bytes(),
        ));
    }
    assemble(&objects, "")
}

/// A synthetic PDF whose one page is locked with a password, as the standard security handler of
/// revision 2 does (ISO 32000-1 7.6.3, Algorithm 6): the empty password does not open it.
pub(crate) fn locked_pdf() -> Vec<u8> {
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_vec(),
    ];
    let (owner, user, id) = ("11".repeat(32), "22".repeat(32), "33".repeat(16));
    assemble(
        &objects,
        &format!("/Encrypt << /Filter /Standard /V 1 /R 2 /O <{owner}> /U <{user}> /P -4 >> /ID [<{id}> <{id}>]"),
    )
}

/// A synthetic PDF of 20 pages built to draw slowly: each page draws a form that draws the next
/// form twice, seven deep, so every page fills itself 128 times.
fn slow_pdf() -> Vec<u8> {
    const PAGES: usize = 20;
    const DEPTH: usize = 7;
    let content = 3 + PAGES;
    let first = content + 1;
    let kids: Vec<String> = (0..PAGES).map(|page| format!("{} 0 R", 3 + page)).collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{}] /Count {PAGES} >>", kids.join(" ")).into_bytes(),
    ];
    for _ in 0..PAGES {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {content} 0 R \
                 /Resources << /XObject << /X {first} 0 R >> >> >>"
            )
            .into_bytes(),
        );
    }
    objects.push(stream("", b"/X Do"));
    for level in 1..=DEPTH {
        let next = first + level;
        objects.push(stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 600 800] /Resources << /XObject << /X {next} 0 R >> >>"),
            b"/X Do /X Do",
        ));
    }
    objects.push(stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 600 800]",
        b"0.5 g 0 0 600 800 re f",
    ));
    assemble(&objects, "")
}

/// A stream object with the entries `dict` besides its length.
pub(crate) fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    [
        format!("<< {dict} /Length {} >>\nstream\n", data.len()).as_bytes(),
        data,
        b"\nendstream",
    ]
    .concat()
}

/// Numbers `objects` from 1 and writes them as a PDF with a cross-reference table, with `trailer`
/// added to the trailer dictionary.
pub(crate) fn assemble(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let (xref, size) = (out.len(), objects.len() + 1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// A one-page PDF 1.5 whose catalog, page tree and page sit in a compressed object stream, found
/// through a cross-reference stream (ISO 32000-1 7.5.7, 7.5.8), with `padding` spaces after them
/// that compress to almost nothing.
pub(crate) fn object_stream_pdf(padding: usize) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 595 842] >>",
    ];
    let mut header = String::new();
    let mut body = String::new();
    for (number, object) in (2..).zip(objects) {
        header.push_str(&format!("{number} {} ", body.len()));
        body.push_str(object);
        body.push(' ');
    }
    let mut content = format!("{header}{body}").into_bytes();
    content.resize(content.len() + padding, b' ');
    let mut packed = lopdf::Stream::new(lopdf::Dictionary::new(), content);
    packed.compress().expect("the object stream compresses");

    let mut pdf = b"%PDF-1.5\n".to_vec();
    let stream_at = pdf.len();
    pdf.extend(
        format!(
            "1 0 obj\n<< /Type /ObjStm /N 3 /First {} /Filter /FlateDecode /Length {} >>\nstream\n",
            header.len(),
            packed.content.len()
        )
        .bytes(),
    );
    pdf.extend(&packed.content);
    pdf.extend(b"\nendstream\nendobj\n");
    let xref_at = pdf.len();
    let mut rows = vec![0u8, 0, 0, 0, 0, 0xff, 0xff];
    for (kind, field, index) in [(1u8, stream_at, 0u16), (2, 1, 0), (2, 1, 1), (2, 1, 2), (1, xref_at, 0)] {
        rows.push(kind);
        rows.extend(u32::try_from(field).expect("a small offset").to_be_bytes());
        rows.extend(index.to_be_bytes());
    }
    pdf.extend(
        format!(
            "5 0 obj\n<< /Type /XRef /Size 6 /W [1 4 2] /Root 2 0 R /Length {} >>\nstream\n",
            rows.len()
        )
        .bytes(),
    );
    pdf.extend(rows);
    pdf.extend(format!("\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n").bytes());
    pdf
}

/// A synthetic one-page PDF whose content stream is `spaces` spaces packed with Flate: 200 MiB of
/// them, a byte more than OpenCash unpacks of one stream, take some hundred kilobytes.
fn content_stream_pdf(spaces: usize) -> Vec<u8> {
    let mut packed = lopdf::Stream::new(lopdf::Dictionary::new(), vec![b' '; spaces]);
    packed.compress().expect("the content stream compresses");
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R >>".to_vec(),
        stream("/Filter /FlateDecode", &packed.content),
    ];
    assemble(&objects, "")
}

/// Every file on the disk, as bytes.
pub(crate) async fn stored(disk: &FakeDisk) -> laravel::Result<Vec<Vec<u8>>> {
    let paths: Vec<String> = disk.all_files("").try_collect().await?;
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        files.push(disk.get_with_limit(&path, 32 * 1024 * 1024).await?.to_vec());
    }
    Ok(files)
}

/// The bytes the stored files of `document` take on the fake disk.
pub(crate) async fn stored_size(disk: &FakeDisk, document: &Document) -> laravel::Result<i64> {
    let directory = format!("documents/{}/{}", document.vereniging_id, document.id);
    let paths: Vec<String> = disk.all_files(&directory).try_collect().await?;
    let mut size = 0;
    for path in paths {
        size += disk.get_with_limit(&path, 32 * 1024 * 1024).await?.len();
    }
    Ok(i64::try_from(size)?)
}

/// Whether `haystack` holds any 16 bytes in a row of the start of `plaintext`.
fn holds(haystack: &[u8], plaintext: &[u8]) -> bool {
    plaintext
        .get(..64)
        .unwrap_or(plaintext)
        .windows(16)
        .any(|window| haystack.windows(16).any(|part| part == window))
}

async fn with_role(pen: &User, name: &str, grant: Grant) -> laravel::Result<User> {
    let holder = member(name).await?;
    give_role(pen, holder.id, grant).await?;
    Ok(holder)
}

pub(crate) async fn expense(a: VerenigingId, pen: &User) -> laravel::Result<JournalEntry> {
    let (bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<_> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id)
            };
            Ok((id("1100").await?, id("4010").await?))
        })
        .await?;
    let entry = NewEntry::new(
        date(2026, 10, 5),
        "Taart bestuurswissel".to_owned(),
        vec![
            NewLine {
                account: food,
                booking: Signed::new(Side::Debit, Amount::new(3495).expect("positive")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            },
            NewLine {
                account: bank,
                booking: Signed::new(Side::Credit, Amount::new(3495).expect("positive")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            },
        ],
    )?;
    a.scope(async || JournalEntry::post(pen, "test", entry).await).await
}

// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15): a photo is encoded again and a document is
// encrypted under the vereniging's key before it reaches the file storage.
#[laravel::test]
async fn a_photo_is_encoded_again_and_stored_only_encrypted(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let png = photo();

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(png.clone(), "bon-supermarkt.png"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.pages, 1);
    assert_eq!(document.journal_entry_id, None);
    let page = app
        .get(format!("/documenten/{}/pagina/1", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    page.assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header(
            "content-security-policy",
            "default-src 'none'; sandbox; frame-ancestors 'none'",
        );
    let jpeg = page.bytes().to_vec();
    let kept = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).expect("the page is a JPEG");
    assert_eq!(
        (kept.width(), kept.height()),
        (2000, 1000),
        "the longest side is 2000 pixels"
    );

    let files = stored(&disk).await?;
    assert!(!files.is_empty());
    for file in &files {
        assert_eq!(file.first(), Some(&1), "every stored file is a ciphertext");
        assert!(!holds(file, &png), "the upload never reaches the storage");
        assert!(!holds(file, &jpeg), "the kept photo never reaches the storage");
        assert!(!holds(file, b"bon-supermarkt.png"), "nor its name");
    }
    a.scope(async || {
        let actions: Vec<AuditAction> = AuditRecord::query()
            .filter(AuditRecord::subject_id.eq(i64::from(document.id)))
            .filter(AuditRecord::action.is_in([AuditAction::DocumentUploaded, AuditAction::DocumentLinked]))
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert_eq!(actions, [AuditAction::DocumentUploaded]);
        Ok(())
    })
    .await
}

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: a PDF is kept byte for byte; a page is drawn only to
// show it, and never stored (docs/ARCHITECTURE.md 4.10, #1210).
#[laravel::test]
async fn a_pdf_is_kept_as_it_came_and_shown_as_an_image(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let original = pdf();

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(original.clone(), "factuur.pdf"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    let paths: Vec<String> = disk.all_files("documents").try_collect().await?;
    assert_eq!(
        paths,
        [format!("documents/{a}/{}/original", document.id)],
        "only the PDF is stored, no drawn page"
    );
    let page = app
        .get(format!("/documenten/{}/pagina/1", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    page.assert_ok().assert_header("content-type", "image/jpeg");
    image::load_from_memory_with_format(page.bytes(), ImageFormat::Jpeg).expect("the page is a JPEG");
    assert_eq!(
        disk.all_files("documents").try_collect::<Vec<String>>().await?,
        paths,
        "the page drawn for the view is not written to the storage"
    );
    app.get(format!("/documenten/{}/pagina/2", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_not_found();
    let file = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    file.assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "attachment")
        .assert_header(
            "content-security-policy",
            "default-src 'none'; sandbox; frame-ancestors 'none'",
        );
    assert_eq!(
        file.bytes().as_ref(),
        original.as_slice(),
        "the PDF comes back byte for byte"
    );

    for stored in stored(&disk).await? {
        assert!(!holds(&stored, &original), "no plaintext PDF reaches the storage");
        assert!(!stored.windows(15).any(|part| part == b"Bon synthetisch"));
    }
    Ok(())
}

// NOTE: OWASP ASVS 5.0 15.2.2: a page drawn for a view takes one of the decode slots an upload
// takes, so views and uploads together draw at most two pages at once (#1210).
#[laravel::test]
async fn a_page_view_that_finds_no_decode_slot_is_refused_as_busy(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    let view = || {
        app.get(format!("/documenten/{}/pagina/1", document.id))
            .acting_as(&pen)
            .with_session(session(a))
    };

    let decoding = app.scope(async || laravel::resolve::<Decoding>().await).await?;
    let taken = (decoding.slot().await?, decoding.slot().await?);
    let started = Instant::now();
    view().await.assert_status(503);
    assert!(
        started.elapsed() >= MAX_SLOT_WAIT,
        "the view waited {:?}",
        started.elapsed()
    );
    drop(taken);
    view().await.assert_ok().assert_header("content-type", "image/jpeg");
    Ok(())
}

// NOTE: OWASP File Upload Cheat Sheet, "File Content Validation": the type comes from the contents.
#[laravel::test]
async fn a_file_that_is_no_pdf_photo_or_e_invoice_is_refused_whatever_its_name(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    for (bytes, name, message) in [
        (
            b"<html><script>alert(1)</script></html>".to_vec(),
            "bon.pdf",
            "documentOrInvoiceKind",
        ),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>".to_vec(),
            "bon.png",
            "documentOrInvoiceKind",
        ),
        (
            b"%PDF-1.4\nthis is no pdf at all".to_vec(),
            "kapot.pdf",
            "documentUnreadable",
        ),
        (b"\x89PNG\r\n\x1a\nbroken".to_vec(), "kapot.png", "documentUnreadable"),
        // XML is kept only as an e-invoice whose totals check out.
        (
            b"<?xml version=\"1.0\"?><Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"/>"
                .to_vec(),
            "factuur.xml",
            "invoiceMissing|CustomizationID (BT-24)",
        ),
    ] {
        app.post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(bytes, name))
            .await
            .assert_invalid_messages(&[("files", message)]);
    }
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

/// A 5 by 7 pixel font for the receipt's text, one row of five `#` or `.` per line.
const FONT: [(char, [&str; 7]); 25] = [
    ('0', [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."]),
    ('1', ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."]),
    ('2', [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"]),
    ('3', ["####.", "....#", "....#", ".###.", "....#", "....#", "####."]),
    ('4', ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."]),
    ('6', ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."]),
    ('7', ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."]),
    ('8', [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]),
    ('9', [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."]),
    ('A', [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('D', ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
    ('H', ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('K', ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]),
    ('L', ["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
    ('M', ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('P', ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]),
    ('R', ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]),
    ('S', [".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('-', [".....", ".....", ".....", ".###.", ".....", ".....", "....."]),
    (',', [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."]),
    (' ', [".....", ".....", ".....", ".....", ".....", ".....", "....."]),
];
/// The supplier, the date and the amount on the synthetic receipt.
const RECEIPT: [&str; 3] = ["SUPERMARKT DE HOEK", "17-12-2026", "TOTAAL 12,34"];
/// The pixels of one font pixel in the photo: a letter is 56 pixels high, as a receipt's print is
/// in a 12-megapixel phone photo of the whole receipt.
const DOT: u32 = 8;
const LEFT: u32 = 600;
const TOP: u32 = 800;

fn glyph(letter: char) -> [&'static str; 7] {
    FONT.iter()
        .find(|(known, _)| *known == letter)
        .map(|(_, rows)| *rows)
        .expect("the font has the letter")
}

/// Whether font pixel (`column`, `row`) of letter `index` on line `line` is ink.
fn ink(line: usize, index: usize, column: usize, row: usize) -> bool {
    let letter = RECEIPT[line].chars().nth(index).expect("the line has the letter");
    glyph(letter)[row].as_bytes()[column] == b'#'
}

/// The top-left pixel in the photo of font pixel (`column`, `row`) of letter `index` on `line`.
fn origin(line: usize, index: usize, column: usize, row: usize) -> (u32, u32) {
    let at = |n: usize| u32::try_from(n).expect("a small number");
    (
        LEFT + (at(index) * 6 + at(column)) * DOT,
        TOP + (at(line) * 12 + at(row)) * DOT,
    )
}

/// A synthetic 12-megapixel phone photo of a receipt as a JPEG: paper with grain and uneven light,
/// with the supplier, the date and the amount printed on it.
fn receipt_photo() -> Vec<u8> {
    let (width, height) = (4032, 3024);
    let mut image = RgbImage::new(width, height);
    let mut seed: u32 = 0x9E37_79B9;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let grain = i32::try_from(seed % 19).expect("small") - 9;
        let light = i32::try_from((x + y) / 160).expect("small");
        let base = 245 - light + grain;
        let value = |offset: i32| u8::try_from((base - offset).clamp(0, 255)).expect("clamped");
        *pixel = Rgb([value(0), value(3), value(10)]);
    }
    for (line, text) in RECEIPT.iter().enumerate() {
        for index in 0..text.chars().count() {
            for row in 0..7 {
                for column in 0..5 {
                    if !ink(line, index, column, row) {
                        continue;
                    }
                    let (x, y) = origin(line, index, column, row);
                    for dy in 0..DOT {
                        for dx in 0..DOT {
                            let pixel = image.get_pixel_mut(x + dx, y + dy);
                            *pixel = Rgb(pixel.0.map(|value| value / 8));
                        }
                    }
                }
            }
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
        .encode_image(&image)
        .expect("a JPEG encodes");
    jpeg
}

/// Reads every letter of the receipt back from the kept photo: each font pixel's centre must be
/// dark where the letter has ink and light where it has none, so no letter turns into another.
fn unreadable_letters(kept: &RgbImage, scale: f64) -> Vec<String> {
    let mut wrong = Vec::new();
    for (line, text) in RECEIPT.iter().enumerate() {
        for (index, letter) in text.chars().enumerate() {
            let mut misread = 0;
            for row in 0..7 {
                for column in 0..5 {
                    let (x, y) = origin(line, index, column, row);
                    let centre = |start: u32| {
                        let from = (f64::from(start) + f64::from(DOT) * 0.25) * scale;
                        let to = (f64::from(start) + f64::from(DOT) * 0.75) * scale;
                        (from.ceil() as u32)..=(to.floor() as u32)
                    };
                    let mut sum = 0_u32;
                    let mut count = 0_u32;
                    for py in centre(y) {
                        for px in centre(x) {
                            sum += u32::from(kept.get_pixel(px, py).0[1]);
                            count += 1;
                        }
                    }
                    if (sum / count.max(1) < 128) != ink(line, index, column, row) {
                        misread += 1;
                    }
                }
            }
            if misread > 0 {
                wrong.push(format!("{letter:?} on line {line} at {index}: {misread} of 35 pixels"));
            }
        }
    }
    wrong
}

// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15): a photo of about 2 to 4 MB is kept at about
// 400 KB and stays legible: a JPEG of quality 80 with its longest side at 2000 pixels.
#[laravel::test]
async fn a_receipt_photo_is_kept_small_and_legible(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let upload = receipt_photo();
    assert!(
        (2 * 1024 * 1024..4 * 1024 * 1024).contains(&upload.len()),
        "the phone photo is between 2 and 4 MB: {} bytes",
        upload.len()
    );

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(upload, "bon.jpg"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    let kept = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    kept.assert_ok().assert_header("content-type", "image/jpeg");
    let jpeg = kept.bytes().to_vec();
    assert!(
        jpeg.len() <= 450 * 1024,
        "the kept photo is at most about 400 KB: {} bytes",
        jpeg.len()
    );
    let image = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg)
        .expect("the kept photo is a JPEG")
        .to_rgb8();
    assert_eq!(image.dimensions(), (2000, 1500));
    let unreadable = unreadable_letters(&image, 2000.0 / 4032.0);
    assert!(
        unreadable.is_empty(),
        "the supplier, date and amount stay legible: {unreadable:?}"
    );
    Ok(())
}

/// A synthetic 12-megapixel phone photo of a receipt on a grainy table, as a JPEG of high quality:
/// the grain is what makes a phone photo large once it is encoded again.
fn grainy_photo() -> Vec<u8> {
    let image = RgbImage::from_fn(4032, 3024, |x, y| {
        let grain = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(2_246_822_519)).rotate_left(13) % 41;
        let base = if (1200..2800).contains(&x) { 235 } else { 120 };
        let ink = (1200..2800).contains(&x) && (y / 30) % 3 == 0 && (x / 18) % 2 == 0;
        let level = if ink { 30 } else { base } + grain - 20;
        let level = u8::try_from(level.min(255)).expect("a level fits a byte");
        Rgb([level, level, level.saturating_sub(8)])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
        .encode_image(&image)
        .expect("a JPEG encodes");
    jpeg
}

// NOTE: docs/ARCHITECTURE.md 4.10 (owner, 2026-12-15, #1166): every kept photo fits a fixed size
// and resolution, however much grain the phone put in it.
#[laravel::test]
async fn a_grainy_photo_is_kept_within_the_size_and_resolution_bound(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let upload = grainy_photo();
    assert!(
        (4 * 1024 * 1024..10 * 1024 * 1024).contains(&upload.len()),
        "the phone photo is between 4 and 10 MB: {} bytes",
        upload.len()
    );

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(upload, "IMG_0004.jpg"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    let kept = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    kept.assert_ok().assert_header("content-type", "image/jpeg");
    let jpeg = kept.bytes().to_vec();
    assert!(
        jpeg.len() <= MAX_KEPT_BYTES,
        "the kept photo is at most {MAX_KEPT_BYTES} bytes: {}",
        jpeg.len()
    );
    let image = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).expect("the kept photo decodes");
    assert!(
        image.width().max(image.height()) <= 2000,
        "the longest side is at most 2000 pixels: {} by {}",
        image.width(),
        image.height()
    );
    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.10 and #105: a HEIC photo, as an iPhone takes it, is kept as an
// upright JPEG like any other photo.
#[laravel::test]
async fn a_heic_photo_is_encoded_again_as_a_jpeg(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    // A synthetic 4000 by 3000 HEIC, written by macOS `sips` from a generated PNG: a red band over
    // a dark left and a light right half.
    let heic = include_bytes!("fixtures/receipt.heic");

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(heic.to_vec(), "IMG_0001.HEIC"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    let kept = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    kept.assert_ok().assert_header("content-type", "image/jpeg");
    let image = image::load_from_memory_with_format(kept.bytes(), ImageFormat::Jpeg)
        .expect("the kept photo is a JPEG")
        .to_rgb8();
    assert_eq!(image.dimensions(), (2000, 1500), "the longest side is 2000 pixels");
    let [red, green, _] = image.get_pixel(1000, 100).0;
    assert!(red > 150 && green < 90, "the band is red: {red}, {green}");
    assert!(image.get_pixel(400, 1000).0[1] < 80, "the left half is dark");
    assert!(image.get_pixel(1600, 1000).0[1] > 200, "the right half is light");
    for file in stored(&disk).await? {
        assert!(!holds(&file, heic), "the HEIC never reaches the storage");
    }
    Ok(())
}

/// A PNG of `width` by `height` pixels whose header claims the canvas while its data is a few
/// bytes, as a decompression bomb does.
pub(crate) fn claimed_png(width: u32, height: u32) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0_u32, |crc, &byte| {
            (0..8).fold(crc ^ u32::from(byte), |crc, _| {
                if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                }
            })
        })
    }
    let chunk = |kind: &[u8], data: &[u8]| {
        let body = [kind, data].concat();
        let length = u32::try_from(data.len()).expect("a small chunk");
        [&length.to_be_bytes()[..], &body, &crc(&body).to_be_bytes()].concat()
    };
    let header = [&width.to_be_bytes()[..], &height.to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
    [
        &b"\x89PNG\r\n\x1a\n"[..],
        &chunk(b"IHDR", &header),
        &chunk(b"IDAT", &[0x78, 0x9C, 0x63, 0, 0, 0, 1, 0, 1]),
        &chunk(b"IEND", &[]),
    ]
    .concat()
}

/// Makes the synthetic HEIC claim a canvas of `width` by `height` pixels: its image size property
/// (`ispe`) and its grid both say so, while its tiles stay as small as they were.
fn claim_heic(heic: &mut [u8], width: u16, height: u16) {
    let at = |heic: &[u8], needle: &[u8]| {
        heic.windows(needle.len())
            .position(|window| window == needle)
            .expect("the fixture has the box")
    };
    let ispe = at(
        heic,
        &[b'i', b's', b'p', b'e', 0, 0, 0, 0, 0, 0, 0x0F, 0xA0, 0, 0, 0x0B, 0xB8],
    ) + 8;
    heic[ispe..ispe + 8]
        .copy_from_slice(&[&u32::from(width).to_be_bytes()[..], &u32::from(height).to_be_bytes()].concat());
    let grid = at(heic, &[0, 0, 5, 7, 0x0F, 0xA0, 0x0B, 0xB8]) + 4;
    heic[grid..grid + 4].copy_from_slice(&[width.to_be_bytes(), height.to_be_bytes()].concat());
}

// NOTE: OWASP File Upload Cheat Sheet, "File Content Validation": an image is checked against a
// size before it is decoded, so a small file cannot claim a canvas that fills the server's memory.
#[laravel::test]
async fn a_photo_too_large_to_decode_is_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    let mut heic = include_bytes!("fixtures/receipt.heic").to_vec();
    claim_heic(&mut heic, 11_000, 11_000);
    let mut wide_heic = include_bytes!("fixtures/receipt.heic").to_vec();
    claim_heic(&mut wide_heic, 13_000, 100);
    for (bytes, name) in [
        (claimed_png(20_000, 100), "bon.png"),
        (claimed_png(11_000, 11_000), "bon.png"),
        (heic, "IMG_0002.HEIC"),
        (wide_heic, "IMG_0003.HEIC"),
    ] {
        let response = app
            .post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(bytes, name))
            .await;
        response.assert_invalid_messages(&[("files", "documentPixels")]);
    }
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_pdf_locked_with_a_password_is_refused_as_locked(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(locked_pdf(), "factuur.pdf"))
        .await
        .assert_invalid_messages(&[("files", "documentLocked")]);
    assert!(stored(&disk).await?.is_empty());
    Ok(())
}

// NOTE: OWASP ASVS 5.0 15.2.2 and API Security Top 10 2023 API4 ("Execution timeouts"): drawing a
// PDF is time-consuming, so a PDF built to draw slowly is stopped at the time limit and refused.
#[laravel::test]
async fn a_pdf_that_draws_too_slowly_is_stopped_at_the_limit(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    // The test's application has decode slots of its own, so no other test delays this decode.
    let started = Instant::now();
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(slow_pdf(), "zwaar.pdf"))
        .await
        .assert_invalid_messages(&[("files", "documentSlow")]);
    let took = started.elapsed();
    assert!(
        took >= MAX_READ_TIME,
        "the PDF took {took:?}, so it does not draw slowly enough to test the limit"
    );
    assert!(
        took < MAX_READ_TIME + Duration::from_secs(3),
        "the upload took {took:?}"
    );
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_file_over_10_mb_is_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let mut large = photo();
    large.resize(10 * 1024 * 1024 + 1024, 0);

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(large, "bon.png"))
        .await
        .assert_invalid_messages(&[("files", "documentSize")]);
    assert!(stored(&disk).await?.is_empty());
    Ok(())
}

// NOTE: OWASP ASVS 5.0 5.2.3 and 15.2.2: a PDF is checked against a maximum uncompressed size of
// each stream before hayro, which sets none, reads it.
#[laravel::test]
async fn a_pdf_with_a_stream_that_unpacks_beyond_the_cap_is_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    for (bomb, name) in [
        (object_stream_pdf(64 * 1024 * 1024), "objecten.pdf"),
        (content_stream_pdf(200 * 1024 * 1024 + 1), "inhoud.pdf"),
    ] {
        assert!(
            bomb.len() < 1024 * 1024,
            "{name} is small on disk: {} bytes",
            bomb.len()
        );
        app.post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(bomb, name))
            .await
            .assert_invalid_messages(&[("files", "documentUnreadable")]);
    }
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await?;

    for (twin, name) in [
        (object_stream_pdf(0), "objecten.pdf"),
        (content_stream_pdf(1024), "inhoud.pdf"),
    ] {
        app.post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(twin, name))
            .await
            .assert_valid(&[]);
    }
    a.scope(async || {
        assert_eq!(
            Document::query().count().await?,
            2,
            "the same PDFs within the cap are kept"
        );
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_refused_file_takes_the_files_kept_before_it_out_of_the_storage(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .attach("files[]", Attachment::from_data(locked_pdf(), "slot.pdf"))
        .await
        .assert_invalid_messages(&[("files", "documentLocked")]);
    // The storage is cleared in the background once the rollback ends.
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        match disk.all_files("").try_next().await {
            Ok(None) => break,
            Ok(Some(_)) => {}
            // NOTE: laravel-rust-http 0.4.0 `storage/local.rs` lists a folder the clean-up may
            // remove before the listing reads it, which reports NotFound; the clean-up is not done.
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) => {}
            Err(error) => return Err(error),
        }
        laravel::task::sleep(Duration::from_millis(20)).await;
    }
    nothing_kept(a, &disk).await
}

#[laravel::test]
async fn the_booking_form_gets_the_typed_date_and_amount_of_its_document(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .form([("cents", "3495"), ("date", "2026-10-04")])
        .attach("files[]", Attachment::from_data(pdf(), "bon.pdf"))
        .await
        .assert_redirect();
    let document = a
        .scope(async || Ok(Document::query().first_or_fail().await?.id))
        .await?;

    app.get(format!("/boekingen/nieuw?document={document}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("document.name", "bon.pdf")
        .equals("document.date", "2026-10-04")
        .equals("document.cents", 3495);
    Ok(())
}

#[laravel::test]
async fn a_document_still_to_link_is_booked_with_the_entry_and_then_kept(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    let (document, bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<String> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id
                    .to_string())
            };
            Ok((
                Document::query().first_or_fail().await?,
                id("1100").await?,
                id("4010").await?,
            ))
        })
        .await?;
    app.get("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .component("Documenten/Index")
        .has_count("inbox", 1)
        .equals("inbox.0.name", "factuur.pdf");
    app.get(format!("/boekingen/nieuw?document={}", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("document.name", "factuur.pdf")
        .equals("document.date", Value::Null)
        .equals("document.cents", Value::Null);

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "kind": "uit", "date": "2026-10-05", "description": "Zaalhuur", "from": bank,
            "document": document.id, "lines": [{ "account": food, "cents": "60000" }],
        }))
        .await
        .assert_redirect_to("/boekingen");
    let entry = a
        .scope(async || {
            check_now().await?;
            JournalEntry::query().first_or_fail().await
        })
        .await?;
    app.get(format!("/boekingen/{}", entry.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("documents", 1)
        .equals("documents.0.name", "factuur.pdf");
    app.get("/documenten?status[]=gekoppeld&bedrag=60000")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("inbox", 0)
        .has_count("archive", 1)
        .equals("archive.0.cents", 60000)
        .equals("archive.0.entry.id", i64::from(entry.id))
        .equals("table.facets.status.counts.gekoppeld", 1)
        .equals("table.facets.status.counts.los", 0)
        .equals("table.facets.kostenplaats.counts.0", 0);
    app.get("/documenten?status[]=los")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 0);
    app.get("/documenten?bedrag=59999")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 0);
    app.get("/documenten?zoek=FACTUUR&van=2026-10-05&tot=2026-10-05")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 1)
        .equals("range.van", "2026-10-05");
    app.get("/documenten?van=2026-10-06")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("archive", 0);

    // NOTE: BW 2:10 lid 3 and AWR art. 52 lid 4: no user path removes a document of a posted entry.
    app.delete(format!("/documenten/{}", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_not_found();
    let id = i64::from(document.id);
    let deleted = a
        .scope(async || Document::query().filter(Document::id.eq(document.id)).delete().await)
        .await;
    assert!(deleted.is_err(), "the database keeps a linked document");
    let unlinked = a
        .scope(async || {
            db::query!("UPDATE documents SET journal_entry_id = NULL WHERE id = {id}")
                .update()
                .await
        })
        .await;
    assert!(unlinked.is_err(), "the database keeps the link");
    a.scope(async || {
        let actions: Vec<AuditAction> = AuditRecord::query()
            .filter(AuditRecord::subject_id.eq(id))
            .filter(AuditRecord::action.is_in([AuditAction::DocumentUploaded, AuditAction::DocumentLinked]))
            .order_by(AuditRecord::id)
            .get()
            .await?
            .into_iter()
            .map(|record| record.action)
            .collect();
        assert_eq!(actions, [AuditAction::DocumentUploaded, AuditAction::DocumentLinked]);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_receipt_is_added_to_a_posted_entry_once(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let entry = expense(a, &pen).await?;
    let path = format!("/boekingen/{}/documenten", entry.id);

    app.post(&path)
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.journal_entry_id, Some(entry.id));

    let other = expense(a, &pen).await?;
    app.post(format!("/boekingen/{}/documenten", other.id))
        .acting_as(&pen)
        .with_session(session(a))
        .from(format!("/boekingen/{}", other.id).as_str())
        .form([("document", document.id.to_string())])
        .await
        .assert_invalid_messages(&[("document", "documentLinked")]);
    a.scope(async || {
        let kept = Document::query().first_or_fail().await?;
        assert_eq!(
            kept.journal_entry_id,
            Some(entry.id),
            "a linked document stays with its entry"
        );
        Ok(())
    })
    .await
}

// NOTE: docs/ARCHITECTURE.md 4.5: every role reads the books; only who may book adds a document.
#[laravel::test]
async fn read_roles_see_documents_and_only_bookers_add_them(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let entry = expense(a, &pen).await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    let (document, readers, outsider) = a
        .scope(async || {
            let readers = vec![
                with_role(&pen, "bestuurslid", Grant::Bestuur).await?,
                with_role(
                    &pen,
                    "kas",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                )
                .await?,
                with_role(&pen, "aspirant", Grant::AspirantPenningmeester).await?,
            ];
            Ok((Document::query().first_or_fail().await?, readers, member("lid").await?))
        })
        .await?;

    for reader in &readers {
        app.get("/documenten")
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_ok();
        app.get(format!("/documenten/{}/pagina/1", document.id))
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_ok();
        app.post("/documenten")
            .acting_as(reader)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(pdf(), "ander.pdf"))
            .await
            .assert_forbidden();
        app.post(format!("/boekingen/{}/documenten", entry.id))
            .acting_as(reader)
            .with_session(session(a))
            .form([("document", document.id.to_string())])
            .await
            .assert_forbidden();
    }
    for path in [
        "/documenten".to_owned(),
        format!("/documenten/{}/pagina/1", document.id),
        format!("/documenten/{}/bestand", document.id),
    ] {
        app.get(&path)
            .acting_as(&outsider)
            .with_session(session(a))
            .await
            .assert_forbidden();
    }
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 1);
        assert_eq!(Document::query().first_or_fail().await?.journal_entry_id, None);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn another_vereniging_reaches_no_document(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let entry_b = expense(b, &pen_b).await?;
    app.post("/documenten")
        .acting_as(&pen_a)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;

    for path in [
        format!("/documenten/{}/pagina/1", document.id),
        format!("/documenten/{}/bestand", document.id),
        format!("/boekingen/nieuw?document={}", document.id),
    ] {
        app.get(&path)
            .acting_as(&pen_b)
            .with_session(session(b))
            .await
            .assert_not_found();
    }
    app.get("/documenten")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("inbox", 0)
        .has_count("archive", 0);
    app.post(format!("/boekingen/{}/documenten", entry_b.id))
        .acting_as(&pen_b)
        .with_session(session(b))
        .form([("document", document.id.to_string())])
        .await
        .assert_not_found();
    a.scope(async || {
        assert_eq!(Document::query().first_or_fail().await?.journal_entry_id, None);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_receipt_uploaded_with_the_booking_form_goes_with_the_entry(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<String> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id
                    .to_string())
            };
            Ok((id("1100").await?, id("4010").await?))
        })
        .await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .form([
            ("kind", "uit"),
            ("date", "2026-10-05"),
            ("description", "Taart"),
            ("from", bank.as_str()),
            ("lines[0][account]", food.as_str()),
            ("lines[0][cents]", "3495"),
        ])
        .attach("files", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect_to("/boekingen");
    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        let document = Document::query().first_or_fail().await?;
        assert_eq!(document.journal_entry_id, Some(entry.id));
        assert_eq!(document.decrypt_name().await?, "bon.png");
        Ok(())
    })
    .await
}

/// Says that `a` holds no entry, no document, no audit record of either and no stored file.
async fn nothing_kept(a: VerenigingId, disk: &FakeDisk) -> laravel::Result<()> {
    assert!(stored(disk).await?.is_empty(), "no file stays in the storage");
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0, "no entry is posted");
        assert_eq!(Document::query().count().await?, 0, "no document is kept");
        let audited = AuditRecord::query()
            .filter(AuditRecord::action.is_in([
                AuditAction::JournalEntryPosted,
                AuditAction::DocumentUploaded,
                AuditAction::DocumentLinked,
            ]))
            .count()
            .await?;
        assert_eq!(audited, 0, "nothing is audited");
        Ok(())
    })
    .await
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1 ask for the source document of every entry, and a
// posted entry never changes, so a receipt the form cannot keep posts nothing at all.
#[laravel::test]
async fn a_refused_receipt_on_the_booking_form_posts_nothing(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<String> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id
                    .to_string())
            };
            Ok((id("1100").await?, id("4010").await?))
        })
        .await?;
    let mut large = photo();
    large.resize(10 * 1024 * 1024 + 1024, 0);

    for (bytes, name, message) in [
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            "bon.png",
            "documentKind",
        ),
        (large, "bon.png", "documentSize"),
        (b"\x89PNG\r\n\x1a\nbroken".to_vec(), "kapot.png", "documentUnreadable"),
        (claimed_png(20_000, 100), "bon.png", "documentPixels"),
        (locked_pdf(), "factuur.pdf", "documentLocked"),
        (slow_pdf(), "zwaar.pdf", "documentSlow"),
    ] {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/boekingen/nieuw")
            .form([
                ("kind", "uit"),
                ("date", "2026-10-05"),
                ("description", "Taart"),
                ("from", bank.as_str()),
                ("lines[0][account]", food.as_str()),
                ("lines[0][cents]", "3495"),
            ])
            .attach("files", Attachment::from_data(bytes, name))
            .await
            .assert_redirect_to("/boekingen/nieuw")
            .assert_invalid_messages(&[("files", message)])
            .assert_session_has_input("description", "Taart")
            .assert_session_has_input("lines.0.cents", "3495");
        nothing_kept(a, &disk).await?;
    }
    Ok(())
}

// NOTE: PostgreSQL 18 documentation, 13.3.2 "Row-Level Locks": a posted entry locks its boekjaar
// until the request commits, so the receipts are read before the request takes its connection; on
// a pool of one, the other booking then waits on neither a lock nor the connection.
#[laravel::test]
async fn a_slow_receipt_holds_no_lock_another_booking_waits_on(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_slow_receipt_holds_no_lock", 1, &[], async |own| {
        storage::fake("local")?;
        // One decode slot the test holds, and a wait no run outlasts, so the upload waits for the
        // slot until the test lets it go.
        let decoding = own.swap(Decoding::new(1, Duration::from_secs(3600)));
        let (a, pen) = vereniging(own, "C").await?;
        let (bank, food) = a
            .scope(async || {
                let id = async |number: &str| -> laravel::Result<String> {
                    Ok(Account::query()
                        .filter(Account::number.eq(number))
                        .first_or_fail()
                        .await?
                        .id
                        .to_string())
                };
                Ok((id("1100").await?, id("4010").await?))
            })
            .await?;
        let upload = own
            .post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(photo(), "bon.png"))
            .attach("files[]", Attachment::from_data(slow_pdf(), "zwaar.pdf"));
        let gate = async {
            let mut held = decoding.slot().await?;
            // A waiter the test queues behind the upload gets the slot only once the upload has
            // read its first receipt, so the upload is then in its reads, waiting for the second.
            let mut behind = loop {
                let mut probe = Box::pin(decoding.slot());
                let queued = poll_once(&mut probe).await;
                assert!(queued.is_pending(), "the test holds the only slot");
                drop(held);
                match poll_once(&mut probe).await {
                    Poll::Ready(slot) => {
                        held = slot?;
                        laravel::task::sleep(Duration::from_millis(1)).await;
                    }
                    Poll::Pending => break probe,
                }
            };
            let held = (&mut behind).await?;
            let quick = own
                .post("/boekingen")
                .acting_as(&pen)
                .with_session(session(a))
                .from("/boekingen/nieuw")
                .form([
                    ("kind", "uit"),
                    ("date", "2026-10-05"),
                    ("description", "Koffie"),
                    ("from", bank.as_str()),
                    ("lines[0][account]", food.as_str()),
                    ("lines[0][cents]", "3495"),
                ])
                .await;
            drop(held);
            Ok::<_, laravel::Error>(quick)
        };
        let (upload, quick) = laravel::task::join!(upload, gate);
        quick?.assert_redirect_to("/boekingen");
        upload.assert_invalid_messages(&[("files", "documentSlow")]);
        a.scope(async || {
            assert_eq!(JournalEntry::query().count().await?, 1, "only the booking is posted");
            assert_eq!(Document::query().count().await?, 0, "the refused upload keeps nothing");
            Ok(())
        })
        .await
    })
    .await
}

/// Polls `future` once and gives what it answered.
async fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    std::future::poll_fn(|context| Poll::Ready(Pin::new(&mut *future).poll(context))).await
}

// NOTE: OWASP ASVS 5.0 15.2.2: the wait for a decode slot is bounded on its own, and a form refused
// for it keeps its input and says when to try again.
#[laravel::test]
async fn an_upload_that_finds_no_decode_slot_is_refused_as_busy(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<String> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id
                    .to_string())
            };
            Ok((id("1100").await?, id("4010").await?))
        })
        .await?;
    let decoding = app.scope(async || laravel::resolve::<Decoding>().await).await?;
    let taken = (decoding.slot().await?, decoding.slot().await?);
    let book = || {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/boekingen/nieuw")
            .form([
                ("kind", "uit"),
                ("date", "2026-10-05"),
                ("description", "Taart"),
                ("from", bank.as_str()),
                ("lines[0][account]", food.as_str()),
                ("lines[0][cents]", "3495"),
            ])
            .attach("files", Attachment::from_data(pdf(), "bon.pdf"))
    };

    let started = Instant::now();
    book()
        .await
        .assert_invalid_messages(&[("files", "documentBusy")])
        .assert_session_has_input("description", "Taart")
        .assert_header("retry-after", "10");
    assert!(
        started.elapsed() >= MAX_SLOT_WAIT,
        "the form waited {:?}",
        started.elapsed()
    );
    book()
        .header("accept", "application/json")
        .await
        .assert_status(503)
        .assert_header("retry-after", "10");
    drop(taken);
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1: every entry may carry its source document, so an
// overboeking and a memoriaal take a receipt on the form as Geld uit and Geld in do.
#[laravel::test]
async fn an_overboeking_and_a_memoriaal_keep_their_receipt(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let [bank, savings, prepaid, drukwerk] = a
        .scope(async || {
            let mut ids = Vec::new();
            for number in ["1100", "1110", "1240", "4300"] {
                ids.push(
                    Account::query()
                        .filter(Account::number.eq(number))
                        .first_or_fail()
                        .await?
                        .id
                        .to_string(),
                );
            }
            Ok(ids.try_into().expect("four accounts"))
        })
        .await?;
    let forms = [
        vec![
            ("kind", "overboeking"),
            ("from", &bank),
            ("to", &savings),
            ("cents", "10000"),
        ],
        vec![
            ("kind", "memoriaal"),
            ("lines[0][account]", &prepaid),
            ("lines[0][debit]", "60000"),
            ("lines[1][account]", &drukwerk),
            ("lines[1][credit]", "60000"),
        ],
    ];
    for mut form in forms {
        form.extend([("date", "2026-10-05"), ("description", "Spaarrekening")]);
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/boekingen/nieuw")
            .form(form)
            .attach("files", Attachment::from_data(pdf(), "bon.pdf"))
            .await
            .assert_redirect_to("/boekingen");
    }

    a.scope(async || {
        let entries = JournalEntry::query().order_by(JournalEntry::number).get().await?;
        assert_eq!(entries.len(), 2);
        for entry in entries {
            let documents = Document::of_entry(&entry).await?;
            assert_eq!(documents.len(), 1, "entry {} keeps its receipt", entry.number);
        }
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_document_linked_meanwhile_posts_no_second_entry(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_redirect();
    let (document, bank, food) = a
        .scope(async || {
            let id = async |number: &str| -> laravel::Result<String> {
                Ok(Account::query()
                    .filter(Account::number.eq(number))
                    .first_or_fail()
                    .await?
                    .id
                    .to_string())
            };
            Ok((
                Document::query().first_or_fail().await?.id.to_string(),
                id("1100").await?,
                id("4010").await?,
            ))
        })
        .await?;
    let book = async || {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .from(format!("/boekingen/nieuw?document={document}").as_str())
            .form([
                ("kind", "uit"),
                ("date", "2026-10-05"),
                ("description", "Zaalhuur"),
                ("from", bank.as_str()),
                ("document", document.as_str()),
                ("lines[0][account]", food.as_str()),
                ("lines[0][cents]", "60000"),
            ])
            .await
    };

    book().await.assert_redirect_to("/boekingen");
    book()
        .await
        .assert_invalid_messages(&[("document", "documentLinked")])
        .assert_session_has_input("description", "Zaalhuur");
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1, "the second form posts nothing");
        Ok(())
    })
    .await
}
