// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What Congressus reports paid through Mollie on a booked member invoice, moved off the member's
//! relatie onto debiteuren without a relatie, where the Mollie day credits the payment (#1120).

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;

use opencash_money::Cents;

use super::congressus_proposal::{Side, line, memoriaal, sides};
use crate::models::{AccountId, Booking, BookingLine, CongressusInvoiceId, RelatieId, VerenigingId};

/// The moves of one booking: per invoice the cents it settles, and the lines that move them.
// NOTE: live read on the Congressus demo (#1120, 2026-12-20): Congressus records a Mollie payment
// on the invoice itself, and no Mollie field names the invoice, so the move follows the invoice.
pub(crate) struct MollieSettlement {
    /// The account the Mollie day credits a Congressus payment on.
    mollie: AccountId,
    moves: Vec<(CongressusInvoiceId, Cents)>,
    /// Cents per receivable account and relatie, positive for what moves off the relatie.
    relaties: Vec<((AccountId, RelatieId), i64)>,
}

#[derive(db::FromRow)]
struct Pending {
    id: CongressusInvoiceId,
    cents: Cents,
    account_id: Option<AccountId>,
    relatie_id: Option<RelatieId>,
}

impl MollieSettlement {
    /// Locks the booked invoices of `vereniging` whose Mollie payments are not moved yet, with the
    /// receivable line and relatie their entry booked.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn pending(vereniging: VerenigingId, mollie: AccountId) -> laravel::Result<Self> {
        let pending = db::query!(
            "SELECT i.id, i.mollie_paid - i.mollie_settled AS cents, l.account_id, l.relatie_id
               FROM congressus_invoices i
               LEFT JOIN journal_lines l ON l.vereniging_id = i.vereniging_id
                                        AND l.journal_entry_id = i.journal_entry_id AND l.relatie_id IS NOT NULL
              WHERE i.vereniging_id = {vereniging} AND i.journal_entry_id IS NOT NULL
                AND i.mollie_paid <> i.mollie_settled
              ORDER BY i.id
                FOR UPDATE OF i"
        )
        .select_as::<Pending>()
        .await?;
        let mut settlement = Self {
            mollie,
            moves: Vec::with_capacity(pending.len()),
            relaties: Vec::new(),
        };
        for invoice in pending {
            let relatie = invoice.account_id.zip(invoice.relatie_id);
            settlement.add(invoice.id, invoice.cents, relatie)?;
        }

        Ok(settlement)
    }

    /// Adds the move of `cents` of `invoice` off `relatie` on its receivable account; an invoice
    /// booked without a relatie has nothing to move and is only marked.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a sum leaves the range.
    pub(crate) fn add(
        &mut self,
        invoice: CongressusInvoiceId,
        cents: Cents,
        relatie: Option<(AccountId, RelatieId)>,
    ) -> laravel::Result<()> {
        if let Some(key) = relatie {
            match self.relaties.iter_mut().find(|(held, _)| *held == key) {
                Some((_, sum)) => *sum = sum.checked_add(cents.get()).or_abort(500)?,
                None => self.relaties.push((key, cents.get())),
            }
        }
        self.moves.push((invoice, cents));

        Ok(())
    }

    /// Returns the lines that move the cents: each relatie's receivable on its other side, and
    /// their sum on the Mollie day's debiteuren without a relatie.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a sum leaves the range.
    pub(crate) fn lines(&self) -> laravel::Result<Vec<BookingLine>> {
        let mut lines = Vec::with_capacity(self.relaties.len() + 1);
        let mut total: i64 = 0;
        for &((account, relatie), cents) in self.relaties.iter().filter(|(_, cents)| *cents != 0) {
            total = total.checked_add(cents).or_abort(500)?;
            let (debit, credit) = sides(Cents::new(cents)?, Side::Credit);
            lines.push(BookingLine {
                relatie: Some(relatie),
                asset: None,
                ..line(account, debit, credit, None, None, None)
            });
        }
        if total != 0 {
            let (debit, credit) = sides(Cents::new(total)?, Side::Debit);
            lines.push(line(self.mollie, debit, credit, None, None, None));
        }

        Ok(lines)
    }

    /// Returns the moves as a memoriaal of their own on `on`; `None` when nothing moves.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a sum leaves the range.
    pub(crate) fn booking(&self, on: Date, description: String) -> laravel::Result<Option<Booking>> {
        let lines = self.lines()?;

        Ok((!lines.is_empty()).then(|| memoriaal(on, description, lines)))
    }

    /// Marks the moved cents on their invoices, in the transaction that posted the lines.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn record(self, vereniging: VerenigingId) -> laravel::Result<()> {
        for (invoice, cents) in self.moves {
            db::query!(
                "UPDATE congressus_invoices SET mollie_settled = mollie_settled + {cents}
                  WHERE vereniging_id = {vereniging} AND id = {invoice}"
            )
            .statement()
            .await?;
        }

        Ok(())
    }
}
