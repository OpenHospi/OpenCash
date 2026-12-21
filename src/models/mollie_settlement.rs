// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use opencash_money::Cents;

use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Automatic, Booking, BookingKind, BookingLine, Categories,
    JournalEntry, JournalEntryId, KostenplaatsId, LedgerPolicy, MollieConnection, SubkostenplaatsId, User,
    VerenigingId,
};
use crate::mollie::{self, MollieError};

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
    pub amount_cents: Cents,
    pub revenue_cents: Cents,
    /// What Mollie withheld: the revenue less what it paid out.
    pub costs_cents: Cents,
    /// The bank reference the transfer's line on the statement carries.
    pub reference: Option<String>,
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
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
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
    pub amount: Cents,
    pub revenue: Cents,
    pub costs: Cents,
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

/// The cents of a settlement's figures.
#[derive(Debug, PartialEq, Eq)]
pub struct SettlementFigures {
    pub amount: i64,
    pub revenue: i64,
    pub costs: i64,
}

impl SettlementFigures {
    /// Sums the revenue of each period of `settlement` and rounds each sum once to cents; the
    /// costs are the revenue less what Mollie paid out.
    ///
    /// # Errors
    ///
    /// Returns [`MollieError::Unreadable`] for an amount that is not an exact euro amount at four
    /// decimals, or a sum that overflows.
    // NOTE: docs/ARCHITECTURE.md 5.1 "Afronden en aftrekbare btw": per period, rounded once, half
    // a cent away from zero; the difference with `amount` goes to the costs.
    pub fn of(settlement: &mollie::Settlement) -> Result<Self, MollieError> {
        let overflow = || MollieError::Unreadable("settlement");
        let amount = settlement.amount.cents()?;
        let mut revenue = 0_i64;
        for period in settlement.periods.values().flat_map(|months| months.values()) {
            let mut exact = 0_i64;
            for line in &period.revenue {
                exact = exact
                    .checked_add(line.amount_gross.ten_thousandths()?)
                    .ok_or_else(overflow)?;
            }
            revenue = revenue
                .checked_add(Cents::from_ten_thousandths(exact).get())
                .ok_or_else(overflow)?;
        }

        Ok(Self {
            amount,
            revenue,
            costs: revenue.checked_sub(amount).ok_or_else(overflow)?,
        })
    }
}

impl MollieSettlement {
    /// Stores a settlement Mollie paid out on `on`, once; a settlement already stored stays as it is.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`SettlementFigures::of`] and the database's error.
    pub async fn store(vereniging: VerenigingId, settlement: &mollie::Settlement, on: Date) -> laravel::Result<()> {
        let SettlementFigures { amount, revenue, costs } = SettlementFigures::of(settlement)?;
        let id = &settlement.id;
        let reference = &settlement.reference;
        db::query!(
            "INSERT INTO mollie_settlements
             (vereniging_id, mollie_id, settled_on, amount_cents, revenue_cents, costs_cents, reference)
             VALUES ({vereniging}, {id}, {on}, {amount}, {revenue}, {costs}, {reference})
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
        let (account, kostenplaats, subkostenplaats) = cost_coding(vereniging).await?;

        Ok(waiting
            .into_iter()
            .map(|settlement| ProposedSettlement {
                id: settlement.id,
                on: settlement.settled_on,
                amount: settlement.amount_cents,
                revenue: settlement.revenue_cents,
                costs: settlement.costs_cents,
                account,
                kostenplaats,
                subkostenplaats,
            })
            .collect())
    }

    /// Books the costs Mollie withheld from settlement `id` against the Mollie-saldo on the cost
    /// account `form` names, btw included, with an audit record; a settlement without costs is only
    /// marked booked; `automatic` names the rule that books it without a click. The btw is deducted at Mollie's invoice ([`MollieInvoice`](crate::models::MollieInvoice)).
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` books the ledger, a `404` for another vereniging's settlement
    /// or without a Mollie-saldo account, a validation error on `account` for a settlement already
    /// booked or a refused booking, and the database's error.
    // NOTE: docs/ARCHITECTURE.md 5.1: Mollie's costs are booked per settlement against the
    // Mollie-saldo; Wet OB 1968 art. 15 lid 1 onder a ties the deduction to the invoice.
    pub async fn confirm(
        actor: &User,
        source: &str,
        id: MollieSettlementId,
        form: MollieSettlementBooking,
        description: String,
        automatic: Option<Automatic>,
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
            Cents::ZERO => None,
            costs => {
                let booking = Booking {
                    kind: if costs > Cents::ZERO {
                        BookingKind::Uit
                    } else {
                        BookingKind::In
                    },
                    date: settlement.settled_on,
                    description,
                    from: None,
                    to: None,
                    cents: None,
                    lines: vec![BookingLine {
                        account: form.account,
                        kostenplaats: form.kostenplaats,
                        subkostenplaats: form.subkostenplaats,
                        cents: Some(costs.magnitude().get()),
                        debit: None,
                        credit: None,
                        btw: None,
                        btw_cents: None,
                        rubriek: None,
                        rgs_mutatie: None,
                        relatie: None,
                        asset: None,
                    }],
                    concept: None,
                    recurring: None,
                    reason: Some(format!("Mollie {}", settlement.mollie_id)),
                    document: None,
                    files: None,
                };
                let entry = booking.entry_against(vereniging, Categories::Either, saldo).await?;
                Some(JournalEntry::post(actor, source, entry.automatic(automatic)).await?)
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
}

/// The transfers Mollie made to the bank, which a bank line of the same amount that names the
/// settlement's reference books against the Mollie-saldo.
pub struct Payouts {
    saldo: AccountId,
    transfers: Vec<(Cents, String)>,
}

impl Payouts {
    /// Reads the Mollie-saldo account and the settlements with a reference of `vereniging`; none
    /// without a Mollie-saldo account.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: Mollie OpenAPI, schema `entity-settlement-base`: `reference` is "the settlement's bank
    // reference, as found in your Mollie account and on your bank statement".
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        let Some(saldo) = MollieConnection::of(vereniging)
            .await?
            .and_then(|connection| connection.account_id)
        else {
            return Ok(None);
        };
        let transfers = MollieSettlement::query()
            .filter(MollieSettlement::vereniging_id.eq(vereniging) & MollieSettlement::reference.is_not_null())
            .get()
            .await?
            .into_iter()
            .filter_map(|settlement| Some((settlement.amount_cents, settlement.reference?)))
            .collect();

        Ok(Some(Self { saldo, transfers }))
    }

    /// Returns the Mollie-saldo account when a bank line of `cents` with `description` is the
    /// transfer of a settlement.
    #[must_use]
    pub fn account_for(&self, cents: Cents, description: &str) -> Option<AccountId> {
        self.transfers
            .iter()
            .any(|(amount, reference)| *amount == cents && description.contains(reference.as_str()))
            .then_some(self.saldo)
    }
}

/// The cost account Mollie's costs are proposed on: that of the last booked settlement, else the
/// default chart's Mollie-kosten.
///
/// # Errors
///
/// Returns the database's error.
pub async fn cost_coding(
    vereniging: VerenigingId,
) -> laravel::Result<(Option<AccountId>, Option<KostenplaatsId>, Option<SubkostenplaatsId>)> {
    let last = MollieSettlement::query()
        .filter(MollieSettlement::vereniging_id.eq(vereniging) & MollieSettlement::account_id.is_not_null())
        .order_by(MollieSettlement::booked_at.desc())
        .first()
        .await?;
    if let Some(last) = last {
        return Ok((last.account_id, last.kostenplaats_id, last.subkostenplaats_id));
    }
    let default = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::number.eq(MOLLIE_KOSTEN) & Account::enabled.eq(true))
        .first()
        .await?;

    Ok((default.map(|account| account.id), None, None))
}
