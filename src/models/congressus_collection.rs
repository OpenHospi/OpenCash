// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The direct debits and storno of Congressus sale invoices on the bank statement: a waiting bank
//! line proposed against the invoices it collects or returns, booked against their receivable
//! (#698).

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::model::{model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use opencash_money::Cents;

use super::congressus_proposal::{Ledger, Side, line, member_relatie, memoriaal, number, sides};
use crate::congressus::collection::{self, Candidate, Kind, Matched};
use crate::congressus::invoices::Details;
use crate::models::{
    AccountId, AuditAction, AuditRecord, BankAccount, BankError, BankLine, BankLineId, BookingLine, Categories,
    CongressusInvoice, CongressusInvoiceId, Duplicate, JournalEntry, LedgerPolicy, LineDetails, RelatieId, User,
    VerenigingId,
};

super::id! {
    /// Identifies what one bank line collected of one invoice.
    CongressusCollectionId
}

/// What one bank line collected of one invoice: positive for a direct debit, negative for a storno.
#[model(table = "congressus_collections")]
pub struct CongressusCollection {
    pub id: CongressusCollectionId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub congressus_invoice_id: CongressusInvoiceId,
    pub bank_line_id: BankLineId,
    pub cents: Cents,
}

/// One invoice of a proposed collection or storno, by its number and the cents the line takes.
#[derive(Debug, Serialize)]
pub struct CollectedInvoice {
    pub number: String,
    pub cents: i64,
}

/// The invoices a waiting bank line collects or returns, and what the line differs from their sum.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionProposal {
    pub storno: bool,
    pub invoices: Vec<CollectedInvoice>,
    pub difference: i64,
}

/// The booked invoices of a vereniging a bank line may collect or return.
pub struct Collectable {
    invoices: Vec<(CongressusInvoice, Details)>,
    candidates: Vec<Candidate>,
}

impl Collectable {
    /// Reads the booked invoices that are not written off, with what bank lines collected of them.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or a key error when an invoice does not decrypt.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Self> {
        Self::read(vereniging, false).await
    }

    async fn read(vereniging: VerenigingId, lock: bool) -> laravel::Result<Self> {
        let query = CongressusInvoice::query()
            .filter(
                CongressusInvoice::vereniging_id.eq(vereniging)
                    & CongressusInvoice::journal_entry_id.is_not_null()
                    & CongressusInvoice::write_off_entry_id.is_null(),
            )
            .order_by(CongressusInvoice::id);
        let rows = if lock {
            query.lock_for_update().get().await?
        } else {
            query.get().await?
        };
        let mut collected: HashMap<CongressusInvoiceId, i64> = HashMap::new();
        for row in CongressusCollection::query()
            .filter(CongressusCollection::vereniging_id.eq(vereniging))
            .get()
            .await?
        {
            let sum = collected.entry(row.congressus_invoice_id).or_default();
            *sum = sum.checked_add(row.cents.get()).or_abort(500)?;
        }
        let mut invoices = Vec::with_capacity(rows.len());
        let mut candidates = Vec::with_capacity(rows.len());
        for invoice in rows {
            let details = invoice.decrypt_details().await?;
            candidates.push(Candidate {
                number: details.number.clone(),
                receivable: Cents::from_ten_thousandths(invoice.price_inclusive_vat).get(),
                collected: collected.get(&invoice.id).copied().unwrap_or_default(),
                direct_debit: details.use_direct_debit,
                payments: details
                    .payments
                    .iter()
                    .filter_map(|payment| {
                        let day: Date = payment.payment_date_time.as_deref()?.get(..10)?.parse().ok()?;
                        Some((
                            day,
                            Cents::from_ten_thousandths(payment.payment_amount.ten_thousandths()).get(),
                        ))
                    })
                    .collect(),
            });
            invoices.push((invoice, details));
        }

        Ok(Self { invoices, candidates })
    }

    fn matched(&self, line: &BankLine, details: &LineDetails) -> Option<Matched> {
        if self.candidates.is_empty() {
            return None;
        }
        let mut texts: Vec<&str> = vec![details.description.as_str()];
        texts.extend(details.references.iter().map(String::as_str));
        collection::match_line(
            &collection::Line {
                cents: line.cents.get(),
                booked_on: line.booked_on,
                texts: &texts,
                returned: details.reversal || details.return_reason.is_some(),
            },
            &self.candidates,
        )
    }

    /// Proposes the invoices `line` collects or returns, if it names or sums to any.
    #[must_use]
    pub fn proposal(&self, line: &BankLine, details: &LineDetails) -> Option<CollectionProposal> {
        let matched = self.matched(line, details)?;

        Some(CollectionProposal {
            storno: matched.kind == Kind::Storno,
            invoices: matched
                .parts
                .iter()
                .filter_map(|&(index, cents)| {
                    let (invoice, details) = self.invoices.get(index)?;
                    Some(CollectedInvoice {
                        number: number(details, invoice),
                        cents,
                    })
                })
                .collect(),
            difference: matched.difference,
        })
    }
}

impl CongressusCollection {
    /// Books a waiting bank line as the direct debit or storno of the Congressus invoices it
    /// matches: the bank against each invoice's receivable, on the line's date. A storno opens the
    /// receivable again.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a line of another
    /// vereniging, [`BankError::Processed`] for a line that has its entry, a validation error on
    /// `line` when it matches no invoice or differs from their sum and on `invoice` when the
    /// receivable account is missing, and the errors of posting.
    // NOTE: #698 (2026-12-18): a collection matched on its invoice number or end-to-end id and its
    // amount, or a batch on the direct-debit payments of one day, is booked only on confirmation.
    pub async fn collect(actor: &User, source: &str, id: BankLineId) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut bank_line = BankLine::query()
            .filter(BankLine::vereniging_id.eq(vereniging) & BankLine::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if bank_line.journal_entry_id.is_some() || bank_line.duplicate == Some(Duplicate::Confirmed) {
            return Err(BankError::Processed.into());
        }
        let collectable = Collectable::read(vereniging, true).await?;
        let details = bank_line.decrypt_details().await?;
        let Some(matched) = collectable.matched(&bank_line, &details) else {
            invalid!(line => "congressusNoMatch");
        };
        if matched.difference != 0 {
            invalid!(line => "congressusDifference");
        }
        let bank = BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(vereniging) & BankAccount::id.eq(bank_line.bank_account_id))
            .first_or_fail()
            .await?;
        let ledger = Ledger::of(vereniging).await?;
        let storno = matched.kind == Kind::Storno;
        let mut per_account: Vec<(AccountId, Option<RelatieId>, i64)> = Vec::new();
        let mut taken = Vec::with_capacity(matched.parts.len());
        for &(index, part) in &matched.parts {
            let (invoice, details) = collectable.invoices.get(index).or_abort(500)?;
            let Some(account) = ledger.receivable(details) else {
                invalid!(invoice => "congressusNoReceivableAccount");
            };
            let relatie = member_relatie(vereniging, details.member_id).await?;
            match per_account
                .iter_mut()
                .find(|(known, named, _)| *known == account && *named == relatie)
            {
                Some((_, _, sum)) => *sum = sum.checked_add(part).or_abort(500)?,
                None => per_account.push((account, relatie, part)),
            }
            let part = Cents::new(part)?;
            taken.push((
                invoice.id,
                if storno { part.negated() } else { part },
                number(details, invoice),
            ));
        }
        // Money in is a debit on the bank; the receivable takes the other side.
        let (debit, credit) = sides(bank_line.cents, Side::Debit);
        let mut lines = vec![line(bank.account_id, debit, credit, None, None, None)];
        for (account, relatie, part) in per_account {
            let part = Cents::new(part)?;
            let (debit, credit) = sides(if storno { part } else { part.negated() }, Side::Debit);
            lines.push(BookingLine {
                relatie,
                asset: None,
                ..line(account, debit, credit, None, None, None)
            });
        }
        let numbers: Vec<&str> = taken.iter().map(|(_, _, number)| number.as_str()).collect();
        let description = format!(
            "{} Congressus {}",
            if storno { "Storno" } else { "Incasso" },
            numbers.join(", ")
        );
        let booking = memoriaal(bank_line.booked_on, description.chars().take(500).collect(), lines);
        let posted = JournalEntry::post(actor, source, booking.entry(vereniging, Categories::Either).await?).await?;
        update!(bank_line {
            journal_entry_id: Some(posted.id)
        })
        .await?;
        CongressusCollection::insert(
            taken
                .iter()
                .map(|&(invoice, cents, _)| {
                    row!(CongressusCollection {
                        congressus_invoice_id: invoice,
                        bank_line_id: id,
                        cents,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::BankLineProcessed, id.into(), Some(source)).await?;
        for (invoice, _, _) in &taken {
            AuditRecord::write(
                Some(actor.id),
                AuditAction::CongressusInvoiceCollected,
                (*invoice).into(),
                Some(source),
            )
            .await?;
        }

        Ok(posted)
    }
}
