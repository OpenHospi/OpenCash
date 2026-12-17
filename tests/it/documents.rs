// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::Cursor;

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, Document, Grant, JournalEntry, NewEntry, NewLine, User, VerenigingId,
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

use super::database::check_now;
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
    let stream = b"BT /F1 24 Tf 40 100 Td (Bon synthetisch 12,34) Tj ET";
    let objects: [Vec<u8>; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        [format!("<< /Length {} >>\nstream\n", stream.len()).as_bytes(), stream, b"\nendstream"].concat(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    out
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

async fn expense(a: VerenigingId, pen: &User) -> laravel::Result<JournalEntry> {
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
            },
            NewLine {
                account: bank,
                booking: Signed::new(Side::Credit, Amount::new(3495).expect("positive")),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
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

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: a PDF is kept byte for byte; only its preview is drawn.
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
    let page = app
        .get(format!("/documenten/{}/pagina/1", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    page.assert_ok().assert_header("content-type", "image/jpeg");
    image::load_from_memory_with_format(page.bytes(), ImageFormat::Jpeg).expect("the page is a JPEG");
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

// NOTE: OWASP File Upload Cheat Sheet, "File Content Validation": the type comes from the contents.
#[laravel::test]
async fn a_file_that_is_no_pdf_or_photo_is_refused_whatever_its_name(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    for (bytes, name) in [
        (b"<html><script>alert(1)</script></html>".to_vec(), "bon.pdf"),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>".to_vec(),
            "bon.png",
        ),
        (b"%PDF-1.4\nthis is no pdf at all".to_vec(), "kapot.pdf"),
        (b"\x89PNG\r\n\x1a\nbroken".to_vec(), "kapot.png"),
    ] {
        app.post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(bytes, name))
            .await
            .assert_invalid(&["files"]);
    }
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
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
        .equals("document.name", "factuur.pdf");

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
    app.get("/documenten?status=gekoppeld&bedrag=60000")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("inbox", 0)
        .has_count("archive", 1)
        .equals("archive.0.cents", 60000)
        .equals("archive.0.entry.id", i64::from(entry.id));
    app.get("/documenten?status=los")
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
        .form([("document", document.id.to_string())])
        .await
        .assert_unprocessable();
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
