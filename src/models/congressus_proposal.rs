// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The booking proposals of the Congressus sale invoices in Te verwerken: the invoice on the
//! receivable, the write-off of an uncollectible one, and Overslaan (docs/ARCHITECTURE.md 4.4, #58).

use std::collections::{HashMap, HashSet};

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use opencash_money::Cents;

use super::congressus_mollie::MollieSettlement;
use super::mollie_day::CongressusProfile;
use crate::congressus::invoices::{Details, InvoiceStatus, InvoiceType};
use crate::congressus::money::Euros;
use crate::congressus::proposal::{self, SplitError};
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Booking, BookingKind, BookingLine, BtwStatus, Categories,
    CongressusInvoice, CongressusInvoiceId, JournalEntry, KostenplaatsId, LedgerPolicy, Relatie, RelatieId,
    SubkostenplaatsId, User, VerenigingId, today,
};
use crate::rules::{BtwTarief, BtwTariefKind};

// NOTE: RGS 3.9 and the default chart (docs/research/default-chart-of-accounts.md): the accounts
// decisions 2, 3 and 5 on #58 name, found by their RGS code, the lowest number first.
pub(crate) const DEBITEUREN: &str = "BVorDebHad";
const DEBITEUREN_LEDEN: &str = "BVorOvrLek";
const CONTRIBUTIE: &str = "WOvbSgbBvlBvl";
const DONATIES: &str = "WOvbSgbBvdBvd";
const ONINBAAR: &str = "WBedVkkAdd";
const BTW: &str = "BSchBepBtw";
const CODES: [&str; 6] = [DEBITEUREN, DEBITEUREN_LEDEN, CONTRIBUTIE, DONATIES, ONINBAAR, BTW];

/// The revenue account the penningmeester remembered for an invoice type and btw percentage.
#[model(table = "congressus_revenue_accounts")]
pub struct CongressusRevenueAccount {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub invoice_type: Option<InvoiceType>,
    /// Ten-thousandths of a percent.
    pub vat_percentage: i64,
    pub account_id: AccountId,
}

/// Why an invoice waits in Te verwerken without a booking to confirm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Blocked {
    NoDate,
    NoItems,
    PricesDisagree,
    NegativeRate,
    TooLarge,
    /// A percentage that is no btw tariff on the invoice date.
    UnknownRate,
    /// Btw on an invoice of a day the vereniging is not btw-plichtig.
    NotBtwPlichtig,
    NoReceivableAccount,
    NoBtwAccount,
}

impl From<SplitError> for Blocked {
    fn from(error: SplitError) -> Self {
        match error {
            SplitError::NoItems => Self::NoItems,
            SplitError::PricesDisagree => Self::PricesDisagree,
            SplitError::NegativeRate => Self::NegativeRate,
            SplitError::Overflow => Self::TooLarge,
        }
    }
}

/// The part of a proposal at one btw percentage.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateProposal {
    /// Ten-thousandths of a percent, the key the form sends the account under.
    pub percentage: Euros,
    pub tarief: Option<BtwTariefKind>,
    pub btw: Cents,
    pub revenue: Cents,
    /// The remembered or default account; `None` waits for the penningmeester.
    pub account: Option<AccountId>,
}

/// An invoice as Te verwerken proposes it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceProposal {
    pub id: CongressusInvoiceId,
    pub congressus_id: i64,
    pub number: Option<String>,
    pub addressee: Option<String>,
    pub invoice_type: Option<InvoiceType>,
    pub status: InvoiceStatus,
    pub date: Option<Date>,
    pub receivable: Cents,
    pub receivable_account: Option<AccountId>,
    pub rates: Vec<RateProposal>,
    pub blocked: Option<Blocked>,
    /// What an uncollectible invoice that is booked still has open, to write off.
    pub write_off: Option<Cents>,
    #[serde(skip)]
    member: Option<i64>,
}

/// How the penningmeester confirms an invoice: an account per btw percentage where it differs
/// from the proposal, the kostenplaats, and whether to remember the accounts.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct InvoiceBooking {
    #[validate(max_items(20).message("tooManyLines"))]
    #[serde(default)]
    pub accounts: Vec<RateAccount>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[serde(default)]
    pub remember: bool,
}

/// The revenue account of one btw percentage.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct RateAccount {
    /// The percentage as the proposal names it, such as `21` or `9.5`.
    #[validate(required.message("required"), max_length(32).message("required"))]
    pub percentage: String,
    #[validate(required.message("required"))]
    pub account: AccountId,
}

/// The kostenplaats of a write-off.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct WriteOff {
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
}

/// The invoice proposals the penningmeester skips at once.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Skipping {
    #[validate(required.message("required"), max_items(500).message("tooManyLines"))]
    pub invoices: Vec<CongressusInvoiceId>,
}

/// The accounts a proposal books on.
pub(super) struct Ledger {
    by_code: HashMap<String, AccountId>,
    remembered: Vec<CongressusRevenueAccount>,
}

impl Ledger {
    pub(super) async fn of(vereniging: VerenigingId) -> laravel::Result<Self> {
        let accounts = Account::query()
            .filter(
                Account::vereniging_id.eq(vereniging)
                    & Account::enabled.eq(true)
                    & Account::rgs_code.is_in(CODES.map(str::to_owned)),
            )
            .order_by(Account::number.asc())
            .get()
            .await?;
        let mut by_code = HashMap::new();
        for account in accounts {
            by_code.entry(account.rgs_code).or_insert(account.id);
        }
        let remembered = CongressusRevenueAccount::query()
            .filter(CongressusRevenueAccount::vereniging_id.eq(vereniging))
            .get()
            .await?;

        Ok(Self { by_code, remembered })
    }

    fn code(&self, code: &str) -> Option<AccountId> {
        self.by_code.get(code).copied()
    }

    pub(super) fn receivable(&self, details: &Details) -> Option<AccountId> {
        self.code(if details.member_id.is_some() {
            DEBITEUREN_LEDEN
        } else {
            DEBITEUREN
        })
    }

    /// The remembered account, else the default of decision 2 on #58.
    fn revenue(&self, invoice_type: Option<InvoiceType>, percentage: Euros) -> Option<AccountId> {
        let remembered = self
            .remembered
            .iter()
            .find(|row| row.invoice_type == invoice_type && row.vat_percentage == percentage.ten_thousandths());
        match (remembered, invoice_type) {
            (Some(row), _) => Some(row.account_id),
            (None, Some(InvoiceType::Contribution)) => self.code(CONTRIBUTIE),
            (None, Some(InvoiceType::Donation)) => self.code(DONATIES),
            (None, _) => None,
        }
    }
}

/// The btw tariff a Congressus percentage is on `day`; `None` for 0 %.
fn tarief(percentage: Euros, day: Date) -> Result<Option<BtwTariefKind>, Blocked> {
    if percentage.ten_thousandths() == 0 {
        return Ok(None);
    }
    [BtwTariefKind::Hoog, BtwTariefKind::Laag]
        .into_iter()
        .find(|kind| {
            BtwTarief::on(*kind, day)
                .is_some_and(|tarief| tarief.percent.checked_mul(10_000) == Some(percentage.ten_thousandths()))
        })
        .map(Some)
        .ok_or(Blocked::UnknownRate)
}

/// The rubriek of the aangifte a sale at `tarief` counts in, as the Geld in form books it.
// NOTE: GSP OB aangifte & Suppletie 2025_3 (src/rules/btw_rubrieken.rs): 1a for the general
// tariff and 1b for the reduced one.
fn rubriek(tarief: BtwTariefKind) -> &'static str {
    match tarief {
        BtwTariefKind::Hoog => "1a",
        BtwTariefKind::Laag => "1b",
    }
}

/// Turns cents into a memoriaal line's debit and credit: `cents` on `positive`, its size on the
/// other side when negative.
pub(super) fn sides(cents: Cents, positive: Side) -> (Option<i64>, Option<i64>) {
    let size = Some(cents.magnitude().get());
    match (cents.get() >= 0, positive) {
        (true, Side::Debit) | (false, Side::Credit) => (size, None),
        (true, Side::Credit) | (false, Side::Debit) => (None, size),
    }
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Debit,
    Credit,
}

impl InvoiceProposal {
    async fn of(invoice: &CongressusInvoice, ledger: &Ledger) -> laravel::Result<Self> {
        let details = invoice.decrypt_details().await?;
        let mut proposal = Self {
            id: invoice.id,
            congressus_id: invoice.congressus_id,
            number: details.number.clone(),
            addressee: details.addressee.clone(),
            invoice_type: details.invoice_type,
            status: invoice.status,
            date: invoice.invoice_date,
            receivable: Cents::from_ten_thousandths(invoice.price_inclusive_vat),
            receivable_account: ledger.receivable(&details),
            rates: Vec::new(),
            blocked: None,
            write_off: None,
            member: details.member_id,
        };
        if invoice.journal_entry_id.is_some() {
            proposal.write_off = Some(Cents::from_ten_thousandths(invoice.price_unpaid));
            return Ok(proposal);
        }
        let Some(day) = invoice.invoice_date else {
            proposal.blocked = Some(Blocked::NoDate);
            return Ok(proposal);
        };
        let split = match proposal::split(
            &details.items,
            Euros::from_ten_thousandths(invoice.price_inclusive_vat),
            Euros::from_ten_thousandths(invoice.price_exclusive_vat),
        ) {
            Ok(split) => split,
            Err(error) => {
                proposal.blocked = Some(error.into());
                return Ok(proposal);
            }
        };
        let plichtig = BtwStatus::plichtig_on(invoice.vereniging_id, day).await?;
        for rate in split.rates {
            let tarief = match tarief(rate.percentage, day) {
                Ok(tarief) => tarief,
                Err(blocked) => {
                    proposal.blocked.get_or_insert(blocked);
                    None
                }
            };
            if rate.btw != 0 && !plichtig {
                proposal.blocked.get_or_insert(Blocked::NotBtwPlichtig);
            }
            if rate.btw != 0 && ledger.code(BTW).is_none() {
                proposal.blocked.get_or_insert(Blocked::NoBtwAccount);
            }
            proposal.rates.push(RateProposal {
                percentage: rate.percentage,
                tarief,
                btw: Cents::new(rate.btw)?,
                revenue: Cents::new(rate.revenue)?,
                account: ledger.revenue(details.invoice_type, rate.percentage),
            });
        }
        if proposal.receivable_account.is_none() {
            proposal.blocked.get_or_insert(Blocked::NoReceivableAccount);
        }

        Ok(proposal)
    }

    /// Lists the invoices that wait in Te verwerken: each one not booked or skipped, and each
    /// booked uncollectible one with an amount still open to write off.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or a key error when the details do not decrypt.
    pub async fn waiting(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        let invoices = CongressusInvoice::query()
            .filter(
                CongressusInvoice::vereniging_id.eq(vereniging)
                    & CongressusInvoice::skipped_at.is_null()
                    & CongressusInvoice::write_off_entry_id.is_null()
                    & (CongressusInvoice::journal_entry_id.is_null()
                        | (CongressusInvoice::status.eq(InvoiceStatus::Uncollectible)
                            & CongressusInvoice::price_unpaid.ne(0))),
            )
            .order_by(CongressusInvoice::invoice_date.asc())
            .order_by(CongressusInvoice::congressus_id.asc())
            .get()
            .await?;
        let ledger = Ledger::of(vereniging).await?;
        let mut proposals = Vec::with_capacity(invoices.len());
        for invoice in &invoices {
            proposals.push(Self::of(invoice, &ledger).await?);
        }

        Ok(proposals)
    }
}

impl CongressusInvoice {
    async fn locked(vereniging: VerenigingId, id: CongressusInvoiceId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Books the invoice as the penningmeester confirmed its proposal: the price incl. btw on the
    /// receivable, the btw and the revenue per percentage, on the invoice date. A credit invoice
    /// books the same lines on the other side.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for an invoice of another
    /// vereniging, a validation error on `invoice` for one booked or skipped before or one that is
    /// blocked, on `accounts` for a percentage without an account, and the errors of
    /// [`Booking::entry`] and [`JournalEntry::post`].
    // NOTE: decisions 1 to 4 and 6 on #58 (2026-12-18), and Wet OB 1968 art. 8 and 9; nothing is
    // posted without the penningmeester (docs/ARCHITECTURE.md 4.12, "Voorstellen").
    pub async fn book(
        actor: &User,
        source: &str,
        id: CongressusInvoiceId,
        form: InvoiceBooking,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut invoice = Self::locked(vereniging, id).await?;
        if invoice.journal_entry_id.is_some() || invoice.skipped_at.is_some() {
            invalid!(invoice => "congressusProcessed");
        }
        let ledger = Ledger::of(vereniging).await?;
        let proposal = InvoiceProposal::of(&invoice, &ledger).await?;
        if let Some(blocked) = proposal.blocked {
            invalid!(invoice => blocked_message(blocked));
        }
        let (Some(day), Some(receivable)) = (proposal.date, proposal.receivable_account) else {
            invalid!(invoice => "congressusNoReceivableAccount");
        };
        let mut lines = Vec::with_capacity(proposal.rates.len() * 2 + 3);
        let (debit, credit) = sides(proposal.receivable, Side::Debit);
        let relatie = member_relatie(vereniging, proposal.member).await?;
        lines.push(BookingLine {
            relatie,
            asset: None,
            ..line(receivable, debit, credit, None, None, None)
        });
        let mut chosen = Vec::with_capacity(proposal.rates.len());
        for rate in &proposal.rates {
            let picked = form
                .accounts
                .iter()
                .find(|choice| Euros::parse(&choice.percentage) == Ok(rate.percentage))
                .map(|choice| choice.account);
            let Some(account) = picked.or(rate.account) else {
                invalid!(accounts => "required");
            };
            chosen.push((rate.percentage, account));
            let code = rate.tarief.map(rubriek);
            if rate.revenue != Cents::ZERO {
                let (debit, credit) = sides(rate.revenue, Side::Credit);
                lines.push(line(
                    account,
                    debit,
                    credit,
                    form.kostenplaats,
                    form.subkostenplaats,
                    code,
                ));
            }
            if rate.btw != Cents::ZERO {
                let btw = ledger.code(BTW).or_abort(500)?;
                let (debit, credit) = sides(rate.btw, Side::Credit);
                lines.push(line(btw, debit, credit, None, None, code));
            }
        }
        // NOTE: #1120: what Congressus reports paid through Mollie moves off the relatie onto the
        // Mollie day's debiteuren, for this invoice and for those whose payment came after booking.
        let settlement = match CongressusProfile::of(vereniging)
            .await?
            .and_then(|profile| profile.debiteuren)
        {
            Some(mollie) => {
                let mut settlement = MollieSettlement::pending(vereniging, mollie).await?;
                let open = invoice.mollie_paid.checked_sub(invoice.mollie_settled)?;
                settlement.add(id, open, relatie.map(|relatie| (receivable, relatie)))?;
                lines.extend(settlement.lines()?);
                Some(settlement)
            }
            None => None,
        };
        let booking = memoriaal(day, description(&proposal), lines);
        let posted = JournalEntry::post(actor, source, booking.entry(vereniging, Categories::Either).await?).await?;
        update!(invoice {
            journal_entry_id: Some(posted.id)
        })
        .await?;
        if let Some(settlement) = settlement {
            settlement.record(vereniging).await?;
        }
        if form.remember {
            remember(actor, source, proposal.invoice_type, &chosen).await?;
        }
        AuditRecord::write(
            Some(actor.id),
            AuditAction::CongressusInvoiceBooked,
            id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }

    /// Writes off what an uncollectible invoice still has open: Oninbare contributie against the
    /// receivable, today.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for an invoice of another
    /// vereniging, a validation error on `invoice` for one that is not booked, not uncollectible,
    /// has nothing open or was written off before, and the errors of [`Booking::entry`] and
    /// [`JournalEntry::post`].
    // NOTE: decision 5 on #58 (2026-12-18): an uncollectible invoice becomes a proposal to write
    // off, for the penningmeester to confirm, never automatic.
    pub async fn write_off(
        actor: &User,
        source: &str,
        id: CongressusInvoiceId,
        form: WriteOff,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut invoice = Self::locked(vereniging, id).await?;
        let open = Cents::from_ten_thousandths(invoice.price_unpaid).get();
        if invoice.journal_entry_id.is_none()
            || invoice.write_off_entry_id.is_some()
            || invoice.status != InvoiceStatus::Uncollectible
            || open == 0
        {
            invalid!(invoice => "congressusProcessed");
        }
        let ledger = Ledger::of(vereniging).await?;
        let details = invoice.decrypt_details().await?;
        let (Some(receivable), Some(oninbaar)) = (ledger.receivable(&details), ledger.code(ONINBAAR)) else {
            invalid!(invoice => "congressusNoWriteOffAccount");
        };
        let (debit, credit) = sides(Cents::new(open)?, Side::Debit);
        let lines = vec![
            line(oninbaar, debit, credit, form.kostenplaats, form.subkostenplaats, None),
            BookingLine {
                relatie: member_relatie(vereniging, details.member_id).await?,
                asset: None,
                ..line(receivable, credit, debit, None, None, None)
            },
        ];
        let booking = memoriaal(
            today()?,
            format!("Afboeking Congressus {}", number(&details, &invoice)),
            lines,
        );
        let posted = JournalEntry::post(actor, source, booking.entry(vereniging, Categories::Either).await?).await?;
        update!(invoice {
            write_off_entry_id: Some(posted.id)
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::CongressusInvoiceWrittenOff,
            id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }

    /// Takes the chosen invoices out of Te verwerken without an entry, for invoices booked before
    /// OpenCash read them. A later sync keeps them skipped.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on
    /// `invoices` when one is of another vereniging, or booked or skipped before.
    // NOTE: decided on #58 (2026-12-18), as Overslaan of #604 and the duplicate decision of #564:
    // people decide, OpenCash reminds.
    pub async fn skip(actor: &User, source: &str, skipping: Skipping) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let chosen: HashSet<CongressusInvoiceId> = skipping.invoices.into_iter().collect();
        let ids: Vec<CongressusInvoiceId> = chosen.into_iter().collect();
        let invoices = Self::query()
            .filter(
                Self::vereniging_id.eq(actor.vereniging_id)
                    & Self::id.is_in(&ids)
                    & Self::journal_entry_id.is_null()
                    & Self::skipped_at.is_null(),
            )
            .lock_for_update()
            .get()
            .await?;
        if invoices.len() != ids.len() {
            invalid!(invoices => "congressusProcessed");
        }
        let now = laravel::now().timestamp();
        for mut invoice in invoices {
            let id = invoice.id;
            update!(invoice { skipped_at: Some(now) }).await?;
            AuditRecord::write(
                Some(actor.id),
                AuditAction::CongressusInvoiceSkipped,
                id.into(),
                Some(source),
            )
            .await?;
        }

        Ok(())
    }
}

/// The receivables in the ledger beside what Congressus still has open on the invoices booked in
/// OpenCash, in cents, on the day the boekjaar of today holds; `None` without a booked invoice.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: decided on #58 (2026-12-18): Congressus API v30 `SaleInvoicePayment` has no Mollie payment
// id, so the Debiteuren total is reconciled against `price_unpaid`, with a warning on a difference.
pub async fn receivables(vereniging: VerenigingId) -> laravel::Result<Option<Receivables>> {
    let day = today()?;
    db::query!(
        "SELECT (SELECT coalesce(sum(l.amount), 0)::bigint
                   FROM ledger_lines l
                   JOIN boekjaren b ON b.vereniging_id = l.vereniging_id AND b.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id
                                                AND s.boekjaar_id = l.boekjaar_id AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND {day} BETWEEN b.starts_on AND b.ends_on
                    AND coalesce(s.rgs_code, a.rgs_code) IN ({DEBITEUREN}, {DEBITEUREN_LEDEN})) AS ledger,
                coalesce(sum(round(i.price_unpaid / 100.0)), 0)::bigint AS congressus
           FROM congressus_invoices i
          WHERE i.vereniging_id = {vereniging} AND i.journal_entry_id IS NOT NULL
            AND i.write_off_entry_id IS NULL
         HAVING count(*) > 0"
    )
    .select_one_as::<Receivables>()
    .await
}

/// The figures of [`receivables`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct Receivables {
    pub ledger: Cents,
    pub congressus: Cents,
}

/// The validation message of a blocked invoice.
fn blocked_message(blocked: Blocked) -> &'static str {
    match blocked {
        Blocked::NoDate => "congressusNoDate",
        Blocked::NoItems => "congressusNoItems",
        Blocked::PricesDisagree => "congressusPricesDisagree",
        Blocked::NegativeRate | Blocked::UnknownRate => "congressusUnknownRate",
        Blocked::TooLarge => "amount",
        Blocked::NotBtwPlichtig => "congressusNotBtwPlichtig",
        Blocked::NoReceivableAccount => "congressusNoReceivableAccount",
        Blocked::NoBtwAccount => "btwAccount",
    }
}

pub(super) fn number(details: &Details, invoice: &CongressusInvoice) -> String {
    details
        .number
        .clone()
        .unwrap_or_else(|| invoice.congressus_id.to_string())
}

fn description(proposal: &InvoiceProposal) -> String {
    format!(
        "Congressus {}",
        proposal
            .number
            .clone()
            .unwrap_or_else(|| proposal.congressus_id.to_string())
    )
}

/// The relatie the member sync keeps for the invoice's member; `None` for an addressee who is no
/// member, or a member the sync has not read yet.
// NOTE: owner decision of 2026-12-19 on #973: a Congressus invoice on debiteuren names its member's
// relatie, so the invoice and what settles it net to zero per relatie.
pub(super) async fn member_relatie(
    vereniging: VerenigingId,
    member: Option<i64>,
) -> laravel::Result<Option<RelatieId>> {
    let Some(member) = member else { return Ok(None) };

    Ok(Relatie::for_member(vereniging, member).await?.map(|relatie| relatie.id))
}

pub(super) fn line(
    account: AccountId,
    debit: Option<i64>,
    credit: Option<i64>,
    kostenplaats: Option<KostenplaatsId>,
    subkostenplaats: Option<SubkostenplaatsId>,
    rubriek: Option<&str>,
) -> BookingLine {
    BookingLine {
        account,
        kostenplaats,
        subkostenplaats,
        cents: None,
        debit,
        credit,
        btw: None,
        btw_cents: None,
        rubriek: rubriek.map(str::to_owned),
        rgs_mutatie: None,
        relatie: None,
        asset: None,
    }
}

pub(super) fn memoriaal(date: Date, description: String, lines: Vec<BookingLine>) -> Booking {
    Booking {
        kind: BookingKind::Memoriaal,
        date,
        description,
        from: None,
        to: None,
        cents: None,
        lines,
        concept: None,
        recurring: None,
        reason: None,
        document: None,
        files: None,
    }
}

/// Remembers the chosen revenue account of each percentage for the invoice type.
async fn remember(
    actor: &User,
    source: &str,
    invoice_type: Option<InvoiceType>,
    chosen: &[(Euros, AccountId)],
) -> laravel::Result<()> {
    for (percentage, account) in chosen {
        CongressusRevenueAccount::upsert(
            row!([CongressusRevenueAccount {
                invoice_type,
                vat_percentage: percentage.ten_thousandths(),
                account_id: *account,
            }]),
            (
                CongressusRevenueAccount::vereniging_id,
                CongressusRevenueAccount::invoice_type,
                CongressusRevenueAccount::vat_percentage,
            ),
            (CongressusRevenueAccount::account_id,),
        )
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::CongressusRevenueAccountRemembered,
            i64::from(*account),
            Some(source),
        )
        .await?;
    }

    Ok(())
}
