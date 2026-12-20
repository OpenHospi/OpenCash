// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Automatic, Booking, BookingKind, BookingLine, BtwStatus, Categories,
    JournalEntry, JournalEntryId, KostenplaatsId, LedgerPolicy, MollieSettlementBooking, SubkostenplaatsId, User,
    VerenigingId, cost_coding,
};
use crate::mollie;
use opencash_money::Cents;

super::id! {
    /// Identifies a Mollie invoice of a vereniging.
    MollieInvoiceId
}

/// The RGS code of the voorbelasting, Te vorderen btw.
const VOORBELASTING: &str = "BSchBepBoo";

/// Mollie's monthly invoice of the costs it withheld from the settlements (`docs/ARCHITECTURE.md`
/// 5.1), whose btw the vereniging deducts in the tijdvak of the invoice.
#[model(table = "mollie_invoices")]
pub struct MollieInvoice {
    pub id: MollieInvoiceId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The invoice's id at Mollie, which books it once.
    pub mollie_id: String,
    /// The invoice number, such as `2024.10000`.
    pub reference: String,
    pub issued_on: Date,
    pub vat_cents: Cents,
    pub gross_cents: Cents,
    #[default]
    pub journal_entry_id: Option<JournalEntryId>,
    #[default]
    pub account_id: Option<AccountId>,
    #[default]
    pub kostenplaats_id: Option<KostenplaatsId>,
    #[default]
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    #[default]
    pub booked_at: Option<Timestamp>,
    #[default]
    pub created_at: Timestamp,
}

/// A waiting invoice as Te verwerken shows it, with the cost account its btw leaves.
#[derive(Debug, Serialize)]
pub struct ProposedInvoice {
    pub id: MollieInvoiceId,
    pub on: Date,
    pub reference: String,
    pub btw: Cents,
    pub gross: Cents,
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

impl MollieInvoice {
    /// Stores an invoice once; an invoice already stored stays as it is.
    ///
    /// # Errors
    ///
    /// Returns [`mollie::MollieError::Unreadable`] for an amount or date Mollie sent wrong, and the
    /// database's error.
    pub async fn store(vereniging: VerenigingId, invoice: &mollie::Invoice) -> laravel::Result<()> {
        let issued: Date = invoice
            .issued_at
            .parse()
            .map_err(|_| mollie::MollieError::Unreadable("issuedAt"))?;
        let (id, reference) = (&invoice.id, &invoice.reference);
        let vat = invoice.vat_amount.cents()?;
        let gross = invoice.gross_amount.cents()?;
        db::query!(
            "INSERT INTO mollie_invoices (vereniging_id, mollie_id, reference, issued_on, vat_cents, gross_cents)
             VALUES ({vereniging}, {id}, {reference}, {issued}, {vat}, {gross})
             ON CONFLICT (vereniging_id, mollie_id) DO NOTHING"
        )
        .statement()
        .await?;

        Ok(())
    }

    /// Says whether the invoice `id` is stored for `vereniging`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn known(vereniging: VerenigingId, id: &str) -> laravel::Result<bool> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::mollie_id.eq(id))
            .exists()
            .await
    }

    /// Returns the invoices of `vereniging` whose btw waits to be deducted, oldest first: those with
    /// btw issued while the vereniging was btw-plichtig, each with the cost account Mollie's costs
    /// are proposed on.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn proposals(vereniging: VerenigingId) -> laravel::Result<Vec<ProposedInvoice>> {
        let waiting = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::booked_at.is_null() & Self::vat_cents.ne(Cents::ZERO))
            .order_by(Self::issued_on.asc())
            .order_by(Self::id.asc())
            .get()
            .await?;
        let mut proposals = Vec::with_capacity(waiting.len());
        if waiting.is_empty() {
            return Ok(proposals);
        }
        let (account, kostenplaats, subkostenplaats) = cost_coding(vereniging).await?;
        for invoice in waiting {
            if !BtwStatus::plichtig_on(vereniging, invoice.issued_on).await? {
                continue;
            }
            proposals.push(ProposedInvoice {
                id: invoice.id,
                on: invoice.issued_on,
                reference: invoice.reference,
                btw: invoice.vat_cents,
                gross: invoice.gross_cents,
                account,
                kostenplaats,
                subkostenplaats,
            });
        }

        Ok(proposals)
    }

    /// Moves the btw of invoice `id` from the cost account `form` names to the voorbelasting, on the
    /// invoice's date, with an audit record; `automatic` names the rule that books it without a click.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` books the ledger, a `404` for another vereniging's invoice or
    /// one without btw to deduct, a validation error on `account` for an invoice already booked,
    /// without a voorbelasting account or for a refused booking, and the database's error.
    // NOTE: Wet OB 1968 art. 15 lid 1 onder a: the deduction is the btw "in rekening gebracht" on
    // the invoice, in the tijdvak of the invoice; the settlements booked Mollie's costs with it.
    pub async fn confirm(
        actor: &User,
        source: &str,
        id: MollieInvoiceId,
        form: MollieSettlementBooking,
        description: String,
        automatic: Option<Automatic>,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut invoice = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id) & Self::vat_cents.ne(Cents::ZERO))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if invoice.booked_at.is_some() {
            invalid!(account => "mollieInvoiceBooked");
        }
        BtwStatus::plichtig_on(vereniging, invoice.issued_on)
            .await?
            .then_some(())
            .or_abort(404)?;
        let Some(voorbelasting) = Account::bookable(vereniging, invoice.issued_on)
            .await?
            .into_iter()
            .filter(|account| account.rgs_code == VOORBELASTING)
            .min_by(|a, b| a.number.cmp(&b.number))
        else {
            invalid!(account => "btwAccount");
        };
        if form.account == voorbelasting.id {
            invalid!(account => "account");
        }
        let btw = invoice.vat_cents.magnitude().get();
        // A credit invoice gives the btw back: the voorbelasting goes down again.
        let (debit, credit) = if invoice.vat_cents > Cents::ZERO {
            (Some(btw), None)
        } else {
            (None, Some(btw))
        };
        let booking = Booking {
            kind: BookingKind::Memoriaal,
            date: invoice.issued_on,
            description,
            from: None,
            to: None,
            cents: None,
            lines: vec![
                BookingLine {
                    account: voorbelasting.id,
                    kostenplaats: None,
                    subkostenplaats: None,
                    cents: None,
                    debit,
                    credit,
                    btw: None,
                    btw_cents: None,
                    rubriek: Some("5b".to_owned()),
                    rgs_mutatie: None,
                    relatie: None,
                    asset: None,
                },
                BookingLine {
                    account: form.account,
                    kostenplaats: form.kostenplaats,
                    subkostenplaats: form.subkostenplaats,
                    cents: None,
                    debit: credit,
                    credit: debit,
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
        };
        let entry = booking.entry(vereniging, Categories::Either).await?;
        let posted = JournalEntry::post(actor, source, entry.automatic(automatic)).await?;
        update!(invoice {
            journal_entry_id: Some(posted.id),
            account_id: Some(form.account),
            kostenplaats_id: form.kostenplaats,
            subkostenplaats_id: form.subkostenplaats,
            booked_at: Some(laravel::now().timestamp())
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieInvoiceBooked,
            invoice.id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }
}

/// The Mollie invoices with btw a bank line may pay, and the cost coding such a line books on.
pub struct BankPaid {
    invoices: Vec<MollieInvoice>,
    coding: (Option<AccountId>, Option<KostenplaatsId>, Option<SubkostenplaatsId>),
}

/// The booking OpenCash proposes for a bank line that pays a Mollie invoice.
#[derive(Debug, Serialize)]
pub struct BankPaidProposal {
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    /// The invoice number, whose btw is deducted at the invoice date already.
    #[serde(rename = "mollieInvoice")]
    pub mollie_invoice: String,
}

impl BankPaid {
    /// Reads the invoices with btw of `vereniging` and the coding of Mollie's costs.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Self> {
        let invoices = MollieInvoice::query()
            .filter(MollieInvoice::vereniging_id.eq(vereniging) & MollieInvoice::vat_cents.ne(Cents::ZERO))
            .get()
            .await?;
        let coding = if invoices.is_empty() {
            (None, None, None)
        } else {
            cost_coding(vereniging).await?
        };

        Ok(Self { invoices, coding })
    }

    /// Returns the invoice a bank line of `cents` with `description` pays: its gross amount leaves
    /// the bank and the description holds its number.
    // NOTE: no specification governs this: our own design; Mollie OpenAPI `entity-invoice` gives the
    // number (`reference`) and `grossAmount`, the same match as a settlement's transfer.
    #[must_use]
    pub fn pays(&self, cents: Cents, description: &str) -> Option<&MollieInvoice> {
        self.invoices
            .iter()
            .find(|invoice| invoice.gross_cents.negated() == cents && description.contains(invoice.reference.as_str()))
    }

    /// Proposes the cost account of the invoice, else of Mollie's costs, without btw, for a bank
    /// line that pays a Mollie invoice.
    // NOTE: Wet OB 1968 art. 15 lid 1 onder a: the btw of the invoice is deducted at its date (#782),
    // so the payment by bank books the amount without btw.
    #[must_use]
    pub fn proposal(&self, cents: Cents, description: &str) -> Option<BankPaidProposal> {
        let invoice = self.pays(cents, description)?;
        let (account, kostenplaats, subkostenplaats) = match invoice.account_id {
            Some(account) => (account, invoice.kostenplaats_id, invoice.subkostenplaats_id),
            None => (self.coding.0?, self.coding.1, self.coding.2),
        };

        Some(BankPaidProposal {
            account,
            kostenplaats,
            subkostenplaats,
            mollie_invoice: invoice.reference.clone(),
        })
    }
}
