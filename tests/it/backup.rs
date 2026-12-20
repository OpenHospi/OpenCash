// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use app::config::services::OpenBao;
use app::encryption::CANARY_KEY;
use app::models::{Document, VerenigingId, restore_canary};
use laravel::db;
use laravel::http::client::{self, Attachment};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use super::documents::{photo, session};
use super::encryption::{bao, periodic_token, server_policy, vereniging};

const OPENER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/deploy/hetzner/root/usr/local/lib/opencash/open-document.mjs"
);
const RESTORE_TEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/deploy/hetzner/root/usr/local/sbin/opencash-restore-test"
);
const BAO_RESTORE_TEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/deploy/hetzner/openbao/root/usr/local/sbin/opencash-bao-restore-test"
);

/// Asks Transit to decrypt `ciphertext` under the key `key` with `token`, and returns the status
/// with the plaintext, base64, when it answered one.
async fn decrypt_as(token: &str, key: &str, ciphertext: &str) -> laravel::Result<(u16, Option<String>)> {
    let config = laravel::config();
    let response = client::post(format!(
        "{}/v1/transit/decrypt/{key}",
        config.section::<OpenBao>().address
    ))
    .token(token)
    .json(json!({ "ciphertext": ciphertext }))
    .await?;
    let status = response.status().as_u16();
    if status != 200 {
        return Ok((status, None));
    }
    let reply = response.json::<serde_json::Value>()?;

    Ok((status, reply["data"]["plaintext"].as_str().map(str::to_owned)))
}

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
    static OPENED: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "opencash-open-document-{}-{}",
        std::process::id(),
        OPENED.fetch_add(1, Ordering::Relaxed)
    ));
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

// NOTE: owner decision of 2026-12-20: the restore test opens a canary document OpenCash keeps for
// itself, sealed as a vereniging's document, with the backup token alone; the app makes it once.
#[laravel::test]
async fn the_restore_canary_is_made_once_and_opens_with_the_backup_token_alone(
    _app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    restore_canary::ensure().await?;
    let sealed = disk.get_with_limit(restore_canary::FILE, 64 * 1024).await?.to_vec();
    let wrapped = String::from_utf8(
        disk.get_with_limit(restore_canary::WRAPPED_KEY, 64 * 1024)
            .await?
            .to_vec(),
    )?;
    restore_canary::ensure().await?;
    disk.assert_contents(restore_canary::FILE, &sealed).await;
    server_policy("opencash-app").await?;
    server_policy("opencash-backup").await?;
    let backup_token = periodic_token(&["opencash-backup"]).await?;
    let app_token = periodic_token(&["opencash-app"]).await?;

    let (status, key) = decrypt_as(&backup_token, CANARY_KEY, &wrapped).await?;
    assert_eq!(status, 200, "the backup token unwraps the canary's data key");
    let key = key.expect("Transit answers the plaintext");
    let record = format!("{CANARY_KEY}/{}", restore_canary::RECORD);
    assert!(
        opens(&sealed, &record, &key)?,
        "the restore test's opener opens the canary"
    );
    assert!(
        !opens(&sealed, &format!("1/documents/1/{}", restore_canary::RECORD), &key)?,
        "the canary is bound to its own owner"
    );
    assert_eq!(
        decrypt_as(&app_token, CANARY_KEY, &wrapped).await?.0,
        403,
        "the app never unwraps the canary's key again"
    );

    Ok(())
}

#[laravel::test]
async fn the_backup_token_unwraps_no_vereniging_key(app: Application) -> laravel::Result<()> {
    let (vereniging, _) = vereniging(&app, "A", "pen@example.test").await?;
    let wrapped = vereniging
        .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
        .await?
        .expect("a vereniging has a data key");
    server_policy("opencash-backup").await?;
    let backup_token = periodic_token(&["opencash-backup"]).await?;

    assert_eq!(
        decrypt_as(&backup_token, &format!("vereniging-{vereniging}"), &wrapped)
            .await?
            .0,
        403
    );

    Ok(())
}

#[test]
fn the_restore_test_reads_no_vereniging_key_or_document() -> std::io::Result<()> {
    let restore_test = std::fs::read_to_string(RESTORE_TEST)?;
    for reached in [
        "app.env",
        "OPENBAO_TOKEN",
        "data_keys",
        "private/documents/$",
        "vereniging-",
    ] {
        assert!(
            !restore_test.contains(reached),
            "opencash-restore-test reaches {reached}"
        );
    }
    let bao_restore_test = std::fs::read_to_string(BAO_RESTORE_TEST)?;
    for reached in ["vereniging-", "app-token"] {
        assert!(
            !bao_restore_test.contains(reached),
            "opencash-bao-restore-test reaches {reached}"
        );
    }

    Ok(())
}
