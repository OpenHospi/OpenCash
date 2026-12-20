// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A year the package before split over a first file and continuation files (Toelichting XML
//! Auditfile Financieel 4.0, 1.4 "Opdelen in meerdere bestanden").

use app::models::xaf_switch::XafLine;
use app::models::{BtwPlicht, BtwStatus, Kostenplaats, User, VerenigingId, XafSwitch};
use laravel::http::client::Attachment;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;

use super::verenigingen::vereniging;
use super::xaf_import::{confirm, current, proposed, session, with_vat};

/// The current file of `xaf_import` cut before its second transaction: the first file and
/// continuation file 2 of 2.
fn parts() -> (Vec<u8>, Vec<u8>) {
    let xml = String::from_utf8(with_vat(&current())).expect("UTF-8");
    let (cut, _) = xml.match_indices("<transaction>").nth(1).expect("a second transaction");
    (
        xml.as_bytes()[..cut].to_vec(),
        format!("<!-- Vervolgbestand 2 van 2 -->\n{}", &xml[cut..]).into_bytes(),
    )
}

async fn upload(app: &Application, vereniging: VerenigingId, pen: &User, parts: &[&[u8]]) -> TestResponse {
    let mut request = app
        .post("/beginbalans/xaf")
        .acting_as(pen)
        .with_session(session(vereniging))
        .form([("switched_on", "2027-01-01")]);
    for (index, part) in parts.iter().enumerate() {
        let name = format!("lopend-{}.xaf", index + 1);
        request = request.attach("current[]", Attachment::from_data(part.to_vec(), &name));
    }
    request.await
}

// NOTE: Toelichting XML Auditfile Financieel 4.0, 1.4, optie 1: the continuation files hold whole
// transactions and join after the first file in the order of their numbers.
#[laravel::test]
async fn a_year_split_over_continuation_files_reads_in_as_one_file(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, second) = parts();
    a.scope(async || {
        BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        Kostenplaats::add(&pen, 210, "Acie").await.map(drop)
    })
    .await?;

    upload(&app, a, &pen, &[&second, &first])
        .await
        .assert_redirect_to("/beginbalans");

    let rows = a
        .scope(async || Ok(XafSwitch::query().first_or_fail().await?.mappings().await?.len()))
        .await?;
    assert_eq!(rows, current().accounts.len());
    let lines = a.scope(async || XafLine::query().count().await).await?;
    assert_eq!(lines, 12, "four opening lines and eight lines of three transactions");
    let body = a.scope(async || proposed(None).await).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");
    Ok(())
}

#[laravel::test]
async fn a_missing_or_doubled_continuation_file_is_refused_with_its_number(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (first, second) = parts();
    let three = String::from_utf8(second.clone())
        .expect("UTF-8")
        .replace("2 van 2", "2 van 3")
        .into_bytes();

    upload(&app, a, &pen, &[&first, &three])
        .await
        .assert_invalid_messages(&[("current", "xafPartMissing|3")]);
    upload(&app, a, &pen, &[&first, &second, &second])
        .await
        .assert_invalid_messages(&[("current", "xafPartTwice|2")]);
    upload(&app, a, &pen, &[&second])
        .await
        .assert_invalid_messages(&[("current", "xafParts")]);
    upload(&app, a, &pen, &[&first, &first])
        .await
        .assert_invalid_messages(&[("current", "xafParts")]);
    assert!(!a.scope(async || XafSwitch::query().exists().await).await?);
    Ok(())
}

/// A file of `megabytes` MB that is no XAF.
fn filler(megabytes: usize) -> Vec<u8> {
    vec![b' '; megabytes * 1024 * 1024]
}

#[laravel::test]
async fn the_form_takes_two_years_of_32_mb_each(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let post = async |megabytes: usize| {
        app.post("/beginbalans/xaf")
            .acting_as(&pen)
            .with_session(session(a))
            .form([("switched_on", "2027-01-01")])
            .attach("closed[]", Attachment::from_data(filler(megabytes), "afgesloten.xaf"))
            .attach("current[]", Attachment::from_data(filler(megabytes), "lopend.xaf"))
            .await
    };

    post(31).await.assert_invalid(&["closed"]);
    post(33).await.assert_status(413);
    Ok(())
}
