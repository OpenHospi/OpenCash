// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::config::services::OpenBao;
use app::encryption::{self, KeyError};
use app::models::{Person, User, VerenigingId};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use laravel::config::app::Environment;
use laravel::crypt::Cipher;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::{db, mail};
use serde_json::{Value, json};

use crate::log::capture;
use crate::verenigingen::accepted;

const PEN: &str = "Pien Penvoerder";

/// Creates a vereniging through the console command, with a fresh id so its Transit key is its
/// own in the OpenBao that every test database shares.
pub(crate) async fn vereniging(app: &Application, name: &str, email: &str) -> laravel::Result<(VerenigingId, User)> {
    // Only the owner of the sequence sets it; the test then goes on as the app's user.
    db::query!(
        "SET LOCAL ROLE opencash_owner;
         SELECT setval('verenigingen_id_seq', (random() * 1e12)::bigint);
         SET LOCAL ROLE opencash"
    )
    .unprepared()
    .await?;
    app.command_args(["vereniging:create", name, PEN, email, "2026-09-01"])
        .await
        .assert_successful();
    let id = db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value");
    // The first passkey accepts the invitation that makes the user penningmeester.
    let user = id
        .scope(async || {
            let user = User::query().first_or_fail().await?;
            accepted(user.id).await?;
            Ok(user)
        })
        .await?;

    Ok((id, user))
}

/// Sends a request to OpenBao with the test server's root token.
pub(crate) async fn bao(method: &str, path: &str, body: Value) -> laravel::Result<client::Response> {
    let config = laravel::config();
    let bao = config.section::<OpenBao>();
    let url = format!("{}/v1/{path}", bao.address);
    let request = match method {
        "DELETE" => client::delete(url),
        "GET" => client::get(url),
        _ => client::post(url).json(body),
    };

    Ok(request.token(&bao.token).await?)
}

fn key_error(error: &laravel::Error) -> Option<&KeyError> {
    error.downcast_ref::<KeyError>()
}

fn assert_undecryptable<T: std::fmt::Debug>(result: laravel::Result<T>) {
    let error = result.unwrap_err();
    assert!(matches!(key_error(&error), Some(KeyError::Undecryptable)), "{error:?}");
}

#[laravel::test]
async fn each_vereniging_unwraps_only_its_own_data_key(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A", "pen@example.test").await?;
    let (b, _) = vereniging(&app, "B", "pen@example.test").await?;
    let wrapped_b = b
        .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
        .await?
        .expect("B has a data key");

    let rows = a
        .scope(async || {
            db::query!("SELECT vereniging_id FROM data_keys")
                .select_as::<VerenigingId>()
                .await
        })
        .await?;
    assert_eq!(rows, [a], "row-level security shows A its own key only");
    assert!(wrapped_b.starts_with("vault:v1:"), "only the wrapped key is stored");
    let refused = bao(
        "POST",
        &format!("transit/decrypt/vereniging-{a}"),
        json!({ "ciphertext": wrapped_b }),
    )
    .await?;
    assert!(refused.failed(), "A's Transit key cannot unwrap B's data key");

    Ok(())
}

#[laravel::test]
async fn a_value_moved_to_another_vereniging_or_record_does_not_decrypt(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A", "pen@example.test").await?;
    let (b, _) = vereniging(&app, "B", "pen@example.test").await?;
    let sealed = encryption::encrypt(a, "users/1/name", PEN.as_bytes()).await?;

    assert_eq!(encryption::decrypt(a, "users/1/name", &sealed).await?, PEN.as_bytes());
    assert_ne!(
        encryption::encrypt(a, "users/1/name", PEN.as_bytes()).await?,
        sealed,
        "a fresh nonce"
    );
    assert_eq!(sealed[0], 1, "the algorithm id leads the ciphertext");
    assert_undecryptable(encryption::decrypt(b, "users/1/name", &sealed).await);
    assert_undecryptable(encryption::decrypt(a, "users/2/name", &sealed).await);
    assert_undecryptable(encryption::decrypt(a, "users/1/email", &sealed).await);
    let mut changed = sealed.clone();
    *changed.last_mut().expect("a tag") ^= 1;
    assert_undecryptable(encryption::decrypt(a, "users/1/name", &changed).await);

    a.scope(async || {
        let other = User::register(a, "Other", "other@example.test").await?;
        let moved = User {
            name: pen_a.name.clone(),
            ..other
        };
        assert_undecryptable(moved.person().await);
        assert_eq!(
            pen_a.person().await?,
            Person {
                name: PEN.to_owned(),
                email: "pen@example.test".to_owned()
            }
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn decrypt_text_opens_text_of_its_record_and_refuses_bytes_that_are_no_text(
    app: Application,
) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A", "pen@example.test").await?;
    let record = encryption::record("users", 1, "name");
    assert_eq!(record, "users/1/name");
    let sealed = encryption::encrypt(a, &record, PEN.as_bytes()).await?;
    let bytes = encryption::encrypt(a, &record, &[0xff, 0xfe]).await?;

    assert_eq!(encryption::decrypt_text(a, &record, &sealed).await?, PEN);
    assert_undecryptable(encryption::decrypt_text(a, &encryption::record("users", 1, "email"), &sealed).await);
    assert_undecryptable(encryption::decrypt_text(a, &record, &bytes).await);

    Ok(())
}

#[laravel::test]
async fn the_database_holds_no_person_field_in_plaintext(app: Application) -> laravel::Result<()> {
    let (a, _) = vereniging(&app, "A", "pen@example.test").await?;

    let plain = a
        .scope(async || {
            db::query!(
                "SELECT count(*) FROM users
                 WHERE position('Penvoerder'::bytea IN name) > 0 OR position('pen@example.test'::bytea IN email) > 0"
            )
            .scalar::<i64>()
            .await
        })
        .await?;
    assert_eq!(plain, Some(0));
    let refused = a
        .scope(async || db::query!("UPDATE users SET name = 'Pen'::bytea").statement().await)
        .await;
    assert!(refused.unwrap_err().to_string().contains("check constraint"));

    Ok(())
}

// NOTE: ARCHITECTURE 4.1: an e-mail address is found and kept unique through its blind index.
#[laravel::test]
async fn the_blind_index_finds_an_address_and_keeps_it_unique(app: Application) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A", "pen@example.test").await?;
    let (b, _) = vereniging(&app, "B", "pen@example.test").await?;

    a.scope(async || {
        let index = User::index_of_email(a, "PEN@example.test").await?;
        let found = User::query()
            .filter(User::email_index.eq(index))
            .first_or_fail()
            .await?;
        assert_eq!(found.id, pen_a.id);

        Ok(())
    })
    .await?;
    let taken = a
        .scope(async || User::register(a, "Twin", "Pen@Example.test").await)
        .await;
    assert!(db::is_unique_violation(&taken.unwrap_err()));
    assert_ne!(
        User::index_of_email(a, "pen@example.test").await?,
        User::index_of_email(b, "pen@example.test").await?,
        "each vereniging has its own index key"
    );

    Ok(())
}

#[laravel::test]
async fn destroying_the_transit_key_makes_the_data_unreadable(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A", "pen@example.test").await?;
    let key = format!("transit/keys/vereniging-{a}");

    assert!(
        bao("POST", &format!("{key}/config"), json!({ "deletion_allowed": true }))
            .await?
            .successful()
    );
    assert!(bao("DELETE", &key, Value::Null).await?.successful());

    // A new scope is a new request, which unwraps the data key again.
    let read = app.scope(async || a.scope(async || pen.person().await).await).await;
    let error = read.unwrap_err();
    assert!(matches!(key_error(&error), Some(KeyError::Refused(_))), "{error:?}");

    Ok(())
}

fn without_openbao() -> Application {
    app::testing::configure()
        .with_envs([("OPENBAO_ADDR", "http://127.0.0.1:9")])
        .create()
}

#[laravel::test(app = without_openbao)]
async fn an_unreachable_key_service_fails_loud(_app: Application) -> laravel::Result<()> {
    let id: VerenigingId = serde_json::from_str("1").expect("an id");
    id.scope(async || {
        db::query!("INSERT INTO verenigingen (id, name) VALUES (current_vereniging(), 'A')")
            .insert()
            .await?;
        db::query!("INSERT INTO data_keys (wrapped) VALUES ('vault:v1:synthetic')")
            .insert()
            .await
    })
    .await?;
    let error = encryption::encrypt(id, "users/1/name", PEN.as_bytes())
        .await
        .unwrap_err();

    assert_eq!(error.status(), 503, "{error:?}");
    assert!(matches!(key_error(&error), Some(KeyError::Unreachable(_))), "{error:?}");
    assert_eq!(error.to_string(), "the key service cannot be reached");

    Ok(())
}

// NOTE: ASVS 5.0 16.2.5: no key, token or personal data in a log; reported errors are what an
// error tracker such as Sentry receives.
#[laravel::test]
async fn no_key_plaintext_or_token_reaches_a_log(app: Application) -> laravel::Result<()> {
    // NOTE: the log mailer writes each whole message to the log by design, so the invitation
    // goes to the fake; this test covers what OpenCash itself logs.
    let _mail = mail::fake();
    let (log, data_key) = capture(async {
        let (a, pen) = vereniging(&app, "A", "secret.person@example.test").await?;
        let wrapped = a
            .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
            .await?
            .expect("a data key");
        let reply = bao(
            "POST",
            &format!("transit/decrypt/vereniging-{a}"),
            json!({ "ciphertext": wrapped }),
        )
        .await?
        .json::<Value>()?;
        a.scope(async || pen.person().await).await?;
        let moved = encryption::decrypt(a, "users/0/name", &pen.name).await.unwrap_err();
        laravel::report(moved);

        Ok::<_, laravel::Error>(reply["data"]["plaintext"].as_str().expect("a data key").to_owned())
    })
    .await;
    let data_key = data_key?;
    let config = laravel::config();
    let token = &config.section::<OpenBao>().token;
    assert!(
        log.contains("does not decrypt"),
        "the log has the reported error: {log}"
    );
    for secret in [PEN, "secret.person@example.test", data_key.as_str(), token.as_str()] {
        assert!(!log.contains(secret), "the log holds a secret: {log}");
    }

    Ok(())
}

/// A periodic orphan token of `policies` alone, as the server's tokens are made.
pub(crate) async fn periodic_token(policies: &[&str]) -> laravel::Result<String> {
    let created = bao(
        "POST",
        "auth/token/create-orphan",
        json!({ "policies": policies, "no_default_policy": true, "period": "768h" }),
    )
    .await?;
    assert!(created.successful(), "{}", created.status());
    let reply: Value = created.json()?;

    Ok(reply["auth"]["client_token"].as_str().expect("a token").to_owned())
}

/// Writes the policy `name` from its file in `deploy/hetzner/openbao/root/etc/opencash/openbao/`.
pub(crate) async fn server_policy(name: &str) -> laravel::Result<()> {
    let path = format!(
        "{}/deploy/hetzner/openbao/root/etc/opencash/openbao/{name}.hcl",
        env!("CARGO_MANIFEST_DIR")
    );
    let policy = std::fs::read_to_string(path)?;
    let written = bao("POST", &format!("sys/policies/acl/{name}"), json!({ "policy": policy })).await?;
    assert!(written.successful(), "{}", written.status());

    Ok(())
}

// NOTE: #809 and ASVS 5.0 13.3.2: the server's policies, as written: the app's token makes and uses a
// vereniging's key but cannot delete it; only the deletion token can, and it can do nothing else.
#[laravel::test]
async fn only_the_deletion_token_deletes_a_key(_app: Application) -> laravel::Result<()> {
    server_policy("opencash-app").await?;
    server_policy("opencash-key-delete").await?;
    let app_token = periodic_token(&["opencash-app"]).await?;
    let deletion_token = periodic_token(&["opencash-key-delete"]).await?;
    let config = laravel::config();
    let address = &config.section::<OpenBao>().address;
    let key = format!("{address}/v1/transit/keys/vereniging-{}", super::database::unique_id());
    let as_token = async |token: &str, method: &str, url: &str, body: Value| -> laravel::Result<u16> {
        let request = match method {
            "DELETE" => client::delete(url),
            _ => client::post(url).json(body),
        };
        Ok(request.token(token).await?.status().as_u16())
    };

    let made = as_token(&app_token, "POST", &key, json!({ "type": "aes256-gcm96" })).await?;
    assert!((200..300).contains(&made), "{made}");
    let allow = json!({ "deletion_allowed": "true" });
    let config_url = format!("{key}/config");
    assert_eq!(as_token(&app_token, "POST", &config_url, allow.clone()).await?, 403);
    assert_eq!(as_token(&app_token, "DELETE", &key, json!({})).await?, 403);
    let decrypt = key.replace("/keys/", "/decrypt/");
    assert_eq!(
        as_token(
            &deletion_token,
            "POST",
            &decrypt,
            json!({ "ciphertext": "vault:v1:AAAA" })
        )
        .await?,
        403,
        "the deletion token reads nothing"
    );
    let allowed = as_token(&deletion_token, "POST", &config_url, allow).await?;
    assert!((200..300).contains(&allowed), "{allowed}");
    assert_eq!(as_token(&deletion_token, "DELETE", &key, json!({})).await?, 204);
    assert_eq!(
        bao("GET", &key.replace(&format!("{address}/v1/"), ""), json!({}))
            .await?
            .status()
            .as_u16(),
        404
    );
    encryption::renew_token(address, &deletion_token).await?;

    Ok(())
}

// NOTE: #1394 and #1435: under the server's policies the app's token makes the `signup-contacts`
// key twice without harm and seals a contact; only the admin's token opens it.
#[laravel::test]
async fn the_app_token_seals_a_signup_contact_and_the_admin_token_opens_it(_app: Application) -> laravel::Result<()> {
    server_policy("opencash-app").await?;
    server_policy("opencash-admin").await?;
    server_policy("opencash-key-delete").await?;
    let app_token = periodic_token(&["opencash-app"]).await?;
    let admin_token = periodic_token(&["opencash-admin"]).await?;
    let deletion_token = periodic_token(&["opencash-key-delete"]).await?;
    for _ in 0..2 {
        let (made, _) = transit(&app_token, "keys/signup-contacts", json!({ "type": "aes256-gcm96" })).await?;
        assert!((200..300).contains(&made), "{made}");
    }
    let plaintext = BASE64_STANDARD.encode(b"{}");
    let (sealed, reply) = transit(&app_token, "encrypt/signup-contacts", json!({ "plaintext": plaintext })).await?;
    assert_eq!(sealed, 200);
    let ciphertext = json!({ "ciphertext": reply["data"]["ciphertext"] });
    let (opened, reply) = transit(&admin_token, "decrypt/signup-contacts", ciphertext.clone()).await?;
    assert_eq!(opened, 200);
    assert_eq!(reply["data"]["plaintext"], plaintext);
    for token in [&app_token, &deletion_token] {
        let (refused, _) = transit(token, "decrypt/signup-contacts", ciphertext.clone()).await?;
        assert_eq!(refused, 403);
    }

    Ok(())
}

/// Posts to the Transit engine of the test server with `token`, and returns the status and the body.
async fn transit(token: &str, path: &str, body: Value) -> laravel::Result<(u16, Value)> {
    let address = laravel::config().section::<OpenBao>().address.clone();
    let response = client::post(format!("{address}/v1/transit/{path}"))
        .json(body)
        .token(token)
        .await?;
    let status = response.status().as_u16();

    Ok((status, response.json::<Value>().unwrap_or(Value::Null)))
}

// NOTE: OWASP ASVS 5.0 13.2.2 and #1435: the admin's token reaches no vereniging's key, and an
// admin request sends every Transit call with it, so an admin handler unwraps no data key.
#[laravel::test]
async fn an_admin_request_reaches_no_key_of_a_vereniging(app: Application) -> laravel::Result<()> {
    server_policy("opencash-admin").await?;
    let admin_token = periodic_token(&["opencash-admin"]).await?;
    let (a, _) = vereniging(&app, "A", "pen@example.test").await?;
    let wrapped = a
        .scope(async || db::query!("SELECT wrapped FROM data_keys").scalar::<String>().await)
        .await?
        .expect("A has a data key");
    let (unwrapped, _) = transit(
        &admin_token,
        &format!("decrypt/vereniging-{a}"),
        json!({ "ciphertext": wrapped }),
    )
    .await?;
    assert_eq!(unwrapped, 403);
    let (made, _) = transit(
        &admin_token,
        &format!("datakey/wrapped/vereniging-{a}"),
        json!({ "bits": 512 }),
    )
    .await?;
    assert_eq!(made, 403);
    encryption::renew_token(&laravel::config().section::<OpenBao>().address, &admin_token).await?;

    // Nothing in this test unwrapped A's data key yet, so sealing a value asks OpenBao for it.
    let error = encryption::as_admin(a.scope(async || encryption::encrypt(a, "test", b"synthetic").await))
        .await
        .unwrap_err();
    assert!(matches!(key_error(&error), Some(KeyError::Refused(403))), "{error:?}");

    Ok(())
}

// NOTE: OpenBao 2.7 Transit API, "Read key": the app's token reads a key's metadata, never the key,
// and a missing key answers 404, which the anchors run reads as gone (#1435).
#[laravel::test]
async fn the_app_token_tells_a_kept_key_from_a_deleted_one(app: Application) -> laravel::Result<()> {
    server_policy("opencash-app").await?;
    let app_token = periodic_token(&["opencash-app"]).await?;
    let (a, _) = vereniging(&app, "A", "pen@example.test").await?;
    let address = laravel::config().section::<OpenBao>().address.clone();
    let read = client::get(format!("{address}/v1/transit/keys/vereniging-{a}"))
        .token(&app_token)
        .await?;
    assert_eq!(read.status().as_u16(), 200);
    let metadata: Value = read.json()?;
    let keys = metadata["data"]["keys"].as_object().expect("the key versions");
    assert!(
        keys.values().all(Value::is_number),
        "a version shows its creation time only"
    );

    assert!(encryption::key_exists(a).await?);
    encryption::delete_key(a).await?;
    assert!(!encryption::key_exists(a).await?);

    Ok(())
}

// NOTE: OpenBao 2.7 Token auth API, POST /auth/token/renew-self; without the default policy a
// token renews only where its own policy grants `update` on that path.
#[laravel::test]
async fn the_app_renews_its_periodic_token(_app: Application) -> laravel::Result<()> {
    let policy = r#"path "auth/token/renew-self" { capabilities = ["update"] }"#;
    let written = bao("POST", "sys/policies/acl/opencash-renew", json!({ "policy": policy })).await?;
    assert!(written.successful(), "{}", written.status());
    let token = periodic_token(&["opencash-renew"]).await?;
    let config = laravel::config();

    encryption::renew_token(&config.section::<OpenBao>().address, &token).await?;

    Ok(())
}

#[laravel::test]
async fn a_refused_renewal_fails_loud(_app: Application) -> laravel::Result<()> {
    // An empty policy list would inherit the creating root token's policies.
    let policy = r#"path "transit/keys/vereniging-none" { capabilities = ["read"] }"#;
    let written = bao(
        "POST",
        "sys/policies/acl/opencash-no-renew",
        json!({ "policy": policy }),
    )
    .await?;
    assert!(written.successful(), "{}", written.status());
    let token = periodic_token(&["opencash-no-renew"]).await?;
    let config = laravel::config();

    let error = encryption::renew_token(&config.section::<OpenBao>().address, &token)
        .await
        .unwrap_err();

    assert!(matches!(key_error(&error), Some(KeyError::Refused(403))), "{error:?}");
    Ok(())
}

// NOTE: NIST SP 800-38D; laravel-rust 0.4 encryption.md, "Configuration": cookies and sessions use
// AES-256-CBC unless APP_CIPHER names another cipher.
#[laravel::test]
async fn cookies_and_sessions_are_encrypted_with_aes_256_gcm(app: Application) {
    assert_eq!(laravel::config().app.cipher, Cipher::Aes256Gcm);
    let payload = app
        .encrypter()
        .expect("the test key")
        .encrypt_string(PEN)
        .expect("encrypted");
    let decoded = BASE64_STANDARD.decode(payload).expect("base64");
    let fields: Value = serde_json::from_slice(&decoded).expect("a JSON payload");
    assert_eq!(fields["mac"], "", "GCM carries its tag, never a CBC MAC");
    assert!(fields["tag"].as_str().is_some_and(|tag| !tag.is_empty()), "{fields}");
}

#[test]
#[should_panic(expected = "APP_CIPHER must be AES-256-GCM")]
fn the_app_refuses_any_other_cipher() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_CIPHER", "AES-256-CBC"),
            ("OPENBAO_ADDR", "https://openbao.example.test:8200"),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create();
}

// NOTE: ASVS 5.0 12.3.1 and 12.3.3: the key service is reached over TLS, except over loopback on a
// developer's machine or in the test suite.
#[test]
fn the_key_service_address_must_be_https_outside_loopback() {
    let cases = [
        ("https://openbao.example.test:8200", Environment::Production, true),
        ("HTTPS://127.0.0.1:8200", Environment::Production, true),
        ("http://127.0.0.1:8200", Environment::Local, true),
        ("http://127.0.0.2:8200/", Environment::Testing, true),
        ("http://[::1]:8200", Environment::Testing, true),
        ("http://127.0.0.1:8200", Environment::Production, false),
        ("http://127.0.0.1:8200", Environment::Staging, false),
        ("http://openbao.example.test:8200", Environment::Local, false),
        ("http://localhost:8200", Environment::Local, false),
        ("http://127.0.0.1.example.test:8200", Environment::Local, false),
        ("http://127.0.0.1@openbao.example.test:8200", Environment::Local, false),
        ("http://[2001:db8::1]:8200", Environment::Local, false),
        ("ftp://127.0.0.1:8200", Environment::Local, false),
        ("127.0.0.1:8200", Environment::Local, false),
    ];
    for (address, environment, allowed) in cases {
        assert_eq!(
            OpenBao::reachable_safely(address, &environment),
            allowed,
            "{address} under {environment:?}"
        );
    }
}

/// Starts the application in `environment` with `address` as OPENBAO_ADDR; it never connects.
fn start_with_openbao_at(environment: &str, address: &str) -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", environment),
            (
                "DB_REKEY_URL",
                "postgres://opencash_rekey@db.example.test/opencash?sslmode=verify-full",
            ),
            (
                "DB_ADMIN_URL",
                "postgres://opencash_admin@db.example.test/opencash?sslmode=verify-full",
            ),
            ("ADMIN_HOST", "admin.example.test"),
            ("SITE_URL", "https://example.test"),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
            ("OPENBAO_ADDR", address),
            ("OPENBAO_TOKEN", "t"),
        ])
        .create()
}

#[test]
#[should_panic(expected = "OPENBAO_ADDR must be https")]
fn a_server_refuses_plain_http_to_the_key_service_even_on_loopback() {
    start_with_openbao_at("production", "http://127.0.0.1:8200");
}

#[test]
#[should_panic(expected = "OPENBAO_ADDR must be https")]
fn a_local_app_refuses_plain_http_to_another_host() {
    start_with_openbao_at("local", "http://openbao.example.test:8200");
}

#[test]
fn a_local_app_reaches_a_loopback_key_service_over_plain_http() {
    let app = start_with_openbao_at("local", "http://127.0.0.1:8200");
    assert_eq!(app.config().section::<OpenBao>().address, "http://127.0.0.1:8200");
}

#[test]
fn a_test_run_refuses_an_openbao_it_does_not_throw_away() {
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "encryption::each_vereniging_unwraps_only_its_own_data_key",
            "--exact",
            "--test-threads=1",
        ])
        .env_remove("OPENBAO_THROWAWAY_ADDR")
        .output()
        .unwrap();

    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stdout).contains("the tests leave a Transit key per vereniging"));
}

// NOTE: OWASP ASVS 5.0 15.2.2: an OpenBao answer past the cap is never read whole.
#[laravel::test]
async fn an_oversized_key_service_answer_fails_loud(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "openbao.test/*",
        client::response().status(200).body(" ".repeat(65 * 1024)),
    );
    let error = encryption::renew_token("https://openbao.test", "synthetic")
        .await
        .unwrap_err();

    assert_eq!(error.status(), 503, "{error:?}");
    assert!(matches!(key_error(&error), Some(KeyError::Unreachable(_))), "{error:?}");

    Ok(())
}
