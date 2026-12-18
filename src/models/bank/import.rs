// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::task;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use opencash_bank::{
    AccountNumber, BalanceKind, BankBalance, BankFile as ReadFile, BankStatement as Statement, BankTransaction,
    LINE_KEY_VERSION, LineKey, read_camt053, unpack_zip,
};

use super::file::BankFile;
use super::line::{BankLine, BankLineId, LineDetails};
use super::{BankAccount, BankAccountId, BankError};
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, LedgerPolicy, User, UserId, VerenigingId};

/// A statement imported for a bank account: its booked opening and closing balance, and whether
/// its opening differs from the closing balance stored before it.
#[model(table = "bank_statements")]
pub struct BankStatement {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub bank_account_id: BankAccountId,
    pub imported_by: UserId,
    #[default]
    pub imported_at: Timestamp,
    pub opening_on: Date,
    /// Cents, credit positive.
    pub opening_cents: i64,
    pub closing_on: Date,
    /// Cents, credit positive.
    pub closing_cents: i64,
    pub gap: bool,
}

/// What an upload added.
#[derive(Debug, Default)]
pub struct Imported {
    /// The new lines; a line stored before is not counted again.
    pub lines: u64,
    /// The new statements whose opening balance differs from the closing balance before them.
    pub gaps: u64,
}

impl BankStatement {
    /// Reads a camt.053 file, or each camt.053 file of a ZIP file when `zip` is set, keeps the upload
    /// as it came, and stores each new statement and each line not stored before, which then waits
    /// in Te verwerken. Nothing is booked.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, [`BankError::Unreadable`] for a file
    /// the reader refuses (a non-euro amount included), [`BankError::Archive`] for a ZIP file the
    /// unpacker refuses, [`BankError::UnreadableEntry`] for an entry of it the reader refuses,
    /// [`BankError::NoIban`] and
    /// [`BankError::UnknownAccount`] for a statement of an account the vereniging did not
    /// register, in which case nothing of the file is stored or kept, a
    /// [`KeyError`](crate::encryption::KeyError) and the error of the file storage.
    // NOTE: docs/ARCHITECTURE.md 5 (#21): the account is checked per statement, and every line is
    // stored once per account under the blind index of its line key.
    pub async fn import(actor: &User, bytes: Vec<u8>, zip: bool) -> laravel::Result<Imported> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let (bytes, read) = task::spawn_blocking(move || {
            let read = read_upload(&bytes, zip);
            (bytes, read)
        })
        .await?;
        let files = read?;
        let statements = files.iter().flat_map(|file| &file.statements).collect::<Vec<_>>();
        let mut accounts = Vec::with_capacity(statements.len());
        for statement in &statements {
            let AccountNumber::Iban(iban) = &statement.account.number else {
                return Err(BankError::NoIban.into());
            };
            let account = BankAccount::by_iban(vereniging, iban)
                .await?
                .ok_or_else(|| BankError::UnknownAccount(iban.masked()))?;
            accounts.push(account.id);
        }
        let mut period = None;
        for statement in &statements {
            let (opening, closing) = booked(statement)?;
            let (starts, ends) = (civil(opening.date)?, civil(closing.date)?);
            period = Some(match period {
                Some((first, last)) => (std::cmp::min(first, starts), std::cmp::max(last, ends)),
                None => (starts, ends),
            });
        }
        // The reader refuses a file without a statement, the unpacker a ZIP file without a file.
        let (starts_on, ends_on) = period.or_abort(500)?;
        BankFile::keep(actor, starts_on, ends_on, &bytes).await?;
        let mut imported = Imported::default();
        for (statement, account) in statements.into_iter().zip(accounts) {
            let Some(stored) = Self::store(actor, account, statement).await? else {
                continue;
            };
            if stored.gap {
                imported.gaps += 1;
            }
            for transaction in &statement.transactions {
                if store_line(vereniging, &stored, transaction).await? {
                    imported.lines += 1;
                }
            }
        }

        Ok(imported)
    }

    /// Stores a statement with its gap against the statement before it, or returns `None` for a
    /// statement stored before with the same balances.
    // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-15): a gap between statements, found by the
    // opening balance (OPBD or PRCD) against the last CLBD, is a warning.
    async fn store(actor: &User, account: BankAccountId, statement: &Statement) -> laravel::Result<Option<Self>> {
        let vereniging = actor.vereniging_id;
        let (opening, closing) = booked(statement)?;
        let (opening_on, closing_on) = (civil(opening.date)?, civil(closing.date)?);
        let (opening_cents, closing_cents) = (opening.amount.cents().get(), closing.amount.cents().get());
        let of_account =
            || Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::bank_account_id.eq(account));
        let again = of_account()
            .filter(
                Self::opening_on.eq(opening_on)
                    & Self::opening_cents.eq(opening_cents)
                    & Self::closing_on.eq(closing_on)
                    & Self::closing_cents.eq(closing_cents),
            )
            .exists()
            .await?;
        if again {
            return Ok(None);
        }
        let previous = of_account()
            .filter(Self::closing_on.le(opening_on))
            .order_by(Self::closing_on.desc())
            .order_by(Self::id.desc())
            .first()
            .await?;
        let stored = create!(BankStatement {
            vereniging_id: vereniging,
            bank_account_id: account,
            imported_by: actor.id,
            opening_on,
            opening_cents,
            closing_on,
            closing_cents,
            gap: previous.is_some_and(|previous| previous.closing_cents != opening_cents),
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::BankStatementImported, stored.id, None).await?;

        Ok(Some(stored))
    }
}

/// Reads the camt.053 file, or each camt.053 file of the ZIP file.
fn read_upload(bytes: &[u8], zip: bool) -> Result<Vec<ReadFile>, BankError> {
    if !zip {
        return Ok(vec![read_camt053(bytes)?]);
    }
    unpack_zip(bytes)?
        .into_iter()
        .map(|entry| read_camt053(&entry.bytes).map_err(|error| BankError::UnreadableEntry(entry.name, error)))
        .collect()
}

/// Stores a line of `statement` unless its account holds it already, and says whether it did.
async fn store_line(
    vereniging: VerenigingId,
    statement: &BankStatement,
    transaction: &BankTransaction,
) -> laravel::Result<bool> {
    let account = statement.bank_account_id;
    let key = transaction.key.to_stored();
    let index = BankLine::index_of_key(vereniging, &key).await?;
    let mut candidates = vec![index.clone()];
    // NOTE: #564: a line stored under key version 1 is matched on that key too, so it is not added again.
    let first_version_key = transaction.first_version_key.as_ref().map(LineKey::to_stored);
    if let Some(first) = &first_version_key {
        candidates.push(BankLine::index_of_key(vereniging, first).await?);
    }
    for stored_key in std::iter::once(&key).chain(&first_version_key) {
        let retiring = encryption::retiring_blind_index(vereniging, super::line::KEY_INDEX, stored_key.as_bytes());
        candidates.extend(retiring.await?);
    }
    for candidate in candidates {
        let stored = BankLine::query()
            .filter(
                BankLine::vereniging_id.eq(vereniging)
                    & BankLine::bank_account_id.eq(account)
                    & BankLine::line_key.eq(candidate),
            )
            .exists()
            .await?;
        if stored {
            return Ok(false);
        }
    }
    let details = LineDetails::of(key, transaction);
    let counterparty_index = match &details.iban {
        Some(iban) => Some(BankLine::index_of_counterparty(vereniging, iban).await?),
        None => None,
    };
    // The id comes first, because it is bound into the ciphertext.
    let id = db::query!("SELECT nextval('bank_lines_id_seq')")
        .scalar::<BankLineId>()
        .await?
        .or_abort(500)?;
    let sealed = details.seal(vereniging, id).await?;
    let booked_on = civil(transaction.booking_date)?;
    let cents = transaction.amount.cents().get();
    // The unique key on (vereniging, account, line key) keeps a line once, also against an upload
    // that runs at the same time.
    let inserted = db::query!(
        "INSERT INTO bank_lines (id, bank_account_id, bank_statement_id, line_key, line_key_version, booked_on, cents,
                                 details, counterparty_index)
         VALUES ({id}, {account}, {statement.id}, {index}, {LINE_KEY_VERSION}, {booked_on}, {cents}, {sealed},
                 {counterparty_index})
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    Ok(inserted.rows_affected() == 1)
}

/// Finds the booked opening balance (OPBD or PRCD) and the booked closing balance of a statement.
fn booked(statement: &Statement) -> laravel::Result<(&BankBalance, &BankBalance)> {
    let balance = |opening: bool| {
        statement
            .balances
            .iter()
            .find(|balance| match balance.kind {
                BalanceKind::OpeningBooked | BalanceKind::PreviouslyClosedBooked => opening,
                BalanceKind::ClosingBooked => !opening,
                _ => false,
            })
            .or_abort(500)
    };

    Ok((balance(true)?, balance(false)?))
}

/// Turns a date of the reader into the framework's date.
fn civil(date: jiff::civil::Date) -> laravel::Result<Date> {
    Date::new(date.year(), date.month(), date.day()).ok().or_abort(500)
}
