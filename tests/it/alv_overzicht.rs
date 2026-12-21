// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The ALV-overzicht as one download: the voorblad, the balans, the staat van baten en lasten, the
//! begroting against the realisatie per kostenplaats, the toelichting and the page to sign.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use app::http::middleware::SignedIn;
use app::models::{
    Account, AuditAction, AuditRecord, Begroting, Boekjaar, BoekjaarId, Grant, JournalEntry, Kostenplaats, Length,
    NewEntry, NewLine, Relatie, RelatieForm, RelatieKind, User, VerenigingId, VerenigingLogo,
};
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};
use zip::ZipArchive;

use super::verenigingen::{give_role, member, vereniging};

/// OpenCash's sentence on the grondslagen, in Dutch.
const DEFAULT: &str = "Activa en passiva zijn gewaardeerd tegen de verkrijgingsprijs, de vaste activa onder aftrek \
                       van de afschrijvingen. Vorderingen en schulden zijn gewaardeerd tegen de nominale waarde.";

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn get(app: &Application, vereniging: VerenigingId, user: &User, query: &str) -> TestResponse {
    app.get(format!("/rapporten/alv-overzicht?{query}"))
        .acting_as(user)
        .with_session(session(vereniging))
        .await
}

async fn line(number: &str, side: Side, cents: i64) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: Account::query()
            .filter(Account::number.eq(number))
            .first_or_fail()
            .await?
            .id,
        booking: Signed::new(side, Amount::new(cents).expect("a positive amount")),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie: None,
    })
}

/// Books 1 000,00 into the bestemmingsreserve lustrum, 500,00 contributie and 150,00 costs in the
/// boekjaar 2026-2027, so the result is 350,00.
async fn books(pen: &User, vereniging: VerenigingId) -> laravel::Result<BoekjaarId> {
    vereniging
        .scope(async || {
            let (d, c) = (Side::Debit, Side::Credit);
            for (description, lines) in [
                ("Reservering lustrum", [("1100", d, 100_000), ("0510", c, 100_000)]),
                ("Contributie", [("1100", d, 50_000), ("8000", c, 50_000)]),
                ("Borrel", [("4010", d, 15_000), ("1100", c, 15_000)]),
            ] {
                let mut posted = Vec::new();
                for (number, side, cents) in lines {
                    posted.push(line(number, side, cents).await?);
                }
                let entry = NewEntry::new(date(2026, 10, 1), description.to_owned(), posted)?;
                JournalEntry::post(pen, "alv-test", entry).await?;
            }

            Ok(Boekjaar::query().first_or_fail().await?.id)
        })
        .await
}

/// Reads every file of the ZIP in the response, by name.
fn unzipped(response: &TestResponse) -> Vec<(String, String)> {
    let mut zip = ZipArchive::new(Cursor::new(response.bytes().to_vec())).expect("the download is a ZIP");
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).expect("a file of the ZIP");
            let mut text = String::new();
            file.read_to_string(&mut text).expect("a CSV is text");
            (file.name().expect("a file name").into_owned(), text)
        })
        .collect()
}

/// Reads the file of the ZIP whose name starts with `name`.
fn file(files: &[(String, String)], name: &str) -> String {
    files
        .iter()
        .find(|(file, _)| file.starts_with(name))
        .map(|(_, text)| text.clone())
        .unwrap_or_else(|| panic!("no {name} in {:?}", files.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

// NOTE: BW 2:48 lid 1 and 2:378 lid 1: the balans and the staat with the movement of each post
// of the eigen vermogen; RFC 4180 keeps one table per CSV file.
#[laravel::test]
async fn the_alv_overzicht_holds_every_part_in_order(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;

    let csv = get(&app, a, &pen, &format!("boekjaar={year}&formaat=csv")).await;
    csv.assert_ok().assert_download("ALV-overzicht 2026-2027.zip");
    let files = unzipped(&csv);
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    // Without vaste activa, open posten or a next begroting those parts stay out.
    assert_eq!(
        names,
        [
            "ALV-overzicht 2026-2027.txt",
            "Balans 2026-2027.csv",
            "Staat van baten en lasten 2026-2027.csv",
            "Kostenplaatsen 2026-2027.csv",
            "Grondslagen 2026-2027.txt",
            "Verloop eigen vermogen 2026-2027.csv",
        ]
    );
    let voorblad = &files[0].1;
    assert!(
        voorblad.starts_with("A\nBoekjaar 2026-2027: 1 september 2026 tot en met 31 augustus 2027\n"),
        "{voorblad}"
    );
    assert!(voorblad.contains("Concept: het boekjaar is nog open."), "{voorblad}");
    assert_eq!(files[4].1, format!("{DEFAULT}\n"));
    assert_eq!(
        files[5].1,
        "Rekening,Beginsaldo,Toevoegingen,Onttrekkingen,Overboekingen tussen reserves,Eindsaldo\n\
         0510 Bestemmingsreserve lustrum,0.00,1000.00,0.00,0.00,1000.00\n\
         Resultaat boekjaar,0.00,350.00,0.00,0.00,350.00\n\
         Totaal,0.00,1350.00,0.00,0.00,1350.00\n"
    );
    assert!(files[2].1.ends_with("Resultaat,,350.00,\n"), "{}", files[2].1);

    let xlsx = get(&app, a, &pen, &format!("boekjaar={year}&formaat=xlsx")).await;
    xlsx.assert_ok().assert_download("ALV-overzicht 2026-2027.xlsx");
    let sheets = unzipped(&xlsx)
        .into_iter()
        .filter(|(name, _)| name.starts_with("xl/worksheets/sheet"))
        .count();
    assert_eq!(sheets, 6, "one sheet per part");
    let pdf = get(&app, a, &pen, &format!("boekjaar={year}&formaat=pdf")).await;
    pdf.assert_ok().assert_download("ALV-overzicht 2026-2027.pdf");
    assert!(pdf.bytes().starts_with(b"%PDF"));
    // In English, by the language of the session.
    let mut english = session(a);
    english["locale"] = json!("en");
    let english = app
        .get(format!("/rapporten/alv-overzicht?boekjaar={year}&formaat=csv"))
        .acting_as(&pen)
        .with_session(english)
        .await;
    english
        .assert_ok()
        .assert_download("General meeting overview 2026-2027.zip");
    assert!(file(&unzipped(&english), "General meeting overview").contains("Draft: the financial year is still open."));

    Ok(())
}

/// A vereniging over two boekjaren with kostenplaatsen, begrotingen and open items:
///
/// - 2026-2027: contributie 500,00 on 100 Algemeen, a borrel 150,00 on 210 Borrel, a lid who owes
///   25,00, a lid with a declaratie of 30,00 to pay and a leverancier owed 40,00; an adopted
///   begroting.
/// - 2027-2028: contributie 600,00 on 100 Algemeen; a voorlopig begroting.
struct TwoYears {
    first: BoekjaarId,
    second: BoekjaarId,
}

async fn two_years(pen: &User, vereniging: VerenigingId) -> laravel::Result<TwoYears> {
    vereniging
        .scope(async || {
            let algemeen = Kostenplaats::query()
                .filter(Kostenplaats::standard.eq(true))
                .first_or_fail()
                .await?
                .id;
            let borrel = Kostenplaats::seed(vereniging, 210, "Borrel").await?.id;
            let form = |name, kind| RelatieForm { name, kind, iban: None };
            let anna = Relatie::add(pen, form("Anna Synthetisch", RelatieKind::Lid)).await?.id;
            let bram = Relatie::add(pen, form("Bram Synthetisch", RelatieKind::Lid)).await?.id;
            let drukker = Relatie::add(pen, form("Drukkerij Synthetisch", RelatieKind::Leverancier))
                .await?
                .id;
            let (d, c) = (Side::Debit, Side::Credit);
            let on = |mut line: NewLine, kostenplaats, relatie| {
                line.kostenplaats = kostenplaats;
                line.relatie = relatie;
                line
            };
            let first_year = [
                (
                    "Contributie",
                    vec![
                        on(line("1100", d, 50_000).await?, None, None),
                        on(line("8000", c, 50_000).await?, Some(algemeen), None),
                    ],
                ),
                (
                    "Borrel",
                    vec![
                        on(line("4010", d, 15_000).await?, Some(borrel), None),
                        on(line("1100", c, 15_000).await?, None, None),
                    ],
                ),
                (
                    "Contributie Anna",
                    vec![
                        on(line("1210", d, 2_500).await?, None, Some(anna)),
                        on(line("8000", c, 2_500).await?, Some(algemeen), None),
                    ],
                ),
                (
                    "Declaratie Bram",
                    vec![
                        on(line("4010", d, 3_000).await?, Some(borrel), None),
                        on(line("1410", c, 3_000).await?, None, Some(bram)),
                    ],
                ),
                (
                    "Drukwerk",
                    vec![
                        on(line("4300", d, 4_000).await?, Some(algemeen), None),
                        on(line("1400", c, 4_000).await?, None, Some(drukker)),
                    ],
                ),
            ];
            for (description, lines) in first_year {
                let entry = NewEntry::new(date(2026, 10, 1), description.to_owned(), lines)?;
                JournalEntry::post(pen, "alv-test", entry).await?;
            }
            let first = Boekjaar::query().first_or_fail().await?.id;
            let cents = |cents| Amount::new(cents).expect("a positive amount");
            let mut begroting = Begroting::add(pen, first, "Begroting 2026-2027", None).await?;
            let budget = HashMap::from([
                (algemeen, (cents(60_000), cents(10_000))),
                (borrel, (cents(0), cents(12_000))),
            ]);
            begroting.set(pen, &budget, &HashMap::new(), cents(5_000)).await?;
            begroting.adopt(pen, date(2026, 9, 20)).await?;
            let second = Boekjaar::open_next(pen, Length::TwelveMonths).await?.id;
            let mut next = Begroting::add(pen, second, "Begroting 2027-2028", None).await?;
            let budget = HashMap::from([(algemeen, (cents(65_000), cents(0)))]);
            next.set(pen, &budget, &HashMap::new(), cents(0)).await?;
            let entry = NewEntry::new(
                date(2027, 10, 1),
                "Contributie".to_owned(),
                vec![
                    on(line("1100", d, 60_000).await?, None, None),
                    on(line("8000", c, 60_000).await?, Some(algemeen), None),
                ],
            )?;
            JournalEntry::post(pen, "alv-test", entry).await?;

            Ok(TwoYears { first, second })
        })
        .await
}

/// Reads the CSV of `path` for the boekjaar `year`.
async fn report(app: &Application, vereniging: VerenigingId, user: &User, path: &str, year: BoekjaarId) -> String {
    let response = app
        .get(format!("{path}?boekjaar={year}&formaat=csv"))
        .acting_as(user)
        .with_session(session(vereniging))
        .await;
    response.assert_ok();
    response.text()
}

// NOTE: decision on #1377 (2026-12-21): the ALV-overzicht uses the functions of the reports, so
// every figure equals its report to the cent, the prior year beside each kostenplaats included.
#[laravel::test]
async fn every_figure_equals_its_report_to_the_cent(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let years = two_years(&pen, a).await?;

    let files = unzipped(&get(&app, a, &pen, &format!("boekjaar={}&formaat=csv", years.second)).await);
    for (name, path) in [
        ("Balans", "/rapporten/balans"),
        ("Staat van baten en lasten", "/rapporten/staat-van-baten-en-lasten"),
    ] {
        assert_eq!(
            file(&files, name),
            report(&app, a, &pen, path, years.second).await,
            "{name}"
        );
    }
    // The kostenplaatsen as their report shows them, with the saldo of 2026-2027 beside each.
    let own = report(&app, a, &pen, "/rapporten/kostenplaatsen", years.second).await;
    let alv = file(&files, "Kostenplaatsen");
    let prior = app
        .get(format!("/rapporten/kostenplaatsen?boekjaar={}", years.first))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    let page = prior.assert_inertia();
    let saldo = |number: &str| -> String {
        let rows = page.prop("kostenplaatsen").and_then(Value::as_array).expect("the rows");
        let row = rows
            .iter()
            .find(|row| row["number"] == json!(number))
            .expect("the kostenplaats");
        let cents = row["saldo"].as_i64().expect("a saldo");
        format!("{}.{:02}", cents / 100, (cents % 100).abs())
    };
    let total = page
        .prop("total")
        .and_then(|total| total["saldo"].as_i64())
        .expect("the total saldo");
    let expected: Vec<String> = own
        .lines()
        .enumerate()
        .map(|(index, row)| match row.split(',').next() {
            _ if index == 0 => format!("{row},Saldo 2026-2027"),
            Some("Totaal") => format!("{row},{}.{:02}", total / 100, total % 100),
            Some("Onvoorzien") => format!("{row},"),
            Some(label) => format!("{row},{}", saldo(&label[..3])),
            None => unreachable!("a CSV row has a field"),
        })
        .collect();
    assert_eq!(alv.lines().collect::<Vec<_>>(), expected);
    // 2026-2027: Algemeen 525,00 less 40,00, Borrel 180,00 of lasten; 2027-2028: 600,00.
    assert_eq!(
        alv,
        "Kostenplaats,Begroting 2027-2028 Baten,Begroting 2027-2028 Lasten,Realisatie Baten,Realisatie Lasten,Verschil t.o.v. begroting,Saldo 2026-2027\n\
         Totaal,650.00,0.00,600.00,0.00,-50.00,305.00\n\
         100 Algemeen,650.00,0.00,600.00,0.00,-50.00,485.00\n\
         210 Borrel,0.00,0.00,0.00,0.00,0.00,-180.00\n\
         Onvoorzien,0.00,0.00,0.00,0.00,0.00,\n"
    );

    // 2026-2027 holds the begroting of 2027-2028 and the open items at its balansdatum.
    let files = unzipped(&get(&app, a, &pen, &format!("boekjaar={}&formaat=csv", years.first)).await);
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names[3..5], ["Kostenplaatsen 2026-2027.csv", "Begroting 2027-2028.csv"]);
    // The open items carry their balansdatum as the voorblad writes a date, never as ISO 8601.
    assert!(
        names.contains(&"Openstaande posten per 31 augustus 2027.csv"),
        "{names:?}"
    );
    let text = pages(&get(&app, a, &pen, &format!("boekjaar={}&formaat=pdf", years.first)).await).join(" ");
    assert!(text.contains("Openstaande posten per 31 augustus 2027"), "{text}");
    let iso = text.split_whitespace().any(|word| {
        let digits: Vec<&str> = word.split('-').collect();
        digits.len() == 3
            && digits
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    });
    assert!(!iso, "no ISO date in the PDF: {text}");
    assert_eq!(
        file(&files, "Begroting 2027-2028"),
        "Kostenplaats,Baten,Lasten,Saldo\n\
         100 Algemeen,650.00,0.00,650.00\n\
         Onvoorzien,0.00,0.00,0.00\n\
         Totaal,650.00,0.00,650.00\n"
    );
    assert!(
        file(&files, "ALV-overzicht")
            .contains("Begroting: Begroting 2026-2027, Vastgesteld op de ALV van 20 september 2026"),
        "{}",
        file(&files, "ALV-overzicht")
    );
    // NOTE: owner decision on #1377 (2026-12-21): leden as one line without names, declaraties to
    // pay among them; leveranciers by name; the total equals the Openstaande posten report.
    let open = file(&files, "Openstaande posten");
    assert_eq!(
        open,
        "Relatie,Te ontvangen,Te betalen\n\
         Leden (2),25.00,30.00\n\
         Drukkerij Synthetisch,0.00,40.00\n\
         Totaal,25.00,70.00\n"
    );
    assert!(!open.contains("Anna") && !open.contains("Bram"));
    let listed = app
        .get("/rapporten/openstaande-posten?datum=2027-08-31")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(
        listed.assert_inertia().prop("total"),
        Some(&json!({ "receivable": 2_500, "payable": 7_000 }))
    );

    Ok(())
}

// NOTE: decision on #1377 (2026-12-21): the vereniging's own logo heads the voorblad of the PDF.
#[laravel::test]
async fn the_pdf_carries_the_logo_of_the_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;
    let query = format!("boekjaar={year}&formaat=pdf");
    // The image XObject's dictionary stays uncompressed in the file (ISO 32000-1 8.9.5).
    let image = |pdf: &TestResponse| pdf.bytes().windows(14).any(|part| part == b"/Subtype/Image");

    assert!(!image(&get(&app, a, &pen, &query).await), "no logo, no image");
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(40, 20, image::Rgba([24, 56, 240, 255]))
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG");
    let webp = app::models::vereniging_logo::reencode(&png).expect("a logo");
    a.scope(async || VerenigingLogo::store(&pen, webp, "alv-test").await)
        .await?;
    let pdf = get(&app, a, &pen, &query).await;
    pdf.assert_ok();
    assert!(image(&pdf), "the voorblad draws the logo");
    // The house style of assets/brand/README.md: Plus Jakarta Sans, regular and bold, embedded,
    // never a standard font.
    let document = lopdf::Document::load_mem(pdf.bytes()).expect("a PDF");
    let dictionaries: Vec<_> = document
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .collect();
    let embedded = dictionaries
        .iter()
        .filter(|dictionary| dictionary.has(b"FontFile2"))
        .count();
    assert_eq!(embedded, 2, "two embedded TrueType faces");
    let standard = dictionaries
        .iter()
        .filter_map(|dictionary| dictionary.get(b"BaseFont").ok()?.as_name().ok())
        .filter(|name| {
            [b"Helvetica".as_slice(), b"Courier"]
                .iter()
                .any(|base| name.starts_with(base))
        })
        .count();
    assert_eq!(standard, 0, "no standard font");

    Ok(())
}

// NOTE: decision on #108 (2026-12-19): every role that reads the books reads the ALV-overzicht.
#[laravel::test]
async fn every_ledger_role_reads_the_alv_overzicht_and_a_member_none(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;
    let (readers, lid) = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                (
                    "kascommissie",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let user = member(name).await?;
                give_role(&pen, user.id, grant).await?;
                readers.push(user);
            }
            Ok((readers, member("lid").await?))
        })
        .await?;

    for reader in readers.iter().chain([&pen]) {
        get(&app, a, reader, &format!("boekjaar={year}&formaat=pdf"))
            .await
            .assert_ok();
        let page = get(&app, a, reader, &format!("boekjaar={year}")).await;
        let page = page.assert_inertia();
        page.component("Rapporten/AlvOverzicht");
        assert_eq!(page.prop("state"), Some(&json!("open")));
    }
    get(&app, a, &lid, &format!("boekjaar={year}&formaat=pdf"))
        .await
        .assert_forbidden();
    get(&app, a, &lid, &format!("boekjaar={year}")).await.assert_forbidden();

    Ok(())
}

/// The text of each page of the PDF in the response, its whitespace collapsed.
fn pages(pdf: &TestResponse) -> Vec<String> {
    let document = lopdf::Document::load_mem(pdf.bytes()).expect("a PDF");
    document
        .get_pages()
        .keys()
        .map(|page| {
            let text = document.extract_text(&[*page]).expect("the text extracts");
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect()
}

// NOTE: BW 2:48 lid 1 and the owner decision on #1377 (2026-12-21): the bestuurders sign on a page
// of their own with eight blank lines, since OpenCash does not know who sits on the bestuur, and a
// missing signature is explained.
#[laravel::test]
async fn the_last_page_has_blank_lines_for_the_bestuurders(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;

    let text = pages(&get(&app, a, &pen, &format!("boekjaar={year}&formaat=pdf")).await);
    let last = text.last().expect("a page");
    assert!(last.starts_with("Ondertekend door de bestuurders"), "{last}");
    assert_eq!(last.matches("Handtekening").count(), 8, "{last}");
    assert_eq!(last.matches("Functie").count(), 8, "{last}");
    assert!(last.contains("Reden als een bestuurder niet tekent:"), "{last}");
    assert!(!last.contains("Pen"), "no name from the app: {last}");
    assert_eq!(
        text.iter().filter(|page| page.contains("Handtekening")).count(),
        1,
        "only the last page is signed"
    );
    let count = text.len();
    for (index, page) in text.iter().enumerate() {
        assert!(
            page.contains(&format!("ALV-overzicht 2026-2027 Pagina {} van {count}", index + 1)),
            "page {} lacks its footer: {page}",
            index + 1
        );
    }

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_alv_overzicht(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;

    get(&app, b, &other, &format!("boekjaar={year}&formaat=csv"))
        .await
        .assert_not_found();
    get(&app, b, &other, &format!("boekjaar={year}"))
        .await
        .assert_not_found();
    // Its own overview holds nothing of A.
    let own = get(&app, b, &other, "formaat=csv").await;
    own.assert_ok();
    let files = unzipped(&own);
    assert_eq!(
        file(&files, "Verloop eigen vermogen"),
        "Rekening,Beginsaldo,Toevoegingen,Onttrekkingen,Overboekingen tussen reserves,Eindsaldo\n\
         Totaal,0.00,0.00,0.00,0.00,0.00\n"
    );
    assert!(file(&files, "ALV-overzicht").starts_with("B\n"));

    Ok(())
}

/// Reads the grondslagen in the CSV download of the jaarstukken.
async fn grondslagen(app: &Application, vereniging: VerenigingId, user: &User) -> String {
    let download = get(app, vereniging, user, "formaat=csv").await;
    download.assert_ok();
    unzipped(&download)
        .into_iter()
        .find(|(name, _)| name.starts_with("Grondslagen"))
        .map(|(_, text)| text)
        .expect("the grondslagen")
}

async fn put_grondslagen(app: &Application, vereniging: VerenigingId, user: &User, text: &str) -> TestResponse {
    app.put("/jaarafsluiting/grondslagen")
        .json(json!({ "text": text }))
        .acting_as(user)
        .with_session(session(vereniging))
        .await
}

// NOTE: BW 2:384 lid 1 and the decision on #961 (2026-12-19): OpenCash proposes the grondslagen,
// the penningmeester may rewrite them, encrypted under the vereniging's key and audited.
#[laravel::test]
async fn the_penningmeester_rewrites_the_grondslagen_and_empty_brings_the_default_back(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let own = "Synthetisch: voorraad tegen de laatste inkoopprijs.\nDe rest tegen nominale waarde.";

    put_grondslagen(&app, a, &pen, own).await.assert_redirect();
    assert_eq!(grondslagen(&app, a, &pen).await, format!("{own}\n"));
    let page = app
        .get("/jaarafsluiting")
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(page.assert_inertia().prop("grondslagen"), Some(&json!(own)));
    let stored = a
        .scope(async || {
            db::query!("SELECT grondslagen FROM verenigingen WHERE id = {a}")
                .scalar::<Vec<u8>>()
                .await
        })
        .await?
        .expect("a stored text");
    let plain = b"Synthetisch: voorraad";
    assert!(
        !stored.windows(plain.len()).any(|part| part == plain),
        "the text is encrypted"
    );

    put_grondslagen(&app, a, &pen, "   ").await.assert_redirect();
    assert_eq!(grondslagen(&app, a, &pen).await, format!("{DEFAULT}\n"));
    put_grondslagen(&app, a, &pen, &"x".repeat(2001))
        .await
        .assert_invalid_messages(&[("text", "grondslagenLength")]);
    let set = a
        .scope(async || {
            Ok(AuditRecord::query()
                .get()
                .await?
                .into_iter()
                .filter(|record| record.action == AuditAction::GrondslagenSet)
                .count())
        })
        .await?;
    assert_eq!(set, 2);

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_rewrites_the_grondslagen_of_their_own_vereniging(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let others = a
        .scope(async || {
            let mut others = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Some(Grant::Bestuur)),
                (
                    "kascommissie",
                    Some(Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    }),
                ),
                ("aspirant", Some(Grant::AspirantPenningmeester)),
                ("lid", None),
            ] {
                let user = member(name).await?;
                if let Some(grant) = grant {
                    give_role(&pen, user.id, grant).await?;
                }
                others.push(user);
            }
            Ok(others)
        })
        .await?;

    for other in &others {
        put_grondslagen(&app, a, other, "Synthetisch: anders")
            .await
            .assert_forbidden();
    }
    put_grondslagen(&app, b, &pen_b, "Synthetisch: alleen B")
        .await
        .assert_redirect();
    // B's text stays B's, and nobody of A changed A's.
    assert_eq!(grondslagen(&app, a, &pen).await, format!("{DEFAULT}\n"));
    assert_eq!(grondslagen(&app, b, &pen_b).await, "Synthetisch: alleen B\n");

    Ok(())
}
