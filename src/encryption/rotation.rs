// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Rotates a vereniging's Transit key and replaces its data key while the app keeps working.
//!
//! OWASP Key Management Cheat Sheet, "Cryptoperiods and Rotation": rewrapping leaves the data key
//! unchanged ([`RotateTransitKey`]); replacing it re-encrypts the data ([`ReplaceDataKey`]). An
//! error is a [`KeyError`], which holds no ciphertext, plaintext or key.

use laravel::db::{self, Values, col};
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::json;

use super::{KeyError, Keys, StoredKeys, Wrapped, data, keys, new_data_key, transit};
use crate::config::database::REKEY_CONNECTION;
use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, BankAccount, BankFile, BankLine, CONGRESSUS_MEMBER_INDEX, COUNTERPARTY_INDEX, Document,
    INVOICE_INDEX, KEY_INDEX, LineDetails, MollieTransaction, User, VerenigingId, recognition_key,
};

/// Every encrypted column as `(table, column)`, which [`ReplaceDataKey`] re-encrypts. A value's
/// record is `<table>/<id>/<column>`, as the models bind it. The blind indexes are rebuilt from the
/// values they index (`users.email`, `users.issuer_subject`, `users.issuer_iban`,
/// `users.congressus_member`, `bank_accounts.iban`, the line key and counterparty IBAN in
/// `bank_lines.details`, the IBAN of a declaratie, the seller and number of an e-invoice), and the
/// files of each document and each kept bank statement file in storage move too.
pub const ENCRYPTED: &[(&str, &str)] = &[
    ("recurring_bookings", "form"),
    ("recurring_bookings", "iban"),
    ("relaties", "name"),
    ("relaties", "iban"),
    ("relaties", "congressus_member"),
    ("relaties", "member_number"),
    ("verenigingen", "btw_id"),
    ("verenigingen", "omzetbelastingnummer"),
    ("verenigingen", "grondslagen"),
    ("verenigingen", "role_address"),
    ("users", "name"),
    ("users", "email"),
    ("users", "pending_email"),
    ("users", "locale"),
    ("users", "issuer_subject"),
    ("users", "issuer_iban"),
    ("users", "congressus_member"),
    ("issuers", "client_secret"),
    ("mollie_connections", "refresh_token"),
    ("mollie_connections", "organization"),
    ("mollie_connections", "start_reason"),
    ("mollie_connections", "webhook_secret"),
    ("ponto_connections", "refresh_token"),
    ("ponto_connections", "organization_name"),
    ("ponto_accounts", "iban"),
    ("recommand_connections", "team_name"),
    ("recommand_connections", "refresh_token"),
    ("recommand_connections", "webhook_secret"),
    ("recommand_connections", "peppol_id"),
    ("recommand_documents", "sender"),
    ("mollie_transactions", "description"),
    ("congressus_keys", "key"),
    ("congressus_keys", "member_status_list"),
    ("congressus_webhooks", "signing_secret"),
    ("congressus_invoices", "details"),
    ("issuer_grants", "refresh_token"),
    ("passkeys", "passkey"),
    ("passkeys", "name"),
    ("passkey_resets", "handover_name"),
    ("kostenplaatsen", "name"),
    ("kostenplaatsgroepen", "name"),
    ("subkostenplaatsen", "name"),
    ("accounts", "name"),
    ("accounts", "name_en"),
    ("begrotingen", "name"),
    ("journal_entries", "description"),
    ("journal_entries", "reason"),
    ("concepts", "form"),
    ("documents", "name"),
    ("documents", "counterparty"),
    ("documents", "invoice_key"),
    ("boekjaar_reopenings", "reason"),
    ("boekjaar_closing_reasons", "reason"),
    ("reserves", "purpose"),
    ("reserve_transfers", "reason"),
    ("herziening_ratios", "reason"),
    ("bank_accounts", "iban"),
    ("bank_lines", "details"),
    ("bank_lines", "bank_changes"),
    ("bank_foreign_lines", "key"),
    ("bank_foreign_lines", "details"),
    ("declaraties", "description"),
    ("declaraties", "iban"),
    ("declaraties", "holder"),
    ("declaraties", "reason"),
    ("declaraties", "late_reason"),
    ("assets", "name"),
    ("ontvangers", "name"),
    ("ontvangers", "address"),
    ("ontvangers", "birth_date"),
    ("xaf_files", "file"),
    ("xaf_accounts", "name"),
    ("xaf_codes", "code"),
    ("xaf_codes", "description"),
    ("xaf_lines", "description"),
    ("takeover_requests", "applicant_name"),
    ("takeover_requests", "applicant_email"),
    ("mcp_grants", "client_id"),
    ("mcp_grants", "client_name"),
];

/// The rows one transaction re-encrypts.
const BATCH: u64 = 100;

/// Rotates the vereniging's Transit key to a new version and rewraps its stored data key under it.
///
/// The data key itself stays the same, so every field still decrypts and the app keeps working.
#[derive(Queueable)]
pub struct RotateTransitKey {
    pub vereniging: VerenigingId,
}

// NOTE: a retry rotates once more, which adds a key version and removes none; the rewrap takes
// whatever version is newest. Transit keeps the older versions able to decrypt (OpenBao 2.7 Transit
// API, min_decryption_version stays 1), so a request that read the old wrapped key still unwraps it.
#[job(name = "keys.rotate_transit", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl RotateTransitKey {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        transit(&format!("keys/vereniging-{vereniging}/rotate"), json!({})).await?;

        vereniging
            .scope(async || {
                let stored = stored_for_update(vereniging).await?;
                let wrapped = rewrap(vereniging, &stored.wrapped).await?;
                let retiring = match &stored.retiring {
                    Some(retiring) => Some(rewrap(vereniging, retiring).await?),
                    None => None,
                };
                db::query!(
                    "UPDATE data_keys SET wrapped = {wrapped}, retiring = {retiring}
                     WHERE vereniging_id = {vereniging}"
                )
                .update()
                .await?;

                audit(AuditAction::TransitKeyRotated, vereniging, attempt).await
            })
            .await
    }
}

/// Replaces the vereniging's data key with a new one and re-encrypts every encrypted field and
/// blind index under it, in batches.
///
/// The first run makes the new key current and keeps the old one as `retiring`, so a field not yet
/// re-encrypted still decrypts; it re-encrypts every row and queues the finishing run. The
/// finishing run re-encrypts what a request wrote under the old key in between, and drops the old
/// key once a pass finds nothing left.
#[derive(Queueable)]
pub struct ReplaceDataKey {
    pub vereniging: VerenigingId,
    /// Whether this is the finishing run.
    pub finish: bool,
}

/// How long the finishing run waits after a pass.
// NOTE: a request or job that unwrapped the old key before the swap may still write under it, and
// a request ends within seconds; no queued job carries ciphertext.
const SETTLE: i32 = 15;

// NOTE: every step can run again: the swap happens only while no key is retiring, a pass skips a
// value that already decrypts under the current key, and the old key goes only after a clean pass.
#[job(
    name = "keys.replace_data_key",
    tries = 3,
    backoff = [10.seconds(), 1.minutes()],
    timeout = 10.minutes()
)]
impl ReplaceDataKey {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let now = laravel::now().timestamp();
        let since = vereniging
            .scope(async || {
                let stored = stored_for_update(vereniging).await?;
                if self.finish || stored.retiring.is_some() {
                    return Ok(stored.retiring_since);
                }
                let wrapped = new_data_key(vereniging).await?;
                db::query!(
                    "UPDATE data_keys SET wrapped = {wrapped}, retiring = {stored.wrapped}, retiring_since = {now}
                     WHERE vereniging_id = {vereniging}"
                )
                .update()
                .await?;
                audit(AuditAction::DataKeyReplacementStarted, vereniging, attempt).await?;

                Ok(Some(now))
            })
            .await?;
        // Another run finished the replacement.
        let Some(since) = since else { return Ok(()) };

        // Unwrapped only now, so the keys of this run are the ones the swap stored.
        let keys = keys(vereniging).await?;
        let mut changed = 0;
        for &(table, column) in ENCRYPTED {
            changed += reencrypt(vereniging, table, column, attempt).await?;
        }
        changed += reindex_users(vereniging, &keys, attempt).await?;
        changed += reindex_bank_accounts(vereniging, &keys, attempt).await?;
        changed += reindex_bank_lines(vereniging, &keys, attempt).await?;
        for indexed in [
            ("declaraties", "iban", COUNTERPARTY_INDEX),
            ("recurring_bookings", "iban", COUNTERPARTY_INDEX),
            ("relaties", "iban", COUNTERPARTY_INDEX),
            ("relaties", "congressus_member", CONGRESSUS_MEMBER_INDEX),
            ("bank_foreign_lines", "key", KEY_INDEX),
            ("documents", "invoice_key", INVOICE_INDEX),
        ] {
            changed += reindex(indexed, vereniging, &keys, attempt).await?;
        }
        changed += reindex_mollie_transactions(vereniging, &keys, attempt).await?;
        changed += reencrypt_documents(vereniging, attempt).await?;
        changed += reencrypt_bank_files(vereniging, attempt).await?;

        // NOTE: the old key goes only after a clean pass, at least SETTLE after the swap this run
        // saw, and only if no later swap replaced it, so a stale run never drops a key in use.
        if self.finish && changed == 0 {
            let dropped = vereniging
                .scope(async || {
                    let dropped = db::query!(
                        "UPDATE data_keys SET retiring = NULL, retiring_since = NULL
                         WHERE vereniging_id = {vereniging} AND retiring_since = {since}
                           AND retiring_since <= {now} - make_interval(mins => {SETTLE})"
                    )
                    .update()
                    .await?;
                    if dropped > 0 {
                        audit(AuditAction::DataKeyReplaced, vereniging, attempt).await?;
                    }

                    Ok(dropped > 0)
                })
                .await?;
            if dropped {
                return Ok(());
            }
        }

        Self {
            vereniging,
            finish: true,
        }
        .dispatch()
        .delay(i64::from(SETTLE).minutes())
        .await
        .map(drop)
    }
}

/// Reads the stored keys and locks them, so a rotation and a replacement never interleave.
async fn stored_for_update(vereniging: VerenigingId) -> laravel::Result<StoredKeys> {
    db::query!("SELECT wrapped, retiring, retiring_since FROM data_keys WHERE vereniging_id = {vereniging} FOR UPDATE")
        .select_one_as::<StoredKeys>()
        .await?
        .ok_or_else(|| KeyError::Missing.into())
}

async fn rewrap(vereniging: VerenigingId, wrapped: &str) -> Result<String, KeyError> {
    let response = transit(
        &format!("rewrap/vereniging-{vereniging}"),
        json!({ "ciphertext": wrapped }),
    )
    .await?;

    Ok(data::<Wrapped>(&response)?.ciphertext)
}

/// Re-encrypts one column under the current key, a batch per transaction, and returns how many
/// values changed.
async fn reencrypt(vereniging: VerenigingId, table: &str, column: &str, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    // A posted entry and a linked document each get their own audit record.
    let per_row = match table {
        "journal_entries" => Some(AuditAction::EntryReencrypted),
        "documents" => Some(AuditAction::DocumentReencrypted),
        _ => None,
    };
    let rekey = per_row.is_some()
        || matches!(
            table,
            "bank_lines"
                | "bank_foreign_lines"
                | "declaraties"
                | "assets"
                | "mollie_transactions"
                | "congressus_invoices"
                | "xaf_files"
                | "xaf_accounts"
                | "xaf_codes"
                | "xaf_lines"
        );
    // The vereniging's own row is the one whose id is the vereniging.
    let owner = if table == "verenigingen" { "id" } else { "vereniging_id" };
    loop {
        let batch = vereniging.scope(async || {
            let rows = db::table(table)
                .select(["id", column])
                .filter(col(owner).eq(vereniging) & col("id").gt(after))
                .order_by("id")
                .limit(BATCH)
                .lock_for_update()
                .get::<(i64, Option<Vec<u8>>)>()
                .await?;
            let mut count = 0;
            for (id, value) in &rows {
                let Some(value) = value else { continue };
                let record = format!("{table}/{id}/{column}");
                let Some(sealed) = encryption::reseal(vereniging, &record, value).await? else {
                    continue;
                };
                db::table(table)
                    .filter(col(owner).eq(vereniging) & col("id").eq(*id))
                    .update(Values::new().set(column, sealed))
                    .await?;
                if let Some(action) = per_row {
                    AuditRecord::write(None, action, *id, Some(&attempt.id().to_string())).await?;
                }
                count += 1;
            }
            if per_row.is_none() && count > 0 {
                audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
            }

            Ok((rows.last().map(|(id, _)| *id), count))
        });
        // NOTE: the triggers that keep posted entries, linked documents, bank lines, declaraties,
        // assets, booked Mollie movements, redacted Congressus invoices and the XAF history let only the rekey user
        // rewrite their ciphertext (database/roles.sql), so their batches run as it.
        let (last, count) = if rekey {
            db::using_connection(REKEY_CONNECTION, batch).await?
        } else {
            batch.await?
        };
        changed += count;
        match last {
            Some(id) => after = id,
            None => return Ok(changed),
        }
    }
}

/// Rebuilds the blind indexes of every user's e-mail address, issuer IBAN, issuer subject and Congressus member under
/// the current index key, a batch per transaction, and returns how many changed.
async fn reindex_users(vereniging: VerenigingId, keys: &Keys, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let (last, count) = vereniging
            .scope(async || {
                let users = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(col("id").gt(after))
                    .order_by(User::id)
                    .limit(BATCH)
                    .lock_for_update()
                    .get()
                    .await?;
                let mut count = 0;
                for user in &users {
                    let record = encryption::record("users", user.id, "email");
                    let email = String::from_utf8(keys.open(vereniging, &record, &user.email)?)
                        .map_err(|_| KeyError::Undecryptable)?;
                    let index = User::index_of_email(vereniging, &email).await?;
                    if index != user.email_index {
                        db::query!(
                            "UPDATE users SET email_index = {index}
                             WHERE vereniging_id = {vereniging} AND id = {user.id}"
                        )
                        .update()
                        .await?;
                        count += 1;
                    }
                    if let Some(sealed) = &user.issuer_iban {
                        let record = encryption::record("users", user.id, "issuer_iban");
                        let iban = String::from_utf8(keys.open(vereniging, &record, sealed)?)
                            .map_err(|_| KeyError::Undecryptable)?;
                        let index = BankLine::index_of_counterparty(vereniging, &iban).await?;
                        if user.issuer_iban_index.as_ref() != Some(&index) {
                            db::query!(
                                "UPDATE users SET issuer_iban_index = {index}
                                 WHERE vereniging_id = {vereniging} AND id = {user.id}"
                            )
                            .update()
                            .await?;
                            count += 1;
                        }
                    }
                    if let Some(sealed) = &user.issuer_subject {
                        let record = encryption::record("users", user.id, "issuer_subject");
                        let subject = keys.open(vereniging, &record, sealed)?;
                        let index = encryption::blind_index(vereniging, "users.issuer_subject", &subject).await?;
                        if user.issuer_subject_index.as_ref() != Some(&index) {
                            db::query!(
                                "UPDATE users SET issuer_subject_index = {index}
                                 WHERE vereniging_id = {vereniging} AND id = {user.id}"
                            )
                            .update()
                            .await?;
                            count += 1;
                        }
                    }
                    if let Some(sealed) = &user.congressus_member {
                        let record = format!("users/{}/congressus_member", user.id);
                        let member = keys.open(vereniging, &record, sealed)?;
                        let index = encryption::blind_index(vereniging, CONGRESSUS_MEMBER_INDEX, &member).await?;
                        if user.congressus_member_index.as_ref() != Some(&index) {
                            db::query!(
                                "UPDATE users SET congressus_member_index = {index}
                                 WHERE vereniging_id = {vereniging} AND id = {user.id}"
                            )
                            .update()
                            .await?;
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
                }

                Ok((users.last().map(|user| user.id), count))
            })
            .await?;
        changed += count;
        match last {
            Some(id) => after = id.into(),
            None => return Ok(changed),
        }
    }
}

/// Rebuilds the blind index of every bank account's IBAN under the current index key, a batch per
/// transaction, and returns how many changed.
async fn reindex_bank_accounts(vereniging: VerenigingId, keys: &Keys, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let (last, count) = vereniging
            .scope(async || {
                let accounts = BankAccount::query()
                    .filter(BankAccount::vereniging_id.eq(vereniging))
                    .filter(col("id").gt(after))
                    .order_by(BankAccount::id)
                    .limit(BATCH)
                    .lock_for_update()
                    .get()
                    .await?;
                let mut count = 0;
                for account in &accounts {
                    let record = encryption::record("bank_accounts", account.id, "iban");
                    let iban = String::from_utf8(keys.open(vereniging, &record, &account.iban)?)
                        .map_err(|_| KeyError::Undecryptable)?;
                    let index = BankAccount::index_of_iban(vereniging, &iban).await?;
                    if index != account.iban_index {
                        db::query!(
                            "UPDATE bank_accounts SET iban_index = {index}
                             WHERE vereniging_id = {vereniging} AND id = {account.id}"
                        )
                        .update()
                        .await?;
                        count += 1;
                    }
                }
                if count > 0 {
                    audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
                }

                Ok((accounts.last().map(|account| account.id), count))
            })
            .await?;
        changed += count;
        match last {
            Some(id) => after = id.into(),
            None => return Ok(changed),
        }
    }
}

/// Rebuilds the recognition key of every Mollie payment, and of the codings kept for it, under the
/// current index key, a batch per transaction, and returns how many payments changed.
async fn reindex_mollie_transactions(vereniging: VerenigingId, keys: &Keys, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let (last, count) = vereniging
            .scope(async || {
                let payments = MollieTransaction::query()
                    .filter(MollieTransaction::vereniging_id.eq(vereniging))
                    .filter(col("id").gt(after))
                    .filter(col("recognition").is_not_null())
                    .order_by(MollieTransaction::id)
                    .limit(BATCH)
                    .lock_for_update()
                    .get()
                    .await?;
                let mut count = 0;
                for payment in &payments {
                    let description = match &payment.description {
                        Some(sealed) => {
                            let record = encryption::record("mollie_transactions", payment.id, "description");
                            String::from_utf8(keys.open(vereniging, &record, sealed)?)
                                .map_err(|_| KeyError::Undecryptable)?
                        }
                        None => String::new(),
                    };
                    let key = recognition_key(
                        payment.payment_link_id.as_deref(),
                        payment.profile_id.as_deref().unwrap_or_default(),
                        &description,
                    );
                    let index = MollieTransaction::index_of_recognition(vereniging, &key).await?;
                    if Some(&index) != payment.recognition.as_ref() {
                        db::query!(
                            "UPDATE mollie_transactions SET recognition = {index}
                             WHERE vereniging_id = {vereniging} AND id = {payment.id}"
                        )
                        .update()
                        .await?;
                        // A coding kept with Onthouden holds only the index, so it follows its payments.
                        db::query!(
                            "UPDATE mollie_codings SET recognition = {index}
                             WHERE vereniging_id = {vereniging} AND recognition = {payment.recognition}"
                        )
                        .update()
                        .await?;
                        count += 1;
                    }
                }
                if count > 0 {
                    audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
                }

                Ok((payments.last().map(|payment| payment.id), count))
            })
            .await?;
        changed += count;
        match last {
            Some(id) => after = id.into(),
            None => return Ok(changed),
        }
    }
}

/// Rebuilds the blind index `<column>_index` of every value of `column` in `table` under the
/// current index key of `field`, a batch per transaction, and returns how many changed.
async fn reindex(
    (table, column, field): (&'static str, &'static str, &str),
    vereniging: VerenigingId,
    keys: &Keys,
    attempt: &Attempt,
) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let batch = vereniging.scope(async || {
            let index_column = format!("{column}_index");
            let rows = db::table(table)
                .select(["id", column, &index_column])
                .filter(col("vereniging_id").eq(vereniging) & col("id").gt(after))
                .order_by("id")
                .limit(BATCH)
                .lock_for_update()
                .get::<(i64, Option<Vec<u8>>, Option<Vec<u8>>)>()
                .await?;
            let mut count = 0;
            for (id, sealed, index) in &rows {
                let Some(sealed) = sealed else { continue };
                let value = keys.open(vereniging, &encryption::record(table, id, column), sealed)?;
                let new_index = encryption::blind_index(vereniging, field, &value).await?;
                if index.as_ref() != Some(&new_index) {
                    db::table(table)
                        .filter(col("vereniging_id").eq(vereniging) & col("id").eq(*id))
                        .update(Values::new().set(index_column.as_str(), new_index))
                        .await?;
                    count += 1;
                }
            }
            if count > 0 {
                audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
            }

            Ok((rows.last().map(|(id, ..)| *id), count))
        });
        // The declaraties and the lines in another currency keep their ciphertexts against every
        // user but the rekey user, as in `reencrypt`.
        let (last, count) = if matches!(table, "declaraties" | "bank_foreign_lines" | "documents") {
            db::using_connection(REKEY_CONNECTION, batch).await?
        } else {
            batch.await?
        };
        changed += count;
        match last {
            Some(id) => after = id,
            None => return Ok(changed),
        }
    }
}

/// Rebuilds the blind indexes of every bank line, its line key and its counterparty's IBAN, from
/// its details, as the rekey user, a batch per transaction, and returns how many changed.
async fn reindex_bank_lines(vereniging: VerenigingId, keys: &Keys, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let batch = vereniging.scope(async || {
            let lines = db::table("bank_lines")
                .select(["id", "details", "line_key", "counterparty_index"])
                .filter(col("vereniging_id").eq(vereniging) & col("id").gt(after))
                .order_by("id")
                .limit(BATCH)
                .lock_for_update()
                .get::<(i64, Vec<u8>, Vec<u8>, Option<Vec<u8>>)>()
                .await?;
            let mut count = 0;
            for (id, details, key, counterparty) in &lines {
                let record = encryption::record("bank_lines", id, "details");
                let details: LineDetails = serde_json::from_slice(&keys.open(vereniging, &record, details)?)
                    .map_err(|_| KeyError::Undecryptable)?;
                let new_key = BankLine::index_of_key(vereniging, &details.key).await?;
                let new_counterparty = match &details.iban {
                    Some(iban) => Some(BankLine::index_of_counterparty(vereniging, iban).await?),
                    None => None,
                };
                if new_key != *key || new_counterparty != *counterparty {
                    db::table("bank_lines")
                        .filter(col("vereniging_id").eq(vereniging) & col("id").eq(*id))
                        .update(
                            Values::new()
                                .set("line_key", new_key)
                                .set("counterparty_index", new_counterparty),
                        )
                        .await?;
                    count += 1;
                }
            }
            if count > 0 {
                audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
            }

            Ok((lines.last().map(|(id, ..)| *id), count))
        });
        let (last, count) = db::using_connection(REKEY_CONNECTION, batch).await?;
        changed += count;
        match last {
            Some(id) => after = id,
            None => return Ok(changed),
        }
    }
}

/// Moves the files of every document to the current key, a batch at a time, and returns how many
/// moved. A file is rewritten whole, so each one is under one key or the other.
async fn reencrypt_documents(vereniging: VerenigingId, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let (last, count) = vereniging
            .scope(async || {
                let documents = Document::query()
                    .filter(Document::vereniging_id.eq(vereniging))
                    .filter(col("id").gt(after))
                    .order_by(Document::id)
                    .limit(BATCH)
                    .get()
                    .await?;
                let mut count = 0;
                for document in &documents {
                    count += document.reencrypt_files().await?;
                }
                if count > 0 {
                    audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
                }

                Ok((documents.last().map(|document| document.id), count))
            })
            .await?;
        changed += count;
        match last {
            Some(id) => after = id.into(),
            None => return Ok(changed),
        }
    }
}

/// Moves every kept bank statement file to the current key, a batch at a time, and returns how many
/// moved.
async fn reencrypt_bank_files(vereniging: VerenigingId, attempt: &Attempt) -> laravel::Result<u64> {
    let mut after = 0_i64;
    let mut changed = 0;
    loop {
        let (last, count) = vereniging
            .scope(async || {
                let files = BankFile::query()
                    .filter(BankFile::vereniging_id.eq(vereniging))
                    .filter(col("id").gt(after))
                    .order_by(BankFile::id)
                    .limit(BATCH)
                    .get()
                    .await?;
                let mut count = 0;
                for file in &files {
                    if file.reencrypt().await? {
                        count += 1;
                    }
                }
                if count > 0 {
                    audit(AuditAction::FieldsReencrypted, vereniging, attempt).await?;
                }

                Ok((files.last().map(|file| file.id), count))
            })
            .await?;
        changed += count;
        match last {
            Some(id) => after = id.into(),
            None => return Ok(changed),
        }
    }
}

async fn audit(action: AuditAction, vereniging: VerenigingId, attempt: &Attempt) -> laravel::Result<()> {
    AuditRecord::write(None, action, vereniging.into(), Some(&attempt.id().to_string())).await
}
