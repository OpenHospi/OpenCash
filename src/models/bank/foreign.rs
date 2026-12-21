// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::import::civil;
use super::line::{KEY_INDEX, memoriaal};
use super::{BankAccount, BankAccountId, BankError, BankLine};
use crate::encryption::{self, KeyError};
use crate::models::{
    AccountId, AuditAction, AuditRecord, BookingLine, Categories, JournalEntry, JournalEntryId, KostenplaatsId,
    LedgerPolicy, SubkostenplaatsId, User, VerenigingId,
};
use crate::ponto::ForeignTransaction;

super::super::id! {
    /// Identifies a bank line in another currency.
    ForeignLineId
}

/// A line read through Ponto in another currency than the euro. OpenCash never turns it into
/// euros: it waits in Te verwerken until the penningmeester books it at the euro amount they enter.
#[model(table = "bank_foreign_lines")]
pub struct ForeignLine {
    pub id: ForeignLineId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub bank_account_id: BankAccountId,
    /// The line key, encrypted as record `bank_foreign_lines/<id>/key`.
    pub key: Vec<u8>,
    /// The blind index of the line key.
    pub key_index: Vec<u8>,
    pub booked_on: Date,
    /// The ISO 4217 code.
    pub currency: String,
    /// The amount in [`ForeignLine::currency`], credit positive, as an exact decimal.
    pub amount: String,
    /// [`ForeignDetails`] as JSON, encrypted as record `bank_foreign_lines/<id>/details`.
    pub details: Vec<u8>,
    pub journal_entry_id: Option<JournalEntryId>,
}

/// What a line in another currency says beyond its date and amount.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignDetails {
    pub counterparty: Option<String>,
    /// The counterparty's account, an IBAN or another number.
    pub account: Option<String>,
    pub description: String,
}

/// How the penningmeester books a line in another currency: the account against the bank, and the
/// amount in euro.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct ForeignProcessing {
    #[validate(required.message("required"))]
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub description: String,
    /// The amount in euro, in cents.
    #[validate(required.message("required"), min_value(1).message("amount"))]
    pub cents: i64,
}

impl ForeignLine {
    /// Lists the lines of `vereniging` that wait in Te verwerken, by date.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn waiting(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::journal_entry_id.is_null())
            .order_by(Self::booked_on)
            .order_by(Self::id)
            .get()
            .await
    }

    /// Counts the lines of `vereniging` that wait in Te verwerken, those booked on or before
    /// `until` when given.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn count_waiting(vereniging: VerenigingId, until: Option<Date>) -> laravel::Result<u64> {
        let mut query = Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::journal_entry_id.is_null());
        if let Some(until) = until {
            query = query.filter(Self::booked_on.le(until));
        }

        query.count().await
    }

    /// Decrypts the details.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the details do not decrypt for this line.
    pub async fn decrypt_details(&self) -> laravel::Result<ForeignDetails> {
        let plaintext = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("bank_foreign_lines", self.id, "details"),
            &self.details,
        )
        .await?;

        serde_json::from_slice(&plaintext).map_err(|_| KeyError::Undecryptable.into())
    }

    /// Stores the lines of bank account `account` read through Ponto from `from` on that it does
    /// not hold yet, each with an audit record naming the run `source`.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] and the database's error.
    pub async fn store_read(
        vereniging: VerenigingId,
        account: BankAccountId,
        from: Date,
        lines: &[ForeignTransaction],
        source: &str,
    ) -> laravel::Result<()> {
        for line in lines {
            let booked_on = civil(line.booked_on)?;
            let key = line.key.to_stored();
            if booked_on < from || Self::stored(vereniging, account, &key).await? {
                continue;
            }
            let index = BankLine::index_of_key(vereniging, &key).await?;
            // The id comes first, because it is bound into the ciphertexts.
            let id = db::query!("SELECT nextval('bank_foreign_lines_id_seq')")
                .scalar::<ForeignLineId>()
                .await?
                .or_abort(500)?;
            let record = |column| encryption::record("bank_foreign_lines", id, column);
            let sealed_key = encryption::encrypt(vereniging, &record("key"), key.as_bytes()).await?;
            let details = ForeignDetails {
                counterparty: line.counterparty.clone(),
                account: line.account.clone(),
                description: line.description.clone(),
            };
            let details = encryption::encrypt(vereniging, &record("details"), &serde_json::to_vec(&details)?).await?;
            // The unique key on (vereniging, account, key index) keeps a line once, also against a
            // read that runs at the same time.
            let inserted = db::query!(
                "INSERT INTO bank_foreign_lines (id, bank_account_id, key, key_index, booked_on, currency, amount,
                                                 details)
                 VALUES ({id}, {account}, {sealed_key}, {index}, {booked_on}, {line.currency}, {line.amount},
                         {details})
                 ON CONFLICT DO NOTHING"
            )
            .insert()
            .await?;
            if inserted.rows_affected() == 1 {
                AuditRecord::write(None, AuditAction::BankForeignLineRead, id.into(), Some(source)).await?;
            }
        }

        Ok(())
    }

    /// Whether `account` holds a line under `key`, by its blind index under the current data key or
    /// a retiring one.
    async fn stored(vereniging: VerenigingId, account: BankAccountId, key: &str) -> laravel::Result<bool> {
        let current = BankLine::index_of_key(vereniging, key).await?;
        let retiring = encryption::retiring_blind_index(vereniging, KEY_INDEX, key.as_bytes()).await?;
        for candidate in std::iter::once(current).chain(retiring) {
            let found = Self::query()
                .filter(
                    Self::vereniging_id.eq(vereniging)
                        & Self::bank_account_id.eq(account)
                        & Self::key_index.eq(candidate),
                )
                .exists()
                .await?;
            if found {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Books a waiting line of `actor`'s vereniging as a memoriaal on its date: the bank's ledger
    /// account against `form.account` for the euro amount `form.cents`, a debit on the bank for money
    /// in, and links the line to it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for a line of another vereniging,
    /// [`BankError::Processed`] for a line that has its entry, and the validation errors of the
    /// booking on `lines.*` and `date`.
    // NOTE: reliability.md, Money: the euro amount is the penningmeester's, at the rate the bank
    // applied, so OpenCash converts nothing (#1124).
    pub async fn process(
        actor: &User,
        source: &str,
        id: ForeignLineId,
        form: ForeignProcessing,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut line = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if line.journal_entry_id.is_some() {
            return Err(BankError::Processed.into());
        }
        let bank = BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(vereniging) & BankAccount::id.eq(line.bank_account_id))
            .first_or_fail()
            .await?;
        let against = BookingLine {
            account: form.account,
            kostenplaats: form.kostenplaats,
            subkostenplaats: form.subkostenplaats,
            cents: None,
            debit: None,
            credit: None,
            btw: None,
            btw_cents: None,
            rubriek: None,
            rgs_mutatie: None,
            relatie: None,
            asset: None,
        };
        let money_in = !line.amount.starts_with('-');
        let booking = memoriaal(
            line.booked_on,
            form.description,
            bank.account_id,
            against,
            form.cents,
            money_in,
        );
        let entry = booking.entry(vereniging, Categories::Either).await?;
        let posted = JournalEntry::post(actor, source, entry).await?;
        update!(line {
            journal_entry_id: Some(posted.id)
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::BankForeignLineProcessed,
            id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }
}
