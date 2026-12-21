// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{model, update};
use laravel::prelude::Enum;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_bank::{AccountNumber, BankTransaction};
use opencash_money::Cents;
use serde::{Deserialize, Serialize};

use super::{BankAccount, BankAccountId, BankError, ForeignLine};
use crate::encryption::{self, KeyError};
use crate::models::{
    AccountId, AuditAction, AuditRecord, BankPaid, Booking, BookingKind, BookingLine, Categories, Declaratie,
    DeclaratieId, Document, DocumentId, JournalEntry, JournalEntryId, KostenplaatsId, LedgerPolicy, LineAsset,
    RecurringBooking, RecurringBookingId, Relatie, RelatieForm, RelatieId, RelatieKind, SubkostenplaatsId, User,
    VerenigingId, typed_iban,
};
use crate::rules::BtwTariefKind;

super::super::id! {
    /// Identifies a bank line.
    BankLineId
}

/// The field of the blind index on a line key.
pub const KEY_INDEX: &str = "bank_lines.line_key";
/// The field of the blind index on a counterparty's IBAN.
pub const COUNTERPARTY_INDEX: &str = "bank_lines.counterparty";

/// A line of an imported statement. It waits in Te verwerken until the penningmeester books it,
/// which gives it its entry.
#[model(table = "bank_lines")]
pub struct BankLine {
    pub id: BankLineId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub bank_account_id: BankAccountId,
    pub bank_statement_id: i64,
    /// The blind index of the line key.
    pub line_key: Vec<u8>,
    /// The version of the derived key the line was stored under (`opencash_bank::LINE_KEY_VERSION`).
    pub line_key_version: i16,
    pub booked_on: Date,
    /// Cents, credit positive: money in on the bank account.
    pub cents: Cents,
    /// [`LineDetails`] as JSON, encrypted as record `bank_lines/<id>/details`.
    pub details: Vec<u8>,
    /// The blind index of the counterparty's IBAN.
    pub counterparty_index: Option<Vec<u8>>,
    pub journal_entry_id: Option<JournalEntryId>,
    /// The stored line this line may repeat, when its key version 1 matched more than one line of
    /// its day.
    pub possible_duplicate_of: Option<BankLineId>,
    /// The penningmeester's decision on a possible duplicate.
    pub duplicate: Option<Duplicate>,
    /// [`BankValues`] the bank gives for a booked line read through Ponto that differ from the
    /// line's own, which it keeps; encrypted as record `bank_lines/<id>/bank_changes`.
    #[default]
    pub bank_changes: Option<Vec<u8>>,
    /// Whether the penningmeester saw [`BankLine::bank_changes`].
    #[default]
    pub bank_changes_seen: bool,
}

/// A part of a bank line the bank changed after OpenCash read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BankChange {
    Date,
    Amount,
    /// The counterparty's name or IBAN.
    Counterparty,
    /// The texts, the transaction code or the payment references.
    Description,
}

/// The date, amount and details of a bank line.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankValues {
    pub booked_on: Date,
    pub cents: Cents,
    pub details: LineDetails,
}

impl BankValues {
    /// The parts in which `other` differs from these values.
    #[must_use]
    pub fn changes(&self, other: &Self) -> Vec<BankChange> {
        let (old, new) = (&self.details, &other.details);
        [
            (self.booked_on != other.booked_on, BankChange::Date),
            (self.cents != other.cents, BankChange::Amount),
            (
                (&old.counterparty, &old.iban) != (&new.counterparty, &new.iban),
                BankChange::Counterparty,
            ),
            (
                (
                    &old.description,
                    &old.code,
                    &old.references,
                    old.reversal,
                    &old.return_reason,
                ) != (
                    &new.description,
                    &new.code,
                    &new.references,
                    new.reversal,
                    &new.return_reason,
                ),
                BankChange::Description,
            ),
        ]
        .into_iter()
        .filter_map(|(changed, part)| changed.then_some(part))
        .collect()
    }
}

/// What the penningmeester decided about a possible duplicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum Duplicate {
    /// The line repeats the stored line; it leaves Te verwerken without an entry.
    Confirmed,
    /// The line is a line of its own; it waits in Te verwerken.
    Kept,
}

/// What a bank line says beyond its date and amount, kept encrypted as one record.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineDetails {
    /// The line key as `LineKey::to_stored` writes it, so its blind index can be rebuilt.
    pub key: String,
    pub counterparty: Option<String>,
    /// The counterparty's IBAN.
    pub iban: Option<String>,
    pub description: String,
    /// The ISO 20022 family code (`BkTxCd/Domn/Fmly/Cd`), or the bank's own code without one.
    pub code: Option<String>,
    /// The end-to-end id of each payment that has one, which names the invoice a collection pays.
    #[serde(default)]
    pub references: Vec<String>,
    /// Whether the line reverses an earlier one, or the reason code of a return.
    #[serde(default)]
    pub reversal: bool,
    #[serde(default)]
    pub return_reason: Option<String>,
}

/// How the penningmeester books a bank line: the account against the bank, with its kostenplaats,
/// and the btw tariff the amount includes when the vereniging is btw-plichtig.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Processing {
    /// The account the line books on; a recurring booking brings its own lines instead.
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub description: String,
    /// The tariff the line's amount includes.
    pub btw: Option<BtwTariefKind>,
    /// The btw the invoice states, when it is typed over the tariff's amount.
    #[validate(min_value(0).message("btwAmount"))]
    pub btw_cents: Option<i64>,
    /// Why a typed btw amount differs from the tariff by more than a cent; kept with the entry.
    #[validate(max_length(500).message("descriptionLength"))]
    pub reason: Option<String>,
    /// A document still to link, which the entry gets.
    pub document: Option<DocumentId>,
    /// The approved declaratie the line repays, which it closes.
    pub declaratie: Option<DeclaratieId>,
    /// The recurring booking whose due booking the line pays: its lines replace the account.
    pub recurring: Option<RecurringBookingId>,
    /// The relatie whose open item the line books, on an account that holds open items.
    pub relatie: Option<RelatieId>,
    /// Adds the counterparty as a new relatie and names it on the line.
    #[serde(default)]
    pub new_relatie: bool,
    /// The fixed asset money out on an asset account makes, posted with the entry.
    pub asset: Option<LineAsset>,
}

/// The booking OpenCash proposes for a bank line: the way the last line from the same
/// counterparty was booked.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Proposal {
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

#[derive(db::FromRow)]
struct Booked {
    counterparty_index: Vec<u8>,
    account_id: AccountId,
    kostenplaats_id: Option<KostenplaatsId>,
    subkostenplaats_id: Option<SubkostenplaatsId>,
}

impl LineDetails {
    /// Reads the details of a transaction: the counterparty of its first payment, and the
    /// remittance and additional texts as its description.
    pub(super) fn of(key: String, transaction: &BankTransaction) -> Self {
        let payment = transaction.payments.first();
        let party =
            payment.and_then(|payment| payment.counterparty(transaction.amount.direction, transaction.reversal));
        let iban = party
            .and_then(|party| party.account.as_ref())
            .and_then(|account| match account {
                AccountNumber::Iban(iban) => Some(iban.as_str().to_owned()),
                AccountNumber::Other { .. } => None,
            });
        let mut texts: Vec<&str> = Vec::new();
        for payment in &transaction.payments {
            texts.extend(payment.remittance.unstructured.iter().map(String::as_str));
            texts.extend(
                payment
                    .remittance
                    .structured
                    .iter()
                    .map(|reference| reference.reference.as_str()),
            );
            texts.extend(payment.additional_info.as_deref());
        }
        texts.extend(transaction.additional_info.as_deref());
        let code = match (&transaction.code.domain, &transaction.code.proprietary) {
            (Some(domain), _) => Some(domain.family.clone()),
            (None, Some(own)) => Some(own.code.clone()),
            (None, None) => None,
        };

        let payments = &transaction.payments;
        Self {
            key,
            counterparty: party.and_then(|party| party.name.clone()),
            iban,
            description: texts.join(" "),
            code,
            references: payments
                .iter()
                .filter_map(|payment| payment.references.end_to_end_id.clone())
                .collect(),
            reversal: transaction.reversal,
            return_reason: payments.iter().find_map(|payment| payment.return_reason.clone()),
        }
    }

    pub(super) async fn seal(&self, vereniging: VerenigingId, id: BankLineId) -> laravel::Result<Vec<u8>> {
        encryption::encrypt(
            vereniging,
            &encryption::record("bank_lines", id, "details"),
            &serde_json::to_vec(self)?,
        )
        .await
    }
}

/// Books a bank line as a memoriaal on `date`: the bank's ledger account `bank` against `against`
/// for `cents`, a debit on the bank for money in.
pub(super) fn memoriaal(
    date: Date,
    description: String,
    bank: AccountId,
    mut against: BookingLine,
    cents: i64,
    money_in: bool,
) -> Booking {
    let (debit, credit) = if money_in {
        (Some(cents), None)
    } else {
        (None, Some(cents))
    };
    against.debit = credit;
    against.credit = debit;

    Booking {
        kind: BookingKind::Memoriaal,
        date,
        description,
        from: None,
        to: None,
        cents: None,
        lines: vec![
            against,
            BookingLine {
                account: bank,
                kostenplaats: None,
                subkostenplaats: None,
                cents: None,
                debit,
                credit,
                btw: None,
                btw_cents: None,
                rubriek: None,
                rgs_mutatie: None,
                relatie: None,
                asset: None,
            },
        ],
        concept: None,
        recurring: None,
        reason: None,
        document: None,
        files: None,
    }
}

impl BankLine {
    /// Lists the lines of `vereniging` that wait in Te verwerken, by date.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn waiting(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & Self::journal_entry_id.is_null()
                    & Self::duplicate.is_distinct_from(Some(Duplicate::Confirmed)),
            )
            .order_by(Self::booked_on)
            .order_by(Self::id)
            .get()
            .await
    }

    /// Counts the lines of `vereniging` that wait in Te verwerken, those in another currency
    /// included.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn count_waiting(vereniging: VerenigingId) -> laravel::Result<u64> {
        let euro = Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & Self::journal_entry_id.is_null()
                    & Self::duplicate.is_distinct_from(Some(Duplicate::Confirmed)),
            )
            .count()
            .await?;

        Ok(euro + ForeignLine::count_waiting(vereniging, None).await?)
    }

    /// Counts the lines of `vereniging` booked on or before `until` that wait in Te verwerken,
    /// those in another currency included.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn waiting_until(vereniging: VerenigingId, until: Date) -> laravel::Result<u64> {
        let euro = Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & Self::journal_entry_id.is_null()
                    & Self::duplicate.is_distinct_from(Some(Duplicate::Confirmed))
                    & Self::booked_on.le(until),
            )
            .count()
            .await?;

        Ok(euro + ForeignLine::count_waiting(vereniging, Some(until)).await?)
    }

    /// Decrypts the details.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the details do not decrypt for this line.
    pub async fn decrypt_details(&self) -> laravel::Result<LineDetails> {
        let plaintext = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("bank_lines", self.id, "details"),
            &self.details,
        )
        .await?;

        serde_json::from_slice(&plaintext).map_err(|_| KeyError::Undecryptable.into())
    }

    /// Proposes a booking for each counterparty IBAN index: the account, kostenplaats and
    /// subkostenplaats of the last booked line from it, other than the bank account's own line.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn proposals(vereniging: VerenigingId) -> laravel::Result<HashMap<Vec<u8>, Proposal>> {
        let rows = db::query!(
            "SELECT DISTINCT ON (b.counterparty_index) b.counterparty_index, l.account_id, l.kostenplaats_id,
                    l.subkostenplaats_id
               FROM bank_lines b
               JOIN bank_accounts a ON a.vereniging_id = b.vereniging_id AND a.id = b.bank_account_id
               JOIN journal_lines l ON l.vereniging_id = b.vereniging_id AND l.journal_entry_id = b.journal_entry_id
                                   AND l.account_id <> a.account_id
              WHERE b.vereniging_id = {vereniging} AND b.counterparty_index IS NOT NULL
              ORDER BY b.counterparty_index, b.id DESC, l.id"
        )
        .select_as::<Booked>()
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    row.counterparty_index,
                    Proposal {
                        account: row.account_id,
                        kostenplaats: row.kostenplaats_id,
                        subkostenplaats: row.subkostenplaats_id,
                    },
                )
            })
            .collect())
    }

    /// Books a waiting line of `actor`'s vereniging as one entry on its date: the bank's ledger
    /// account against `form.account`, links the line and `form.document` to it, and closes the
    /// declaratie `form.declaratie` it repays. With a btw tariff the line books as Geld uit or Geld
    /// in, which splits off the btw; money in on a cost (a credit note) or out on an income (a
    /// refund) lowers that btw.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a line of another
    /// vereniging, [`BankError::Processed`] for a line that has its entry, the validation errors of
    /// the booking form on `lines.0.*`, `reason` and `date`, a validation error on `account` when
    /// the form names none and on `recurring` for a recurring booking the line does not pay, and the
    /// errors of [`Document::link`] and of closing the declaratie.
    // NOTE: docs/ARCHITECTURE.md 6 (owner, 2026-12-14): an imported line is booked only when the
    // penningmeester processes it, through the checks of the booking forms.
    pub async fn process(
        actor: &User,
        source: &str,
        id: BankLineId,
        form: Processing,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut line = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if line.journal_entry_id.is_some() || line.duplicate == Some(Duplicate::Confirmed) {
            return Err(BankError::Processed.into());
        }
        let bank = BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(vereniging) & BankAccount::id.eq(line.bank_account_id))
            .first_or_fail()
            .await?;
        let amount = line.cents.magnitude().get();
        let mut recurring = match form.recurring {
            Some(id) => Some(RecurringBooking::of(actor, id).await?),
            None => None,
        };
        let booking = match (&recurring, form.account) {
            (Some(template), _) => {
                let pays = template.running()
                    && template.account_id == Some(bank.account_id)
                    && template.cents == Some(line.cents)
                    && template.pays(&line)
                    && form.declaratie.is_none();
                if !pays {
                    invalid!(recurring => "recurringMismatch");
                }
                let mut booking = template.draft().await?.booking(line.booked_on)?;
                booking.from = Some(bank.account_id);
                booking.description = form.description;
                booking
            }
            (None, None) => invalid!(account => "required"),
            (None, Some(account)) if form.btw.is_some() || form.btw_cents.is_some() || form.asset.is_some() => {
                // NOTE: Wet OB 1968 art. 15 (voorbelasting) and art. 9 (the tariffs): Geld uit and Geld
                // in split the amount incl. btw by tariff, so a bank line takes the same split. Art. 34f
                // and 29 make a credit note or a refund lower the btw, so either result account goes.
                Booking {
                    kind: if line.cents > Cents::ZERO {
                        BookingKind::In
                    } else {
                        BookingKind::Uit
                    },
                    date: line.booked_on,
                    description: form.description,
                    from: Some(bank.account_id),
                    to: None,
                    cents: None,
                    lines: vec![BookingLine {
                        account,
                        kostenplaats: form.kostenplaats,
                        subkostenplaats: form.subkostenplaats,
                        cents: Some(amount),
                        debit: None,
                        credit: None,
                        btw: form.btw,
                        btw_cents: form.btw_cents,
                        rubriek: None,
                        rgs_mutatie: None,
                        relatie: None,
                        asset: form.asset,
                    }],
                    concept: None,
                    recurring: None,
                    reason: form.reason,
                    document: None,
                    files: None,
                }
            }
            (None, Some(account)) => {
                let relatie = if form.new_relatie {
                    Some(Self::new_relatie(actor, &line).await?)
                } else {
                    form.relatie
                };
                let against = BookingLine {
                    account,
                    kostenplaats: form.kostenplaats,
                    subkostenplaats: form.subkostenplaats,
                    cents: None,
                    debit: None,
                    credit: None,
                    btw: None,
                    btw_cents: None,
                    rubriek: None,
                    rgs_mutatie: None,
                    relatie,
                    asset: None,
                };
                memoriaal(
                    line.booked_on,
                    form.description,
                    bank.account_id,
                    against,
                    amount,
                    line.cents > Cents::ZERO,
                )
            }
        };
        let reason = booking.reason.clone().filter(|reason| !reason.trim().is_empty());
        let mut entry = booking.entry(vereniging, Categories::Either).await?;
        // NOTE: Wet OB 1968 art. 15 lid 1 onder a: a Mollie invoice's btw is deducted at its date
        // (#782), so btw on the bank line that pays it asks why (people decide, OpenCash reminds).
        if form.btw.is_some() {
            let description = line.decrypt_details().await?.description;
            if BankPaid::of(vereniging).await?.pays(line.cents, &description).is_some() {
                let Some(reason) = reason else {
                    invalid!(reason => "mollieInvoiceBtw");
                };
                entry = entry.because(reason);
            }
        }
        let posted = JournalEntry::post(actor, source, entry).await?;
        update!(line {
            journal_entry_id: Some(posted.id)
        })
        .await?;
        if let Some(document) = form.document {
            Document::link(actor, document, posted.id).await?;
        }
        if let (Some(declaratie), Some(account)) = (form.declaratie, form.account) {
            Declaratie::pay(actor, declaratie, line.cents, account, posted.id).await?;
        }
        if let Some(template) = &mut recurring {
            template.advance().await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::BankLineProcessed, id.into(), Some(source)).await?;

        Ok(posted)
    }

    /// Adds the line's counterparty as a relatie under the name and IBAN the bank gave.
    ///
    /// # Errors
    ///
    /// Returns a validation error on `relatie` for a line without a counterparty name, and the
    /// errors of [`Relatie::add`].
    // NOTE: #973 (owner, 2026-12-19): a bank line from an unknown IBAN proposes a new relatie with
    // the bank's counterparty name, made with one click.
    async fn new_relatie(actor: &User, line: &Self) -> laravel::Result<RelatieId> {
        let details = line.decrypt_details().await?;
        let Some(name) = details.counterparty.as_deref().filter(|name| !name.trim().is_empty()) else {
            invalid!(relatie => "relatie");
        };
        let iban = details.iban.as_deref().and_then(typed_iban);
        let form = RelatieForm {
            name,
            kind: RelatieKind::Overig,
            iban: iban.as_ref(),
        };

        Ok(Relatie::add(actor, form).await?.id)
    }

    /// Records the penningmeester's decision on a possible duplicate that waits in Te verwerken: a
    /// confirmed duplicate leaves Te verwerken without an entry, a kept line waits to be booked.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a line of another
    /// vereniging or a line that is no possible duplicate, and [`BankError::Decided`] for a line
    /// decided or booked before.
    // NOTE: #564 (owner, 2026-12-18): people decide, OpenCash reminds; the penningmeester confirms a
    // possible duplicate or keeps both lines.
    pub async fn decide(actor: &User, source: &str, id: BankLineId, decision: Duplicate) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let mut line = Self::query()
            .filter(
                Self::vereniging_id.eq(actor.vereniging_id)
                    & Self::id.eq(id)
                    & Self::possible_duplicate_of.is_not_null(),
            )
            .lock_for_update()
            .first_or_fail()
            .await?;
        if line.duplicate.is_some() || line.journal_entry_id.is_some() {
            return Err(BankError::Decided.into());
        }
        update!(line {
            duplicate: Some(decision)
        })
        .await?;
        let action = match decision {
            Duplicate::Confirmed => AuditAction::BankLineDuplicateConfirmed,
            Duplicate::Kept => AuditAction::BankLineDuplicateKept,
        };

        AuditRecord::write(Some(actor.id), action, id.into(), Some(source)).await
    }

    /// Takes the values Ponto now gives for this line, read before: a waiting line takes them, with
    /// an audit record; a booked line keeps its own and stores the bank's beside them. Returns
    /// whether the line changed, so a read of the same values changes nothing.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] and the database's error.
    // NOTE: Ponto Connect v2 API reference, "List Transactions": a transaction keeps its id and
    // shows its values as last synchronized (`updatedAt`); BW 2:10 lid 1: a booked line stays as
    // it was booked, and the penningmeester corrects with a new entry.
    pub(super) async fn take_bank_values(mut self, bank: BankValues, source: &str) -> laravel::Result<bool> {
        let own = BankValues {
            booked_on: self.booked_on,
            cents: self.cents,
            details: self.decrypt_details().await?,
        };
        let changed = own != bank;
        let id = self.id;
        let vereniging = self.vereniging_id;

        if self.journal_entry_id.is_none() {
            if !changed {
                return Ok(false);
            }
            let counterparty_index = match &bank.details.iban {
                Some(iban) => Some(Self::index_of_counterparty(vereniging, iban).await?),
                None => None,
            };
            let sealed = bank.details.seal(vereniging, id).await?;
            update!(self {
                booked_on: bank.booked_on,
                cents: bank.cents,
                details: sealed,
                counterparty_index,
            })
            .await?;
            AuditRecord::write(None, AuditAction::BankLineCorrectedByBank, id.into(), Some(source)).await?;
            return Ok(true);
        }
        let noted = changed.then_some(bank);
        if self.bank_values().await? == noted {
            return Ok(false);
        }
        let bank_changes = match &noted {
            Some(bank) => Some(
                encryption::encrypt(
                    vereniging,
                    &encryption::record("bank_lines", id, "bank_changes"),
                    &serde_json::to_vec(bank)?,
                )
                .await?,
            ),
            None => None,
        };
        update!(self {
            bank_changes,
            bank_changes_seen: false,
        })
        .await?;
        AuditRecord::write(None, AuditAction::BankLineChangedByBank, id.into(), Some(source)).await?;

        Ok(true)
    }

    /// The values the bank now gives for this booked line where they differ from its own.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`].
    pub async fn bank_values(&self) -> laravel::Result<Option<BankValues>> {
        let Some(sealed) = &self.bank_changes else {
            return Ok(None);
        };
        let plaintext = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("bank_lines", self.id, "bank_changes"),
            sealed,
        )
        .await?;

        serde_json::from_slice(&plaintext)
            .map(Some)
            .map_err(|_| KeyError::Undecryptable.into())
    }

    /// Lists the booked lines of `vereniging` whose changes by the bank the penningmeester has not
    /// seen, by date.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn changed_by_bank(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(
                Self::vereniging_id.eq(vereniging)
                    & Self::bank_changes.is_not_null()
                    & Self::bank_changes_seen.eq(false),
            )
            .order_by(Self::booked_on)
            .order_by(Self::id)
            .get()
            .await
    }

    /// Marks what the bank changed in booked line `id` as seen by `actor`, the penningmeester.
    ///
    /// # Errors
    ///
    /// Aborts with 403 for another role and 404 for a line with nothing to see, and returns the
    /// database's error.
    pub async fn see_bank_changes(actor: &User, source: &str, id: BankLineId) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let mut line = Self::query()
            .filter(
                Self::vereniging_id.eq(actor.vereniging_id)
                    & Self::id.eq(id)
                    & Self::bank_changes.is_not_null()
                    & Self::bank_changes_seen.eq(false),
            )
            .lock_for_update()
            .first_or_fail()
            .await?;
        update!(line {
            bank_changes_seen: true
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::BankLineBankChangesSeen,
            id.into(),
            Some(source),
        )
        .await
    }

    /// Returns the blind index of a line key under the vereniging's current key.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`].
    pub(crate) async fn index_of_key(vereniging: VerenigingId, key: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, KEY_INDEX, key.as_bytes()).await
    }

    /// Returns the blind index of a counterparty's IBAN under the vereniging's current key.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`].
    pub(crate) async fn index_of_counterparty(vereniging: VerenigingId, iban: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, COUNTERPARTY_INDEX, iban.as_bytes()).await
    }
}
