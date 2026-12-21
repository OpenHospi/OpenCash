// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Measures what one busy vereniging-year takes in the database, in its `pg_dump` and on the file
//! storage, for the disk sizing in deploy/hetzner/README.md (#1060).

use std::collections::BTreeMap;
use std::io::Cursor;
use std::process::Command;

use app::models::{
    Account, AccountId, Declaratie, Document, FileKind, JournalEntry, Kostenplaats, KostenplaatsId, NewEntry, NewLine,
    Relatie, RelatieForm, RelatieKind, User, VerenigingId, typed_iban,
};
use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};
use laravel::config::database::Source;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::{Amount, Side, Signed};
use serde_json::json;

use super::bank_import::{Line, by_iban, camt, iban, register, upload};
use super::database::with_own_database;
use super::declaraties::{DECLARATIES, last, post};
use super::documents::{assemble, session, stream};
use super::verenigingen::{accepted, member};

/// Journal entries posted by hand; with three lines on average and two per declaratie they make
/// about 15,000 journal lines.
const ENTRIES: usize = 4_800;
/// Weekly bank statements of [`LINES_PER_WEEK`] lines: 3,000 bank lines.
const WEEKS: usize = 50;
const LINES_PER_WEEK: usize = 60;
const DECLARATIES_COUNT: usize = 300;
/// Members who hand in the declaraties, five each.
const MEMBERS: usize = 60;
const RELATIES: usize = 500;
/// Documents uploaded besides the declaratie receipts: with these 300 receipts, 1,000 documents.
const PHOTOS: usize = 300;
const PDFS: usize = 400;
/// Distinct synthetic phone photos, uploaded in turn.
const PHOTO_VARIANTS: u32 = 24;
const FIRST_DAY: Date = date(2025, 9, 1);
const BANK_ACCOUNT: u64 = 900;
const FIRST_RELATIE_IBAN: u64 = 1_000;
const FIRST_MEMBER_IBAN: u64 = 5_000;

/// A deterministic hash of a pixel or an index, for synthetic noise and choices.
fn hash(a: u32, b: u32, seed: u32) -> u32 {
    let mut h = a
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(b.wrapping_mul(0x85EB_CA77))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

/// A synthetic 12-megapixel phone photo of a receipt on a table, as a JPEG: a shaded paper strip
/// with rows of dark glyphs, a textured table around it and sensor noise everywhere.
fn phone_photo(seed: u32) -> Vec<u8> {
    let (width, height) = if seed.is_multiple_of(3) {
        (4032, 3024)
    } else {
        (3024, 4032)
    };
    let image = RgbImage::from_fn(width, height, |x, y| {
        let noise = (hash(x, y, seed) % 13) as i32 - 6;
        let (left, right, top, bottom) = (width / 4, 3 * width / 4, height / 12, 11 * height / 12);
        let level = if (left..right).contains(&x) && (top..bottom).contains(&y) {
            let (column, row) = (x - left, y - top);
            let in_text = column > 80 && column < right - left - 80 && row % 64 < 36;
            let glyph = in_text && column % 22 < 16 && !hash(column / 22, row / 64, seed).is_multiple_of(5);
            if glyph {
                45
            } else {
                238 - (row * 30 / (bottom - top)) as i32
            }
        } else {
            110 + ((x / 37 + y / 53) % 9) as i32 * 4
        };
        let level = (level + noise).clamp(0, 255) as u8;
        Rgb([level, level, level.saturating_sub(6)])
    });
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut Cursor::new(&mut jpeg), 90)
        .encode_image(&image)
        .expect("a JPEG encodes");
    jpeg
}

/// A synthetic invoice PDF of one or two A4 pages, each with a header and 30 invoice lines.
fn invoice_pdf(number: usize) -> Vec<u8> {
    let pages = 1 + number % 2;
    let kids: Vec<String> = (0..pages).map(|page| format!("{} 0 R", 4 + 2 * page)).collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    for page in 0..pages {
        let contents = 5 + 2 * page;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {contents} 0 R /Resources << /Font << /F1 3 0 R >> >> >>"
            )
            .into_bytes(),
        );
        let mut text = format!(
            "BT /F1 18 Tf 50 790 Td (Synthetische Leverancier B.V. factuur 2026-{number:04}) Tj ET\n\
             BT /F1 10 Tf 50 770 Td (Voorbeeldstraat 1, 9999 ZZ Nergenshuizen, pagina {}) Tj ET\n",
            page + 1
        );
        for row in 0..30 {
            let cents = 100 + hash(number as u32, row, 7) % 20_000;
            text.push_str(&format!(
                "BT /F1 10 Tf 50 {} Td (Regel {row:02} synthetisch artikel {} stuks) Tj ET\n\
                 BT /F1 10 Tf 450 {} Td ({},{:02}) Tj ET\n",
                730 - row * 20,
                1 + row % 7,
                730 - row * 20,
                cents / 100,
                cents % 100
            ));
        }
        objects.push(stream("", text.as_bytes()));
    }
    assemble(&objects, "")
}

/// The size of every table of the public schema, its indexes and TOAST included.
async fn table_sizes() -> laravel::Result<BTreeMap<String, i64>> {
    let rows = db::query!(
        "SELECT c.relname::text, pg_total_relation_size(c.oid)
         FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p')"
    )
    .select_as::<(String, i64)>()
    .await?;
    Ok(rows.into_iter().collect())
}

/// The bytes of a `pg_dump --format=custom` of the database, as `opencash-backup` takes it.
fn dump_size(url: &str) -> u64 {
    let output = Command::new("pg_dump")
        .args(["--format=custom", "--dbname", url])
        .output()
        .expect("pg_dump runs; add PostgreSQL 18's bin to PATH");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output.stdout.len() as u64
}

/// The files and bytes on the disk per kind.
async fn stored_bytes(disk: &FakeDisk) -> laravel::Result<BTreeMap<String, (u64, u64)>> {
    let paths: Vec<String> = disk.all_files("").try_collect().await?;
    let mut folders = BTreeMap::new();
    for path in paths {
        let size = disk.size(&path).await?;
        let folder = path.split('/').next().unwrap_or_default().to_owned();
        let (files, bytes) = folders.entry(folder).or_insert((0, 0));
        *files += 1;
        *bytes += size;
    }
    Ok(folders)
}

fn mb(bytes: i64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

fn day(index: usize) -> Date {
    FIRST_DAY
        .checked_add(i64::try_from(index % 365).expect("small").days())
        .expect("a date in the boekjaar")
}

fn line(account: AccountId, side: Side, cents: i64, kostenplaats: Option<KostenplaatsId>) -> NewLine {
    NewLine {
        account,
        booking: Signed::new(side, Amount::new(cents).expect("positive")),
        kostenplaats,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    }
}

async fn id_of(number: &str) -> laravel::Result<AccountId> {
    Ok(Account::query()
        .filter(Account::number.eq(number))
        .first_or_fail()
        .await?
        .id)
}

/// Posts the hand-made entries: a bank line against one to four result lines on the commissies'
/// kostenplaatsen.
async fn post_entries(pen: &User, kostenplaatsen: &[KostenplaatsId]) -> laravel::Result<()> {
    let bank = id_of("1100").await?;
    let mut costs = Vec::new();
    for number in [
        "4000", "4010", "4020", "4030", "4040", "4090", "4300", "4320", "4400", "4600",
    ] {
        costs.push(id_of(number).await?);
    }
    let mut revenues = Vec::new();
    for number in ["8000", "8020", "8100", "8200"] {
        revenues.push(id_of(number).await?);
    }
    for index in 0..ENTRIES {
        let seed = u32::try_from(index).expect("small");
        // One, two or three result lines, two on average: three journal lines per entry.
        let parts = 1 + (hash(seed, 1, 3) % 3) as usize;
        let income = hash(seed, 2, 3).is_multiple_of(3);
        let mut lines = Vec::with_capacity(parts + 1);
        let mut total = 0;
        for part in 0..parts {
            let pick = hash(seed, 10 + part as u32, 3);
            let cents = 250 + i64::from(pick % 40_000);
            let kostenplaats = Some(kostenplaatsen[pick as usize % kostenplaatsen.len()]);
            let (account, side) = if income {
                (revenues[pick as usize % revenues.len()], Side::Credit)
            } else {
                (costs[pick as usize % costs.len()], Side::Debit)
            };
            lines.push(line(account, side, cents, kostenplaats));
            total += cents;
        }
        let side = if income { Side::Debit } else { Side::Credit };
        lines.push(line(bank, side, total, None));
        let description = format!("Synthetische boeking {index} van de activiteit");
        JournalEntry::post(pen, "sizing", NewEntry::new(day(index), description, lines)?).await?;
    }
    Ok(())
}

async fn add_relaties(pen: &User) -> laravel::Result<()> {
    for index in 0..RELATIES {
        let number = FIRST_RELATIE_IBAN + index as u64;
        let typed = typed_iban(&iban(number)).expect("a synthetic IBAN with a valid check");
        let name = format!("Synthetische Relatie {index}");
        let kind = [RelatieKind::Leverancier, RelatieKind::Sponsor, RelatieKind::Overig][index % 3];
        Relatie::add(
            pen,
            RelatieForm {
                name: &name,
                kind,
                iban: Some(&typed),
            },
        )
        .await?;
    }
    Ok(())
}

/// Imports a weekly camt.053 statement of [`LINES_PER_WEEK`] lines from the relaties' IBANs.
async fn import_statements(app: &Application, a: VerenigingId, pen: &User) {
    register(app, a, pen, BANK_ACCOUNT).await.assert_redirect();
    let account = by_iban(&iban(BANK_ACCOUNT));
    let mut balance = 2_500_000;
    for week in 0..WEEKS {
        let opened = FIRST_DAY.checked_add((7 * week as i64).days()).expect("a date");
        let closed = opened.checked_add(7.days()).expect("a date");
        let owned: Vec<(i64, String, String, u64, String)> = (0..LINES_PER_WEEK)
            .map(|index| {
                let seed = u32::try_from(week * LINES_PER_WEEK + index).expect("small");
                let relatie = u64::from(hash(seed, 1, 5)) % RELATIES as u64;
                let cents = 100 + i64::from(hash(seed, 2, 5) % 50_000);
                let cents = if hash(seed, 3, 5).is_multiple_of(2) {
                    cents
                } else {
                    -cents
                };
                (
                    cents,
                    format!("REF-{week:02}-{index:03}"),
                    format!("Synthetische Relatie {relatie}"),
                    FIRST_RELATIE_IBAN + relatie,
                    format!("Synthetische omschrijving {seed} factuur 2026-{relatie:04}"),
                )
            })
            .collect();
        let lines: Vec<Line<'_>> = owned
            .iter()
            .map(|(cents, reference, name, number, text)| Line(*cents, reference, name, *number, text))
            .collect();
        let file = camt(
            &account,
            balance,
            &opened.to_string(),
            &closed.to_string(),
            &lines,
            "EUR",
        );
        balance += lines.iter().map(|line| line.0).sum::<i64>();
        upload(app, a, pen, file).await.assert_redirect();
    }
}

/// Members hand in declaraties with a phone photo of the receipt, and the penningmeester approves
/// each.
async fn declaraties(app: &Application, a: VerenigingId, pen: &User, photos: &[Vec<u8>]) -> laravel::Result<()> {
    let members = a
        .scope(async || {
            let mut members = Vec::with_capacity(MEMBERS);
            for index in 0..MEMBERS {
                members.push(member(&format!("lid{index}")).await?);
            }
            Ok::<_, laravel::Error>(members)
        })
        .await?;
    let cost = a.scope(async || id_of("4010").await).await?;
    for index in 0..DECLARATIES_COUNT {
        let lid = &members[index % MEMBERS];
        let seed = u32::try_from(index).expect("small");
        let cents = (500 + hash(seed, 1, 9) % 15_000).to_string();
        let spent = day(index * 7 / 6).to_string();
        let iban = iban(FIRST_MEMBER_IBAN + (index % MEMBERS) as u64);
        let holder = format!("Synthetisch Lid {}", index % MEMBERS);
        app.post(DECLARATIES)
            .acting_as(lid)
            .with_session(session(a))
            .form([
                ("date", spent.as_str()),
                ("cents", cents.as_str()),
                ("description", "Boodschappen voor de borrel van de commissie"),
                ("iban", iban.as_str()),
                ("holder", holder.as_str()),
                ("late_reason", "Bon pas later ingeleverd"),
            ])
            .attach(
                "receipt",
                Attachment::from_data(photos[index % photos.len()].clone(), "IMG_0001.jpg"),
            )
            .await
            .assert_redirect();
        let declaratie: Declaratie = last(a).await?;
        post(
            app,
            a,
            pen,
            &format!("{DECLARATIES}/{}/goedkeuring", declaratie.id),
            json!({ "account": cost, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(a).await? }),
        )
        .await
        .assert_redirect();
    }
    Ok(())
}

async fn upload_documents(app: &Application, a: VerenigingId, pen: &User, photos: &[Vec<u8>]) {
    for index in 0..PHOTOS + PDFS {
        // Three photos in every seven uploads: 300 photos and 400 PDFs.
        let (bytes, name) = if index % 7 < 3 {
            (photos[index % photos.len()].clone(), "IMG_0002.jpg")
        } else {
            (invoice_pdf(index), "factuur.pdf")
        };
        app.post("/documenten")
            .acting_as(pen)
            .with_session(session(a))
            .attach("files[]", Attachment::from_data(bytes, name))
            .await
            .assert_redirect();
    }
}

/// Seeds one synthetic vereniging with a busy boekjaar through the models and the HTTP routes, so
/// the encryption, the blind indexes and the audit chain are the real ones, and prints what it
/// takes. Opt-in: `scripts/dev/with-scratch-services.sh <scratch> -- cargo test
/// one_busy_vereniging_year -- --ignored --nocapture`.
#[laravel::test]
#[ignore = "measurement for deploy/hetzner/README.md (#1060); run on demand, it takes minutes"]
async fn one_busy_vereniging_year(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "one_busy_vereniging_year", 4, &[], async |own| {
        let disk = storage::fake("local")?;
        let _mail = mail::fake();
        let Source::Url(url) = &own.config().database.connections["postgres"].source else {
            panic!("DATABASE_URL is a URL");
        };
        // pg_dump turns row security off, which only a role that bypasses it may do, as the
        // backup's `postgres` does.
        let (_, server) = url.split_once('@').expect("a URL names its user");
        let superuser = format!("postgres://postgres@{server}");
        let tables_before = table_sizes().await?;
        let dump_before = dump_size(&superuser);

        own.command_args(["vereniging:create", "Sizing", "Pen", "pen@example.test", "2025-09-01"])
            .await
            .assert_successful();
        let a = db::query!("SELECT last_value FROM verenigingen_id_seq")
            .scalar::<VerenigingId>()
            .await?
            .expect("a sequence has a value");
        let pen = a
            .scope(async || {
                let pen = User::query().first_or_fail().await?;
                accepted(pen.id).await?;
                Ok::<_, laravel::Error>(pen)
            })
            .await?;

        let photos: Vec<Vec<u8>> = (0..PHOTO_VARIANTS).map(phone_photo).collect();
        let photo_bytes: usize = photos.iter().map(Vec::len).sum();
        println!(
            "synthetic phone photos: {PHOTO_VARIANTS}, {} on average",
            mb((photo_bytes / photos.len()) as i64)
        );

        a.scope(async || {
            let mut kostenplaatsen = Vec::new();
            for number in 210..225 {
                kostenplaatsen.push(Kostenplaats::seed(a, number, &format!("Commissie {number}")).await?.id);
            }
            add_relaties(&pen).await?;
            post_entries(&pen, &kostenplaatsen).await
        })
        .await?;
        import_statements(own, a, &pen).await;
        declaraties(own, a, &pen, &photos).await?;
        upload_documents(own, a, &pen, &photos).await;

        let counts = a
            .scope(async || {
                let mut counts = Vec::new();
                for table in [
                    "journal_entries",
                    "journal_lines",
                    "bank_lines",
                    "declaraties",
                    "relaties",
                    "documents",
                    "audit_records",
                    "users",
                ] {
                    counts.push((table, db::table(table).count().await?));
                }
                Ok::<_, laravel::Error>(counts)
            })
            .await?;
        let tables_after = table_sizes().await?;
        let dump_after = dump_size(&superuser);
        let stored = stored_bytes(&disk).await?;

        println!("\nrows of the vereniging:");
        for (table, count) in counts {
            println!("  {table:<24} {count:>8}");
        }
        let mut grown: Vec<(String, i64)> = tables_after
            .iter()
            .map(|(table, after)| (table.clone(), after - tables_before.get(table).copied().unwrap_or(0)))
            .filter(|(_, grown)| *grown > 0)
            .collect();
        grown.sort_by_key(|(_, grown)| -grown);
        println!("\npg_total_relation_size, growth per table:");
        for (table, grown) in &grown {
            println!("  {table:<32} {:>12} bytes  {:>9}", grown, mb(*grown));
        }
        let database: i64 = grown.iter().map(|(_, grown)| grown).sum();
        println!("  {:<32} {database:>12} bytes  {:>9}", "total", mb(database));
        let dump = i64::try_from(dump_after - dump_before).expect("fits");
        println!(
            "\npg_dump --format=custom: {} before, {} after, {} for the vereniging",
            mb(i64::try_from(dump_before).expect("fits")),
            mb(i64::try_from(dump_after).expect("fits")),
            mb(dump)
        );
        println!("\nfile storage:");
        let mut total = 0;
        for (folder, (files, bytes)) in &stored {
            println!(
                "  {folder:<16} {files:>6} files {:>9}",
                mb(i64::try_from(*bytes).expect("fits"))
            );
            total += bytes;
        }
        println!("  {:<26} {:>19}", "total", mb(i64::try_from(total).expect("fits")));

        // A page of a PDF is drawn when it is viewed (#1210): the time of one view, for each PDF.
        let documents = a.scope(async || Document::query().get().await).await?;
        let mut views = Vec::new();
        for document in &documents {
            if a.scope(async || document.original().await).await?.1 != FileKind::Pdf {
                continue;
            }
            let started = std::time::Instant::now();
            own.get(format!("/documenten/{}/pagina/1", document.id))
                .acting_as(&pen)
                .with_session(session(a))
                .await
                .assert_ok();
            views.push(started.elapsed());
        }
        views.sort();
        if let (Some(median), Some(slowest)) = (views.get(views.len() / 2), views.last()) {
            println!("\npage views: {}, median {median:?}, slowest {slowest:?}", views.len());
        }

        assert!(database > 0 && dump > 0 && total > 0);
        Ok(())
    })
    .await
}
