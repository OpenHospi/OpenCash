// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The jaarstukken as one download: the balans, the staat van baten en lasten and the movement of
//! the eigen vermogen, and of the vaste activa when the vereniging has any.

use std::io::{Cursor, Read};

use app::http::middleware::SignedIn;
use app::models::{Account, Boekjaar, BoekjaarId, Grant, JournalEntry, NewEntry, NewLine, User, VerenigingId};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::{Amount, Side, Signed};
use serde_json::{Value, json};
use zip::ZipArchive;

use super::verenigingen::{give_role, member, vereniging};

fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

async fn get(app: &Application, vereniging: VerenigingId, user: &User, query: &str) -> TestResponse {
    app.get(format!("/jaarafsluiting/jaarstukken?{query}"))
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
                JournalEntry::post(pen, "jaarstukken-test", entry).await?;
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

// NOTE: BW 2:48 lid 1 and 2:378 lid 1: the balans and the staat with the movement of each post
// of the eigen vermogen; RFC 4180 keeps one table per CSV file.
#[laravel::test]
async fn the_jaarstukken_hold_the_balans_the_staat_and_the_movement_of_equity(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;

    let csv = get(&app, a, &pen, &format!("boekjaar={year}&formaat=csv")).await;
    csv.assert_ok().assert_download("Jaarstukken 2026-2027.zip");
    let files = unzipped(&csv);
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    // Without vaste activa the jaarstukken show no overview of them.
    assert_eq!(
        names,
        [
            "Balans 2026-2027.csv",
            "Staat van baten en lasten 2026-2027.csv",
            "Verloop eigen vermogen 2026-2027.csv",
        ]
    );
    assert_eq!(
        files[2].1,
        "Rekening,Beginsaldo,Toevoegingen,Onttrekkingen,Overboekingen tussen reserves,Eindsaldo\n\
         0510 Bestemmingsreserve lustrum,0.00,1000.00,0.00,0.00,1000.00\n\
         Resultaat boekjaar,0.00,350.00,0.00,0.00,350.00\n\
         Totaal,0.00,1350.00,0.00,0.00,1350.00\n"
    );
    assert!(files[1].1.ends_with("Resultaat,,350.00,\n"), "{}", files[1].1);

    let xlsx = get(&app, a, &pen, &format!("boekjaar={year}&formaat=xlsx")).await;
    xlsx.assert_ok().assert_download("Jaarstukken 2026-2027.xlsx");
    let sheets = unzipped(&xlsx)
        .into_iter()
        .filter(|(name, _)| name.starts_with("xl/worksheets/sheet"))
        .count();
    assert_eq!(sheets, 3, "one sheet per report");
    let pdf = get(&app, a, &pen, &format!("boekjaar={year}&formaat=pdf")).await;
    pdf.assert_ok().assert_download("Jaarstukken 2026-2027.pdf");
    assert!(pdf.bytes().starts_with(b"%PDF"));
    // In English, by the language of the session.
    let mut english = session(a);
    english["locale"] = json!("en");
    app.get(format!("/jaarafsluiting/jaarstukken?boekjaar={year}&formaat=csv"))
        .acting_as(&pen)
        .with_session(english)
        .await
        .assert_ok()
        .assert_download("Annual accounts 2026-2027.zip");

    Ok(())
}

// NOTE: decision on #108 (2026-12-19): every role that reads the books reads the jaarstukken.
#[laravel::test]
async fn every_ledger_role_reads_the_jaarstukken_and_a_member_none(app: Application) -> laravel::Result<()> {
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
    let query = format!("boekjaar={year}&formaat=pdf");

    for reader in &readers {
        get(&app, a, reader, &query).await.assert_ok();
    }
    get(&app, a, &lid, &query).await.assert_forbidden();
    // A file of an unknown kind is refused.
    get(&app, a, &pen, &format!("boekjaar={year}&formaat=docx"))
        .await
        .assert_client_error();

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_jaarstukken(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let year = books(&pen, a).await?;
    let (b, other) = vereniging(&app, "B").await?;

    get(&app, b, &other, &format!("boekjaar={year}&formaat=csv"))
        .await
        .assert_not_found();
    // Its own jaarstukken hold nothing of A.
    let own = get(&app, b, &other, "formaat=csv").await;
    own.assert_ok();
    let equity = unzipped(&own)
        .into_iter()
        .find(|(name, _)| name.starts_with("Verloop eigen vermogen"))
        .map(|(_, text)| text)
        .expect("the movement of equity");
    assert_eq!(
        equity,
        "Rekening,Beginsaldo,Toevoegingen,Onttrekkingen,Overboekingen tussen reserves,Eindsaldo\n\
         Totaal,0.00,0.00,0.00,0.00,0.00\n"
    );

    Ok(())
}
