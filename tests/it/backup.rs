// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::Write;
use std::process::{Command, Stdio};

use app::models::{Document, VerenigingId};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use super::documents::{photo, session};
use super::encryption::{bao, vereniging};

const OPENER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/deploy/hetzner/root/usr/local/lib/opencash/open-document.mjs"
);

/// The data key of the vereniging as Transit unwraps it, base64, as the restore test receives it.
async fn data_key(vereniging: VerenigingId) -> laravel::Result<String> {
    let wrapped = vereniging
        .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
        .await?
        .expect("a vereniging has a data key");
    let unwrapped = bao(
        "POST",
        &format!("transit/decrypt/vereniging-{vereniging}"),
        json!({ "ciphertext": wrapped }),
    )
    .await?
    .json::<serde_json::Value>()?;

    Ok(unwrapped["data"]["plaintext"]
        .as_str()
        .expect("Transit answers the plaintext")
        .to_owned())
}

/// Runs the restore test's opener on `sealed` with `key` on stdin, and says whether it opened.
fn opens(sealed: &[u8], record: &str, key: &str) -> std::io::Result<bool> {
    let path = std::env::temp_dir().join(format!("opencash-open-document-{}", std::process::id()));
    std::fs::write(&path, sealed)?;
    let mut node = Command::new("node")
        .arg(OPENER)
        .arg(&path)
        .arg(record)
        .stdin(Stdio::piped())
        .spawn()?;
    node.stdin.take().expect("a piped stdin").write_all(key.as_bytes())?;
    let status = node.wait()?;
    std::fs::remove_file(&path)?;

    Ok(status.success())
}

async fn uploaded(
    app: &Application,
    disk: &FakeDisk,
    name: &str,
) -> laravel::Result<(VerenigingId, Document, Vec<u8>)> {
    let (vereniging, pen) = vereniging(app, name, "pen@example.test").await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(vereniging))
        .attach("files[]", Attachment::from_data(photo(), "bon.png"))
        .await
        .assert_redirect();
    let document = vereniging
        .scope(async || Document::query().first_or_fail().await)
        .await?;
    let sealed = disk
        .get_with_limit(&format!("documents/{vereniging}/{}/original", document.id), 1024 * 1024)
        .await?
        .to_vec();

    Ok((vereniging, document, sealed))
}

// NOTE: #1203: the monthly restore test opens the newest document with its vereniging's key from
// the restored OpenBao, through this opener, so it must read the format OpenCash seals.
#[laravel::test]
async fn the_restore_test_opens_a_document_only_with_its_own_key_and_record(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, document, sealed) = uploaded(&app, &disk, "A").await?;
    let (b, other, _) = uploaded(&app, &disk, "B").await?;
    let (key_a, key_b) = (data_key(a).await?, data_key(b).await?);
    let record = format!("{a}/documents/{}/original", document.id);

    assert!(
        opens(&sealed, &record, &key_a)?,
        "the vereniging's own key opens its document"
    );
    assert!(!opens(&sealed, &record, &key_b)?, "another vereniging's key does not");
    assert!(
        !opens(&sealed, &format!("{b}/documents/{}/original", other.id), &key_a)?,
        "the ciphertext is bound to its own vereniging and row"
    );
    assert!(
        !opens(&sealed, &format!("{a}/documents/{}/name", document.id), &key_a)?,
        "the ciphertext is bound to its own field"
    );
    let mut tampered = sealed.clone();
    if let Some(byte) = tampered.get_mut(20) {
        *byte ^= 1;
    }
    assert!(!opens(&tampered, &record, &key_a)?, "a changed byte fails the tag");

    Ok(())
}
