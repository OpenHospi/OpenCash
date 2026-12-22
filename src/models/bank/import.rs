// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::task;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use opencash_bank::{
    AccountNumber, BalanceKind, BankBalance, BankFile as ReadFile, BankStatement as Statement, BankTransaction,
    LINE_KEY_VERSION, LineKey, read_camt053, unpack_zip,
};

use super::file::BankFile;
use super::line::{BankLine, BankLineId, BankValues, LineDetails};
use super::{BankAccount, BankAccountId, BankError};
use crate::encryption;
use crate::models::{AuditAction, AuditRecord, LedgerPolicy, User, UserId, VerenigingId};
use opencash_money::Cents;

/// A statement of a bank account: an uploaded one with its booked opening and closing balance and
/// whether its opening differs from the closing balance stored before it, or the new lines of a
/// read through Ponto Connect, which gives no balances.
#[model(table = "bank_statements")]
pub struct BankStatement {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub bank_account_id: BankAccountId,
    /// `upload` or `ponto`.
    pub source: String,
    /// The penningmeester who uploaded; `None` for a read through Ponto.
    #[default]
    pub imported_by: Option<UserId>,
    #[default]
    pub imported_at: Timestamp,
    pub opening_on: Date,
    /// Cents, credit positive; `None` for a read through Ponto.
    #[default]
    pub opening_cents: Option<Cents>,
    pub closing_on: Date,
    /// Cents, credit positive; `None` for a read through Ponto.
    #[default]
    pub closing_cents: Option<Cents>,
    pub gap: bool,
}

/// What an upload added.
#[derive(Debug, Default)]
pub struct Imported {
    /// The new lines; a line stored before is not counted again.
    pub lines: u64,
    /// The new statements whose opening balance differs from the closing balance before them.
    pub gaps: u64,
    /// The lines left out because Ponto reads their account on their day.
    pub skipped: u64,
    /// The first day Ponto reads of an account whose lines were left out.
    pub ponto_from: Option<Date>,
}

/// The days Ponto reads of a bank account: from its first day, open-ended while the link stands,
/// or up to the last day it read once the link is gone.
#[derive(Clone, Copy)]
struct PontoDays {
    from: Date,
    until: Option<Date>,
}

impl PontoDays {
    /// Returns the days Ponto reads or read of bank account `account`, if any.
    // NOTE: decision of 2026-12-19 on #181: one source per account and day; an upload is for the
    // days Ponto does not read.
    async fn of(vereniging: VerenigingId, account: BankAccountId) -> laravel::Result<Option<Self>> {
        let row = db::query!(
            "SELECT (SELECT min(starts_on) FROM ponto_accounts
                      WHERE vereniging_id = {vereniging} AND bank_account_id = {account}) AS linked,
                    min(opening_on) AS first_read, max(closing_on) AS last_read
               FROM bank_statements
              WHERE vereniging_id = {vereniging} AND bank_account_id = {account} AND source = 'ponto'"
        )
        .select_as::<(Option<Date>, Option<Date>, Option<Date>)>()
        .await?
        .into_iter()
        .next();
        let Some((linked, first_read, last_read)) = row else {
            return Ok(None);
        };

        Ok(match (linked, first_read, last_read) {
            (Some(starts_on), first_read, _) => Some(Self {
                from: first_read.map_or(starts_on, |first| first.min(starts_on)),
                until: None,
            }),
            (None, Some(from), until) => Some(Self { from, until }),
            (None, None, _) => None,
        })
    }

    fn holds(self, day: Date) -> bool {
        day >= self.from && self.until.is_none_or(|until| day <= until)
    }
}

/// Statements read from a file or fetched from a bank, each matched to the registered bank
/// account it is of, ready to store.
pub struct BankStatements<'a> {
    /// Each statement with the index of the group it was read in and its account.
    matched: Vec<(usize, &'a Statement, BankAccountId)>,
    /// How many lines of a group share each derived key of version 1.
    first_versions: HashMap<(usize, [u8; 32]), u32>,
    starts_on: Date,
    ends_on: Date,
}

impl<'a> BankStatements<'a> {
    /// Matches each statement to the vereniging's bank account of its IBAN. `groups` holds the
    /// statements per file they were read from.
    ///
    /// # Errors
    ///
    /// Returns [`BankError::NoIban`] and [`BankError::UnknownAccount`] for a statement of an
    /// account the vereniging did not register, and a `500` for a statement without a booked
    /// opening or closing balance or without any statement at all.
    // NOTE: docs/ARCHITECTURE.md 5 (#21): the account is checked per statement before anything of
    // the statements is stored.
    pub async fn of(vereniging: VerenigingId, groups: &[&'a [Statement]]) -> laravel::Result<Self> {
        let mut matched = Vec::new();
        let mut first_versions: HashMap<(usize, [u8; 32]), u32> = HashMap::new();
        let mut period: Option<(Date, Date)> = None;
        for (group, statements) in groups.iter().enumerate() {
            for statement in *statements {
                let AccountNumber::Iban(iban) = &statement.account.number else {
                    return Err(BankError::NoIban.into());
                };
                let account = BankAccount::by_iban(vereniging, iban)
                    .await?
                    .ok_or_else(|| BankError::UnknownAccount(iban.masked()))?;
                let (opening, closing) = booked(statement)?;
                let (starts, ends) = (civil(opening.date)?, civil(closing.date)?);
                period = Some(match period {
                    Some((first, last)) => (std::cmp::min(first, starts), std::cmp::max(last, ends)),
                    None => (starts, ends),
                });
                for transaction in &statement.transactions {
                    if let Some(LineKey::Derived { digest, .. }) = transaction.first_version_key {
                        let count = first_versions.entry((group, digest)).or_default();
                        *count = count.saturating_add(1);
                    }
                }
                matched.push((group, statement, account.id));
            }
        }
        // The reader refuses a file without a statement, the unpacker a ZIP file without a file.
        let (starts_on, ends_on) = period.or_abort(500)?;

        Ok(Self {
            matched,
            first_versions,
            starts_on,
            ends_on,
        })
    }

    /// Returns the first and the last day the statements cover.
    #[must_use]
    pub fn period(&self) -> (Date, Date) {
        (self.starts_on, self.ends_on)
    }

    /// Stores each new statement and each line not stored before, which then waits in Te
    /// verwerken. Nothing is booked.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) and the database's error.
    // NOTE: docs/ARCHITECTURE.md 5 (#21): every line is stored once per account under the blind
    // index of its line key.
    // NOTE: PostgreSQL 18 documentation, 13.3.2 (row-level locks): the accounts stay locked until
    // the upload commits, so the same file uploaded at once finds the other's statement stored.
    pub async fn store(self, actor: &User) -> laravel::Result<Imported> {
        let accounts = self.matched.iter().map(|(_, _, account)| *account).collect::<Vec<_>>();
        BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(actor.vereniging_id) & BankAccount::id.is_in(&accounts))
            .order_by(BankAccount::id)
            .lock_for_update()
            .get()
            .await?;
        let mut imported = Imported::default();
        let mut ponto: HashMap<BankAccountId, Option<PontoDays>> = HashMap::new();
        for (group, statement, account) in self.matched {
            let Some(stored) = BankStatement::store(actor, account, statement).await? else {
                continue;
            };
            if stored.gap {
                imported.gaps += 1;
            }
            let days = if let Some(days) = ponto.get(&account) {
                *days
            } else {
                let days = PontoDays::of(actor.vereniging_id, account).await?;
                ponto.insert(account, days);
                days
            };
            for transaction in &statement.transactions {
                if let Some(days) = days.filter(|days| civil(transaction.booking_date).is_ok_and(|on| days.holds(on))) {
                    imported.skipped += 1;
                    imported.ponto_from = Some(imported.ponto_from.map_or(days.from, |from| from.min(days.from)));
                    continue;
                }
                let shared = match transaction.first_version_key {
                    Some(LineKey::Derived { digest, .. }) => self.first_versions.get(&(group, digest)) > Some(&1),
                    _ => false,
                };
                if store_line(actor.vereniging_id, Some(actor.id), &stored, transaction, shared).await? {
                    imported.lines += 1;
                }
            }
        }

        Ok(imported)
    }
}

impl BankStatement {
    /// Reads a camt.053 file, or each camt.053 file of a ZIP file when `zip` is set, keeps the upload
    /// as it came, and stores its [`BankStatements`].
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, [`BankError::Unreadable`] for a file
    /// the reader refuses (a non-euro amount included), [`BankError::Archive`] for a ZIP file the
    /// unpacker refuses, [`BankError::UnreadableEntry`] for an entry of it the reader refuses, the
    /// errors of [`BankStatements::of`], in which case nothing of the file is stored or kept, a
    /// [`KeyError`](crate::encryption::KeyError) and the error of the file storage.
    pub async fn import(actor: &User, bytes: Vec<u8>, zip: bool) -> laravel::Result<Imported> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let (bytes, read) = task::spawn_blocking(move || {
            let read = read_upload(&bytes, zip);
            (bytes, read)
        })
        .await?;
        let files = read?;
        // Key version 1 numbered the lines of one file, so each file is a group of its own.
        let groups = files.iter().map(|file| file.statements.as_slice()).collect::<Vec<_>>();
        let statements = BankStatements::of(actor.vereniging_id, &groups).await?;
        let (starts_on, ends_on) = statements.period();
        BankFile::keep(actor, starts_on, ends_on, &bytes).await?;

        statements.store(actor).await
    }

    /// Stores a statement with its gap against the statement before it, or returns `None` for a
    /// statement stored before with the same balances.
    // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-15): a gap between statements, found by the
    // opening balance (OPBD or PRCD) against the last CLBD, is a warning.
    async fn store(actor: &User, account: BankAccountId, statement: &Statement) -> laravel::Result<Option<Self>> {
        let vereniging = actor.vereniging_id;
        let (opening, closing) = booked(statement)?;
        let (opening_on, closing_on) = (civil(opening.date)?, civil(closing.date)?);
        let (opening_cents, closing_cents) = (opening.amount.cents(), closing.amount.cents());
        let of_account = || {
            Self::query().filter(
                Self::vereniging_id.eq(vereniging) & Self::bank_account_id.eq(account) & Self::source.eq(UPLOAD),
            )
        };
        let again = of_account()
            .filter(
                Self::opening_on.eq(opening_on)
                    & Self::opening_cents.eq(Some(opening_cents))
                    & Self::closing_on.eq(closing_on)
                    & Self::closing_cents.eq(Some(closing_cents)),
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
            source: UPLOAD.to_owned(),
            imported_by: Some(actor.id),
            opening_on,
            opening_cents: Some(opening_cents),
            closing_on,
            closing_cents: Some(closing_cents),
            gap: previous.is_some_and(|previous| previous.closing_cents != Some(opening_cents)),
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::BankStatementImported, stored.id, None).await?;

        Ok(Some(stored))
    }
}

impl BankStatement {
    /// Stores the lines of bank account `account` read through Ponto from `from` on that it does
    /// not hold yet, as one statement without balances over their days, and returns how many it
    /// stored; a line it holds takes the bank's changes ([`BankLine::take_bank_values`]). `source`
    /// names the run in the audit record.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) and the database's error.
    // NOTE: decision of 2026-12-19 on #181: Ponto gives no booked balances per period, so none is
    // made up; the key `ponto:1:<id>` keeps a line read again stored once.
    pub async fn store_read(
        vereniging: VerenigingId,
        account: BankAccountId,
        from: Date,
        lines: &[BankTransaction],
        source: &str,
    ) -> laravel::Result<u64> {
        let mut new = Vec::new();
        for line in lines {
            let key = line.key.to_stored();
            match stored_under(vereniging, account, &key, None).await? {
                Some(stored) => {
                    let details = LineDetails::of(key, line);
                    stored
                        .take_bank_values(
                            BankValues {
                                booked_on: civil(line.booking_date)?,
                                cents: line.amount.cents(),
                                details,
                            },
                            source,
                        )
                        .await?;
                }
                None if civil(line.booking_date)? >= from => new.push(line),
                None => {}
            }
        }
        let days = new.iter().map(|line| line.booking_date);
        let (Some(first), Some(last)) = (days.clone().min(), days.max()) else {
            return Ok(0);
        };
        let statement = create!(BankStatement {
            vereniging_id: vereniging,
            bank_account_id: account,
            source: PONTO.to_owned(),
            opening_on: civil(first)?,
            closing_on: civil(last)?,
            gap: false,
        })
        .await?;
        AuditRecord::write(None, AuditAction::BankStatementImported, statement.id, Some(source)).await?;
        let mut stored = 0;
        for line in new {
            if store_line(vereniging, None, &statement, line, false).await? {
                stored += 1;
            }
        }

        Ok(stored)
    }
}

/// [`BankStatement::source`] of an uploaded statement file.
pub const UPLOAD: &str = "upload";
/// [`BankStatement::source`] of the lines of a read through Ponto Connect.
pub const PONTO: &str = "ponto";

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
/// `shared` tells that another line of the same file has the same key of version 1.
// NOTE: #564 (owner, 2026-12-18): key version 1 numbered lines alike by their order in the file, so a
// version 1 match counts only where no other line of the day shares that key; a stored line matched
// so moves to version 2, and any other match is stored as a possible duplicate for the penningmeester.
async fn store_line(
    vereniging: VerenigingId,
    actor: Option<UserId>,
    statement: &BankStatement,
    transaction: &BankTransaction,
    shared: bool,
) -> laravel::Result<bool> {
    let account = statement.bank_account_id;
    let key = transaction.key.to_stored();
    let index = BankLine::index_of_key(vereniging, &key).await?;
    if stored_under(vereniging, account, &key, Some(index.clone()))
        .await?
        .is_some()
    {
        return Ok(false);
    }
    let mut possible_duplicate_of = None;
    if let Some(LineKey::Derived { digest, ordinal }) = &transaction.first_version_key {
        let first = |ordinal| {
            LineKey::Derived {
                digest: *digest,
                ordinal,
            }
            .to_stored()
        };
        let own = stored_under(vereniging, account, &first(*ordinal), None).await?;
        let ambiguous = shared || stored_under(vereniging, account, &first(2), None).await?.is_some();
        possible_duplicate_of = match own {
            Some(line) if !ambiguous => {
                upgrade(vereniging, actor, line, key, index).await?;
                return Ok(false);
            }
            Some(line) => Some(line.id),
            None if ambiguous => stored_under(vereniging, account, &first(1), None)
                .await?
                .map(|line| line.id),
            None => None,
        };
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
                                 details, counterparty_index, possible_duplicate_of)
         VALUES ({id}, {account}, {statement.id}, {index}, {LINE_KEY_VERSION}, {booked_on}, {cents}, {sealed},
                 {counterparty_index}, {possible_duplicate_of})
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;

    Ok(inserted.rows_affected() == 1)
}

/// Finds the line of `account` stored under `key`, by its blind index under the current data key
/// (`index` when known) or a retiring one.
async fn stored_under(
    vereniging: VerenigingId,
    account: BankAccountId,
    key: &str,
    index: Option<Vec<u8>>,
) -> laravel::Result<Option<BankLine>> {
    let current = match index {
        Some(index) => index,
        None => BankLine::index_of_key(vereniging, key).await?,
    };
    let retiring = encryption::retiring_blind_index(vereniging, super::line::KEY_INDEX, key.as_bytes()).await?;
    for candidate in std::iter::once(current).chain(retiring) {
        let stored = BankLine::query()
            .filter(
                BankLine::vereniging_id.eq(vereniging)
                    & BankLine::bank_account_id.eq(account)
                    & BankLine::line_key.eq(candidate),
            )
            .first()
            .await?;
        if stored.is_some() {
            return Ok(stored);
        }
    }

    Ok(None)
}

/// Moves a stored line to its key of [`LINE_KEY_VERSION`]: the blind index `index` of `key`, and
/// `key` in its sealed details.
async fn upgrade(
    vereniging: VerenigingId,
    actor: Option<UserId>,
    mut line: BankLine,
    key: String,
    index: Vec<u8>,
) -> laravel::Result<()> {
    let mut details = line.decrypt_details().await?;
    details.key = key;
    let sealed = details.seal(vereniging, line.id).await?;
    let id = line.id;
    update!(line {
        line_key: index,
        line_key_version: LINE_KEY_VERSION,
        details: sealed,
    })
    .await?;

    AuditRecord::write(actor, AuditAction::BankLineKeyUpgraded, id.into(), None).await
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
pub(super) fn civil(date: jiff::civil::Date) -> laravel::Result<Date> {
    Date::new(date.year(), date.month(), date.day()).ok().or_abort(500)
}
