// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's bank accounts, the statements imported for them and the lines that wait in
//! Te verwerken (docs/ARCHITECTURE.md 5 and 6).

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_bank::{ArchiveError, Iban, MaskedIban, ReadError};
use opencash_money::Cents;
use serde::Serialize;

use crate::encryption;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Kostenplaats, KostenplaatsId, LedgerPolicy, PontoAccount,
    PontoConnection, User, UserId, VerenigingId, today,
};

mod file;
mod foreign;
mod import;
mod line;

pub use file::{BankFile, BankFileId};
pub use foreign::{ForeignDetails, ForeignLine, ForeignLineId, ForeignProcessing};
pub use import::{BankStatement, BankStatements, Imported, PONTO, UPLOAD};
pub use line::{
    BankChange, BankLine, BankLineId, BankValues, COUNTERPARTY_INDEX, Duplicate, KEY_INDEX, LineDetails, Processing,
    Proposal,
};

super::id! {
    /// Identifies a bank account of the vereniging.
    BankAccountId
}

/// The largest statement upload, a camt.053 file or a ZIP file of them: a year of daily statements
/// of a few accounts is well under 1 MB packed.
pub const MAX_UPLOAD_BYTES: u64 = 10 * 1024 * 1024;

/// The field of the blind index on a bank account's IBAN.
const IBAN_INDEX: &str = "bank_accounts.iban";

/// Why a statement file or a bank line is refused.
#[derive(Debug, thiserror::Error, Status)]
pub enum BankError {
    #[error("the file is no camt.053 statement OpenCash reads: {0}")]
    #[status(422)]
    Unreadable(#[from] ReadError),
    #[error("the ZIP file is refused: {0}")]
    #[status(422)]
    Archive(#[from] ArchiveError),
    #[error("the entry {0} of the ZIP file is no camt.053 statement OpenCash reads: {1}")]
    #[status(422)]
    UnreadableEntry(String, ReadError),
    #[error("a statement names its account without an IBAN")]
    #[status(422)]
    NoIban,
    #[error("the statement's account {0} is no bank account of the vereniging")]
    #[status(422)]
    UnknownAccount(MaskedIban),
    #[error("the bank line has its entry already")]
    #[status(422)]
    Processed,
    #[error("the possible duplicate is decided already")]
    #[status(422)]
    Decided,
    #[error("bank lines of the boekjaar still wait in Te verwerken")]
    #[status(422)]
    LinesWaiting,
}

/// A bank account of the vereniging: the IBAN its statements name and the ledger account its lines
/// book to. The penningmeester declared it the vereniging's own when registering it.
#[model(table = "bank_accounts")]
pub struct BankAccount {
    pub id: BankAccountId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The ledger account, under RGS `BLimBan`.
    pub account_id: AccountId,
    /// Encrypted as record `bank_accounts/<id>/iban`.
    pub iban: Vec<u8>,
    /// The blind index of the IBAN.
    pub iban_index: Vec<u8>,
    pub declared_by: UserId,
    #[default]
    pub declared_at: Timestamp,
}

/// A bank account the penningmeester registers.
#[laravel::input]
#[validate(authenticated)]
pub struct Registration {
    #[validate(required.message("required"))]
    pub account: AccountId,
    #[validate(required.message("required"), max_length(42).message("iban"))]
    pub iban: String,
    pub kostenplaats: Option<KostenplaatsId>,
    /// The statement that the account is the vereniging's own.
    #[serde(default)]
    pub own: bool,
}

/// Reads an IBAN as a person types it, with spaces and in any case.
#[must_use]
pub fn typed_iban(typed: &str) -> Option<Iban> {
    let compact: String = typed.chars().filter(|c| !c.is_whitespace()).collect();

    Iban::parse(&compact.to_ascii_uppercase()).ok()
}

impl BankAccount {
    /// Registers a bank account of `actor`'s vereniging on an enabled bank account of the ledger,
    /// which takes `kostenplaats` as its own.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `own` without
    /// the statement, on `iban` for an IBAN that fails its check or is registered already, on
    /// `account` for a ledger account that is no enabled bank account or has a bank account, on
    /// `kostenplaats` for an inactive or unknown one, and a [`KeyError`](encryption::KeyError).
    // NOTE: docs/ARCHITECTURE.md 5 (owner, 2026-12-15): only accounts in the vereniging's name;
    // the penningmeester declares it, and each statement is checked against the registered IBANs.
    pub async fn register(actor: &User, form: Registration) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        if !form.own {
            invalid!(own => "bankOwn");
        }
        let Some(iban) = typed_iban(&form.iban) else {
            invalid!(iban => "iban");
        };
        let ledger = Account::bookable(vereniging, today()?)
            .await?
            .into_iter()
            .find(|account| account.id == form.account && account.rgs_code.starts_with("BLimBan"));
        if ledger.is_none() {
            invalid!(account => "bankLedger");
        }
        let taken = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::account_id.eq(form.account))
            .exists()
            .await?;
        if taken {
            invalid!(account => "bankLedgerTaken");
        }
        if Self::by_iban(vereniging, &iban).await?.is_some() {
            invalid!(iban => "ibanTaken");
        }
        if let Some(place) = form.kostenplaats {
            let active = Kostenplaats::query()
                .filter(
                    Kostenplaats::vereniging_id.eq(vereniging)
                        & Kostenplaats::id.eq(place)
                        & Kostenplaats::active.eq(true),
                )
                .exists()
                .await?;
            if !active {
                invalid!(kostenplaats => "kostenplaats");
            }
        }
        let bank = Self::declare(vereniging, form.account, &iban, actor.id, None).await?;
        let mut account = Account::query()
            .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(form.account))
            .first_or_fail()
            .await?;
        if account.kostenplaats_id != form.kostenplaats {
            update!(account {
                kostenplaats_id: form.kostenplaats
            })
            .await?;
            AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account.id.into(), None).await?;
        }

        Ok(bank)
    }

    /// Stores bank account `iban` of `vereniging` on ledger account `account`, declared by
    /// `declared_by`, from `source` when no request made it.
    ///
    /// # Errors
    ///
    /// Returns the database's refusal of an IBAN or a ledger account that has a bank account, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn declare(
        vereniging: VerenigingId,
        account: AccountId,
        iban: &Iban,
        declared_by: UserId,
        source: Option<&str>,
    ) -> laravel::Result<Self> {
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('bank_accounts_id_seq')")
            .scalar::<BankAccountId>()
            .await?
            .or_abort(500)?;
        let bank = create!(BankAccount {
            id,
            vereniging_id: vereniging,
            account_id: account,
            iban: encryption::encrypt(
                vereniging,
                &encryption::record("bank_accounts", id, "iban"),
                iban.as_str().as_bytes()
            )
            .await?,
            iban_index: encryption::blind_index(vereniging, IBAN_INDEX, iban.as_str().as_bytes()).await?,
            declared_by,
        })
        .await?;
        AuditRecord::write(Some(declared_by), AuditAction::BankAccountRegistered, id.into(), source).await?;

        Ok(bank)
    }

    /// Makes `kostenplaats` the owner of the bank account's ledger account, or unlinks it with
    /// `None`, through [`Kostenplaats::own_accounts`] of the old and the new owner.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on
    /// `kostenplaats` for one of another vereniging, and the errors of
    /// [`Kostenplaats::own_accounts`].
    pub async fn set_kostenplaats(&self, actor: &User, kostenplaats: Option<KostenplaatsId>) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = self.vereniging_id;
        let account = Account::query()
            .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(self.account_id))
            .first_or_fail()
            .await?;
        if account.kostenplaats_id == kostenplaats {
            return Ok(());
        }
        let owned = |place: KostenplaatsId| async move {
            Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::kostenplaats_id.eq(Some(place)))
                .get()
                .await
                .map(|accounts| accounts.into_iter().map(|account| account.id).collect::<Vec<_>>())
        };
        let new = match kostenplaats {
            Some(place) => {
                let found = Kostenplaats::query()
                    .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.eq(place))
                    .first()
                    .await?;
                let Some(found) = found else {
                    invalid!(kostenplaats => "kostenplaats");
                };
                Some(found)
            }
            None => None,
        };
        if let Some(old) = account.kostenplaats_id {
            let mut keep = owned(old).await?;
            keep.retain(|id| *id != account.id);
            Kostenplaats::of(actor, old).await?.own_accounts(actor, &keep).await?;
        }
        if let Some(new) = new {
            let mut accounts = owned(new.id).await?;
            accounts.push(account.id);
            new.own_accounts(actor, &accounts).await?;
        }

        Ok(())
    }

    /// Lists the bank accounts of `vereniging`, the first registered first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::id)
            .get()
            .await
    }

    /// Finds the bank account of `vereniging` with `iban`, also while a data key replacement has
    /// not yet reindexed it.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    pub async fn by_iban(vereniging: VerenigingId, iban: &Iban) -> laravel::Result<Option<Self>> {
        let value = iban.as_str().as_bytes();
        let mut indexes = vec![encryption::blind_index(vereniging, IBAN_INDEX, value).await?];
        indexes.extend(encryption::retiring_blind_index(vereniging, IBAN_INDEX, value).await?);
        for index in indexes {
            let found = Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::iban_index.eq(index))
                .first()
                .await?;
            if found.is_some() {
                return Ok(found);
            }
        }

        Ok(None)
    }

    /// Decrypts the IBAN.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the IBAN does not decrypt for this bank account.
    pub async fn decrypt_iban(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("bank_accounts", self.id, "iban"),
            &self.iban,
        )
        .await
    }

    /// Returns the balance of the bank's ledger account on `on`, in cents, debit positive: every
    /// posted line up to that day, the beginbalans included.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn ledger_on(&self, on: Date) -> laravel::Result<Cents> {
        db::query!(
            "SELECT coalesce(sum(l.amount), 0)::bigint FROM ledger_lines l
              WHERE l.vereniging_id = {self.vereniging_id} AND l.account_id = {self.account_id} AND l.booked_on <= {on}"
        )
        .scalar::<Cents>()
        .await?
        .or_abort(500)
    }

    /// Sets the bank's last known balance against the ledger on that day; `None` before the first
    /// statement with a closing balance.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and an error for a sum out of range.
    // NOTE: decision of 2026-12-19 on #181: an account Ponto reads is set against Ponto's booked
    // balance at its synchronization, and a difference warns; an uploaded one against the closing
    // balance of its last statement.
    pub async fn reconciliation(&self) -> laravel::Result<Option<Reconciliation>> {
        let read_at = PontoConnection::of(self.vereniging_id)
            .await?
            .and_then(|connection| connection.read_at);
        let read = PontoAccount::query()
            .filter(PontoAccount::vereniging_id.eq(self.vereniging_id) & PontoAccount::bank_account_id.eq(self.id))
            .first()
            .await?;
        // Only after OpenCash read every line up to Ponto's balance does a difference mean anything.
        let balance = match read
            .and_then(|read| read.current_balance_cents.zip(read.balance_at))
            .filter(|&(_, at)| read_at.is_some_and(|read_at| read_at >= at))
        {
            Some((cents, at)) => Some((at.in_tz("Europe/Amsterdam")?.date(), cents, false, true)),
            None => BankStatement::query()
                .filter(
                    BankStatement::vereniging_id.eq(self.vereniging_id)
                        & BankStatement::bank_account_id.eq(self.id)
                        & BankStatement::source.eq(UPLOAD),
                )
                .order_by(BankStatement::closing_on.desc())
                .order_by(BankStatement::id.desc())
                .first()
                .await?
                .and_then(|statement| {
                    statement
                        .closing_cents
                        .map(|cents| (statement.closing_on, cents, statement.gap, false))
                }),
        };
        let Some((statement, bank, gap, ponto)) = balance else {
            return Ok(None);
        };
        let ledger = self.ledger_on(statement).await?;

        Ok(Some(Reconciliation {
            statement,
            bank,
            ledger,
            difference: bank.checked_sub(ledger)?,
            gap,
            ponto,
        }))
    }

    /// Returns the blind index of `iban` under the vereniging's current key, for a data key
    /// replacement that rebuilds it.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError).
    pub(crate) async fn index_of_iban(vereniging: VerenigingId, iban: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, IBAN_INDEX, iban.as_bytes()).await
    }
}

/// A bank account's last known balance beside the ledger on that day.
#[derive(Debug, Serialize)]
pub struct Reconciliation {
    /// The day of the balance: the statement's closing date or Ponto's synchronization.
    pub statement: Date,
    pub bank: Cents,
    pub ledger: Cents,
    pub difference: Cents,
    /// The statement does not follow on from the one before.
    pub gap: bool,
    pub ponto: bool,
}
