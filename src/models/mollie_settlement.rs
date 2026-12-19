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
    Account, AccountId, AuditAction, AuditRecord, Booking, BookingKind, BookingLine, BtwStatus, Categories,
    JournalEntry, JournalEntryId, KostenplaatsId, LedgerPolicy, MollieConnection, SubkostenplaatsId, User,
    VerenigingId,
};
use crate::mollie::{self, MollieError};
use crate::rules::BtwTariefKind;

super::id! {
    /// Identifies a Mollie settlement of a vereniging.
    MollieSettlementId
}

/// The number of the default chart's Mollie-kosten, proposed until a settlement was booked.
// NOTE: docs/research/default-chart-of-accounts.md: 4610 Mollie-kosten on RGS WBedAdlBan.
const MOLLIE_KOSTEN: &str = "4610";

/// A settlement Mollie paid out to the vereniging's bank (`docs/ARCHITECTURE.md` 5.1), with the
/// figures of its periods and, once confirmed, the entry that booked its costs.
#[model(table = "mollie_settlements")]
pub struct MollieSettlement {
    pub id: MollieSettlementId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The settlement's id at Mollie, which books it once.
    pub mollie_id: String,
    /// The day the transfer left the Mollie balance, in Europe/Amsterdam.
    pub settled_on: Date,
    pub amount_cents: i64,
    pub revenue_cents: i64,
    /// What Mollie withheld: the revenue less what it paid out.
    pub costs_cents: i64,
    pub btw_cents: i64,
    /// The part of the costs Mollie charged btw on, the btw included.
    pub taxed_cents: i64,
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

/// The cost account the penningmeester books a settlement's costs on.
#[laravel::input]
#[validate(authenticated)]
pub struct MollieSettlementBooking {
    #[validate(required.message("required"))]
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

/// A waiting settlement as Te verwerken shows it, with the cost account it proposes.
#[derive(Debug, Serialize)]
pub struct ProposedSettlement {
    pub id: MollieSettlementId,
    pub on: Date,
    pub amount: i64,
    pub revenue: i64,
    pub costs: i64,
    pub btw: i64,
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

/// The cents of a settlement's figures, each summed per period at four decimals and rounded once.
#[derive(Debug, PartialEq, Eq)]
pub struct SettlementFigures {
    pub amount: i64,
    pub revenue: i64,
    pub costs: i64,
    pub btw: i64,
    pub taxed: i64,
}

impl SettlementFigures {
    /// Sums the revenue, the btw and the taxed costs of each period of `settlement` and rounds each
    /// sum once to cents; the costs are the revenue less what Mollie paid out.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for an amount that is not an exact euro amount at four
    /// decimals, or a sum that overflows.
    // NOTE: docs/ARCHITECTURE.md 5.1 "Afronden en aftrekbare btw": per period and per kind, rounded
    // once, half a cent away from zero; the difference with `amount` goes to the costs.
    pub fn of(settlement: &mollie::Settlement) -> Result<Self, MollieError> {
        let overflow = || MollieError::Unreadable("settlement");
        let mut figures = Self {
            amount: settlement.amount.cents()?,
            revenue: 0,
            costs: 0,
            btw: 0,
            taxed: 0,
        };
        for period in settlement.periods.values().flat_map(|months| months.values()) {
            let mut revenue = 0_i64;
            let mut btw = 0_i64;
            let mut taxed = 0_i64;
            for line in &period.revenue {
                revenue = revenue
                    .checked_add(line.amount_gross.ten_thousandths()?)
                    .ok_or_else(overflow)?;
            }
            for line in &period.costs {
                let Some(vat) = &line.amount_vat else { continue };
                btw = btw.checked_add(vat.ten_thousandths()?).ok_or_else(overflow)?;
                taxed = taxed
                    .checked_add(line.amount_gross.ten_thousandths()?)
                    .ok_or_else(overflow)?;
            }
            figures.revenue = figures.revenue.checked_add(to_cents(revenue)).ok_or_else(overflow)?;
            figures.btw = figures.btw.checked_add(to_cents(btw)).ok_or_else(overflow)?;
            figures.taxed = figures.taxed.checked_add(to_cents(taxed)).ok_or_else(overflow)?;
        }
        figures.costs = figures.revenue.checked_sub(figures.amount).ok_or_else(overflow)?;

        Ok(figures)
    }
}

/// Rounds ten-thousandths of a euro to cents, half a cent away from zero.
pub fn to_cents(ten_thousandths: i64) -> i64 {
    let half = if ten_thousandths < 0 { -50 } else { 50 };
    ten_thousandths.saturating_add(half) / 100
}

impl MollieSettlement {
    /// Stores a settlement Mollie paid out on `on`, once; a settlement already stored stays as it is.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`SettlementFigures::of`] and the database's error.
    pub async fn store(vereniging: VerenigingId, settlement: &mollie::Settlement, on: Date) -> laravel::Result<()> {
        let SettlementFigures {
            amount,
            revenue,
            costs,
            btw,
            taxed,
        } = SettlementFigures::of(settlement)?;
        let id = &settlement.id;
        db::query!(
            "INSERT INTO mollie_settlements
             (vereniging_id, mollie_id, settled_on, amount_cents, revenue_cents, costs_cents, btw_cents, taxed_cents)
             VALUES ({vereniging}, {id}, {on}, {amount}, {revenue}, {costs}, {btw}, {taxed})
             ON CONFLICT (vereniging_id, mollie_id) DO NOTHING"
        )
        .statement()
        .await?;

        Ok(())
    }

    /// Returns the settlements of `vereniging` whose costs wait to be booked, oldest first, each
    /// with the cost account of the last booked settlement, else the default chart's Mollie-kosten.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn proposals(vereniging: VerenigingId) -> laravel::Result<Vec<ProposedSettlement>> {
        let waiting = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::booked_at.is_null())
            .order_by(Self::settled_on.asc())
            .order_by(Self::id.asc())
            .get()
            .await?;
        if waiting.is_empty() {
            return Ok(Vec::new());
        }
        let last = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::account_id.is_not_null())
            .order_by(Self::booked_at.desc())
            .first()
            .await?;
        let (account, kostenplaats, subkostenplaats) = match last {
            Some(last) => (last.account_id, last.kostenplaats_id, last.subkostenplaats_id),
            None => {
                let default = Account::query()
                    .filter(
                        Account::vereniging_id.eq(vereniging)
                            & Account::number.eq(MOLLIE_KOSTEN)
                            & Account::enabled.eq(true),
                    )
                    .first()
                    .await?;
                (default.map(|account| account.id), None, None)
            }
        };

        Ok(waiting
            .into_iter()
            .map(|settlement| ProposedSettlement {
                id: settlement.id,
                on: settlement.settled_on,
                amount: settlement.amount_cents,
                revenue: settlement.revenue_cents,
                costs: settlement.costs_cents,
                btw: settlement.btw_cents,
                account,
                kostenplaats,
                subkostenplaats,
            })
            .collect())
    }

    /// Books the costs Mollie withheld from settlement `id` against the Mollie-saldo on the cost
    /// account `form` names, with an audit record; a settlement without costs is only marked booked.
    ///
    /// While the vereniging is btw-plichtig on the day, the btw Mollie charged is voorbelasting on
    /// the part of the costs it is on, and the rest of the costs carries none.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` books the ledger, a `404` for another vereniging's settlement
    /// or without a Mollie-saldo account, a validation error on `account` for a settlement already
    /// booked or a refused booking, and the database's error.
    // NOTE: Wet OB 1968 art. 15 lid 1 onder a: the btw Mollie states is the voorbelasting;
    // docs/ARCHITECTURE.md 5.1: Mollie's costs are booked per settlement against the Mollie-saldo.
    pub async fn confirm(
        actor: &User,
        source: &str,
        id: MollieSettlementId,
        form: MollieSettlementBooking,
        description: String,
    ) -> laravel::Result<Option<JournalEntry>> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let saldo = MollieConnection::of(vereniging)
            .await?
            .and_then(|connection| connection.account_id)
            .or_abort(404)?;
        let mut settlement = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if settlement.booked_at.is_some() {
            invalid!(account => "mollieSettlementBooked");
        }
        if form.account == saldo {
            invalid!(account => "mollieSaldoCoding");
        }

        let posted = match settlement.costs_cents {
            0 => None,
            costs => {
                let plichtig = BtwStatus::plichtig_on(vereniging, settlement.settled_on).await?;
                let booking = settlement.booking(&form, costs, plichtig, description)?;
                let entry = booking.entry_against(vereniging, Categories::Either, saldo).await?;
                Some(JournalEntry::post(actor, source, entry).await?)
            }
        };
        update!(settlement {
            journal_entry_id: posted.as_ref().map(|entry| entry.id),
            account_id: posted.as_ref().map(|_| form.account),
            kostenplaats_id: posted.as_ref().and(form.kostenplaats),
            subkostenplaats_id: posted.as_ref().and(form.subkostenplaats),
            booked_at: Some(laravel::now().timestamp())
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieSettlementBooked,
            settlement.id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }

    /// The Geld uit of the costs against the Mollie-saldo, or the Geld in of a credit Mollie gave.
    fn booking(
        &self,
        form: &MollieSettlementBooking,
        costs: i64,
        plichtig: bool,
        description: String,
    ) -> laravel::Result<Booking> {
        let line = |cents, btw: Option<BtwTariefKind>, btw_cents| BookingLine {
            account: form.account,
            kostenplaats: form.kostenplaats,
            subkostenplaats: form.subkostenplaats,
            cents: Some(cents),
            debit: None,
            credit: None,
            btw,
            btw_cents,
            rubriek: None,
            rgs_mutatie: None,
        };
        let total = costs.checked_abs().or_abort(500)?;
        // Mollie charges its costs at the general tariff; a pass-through fee carries no btw.
        let taxed = self.taxed_cents.min(total);
        let lines = if costs > 0 && plichtig && self.btw_cents > 0 && taxed > 0 {
            let rest = total.checked_sub(taxed).or_abort(500)?;
            let mut lines = vec![line(taxed, Some(BtwTariefKind::Hoog), Some(self.btw_cents))];
            if rest > 0 {
                lines.push(line(rest, None, None));
            }
            lines
        } else {
            vec![line(total, None, None)]
        };

        Ok(Booking {
            kind: if costs > 0 { BookingKind::Uit } else { BookingKind::In },
            date: self.settled_on,
            description,
            from: None,
            to: None,
            cents: None,
            lines,
            concept: None,
            recurring: None,
            reason: Some(format!("Mollie {}", self.mollie_id)),
            document: None,
            files: None,
        })
    }
}
