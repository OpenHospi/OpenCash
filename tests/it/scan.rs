// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The malware scan of every upload whose bytes OpenCash keeps (OWASP ASVS 5.0 5.4.3).

use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::time::Duration;

use app::models::{Account, Declaratie, Document, User, VerenigingId, XafSwitch};
use app::scan::{Clamd, MAX_SCAN_TIME};
use app::testing::eicar;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage::{self, FakeDisk};
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;

use super::bank_import::{iban, kept};
use super::declaraties::DECLARATIES;
use super::documents::{expense, pdf, session, stored};
use super::log::capture;
use super::verenigingen::vereniging;

/// A PDF that carries the EICAR test file: a kept kind, so only the scan refuses it.
fn infected_pdf() -> Vec<u8> {
    [pdf(), eicar()].concat()
}

/// A socket path of this test alone, short enough for a Unix socket.
fn socket(name: &str) -> PathBuf {
    std::path::Path::new("/tmp").join(format!("opencash-{name}-{}.sock", std::process::id()))
}

/// Asserts that nothing of an upload is kept: no document, no file in the storage, no bank file
/// and no pending switch.
async fn nothing_kept(a: VerenigingId, disk: &FakeDisk) -> laravel::Result<()> {
    assert!(stored(disk).await?.is_empty(), "no file stays in the storage");
    assert!(kept(a).await?.is_empty(), "no statement file is kept");
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0, "no document is kept");
        assert_eq!(XafSwitch::query().count().await?, 0, "no audit file is kept");
        assert_eq!(Declaratie::query().count().await?, 0, "no declaratie is handed in");
        Ok(())
    })
    .await
}

/// Every upload path that keeps the bytes it receives, each with `file` on its file field, and
/// the field the refusal names.
async fn uploads(
    app: &Application,
    a: VerenigingId,
    pen: &User,
    file: impl Fn(&str) -> Attachment,
) -> Vec<(TestRequest, &'static str)> {
    let entry = expense(a, pen).await.expect("an entry is posted");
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
            Ok::<_, laravel::Error>((id("1100").await?, id("4010").await?))
        })
        .await
        .expect("the accounts exist");
    let payee = iban(9);
    let signed_in = |request: TestRequest| request.acting_as(pen).with_session(session(a)).from("/");
    vec![
        (
            signed_in(app.post("/documenten")).attach("files[]", file("factuur.pdf")),
            "files",
        ),
        (
            signed_in(app.post("/boekingen"))
                .form([
                    ("kind", "uit"),
                    ("date", "2026-10-05"),
                    ("description", "Taart"),
                    ("from", bank.as_str()),
                    ("lines[0][account]", food.as_str()),
                    ("lines[0][cents]", "3495"),
                ])
                .attach("files", file("factuur.pdf")),
            "files",
        ),
        (
            signed_in(app.post(format!("/boekingen/{}/documenten", entry.id))).attach("files", file("factuur.pdf")),
            "files",
        ),
        (
            signed_in(app.post(DECLARATIES))
                .form([
                    ("date", "2026-10-05"),
                    ("cents", "500"),
                    ("description", "Plakband"),
                    ("iban", payee.as_str()),
                    ("holder", "Synthetisch Lid"),
                    ("late_reason", "Bon pas later gevonden"),
                ])
                .attach("receipt", file("bon.pdf")),
            "receipt",
        ),
        (
            signed_in(app.post("/te-verwerken")).attach("file", file("afschrift.xml")),
            "file",
        ),
        (
            signed_in(app.post("/beginbalans/xaf")).attach("closed[]", file("afgesloten.xaf")),
            "closed",
        ),
        (
            signed_in(app.post("/beginbalans/xaf"))
                .form([("switched_on", "2026-10-01")])
                .attach("current[]", file("lopend.xaf")),
            "current",
        ),
    ]
}

// NOTE: OWASP ASVS 5.0 5.4.3: a file from an untrusted source is scanned, so known malware is never
// kept or served again.
#[laravel::test]
async fn every_upload_that_keeps_its_bytes_refuses_known_malware(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;

    for (request, field) in uploads(&app, a, &pen, |name| Attachment::from_data(infected_pdf(), name)).await {
        request.await.assert_invalid_messages(&[(field, "fileInfected")]);
    }
    nothing_kept(a, &disk).await
}

// NOTE: OWASP ASVS 5.0 5.4.3 and 16.5.3 (fail securely): without a verdict nothing is kept.
#[laravel::test]
async fn every_upload_is_refused_while_clamd_is_unreachable(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _queue = queue::fake();
    app.swap(Clamd::new(socket("clamd-absent"), MAX_SCAN_TIME));
    let (a, pen) = vereniging(&app, "A").await?;

    for (request, field) in uploads(&app, a, &pen, |name| Attachment::from_data(pdf(), name)).await {
        request.await.assert_invalid_messages(&[(field, "scanUnavailable")]);
    }
    nothing_kept(a, &disk).await
}

#[laravel::test]
async fn an_upload_is_refused_when_clamd_gives_no_verdict_in_time(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let path = socket("clamd-silent");
    let _ = std::fs::remove_file(&path);
    // A socket nobody accepts on: the connection waits in its backlog and never gets a verdict.
    let _silent = UnixListener::bind(&path)?;
    app.swap(Clamd::new(&path, Duration::from_millis(300)));
    let (a, pen) = vereniging(&app, "A").await?;

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/")
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_invalid_messages(&[("files", "scanUnavailable")]);
    std::fs::remove_file(&path)?;
    Ok(())
}

#[laravel::test]
async fn an_upload_is_refused_when_clamd_answers_no_verdict(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let path = socket("clamd-error");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut command = [0; 10];
            let _ = stream.read_exact(&mut command);
            let _ = stream.write_all(b"INSTREAM size limit exceeded. ERROR\0");
        }
    });
    app.swap(Clamd::new(&path, MAX_SCAN_TIME));
    let (a, pen) = vereniging(&app, "A").await?;

    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/")
        .attach("files[]", Attachment::from_data(pdf(), "factuur.pdf"))
        .await
        .assert_invalid_messages(&[("files", "scanUnavailable")]);
    std::fs::remove_file(&path)?;
    Ok(())
}

// NOTE: OWASP ASVS 5.0 16.2.5: the log names the verdict, never the file, its name or its contents.
#[laravel::test]
async fn the_log_of_a_refusal_carries_the_verdict_only(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    let (log, response) = capture(
        app.post("/documenten")
            .acting_as(&pen)
            .with_session(session(a))
            .from("/")
            .attach(
                "files[]",
                Attachment::from_data(infected_pdf(), "bon-synthetisch-lid.pdf"),
            ),
    )
    .await;
    response.assert_invalid_messages(&[("files", "fileInfected")]);
    assert!(log.contains("Eicar-Signature"), "the verdict is logged: {log}");
    assert!(
        !log.contains("bon-synthetisch-lid"),
        "the file name stays out of the log"
    );
    assert!(!log.contains("EICAR-STANDARD"), "the contents stay out of the log");
    Ok(())
}
