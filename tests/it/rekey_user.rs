// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Who may rewrite ciphertext: every bytea column is encrypted or known, the app's own user
//! rewrites no posted ciphertext, and the rekey user holds only the grants a replacement needs.

use app::config::database::REKEY_CONNECTION;
use app::encryption::rotation::ENCRYPTED;
use app::models::VerenigingId;
use laravel::db;
use laravel::testing::prelude::*;

use super::database::with_own_database;
use super::encryption::vereniging;
use super::key_rotation::with_data;

#[laravel::test]
async fn every_bytea_column_is_encrypted_or_known(_app: Application) -> laravel::Result<()> {
    let not_encrypted = [
        ("agreement_acceptances", "sha256"),
        ("bank_accounts", "iban_index"),
        ("bank_foreign_lines", "key_index"),
        ("bank_lines", "counterparty_index"),
        ("bank_lines", "line_key"),
        // The SHA-256 of a random URL token, which holds no data of the vereniging.
        ("congressus_webhooks", "token_hash"),
        ("declaraties", "iban_index"),
        ("documents", "invoice_key_index"),
        ("known_devices", "hash"),
        // The SHA-256 of a redirect URI, a random code or a random token (RFC 6749 10.3, 10.5).
        ("mcp_grants", "code_hash"),
        ("mcp_grants", "redirect_uri_hash"),
        ("mcp_tokens", "token_hash"),
        // The SHA-256 of a client's idempotency key and of a whole tool call's arguments, to match a
        // retry; neither is read back.
        ("mcp_writes", "arguments_hash"),
        ("mcp_writes", "key_hash"),
        ("mollie_codings", "recognition"),
        ("mollie_transactions", "recognition"),
        ("recurring_bookings", "iban_index"),
        ("relaties", "congressus_member_index"),
        ("relaties", "iban_index"),
        ("passkeys", "credential"),
        ("recovery_codes", "hash"),
        // Under OpenBao's own `sign-in-lookup` key, as `users.sign_in_index` (#1264).
        ("signups", "role_address_index"),
        ("users", "congressus_member_index"),
        ("users", "email_index"),
        ("users", "issuer_iban_index"),
        ("users", "issuer_subject_index"),
        // Under OpenBao's own `sign-in-lookup` key, which no data key replacement touches.
        ("users", "sign_in_index"),
        // A logo is public brand, and the team reviews it without the vereniging's key (#992).
        ("vereniging_logos", "image"),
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
            (
                "UPDATE documents SET stored_bytes = stored_bytes + 1",
                "permission denied",
            ),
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
                "INSERT INTO audit_records (actor_id, action, subject_id) VALUES (1, 'fields_reencrypted', 1)",
                "only its own re-encryptions",
            ),
            (
                "INSERT INTO audit_records (action, subject_id) VALUES ('entry_reencrypted', 1)",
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
            // The model writes the column with every record; the rekey job leaves it empty.
            "audit_records.mcp_grant_id:INSERT",
            "audit_records.source:INSERT",
            "audit_records.subject_id:INSERT",
            "bank_foreign_lines.details:SELECT",
            "bank_foreign_lines.details:UPDATE",
            "bank_foreign_lines.id:SELECT",
            "bank_foreign_lines.key:SELECT",
            "bank_foreign_lines.key:UPDATE",
            "bank_foreign_lines.key_index:SELECT",
            "bank_foreign_lines.key_index:UPDATE",
            "bank_foreign_lines.vereniging_id:SELECT",
            "bank_lines.bank_changes:SELECT",
            "bank_lines.bank_changes:UPDATE",
            "bank_lines.counterparty_index:SELECT",
            "bank_lines.counterparty_index:UPDATE",
            "bank_lines.details:SELECT",
            "bank_lines.details:UPDATE",
            "bank_lines.id:SELECT",
            "bank_lines.line_key:SELECT",
            "bank_lines.line_key:UPDATE",
            "bank_lines.vereniging_id:SELECT",
            "congressus_invoices.details:SELECT",
            "congressus_invoices.details:UPDATE",
            "congressus_invoices.id:SELECT",
            "congressus_invoices.vereniging_id:SELECT",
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
            "documents.invoice_key:SELECT",
            "documents.invoice_key:UPDATE",
            "documents.invoice_key_index:SELECT",
            "documents.invoice_key_index:UPDATE",
            "documents.name:SELECT",
            "documents.name:UPDATE",
            "documents.vereniging_id:SELECT",
            "journal_entries.description:SELECT",
            "journal_entries.description:UPDATE",
            "journal_entries.id:SELECT",
            "journal_entries.reason:SELECT",
            "journal_entries.reason:UPDATE",
            "journal_entries.vereniging_id:SELECT",
            "mollie_transactions.description:SELECT",
            "mollie_transactions.description:UPDATE",
            "mollie_transactions.id:SELECT",
            "mollie_transactions.vereniging_id:SELECT",
            "xaf_accounts.id:SELECT",
            "xaf_accounts.name:SELECT",
            "xaf_accounts.name:UPDATE",
            "xaf_accounts.vereniging_id:SELECT",
            "xaf_accounts.xaf_switch_id:SELECT",
            "xaf_codes.code:SELECT",
            "xaf_codes.code:UPDATE",
            "xaf_codes.description:SELECT",
            "xaf_codes.description:UPDATE",
            "xaf_codes.id:SELECT",
            "xaf_codes.vereniging_id:SELECT",
            "xaf_codes.xaf_switch_id:SELECT",
            "xaf_files.file:SELECT",
            "xaf_files.file:UPDATE",
            "xaf_files.id:SELECT",
            "xaf_files.vereniging_id:SELECT",
            "xaf_files.xaf_switch_id:SELECT",
            "xaf_lines.description:SELECT",
            "xaf_lines.description:UPDATE",
            "xaf_lines.id:SELECT",
            "xaf_lines.vereniging_id:SELECT",
            "xaf_lines.xaf_file_id:SELECT",
            "xaf_switches.id:SELECT",
            "xaf_switches.journal_entry_id:SELECT",
            "xaf_switches.vereniging_id:SELECT",
        ]
    );
    assert_eq!(deletes, Some(0));
    let (member, create, fixed_path) = db::query!(
        "SELECT pg_has_role('opencash', 'opencash_rekey', 'MEMBER'),
                has_schema_privilege('opencash_rekey', 'public', 'CREATE'),
                (SELECT proconfig = ARRAY['search_path=public, pg_temp']
                   FROM pg_proc WHERE proname = 'audit_records_rekey_only')"
    )
    .select_one_as::<(bool, bool, bool)>()
    .await?
    .expect("a row");
    assert!(!member, "the app's user cannot become the rekey user");
    assert!(!create, "the rekey user creates nothing");
    assert!(
        fixed_path,
        "the check of the rekey user's records runs with a fixed search path"
    );

    Ok(())
}
