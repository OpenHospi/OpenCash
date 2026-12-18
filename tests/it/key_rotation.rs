// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::BTreeMap;

use app::config::database::REKEY_CONNECTION;
use app::encryption::rotation::{ENCRYPTED, ReplaceDataKey};
use app::encryption::{self, KeyError};
use app::http::handlers::language::Locale;
use app::models::{
    AuditAction, AuditRecord, Begroting, Boekjaar, Declaratie, Document, JournalEntry, RecurringBooking, User,
    Vereniging, VerenigingId,
};
use laravel::db::{self, col};
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use super::bank_import::{iban, number};
use super::database::with_own_database;
use super::documents::{photo, session, stored as files};
use super::encryption::{bao, vereniging};
use super::journal::{ON, SOURCE, zaalhuur};

/// Every encrypted value of the vereniging, by its record, as ciphertext and plaintext.
type Values = BTreeMap<String, (Vec<u8>, Vec<u8>)>;

async fn values(vereniging: VerenigingId) -> laravel::Result<Values> {
    let mut values = Values::new();
    for &(table, column) in ENCRYPTED {
        let rows = vereniging
            .scope(async || {
                db::table(table)
                    .select(["id", column])
                    .filter(col(column).is_not_null())
                    .get::<(i64, Vec<u8>)>()
                    .await
            })
            .await?;
        for (id, sealed) in rows {
            let record = format!("{table}/{id}/{column}");
            let opened = encryption::decrypt(vereniging, &record, &sealed).await?;
            values.insert(record, (sealed, opened));
        }
    }

    Ok(values)
}

async fn stored(vereniging: VerenigingId) -> laravel::Result<(String, Option<String>)> {
    vereniging
        .scope(async || {
            db::query!("SELECT wrapped, retiring FROM data_keys")
                .select_one_as::<(String, Option<String>)>()
                .await
        })
        .await?
        .ok_or_else(|| KeyError::Missing.into())
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .filter(AuditRecord::actor_id.is_null())
                .count()
                .await
        })
        .await
}

/// Runs one attempt of the replacement job, the first run or the finishing one.
async fn replace(app: &Application, vereniging: VerenigingId, finish: bool) {
    app.job(ReplaceDataKey { vereniging, finish }).await.assert_succeeded();
}

/// A vereniging with a btw-id, a member who chose a language, the kostenplaats Algemeen, a posted
/// entry and a receipt linked to it, whose files sit in the returned fake storage.
async fn with_data(app: &Application) -> laravel::Result<(VerenigingId, User, FakeDisk)> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(app, "A", "pen@example.test").await?;
    let entry = a
        .scope(async || {
            pen.clone().choose_language(Locale::En).await?;
            // An adopted begroting, whose name a new key still re-encrypts.
            let boekjaar = Boekjaar::query().first_or_fail().await?.id;
            Begroting::add(&pen, boekjaar, "Begroting", Some(ON)).await?;
            Vereniging::set_btw_id(&pen, Some("NL123456789B01")).await?;
            JournalEntry::post(&pen, SOURCE, zaalhuur(ON, 1_000).await?).await
        })
        .await?;
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(photo(), "bon-zaalhuur.png"))
        .await
        .assert_redirect();
    a.scope(async || {
        let document = Document::query().first_or_fail().await?;
        Document::link(&pen, document.id, entry.id).await
    })
    .await?;
    // A recurring rent from a counterparty's IBAN: its form, IBAN and IBAN index change with the key.
    let (bank, rent) = (number(a, "1100").await?, number(a, "4300").await?);
    app.post("/boekingen/terugkerend")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "kind": "uit", "date": ON.to_string(), "description": "Huur opslag", "from": bank,
            "lines": [{ "account": rent, "cents": "25000" }], "interval": "monthly", "iban": iban(9),
        }))
        .await
        .assert_redirect_to("/boekingen/terugkerend");

    Ok((a, pen, disk))
}

/// Opens every value and finds the user by the e-mail index, in a fresh scope that unwraps the
/// keys again, as the next request does.
async fn assert_readable(app: &Application, a: VerenigingId, pen: &User, before: &Values) -> laravel::Result<Values> {
    let after = app.scope(async || values(a).await).await?;
    assert_eq!(after.keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>());
    for (record, (_, opened)) in &after {
        assert_eq!(opened, &before[record].1, "{record} decrypts to what it held");
    }
    let found = app
        .scope(async || {
            let index = User::index_of_email(a, "PEN@example.test").await?;
            a.scope(async || User::query().filter(User::email_index.eq(index)).first_or_fail().await)
                .await
        })
        .await?;
    assert_eq!(found.id, pen.id, "the e-mail index finds its row");

    Ok(after)
}

// NOTE: OWASP Key Management Cheat Sheet, "Cryptoperiods and Rotation": a new key version
// rewraps the data key and leaves it, and so every field, unchanged.
#[laravel::test]
async fn rotating_the_transit_key_rewraps_the_data_key_and_every_field_stays_readable(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen, _disk) = with_data(&app).await?;
    let before = values(a).await?;
    let (old, _) = stored(a).await?;

    app.command_args(["keys:rotate", &a.to_string()])
        .await
        .assert_successful();

    let (wrapped, retiring) = stored(a).await?;
    assert!(old.starts_with("vault:v1:"), "{old}");
    assert!(
        wrapped.starts_with("vault:v2:"),
        "the data key is wrapped by the new version"
    );
    assert_eq!(retiring, None);
    let after = assert_readable(&app, a, &pen, &before).await?;
    for (record, (sealed, _)) in &after {
        assert_eq!(sealed, &before[record].0, "{record} is not re-encrypted");
    }
    let unwrapped = bao(
        "POST",
        &format!("transit/decrypt/vereniging-{a}"),
        json!({ "ciphertext": old }),
    )
    .await?;
    assert!(
        unwrapped.successful(),
        "a request that read the old wrapped key still unwraps it"
    );
    assert_eq!(audited(a, AuditAction::TransitKeyRotated).await?, 1);

    Ok(())
}

#[laravel::test]
async fn replacing_the_data_key_reencrypts_every_field_and_index(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "replacing_the_data_key_reencrypts_every_", 4, &[], async |app| {
        let (a, pen, disk) = with_data(app).await?;
        let (b, pen_b) = vereniging(app, "B", "pen@example.test").await?;
        app.scope(async || {
            let sealed =
                encryption::encrypt(a, &format!("verenigingen/{a}/role_address"), b"bestuur@example.test").await?;
            a.scope(async || {
                db::query!("UPDATE verenigingen SET role_address = {sealed} WHERE id = {a}")
                    .update()
                    .await
                    .map(drop)
            })
            .await
        })
        .await?;
        let before = values(a).await?;
        let files_before = files(&disk).await?;
        let receipt = a.scope(async || Document::query().first_or_fail().await).await?;
        let page = receipt.page(1).await?;
        let before_b = values(b).await?;
        let index = pen.email_index.clone();
        for table in [
            "users",
            "kostenplaatsen",
            "journal_entries",
            "documents",
            "begrotingen",
            "recurring_bookings",
        ] {
            assert!(
                before.keys().any(|record| record.starts_with(&format!("{table}/"))),
                "the test covers {table}"
            );
        }
        let (old, _) = stored(a).await?;
        let role_address = async || {
            a.scope(async || {
                db::query!("SELECT role_address FROM verenigingen WHERE id = {a}")
                    .scalar::<Vec<u8>>()
                    .await
            })
            .await
        };
        let address_before = role_address().await?;

        let queue = queue::fake();
        app.command_args(["keys:replace", &a.to_string()])
            .await
            .assert_successful();
        queue.assert_pushed::<ReplaceDataKey>();
        replace(app, a, false).await;
        app.travel(16.minutes());
        replace(app, a, true).await;

        let (wrapped, retiring) = stored(a).await?;
        assert_ne!(wrapped, old, "a new data key");
        assert_eq!(retiring, None, "the old data key is gone once every field left it");
        let after = assert_readable(app, a, &pen, &before).await?;
        for (record, (sealed, _)) in &after {
            assert_ne!(sealed, &before[record].0, "{record} is re-encrypted");
        }
        let address_after = role_address().await?;
        assert_ne!(address_after, address_before, "the role address is re-encrypted");
        let address = a.scope(async || Vereniging::find_or_fail(a).await).await?;
        assert_eq!(
            app.scope(async || address.decrypt_role_address().await)
                .await?
                .as_deref(),
            Some("bestuur@example.test")
        );
        let reindexed = a
            .scope(async || User::query().filter(User::id.eq(pen.id)).first_or_fail().await)
            .await?;
        assert_ne!(reindexed.email_index, index, "the e-mail index is rebuilt");
        let rent = a
            .scope(async || RecurringBooking::query().first_or_fail().await)
            .await?;
        let expected = app
            .scope(async || encryption::blind_index(a, "bank_lines.counterparty", iban(9).as_bytes()).await)
            .await?;
        assert_eq!(
            rent.iban_index,
            Some(expected),
            "the recurring booking's IBAN index is rebuilt"
        );
        let files_after = files(&disk).await?;
        assert_eq!(files_after.len(), files_before.len());
        for file in &files_after {
            assert!(!files_before.contains(file), "every stored file is re-encrypted");
        }
        let reread = app.scope(async || receipt.page(1).await).await?;
        assert_eq!(reread, page, "the receipt's page decrypts to what it held");
        // The old data key no longer opens anything: no field still depends on it.
        let moved_back = before.iter().find(|(record, _)| record.starts_with("users/"));
        let (record, (old_sealed, _)) = moved_back.expect("a user field");
        let refused = app
            .scope(async || encryption::decrypt(a, record, old_sealed).await)
            .await
            .unwrap_err();
        assert!(matches!(
            refused.downcast_ref::<KeyError>(),
            Some(KeyError::Undecryptable)
        ));

        let other = values(b).await?;
        assert_eq!(other, before_b, "another vereniging is untouched");
        assert_eq!(pen_b.person().await?.email, "pen@example.test");
        assert_eq!(audited(a, AuditAction::DataKeyReplacementStarted).await?, 1);
        assert_eq!(audited(a, AuditAction::DataKeyReplaced).await?, 1);
        assert!(audited(a, AuditAction::FieldsReencrypted).await? >= 1);
        assert_eq!(
            audited(a, AuditAction::EntryReencrypted).await?,
            1,
            "the posted entry's rewrite is audited, as the rekey user"
        );
        assert_eq!(audited(a, AuditAction::DocumentReencrypted).await?, 1);
        assert_eq!(audited(b, AuditAction::DataKeyReplaced).await?, 0);

        Ok(())
    })
    .await
}

// NOTE: a request that unwrapped the old key before the swap may still write under it; the
// finishing run moves that value too before the old key goes.
#[laravel::test]
async fn the_app_keeps_working_while_a_replacement_runs(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "the_app_keeps_working_while_a_replacemen", 4, &[], async |app| {
        let queue = queue::fake();
        let (a, pen, _disk) = with_data(app).await?;
        let before = values(a).await?;

        let straggler = app
            .scope(async || {
                // This request unwraps the old key first, as one does that runs during the swap.
                pen.person().await?;
                replace(app, a, false).await;
                a.scope(async || User::register(a, "Late", "late@example.test").await)
                    .await
            })
            .await?;
        queue.assert_pushed::<ReplaceDataKey>();
        let (_, retiring) = stored(a).await?;
        assert!(retiring.is_some(), "the old key stays while the replacement runs");
        let during = app.scope(async || values(a).await).await?;
        assert_eq!(
            during.len(),
            before.len() + 2,
            "every value decrypts, the straggler's too"
        );
        let late = app.scope(async || straggler.person().await).await?;
        assert_eq!(
            late.email, "late@example.test",
            "a value under the old key still decrypts"
        );

        // The first finishing pass moves the straggler and queues another; the next finds nothing.
        replace(app, a, true).await;
        assert!(
            stored(a).await?.1.is_some(),
            "a pass that moved a value keeps the old key"
        );
        app.travel(16.minutes());
        replace(app, a, true).await;
        queue.assert_pushed_times::<ReplaceDataKey>(2);

        let (_, retiring) = stored(a).await?;
        assert_eq!(retiring, None, "a clean pass drops the old key");
        let late = app.scope(async || straggler.person().await).await;
        assert!(
            late.is_err(),
            "the straggler's loaded row still holds the old ciphertext"
        );
        let reloaded = app
            .scope(async || a.scope(async || User::find(straggler.id).await).await)
            .await?
            .expect("the straggler");
        assert_eq!(
            app.scope(async || reloaded.person().await).await?.email,
            "late@example.test"
        );
        let index = app
            .scope(async || User::index_of_email(a, "late@example.test").await)
            .await?;
        assert_eq!(reloaded.email_index, index, "the straggler's index is rebuilt");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_stale_finishing_run_never_drops_a_key_a_later_swap_retires(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "a_stale_finishing_run_never_drops_a_key_", 4, &[], async |app| {
        let _queue = queue::fake();
        let (a, pen, _disk) = with_data(app).await?;
        let before = values(a).await?;
        replace(app, a, false).await;
        replace(app, a, true).await;
        assert!(
            stored(a).await?.1.is_some(),
            "the old key stays until the settle time passed"
        );
        app.travel(16.minutes());
        replace(app, a, true).await;
        assert_eq!(stored(a).await?.1, None);

        // A second replacement swaps again; a finishing run queued by an earlier chain runs at once.
        replace(app, a, false).await;
        replace(app, a, true).await;

        assert!(stored(a).await?.1.is_some(), "the fresh retiring key stays");
        assert_readable(app, a, &pen, &before).await?;

        Ok(())
    })
    .await
}

/// The issuer and `sub` a user signs in as, as `users.issuer_subject` holds them.
const SUBJECT: &[u8] = b"https://leden.example.test\n42";

#[laravel::test]
async fn an_address_stays_unique_while_a_replacement_runs(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "an_address_stays_unique_while_a_replacem", 4, &[], async |app| {
        let _queue = queue::fake();
        let (a, _, _disk) = with_data(app).await?;
        replace(app, a, false).await;
        // A row the pass has not reached yet still holds its index under the retiring key.
        let early = app
            .scope(async || {
                a.scope(async || {
                    let user = User::register(a, "Early", "early@example.test").await?;
                    let old = encryption::retiring_blind_index(a, "users.email", b"early@example.test")
                        .await?
                        .expect("a retiring key");
                    // An issuer subject sealed and indexed before the pass reaches the row.
                    let sealed = encryption::encrypt(a, &format!("users/{}/issuer_subject", user.id), SUBJECT).await?;
                    let old_subject = encryption::retiring_blind_index(a, "users.issuer_subject", SUBJECT)
                        .await?
                        .expect("a retiring key");
                    db::query!(
                        "UPDATE users SET email_index = {old}, issuer_subject = {sealed},
                         issuer_subject_index = {old_subject} WHERE id = {user.id}"
                    )
                    .update()
                    .await?;

                    Ok(user)
                })
                .await
            })
            .await?;

        let twin = app
            .scope(async || {
                a.scope(async || User::register(a, "Twin", "Early@Example.test").await)
                    .await
            })
            .await;
        assert_eq!(
            twin.unwrap_err().status(),
            409,
            "the address is taken under the retiring index"
        );
        replace(app, a, true).await;
        let index = app
            .scope(async || User::index_of_email(a, "early@example.test").await)
            .await?;
        let reindexed = a
            .scope(async || User::find(early.id).await)
            .await?
            .expect("the early user");
        assert_eq!(reindexed.email_index, index);
        let subject = app
            .scope(async || encryption::blind_index(a, "users.issuer_subject", SUBJECT).await)
            .await?;
        assert_eq!(reindexed.issuer_subject_index, Some(subject));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn every_bytea_column_is_encrypted_or_known(_app: Application) -> laravel::Result<()> {
    let not_encrypted = [
        ("audit_records", "hash"),
        ("bank_accounts", "iban_index"),
        ("bank_lines", "counterparty_index"),
        ("bank_lines", "line_key"),
        ("declaraties", "iban_index"),
        ("known_devices", "hash"),
        ("mollie_codings", "recognition"),
        ("mollie_transactions", "recognition"),
        ("recurring_bookings", "iban_index"),
        ("passkeys", "credential"),
        ("recovery_codes", "hash"),
        ("users", "email_index"),
        ("users", "issuer_iban_index"),
        ("users", "issuer_subject_index"),
        // Under OpenBao's own `sign-in-lookup` key, which no data key replacement touches.
        ("users", "sign_in_index"),
        // Re-encrypted on its own, as the vereniging's row has no vereniging_id.
    ];
    let columns = db::query!(
        "SELECT table_name::text, column_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND data_type = 'bytea' ORDER BY 1, 2"
    )
    .select_as::<(String, String)>()
    .await?;

    for (table, column) in &columns {
        let pair = (table.as_str(), column.as_str());
        assert!(
            ENCRYPTED.contains(&pair) || not_encrypted.contains(&pair),
            "{table}.{column} is neither re-encrypted by ReplaceDataKey nor known as not encrypted"
        );
    }
    for &pair in ENCRYPTED {
        assert!(
            columns
                .iter()
                .any(|(table, column)| (table.as_str(), column.as_str()) == pair),
            "{pair:?} exists"
        );
    }

    Ok(())
}

// NOTE: reliability.md, posted entries are immutable: the app's own user rewrites no ciphertext of a
// posted entry or a linked document, whatever its session sets.
#[laravel::test]
async fn the_app_user_rewrites_no_posted_ciphertext(app: Application) -> laravel::Result<()> {
    let (a, _, _disk) = with_data(&app).await?;
    for (statement, refusal) in [
        (
            "UPDATE journal_entries SET description = description || '\\x00'::bytea",
            "never change",
        ),
        (
            "SELECT set_config('opencash.reencrypting', 'on', true);
             UPDATE journal_entries SET description = description || '\\x00'::bytea",
            "never change",
        ),
        ("UPDATE journal_entries SET booked_on = booked_on + 1", "never change"),
        ("UPDATE journal_entries SET reason = description", "never change"),
        ("UPDATE documents SET name = name || '\\x00'::bytea", "is kept"),
        ("SET LOCAL ROLE opencash_rekey", "permission denied"),
    ] {
        let refused = a
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains(refusal), "{statement}: {refused}");
    }

    Ok(())
}

/// Runs `statement` in the vereniging as the rekey user and returns its error, if any.
async fn as_rekey(vereniging: VerenigingId, statement: &'static str) -> Option<String> {
    db::using_connection(REKEY_CONNECTION, async {
        vereniging
            .scope(async || db::transaction(async |tx| tx.query(statement).unprepared().await.map(drop)).await)
            .await
    })
    .await
    .err()
    .map(|error| error.to_string())
}

#[laravel::test]
async fn the_rekey_user_rewrites_ciphertext_and_nothing_else(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "the_rekey_user_rewrites", 4, &[], async |app| {
        let (a, _, _disk) = with_data(app).await?;

        assert_eq!(
            as_rekey(
                a,
                "UPDATE journal_entries SET description = description || '\\x00'::bytea"
            )
            .await,
            None
        );
        assert_eq!(
            as_rekey(a, "UPDATE documents SET name = name || '\\x00'::bytea").await,
            None
        );
        for (statement, refusal) in [
            (
                "UPDATE journal_entries SET booked_on = booked_on + 1",
                "permission denied",
            ),
            (
                "UPDATE journal_entries SET reason = description WHERE reason IS NULL",
                "never change",
            ),
            ("UPDATE documents SET pages = pages + 1", "permission denied"),
            ("UPDATE users SET name = name", "permission denied"),
            ("SELECT wrapped FROM data_keys", "permission denied"),
            ("SELECT amount FROM journal_lines", "permission denied"),
            ("DELETE FROM journal_entries", "permission denied"),
            ("UPDATE audit_records SET source = 'x'", "permission denied"),
            (
                "INSERT INTO audit_records (action, subject_id) VALUES ('data_key_replaced', 1)",
                "only its own re-encryptions",
            ),
            (
                "INSERT INTO audit_records (actor_id, action, subject_id) VALUES (1, 'entry_reencrypted', 1)",
                "only its own re-encryptions",
            ),
        ] {
            let refused = as_rekey(a, statement).await.expect("refused");
            assert!(refused.contains(refusal), "{statement}: {refused}");
        }

        // Row-level security holds for the rekey user: another vereniging's rows stay out of reach.
        let b = vereniging(app, "B", "pen@example.test").await?.0;
        let reached = db::using_connection(REKEY_CONNECTION, async {
            let other = a
                .scope(async || {
                    db::query!("UPDATE journal_entries SET description = description WHERE vereniging_id = {b}")
                        .update()
                        .await
                })
                .await?;
            let unscoped = db::query!("SELECT count(*) FROM journal_entries")
                .scalar::<i64>()
                .await?;

            Ok::<_, laravel::Error>((other, unscoped))
        })
        .await?;
        assert_eq!(reached, (0, Some(0)));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_rekey_user_holds_only_its_grants(_app: Application) -> laravel::Result<()> {
    let granted = db::query!(
        "SELECT c.relname || '.' || a.attname || ':' || p.privilege
         FROM pg_class c
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
         CROSS JOIN unnest(ARRAY['SELECT', 'INSERT', 'UPDATE']) AS p(privilege)
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
           AND has_column_privilege('opencash_rekey', c.oid, a.attnum, p.privilege)
           AND NOT (c.relname = 'audit_records' AND p.privilege = 'SELECT')
         ORDER BY 1"
    )
    .select_as::<String>()
    .await?;
    let deletes = db::query!(
        "SELECT count(*) FROM pg_class c
         WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p')
           AND has_table_privilege('opencash_rekey', c.oid, 'DELETE, TRUNCATE')"
    )
    .scalar::<i64>()
    .await?;

    assert_eq!(
        granted,
        [
            "assets.id:SELECT",
            "assets.name:SELECT",
            "assets.name:UPDATE",
            "assets.vereniging_id:SELECT",
            "audit_records.action:INSERT",
            "audit_records.actor_id:INSERT",
            "audit_records.source:INSERT",
            "audit_records.subject_id:INSERT",
            "bank_lines.counterparty_index:SELECT",
            "bank_lines.counterparty_index:UPDATE",
            "bank_lines.details:SELECT",
            "bank_lines.details:UPDATE",
            "bank_lines.id:SELECT",
            "bank_lines.line_key:SELECT",
            "bank_lines.line_key:UPDATE",
            "bank_lines.vereniging_id:SELECT",
            "declaraties.description:SELECT",
            "declaraties.description:UPDATE",
            "declaraties.holder:SELECT",
            "declaraties.holder:UPDATE",
            "declaraties.iban:SELECT",
            "declaraties.iban:UPDATE",
            "declaraties.iban_index:SELECT",
            "declaraties.iban_index:UPDATE",
            "declaraties.id:SELECT",
            "declaraties.late_reason:SELECT",
            "declaraties.late_reason:UPDATE",
            "declaraties.reason:SELECT",
            "declaraties.reason:UPDATE",
            "declaraties.vereniging_id:SELECT",
            "documents.counterparty:SELECT",
            "documents.counterparty:UPDATE",
            "documents.id:SELECT",
            "documents.name:SELECT",
            "documents.name:UPDATE",
            "documents.vereniging_id:SELECT",
            "journal_entries.description:SELECT",
            "journal_entries.description:UPDATE",
            "journal_entries.id:SELECT",
            "journal_entries.reason:SELECT",
            "journal_entries.reason:UPDATE",
            "journal_entries.vereniging_id:SELECT",
        ]
    );
    assert_eq!(deletes, Some(0));
    let (member, create, definer) = db::query!(
        "SELECT pg_has_role('opencash', 'opencash_rekey', 'MEMBER'),
                has_schema_privilege('opencash_rekey', 'public', 'CREATE'),
                (SELECT prosecdef AND proconfig = ARRAY['search_path=public, pg_temp']
                   FROM pg_proc WHERE proname = 'audit_records_chain')"
    )
    .select_one_as::<(bool, bool, bool)>()
    .await?
    .expect("a row");
    assert!(!member, "the app's user cannot become the rekey user");
    assert!(!create, "the rekey user creates nothing");
    assert!(definer, "the audit chain runs as its owner, with a fixed search path");

    Ok(())
}

#[laravel::test]
async fn a_replacement_fails_closed_on_a_value_no_key_opens(app: Application) -> laravel::Result<()> {
    let (a, pen, _disk) = with_data(&app).await?;
    // 255 - b never equals b, so the byte always changes. A fixed byte left the value whole when it
    // already held that byte, and the job went on to the posted entries, which only the rekey
    // connection reaches, on a database `refresh_database` never migrates.
    a.scope(async || {
        db::query!("UPDATE users SET name = set_byte(name, 19, 255 - get_byte(name, 19)) WHERE id = {pen.id}")
            .update()
            .await
    })
    .await?;

    let failed = ReplaceDataKey {
        vereniging: a,
        finish: false,
    }
    .dispatch_sync()
    .await
    .unwrap_err();

    assert!(
        matches!(failed.downcast_ref::<KeyError>(), Some(KeyError::Undecryptable)),
        "{failed:?}"
    );
    assert!(
        stored(a).await?.1.is_some(),
        "the old key stays, so nothing becomes unreadable"
    );

    Ok(())
}

// NOTE: a declaratie's IBAN index finds the bank line that repays it, so a new key rebuilds it
// under the same field as the bank line's counterparty index.
#[laravel::test]
async fn replacing_the_data_key_rebuilds_the_declaratie_iban_index(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "replacing_the_data_key_rebuilds_the_decl", 4, &[], async |app| {
        let _disk = storage::fake("local")?;
        let (a, pen) = vereniging(app, "A", "pen@example.test").await?;
        let iban = super::bank_import::iban(7);
        app.post("/declaraties")
            .acting_as(&pen)
            .with_session(session(a))
            .form([
                ("date", "2026-10-05"),
                ("cents", "3495"),
                ("description", "Boodschappen borrel"),
                ("iban", iban.as_str()),
                ("holder", "Pen"),
                ("late_reason", "Bon pas later gevonden"),
            ])
            .attach("receipt", Attachment::from_data(photo(), "bon.png"))
            .await
            .assert_redirect();
        let before = a.scope(async || Declaratie::query().first_or_fail().await).await?;
        // A member's rejected declaratie carries a reason, which the rekey user rewrites too.
        let lid = a
            .scope(async || User::register(a, "Lid", "lid@example.test").await)
            .await?;
        app.post("/declaraties")
            .acting_as(&lid)
            .with_session(session(a))
            .form([
                ("date", "2026-10-05"),
                ("cents", "1250"),
                ("description", "Taart"),
                ("iban", iban.as_str()),
                ("holder", "Lid"),
                ("late_reason", "Bon pas later gevonden"),
            ])
            .attach("receipt", Attachment::from_data(photo(), "bon.png"))
            .await
            .assert_redirect();
        let rejected = a
            .scope(async || {
                Declaratie::query()
                    .order_by(Declaratie::id.desc())
                    .first_or_fail()
                    .await
            })
            .await?;
        app.post(format!("/declaraties/{}/afwijzing", rejected.id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "reason": "Geen bon" }))
            .await
            .assert_redirect();
        let rejected = a
            .scope(async || {
                Declaratie::query()
                    .filter(Declaratie::id.eq(rejected.id))
                    .first_or_fail()
                    .await
            })
            .await?;

        let _queue = queue::fake();
        replace(app, a, false).await;
        app.travel(16.minutes());
        replace(app, a, true).await;

        let after = app
            .scope(async || a.scope(async || Declaratie::query().first_or_fail().await).await)
            .await?;
        assert_ne!(after.iban_index, before.iban_index, "the IBAN index is rebuilt");
        let expected = app
            .scope(async || encryption::blind_index(a, "bank_lines.counterparty", iban.as_bytes()).await)
            .await?;
        assert_eq!(after.iban_index, Some(expected), "under the bank line's field");
        assert_ne!(after.iban, before.iban, "the IBAN is re-encrypted");
        let payee = app.scope(async || after.payee().await).await?.expect("a payee");
        assert_eq!(payee.iban, iban);
        let reasoned = app
            .scope(async || {
                a.scope(async || {
                    Declaratie::query()
                        .filter(Declaratie::id.eq(rejected.id))
                        .first_or_fail()
                        .await
                })
                .await
            })
            .await?;
        assert_ne!(reasoned.reason, rejected.reason, "the reason is re-encrypted");
        let reason = app.scope(async || reasoned.decrypt_reason().await).await?;
        assert_eq!(reason.as_deref(), Some("Geen bon"));

        Ok(())
    })
    .await
}
