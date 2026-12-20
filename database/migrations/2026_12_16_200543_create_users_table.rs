// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-18, #708): the sign-in screen looks an address up
// before it knows the vereniging; the policy `sign_in` shows a guest's sign-in the rows whose index
// the transaction names. The admin user has no privilege on `users`, so it reads no index.
const RULES: &str = "
CREATE UNIQUE INDEX users_issuer_subject_index_unique ON users (vereniging_id, issuer_subject_index)
    WHERE issuer_subject_index IS NOT NULL;
CREATE UNIQUE INDEX users_congressus_member_index_unique ON users (vereniging_id, congressus_member_index)
    WHERE congressus_member_index IS NOT NULL;
CREATE INDEX users_sign_in_index ON users (sign_in_index);
ALTER TABLE users ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON users USING (vereniging_id = current_vereniging());
CREATE POLICY sign_in ON users FOR SELECT
    USING (sign_in_index = decode(current_setting('opencash.sign_in_index', true), 'base64'));
";

// An encrypted field is an algorithm byte (1: AES-256-GCM), a 12-byte nonce, the ciphertext and
// a 16-byte tag, so a plaintext written by mistake is refused. The e-mail address is found by its
// blind index.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.binary("name");
            table.binary("email");
            table.binary("email_index");
            table.timestamp_tz("sessions_ended_at").nullable();
            table.binary("locale").nullable();
            // A user signed in through the vereniging's OIDC issuer is keyed by the issuer and
            // `sub`, encrypted with a blind index, never by the e-mail address.
            table.binary("issuer_subject").nullable();
            table.binary("issuer_subject_index").nullable();
            // The member's IBAN as Congressus's `bank` scope gave it at the last sign-in, encrypted
            // as record `users/<id>/issuer_iban`, with the blind index the declaratie IBAN has.
            table.binary("issuer_iban").nullable();
            table.binary("issuer_iban_index").nullable();
            // The Congressus member id, encrypted as record `users/<id>/congressus_member` with a blind
            // index, which matches a group membership to the user (#56).
            table.binary("congressus_member").nullable();
            table.binary("congressus_member_index").nullable();
            // The platform-wide blind index of the e-mail address, under OpenBao's `sign-in-lookup` key.
            table.binary("sign_in_index").nullable();
            // A new e-mail address that waits for its confirmation link, encrypted as record
            // `users/<id>/pending_email`, and when it was asked; the link names that moment.
            table.binary("pending_email").nullable();
            table.timestamp_tz("pending_email_at").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "email_index"]);
            table.check(
                "users_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
            table.check(
                "users_email_check",
                db::raw!("length(email) >= 29 AND get_byte(email, 0) = 1"),
            );
            table.check("users_email_index_check", db::raw!("length(email_index) = 32"));
            table.check(
                "users_locale_check",
                db::raw!("locale IS NULL OR (length(locale) >= 29 AND get_byte(locale, 0) = 1)"),
            );
            table.check(
                "users_pending_email_check",
                db::raw!("(pending_email IS NULL) = (pending_email_at IS NULL) AND (pending_email IS NULL OR (length(pending_email) >= 29 AND get_byte(pending_email, 0) = 1))"),
            );
            table.check(
                "users_issuer_subject_check",
                db::raw!("(issuer_subject IS NULL) = (issuer_subject_index IS NULL)"),
            );
            table.check(
                "users_congressus_member_check",
                db::raw!("(congressus_member IS NULL) = (congressus_member_index IS NULL) AND (congressus_member IS NULL OR (length(congressus_member) >= 29 AND get_byte(congressus_member, 0) = 1))"),
            );
        })
        .await?;
    // The schema builder has no partial index or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
