// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The daily proposal of the Mollie payments in Te verwerken (`docs/ARCHITECTURE.md` 5.1).

use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::{InvalidInput, invalid};
use opencash_money::{Cents, Side};
use serde::Serialize;

use super::congressus_mollie::MollieSettlement;
use super::congressus_proposal::DEBITEUREN;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Automatic, Booking, BookingKind, BookingLine, Categories,
    CongressusKey, JournalEntry, KostenplaatsId, LedgerPolicy, MollieConnection, MollieTransaction,
    MollieTransactionId, NewEntry, SubkostenplaatsId, User, UserId, VerenigingId,
};
use crate::rules::BtwTariefKind;

/// The kinds of movement the daily proposal books: a payment, and what reverses or restores one.
// NOTE: Mollie OpenAPI, schema `balance-transaction-type`; transfers, fees and the other kinds
// belong to the settlement that carries them.
pub const PROPOSED: [&str; 7] = [
    "payment",
    "refund",
    "returned-refund",
    "chargeback",
    "chargeback-reversal",
    "failed-payment",
    "unauthorized-direct-debit",
];

super::id! {
    /// Identifies a coding the penningmeester kept with Onthouden.
    MollieCodingId
}

/// The coding the penningmeester kept with Onthouden for a recognition key.
#[model(table = "mollie_codings")]
pub struct MollieCoding {
    pub id: MollieCodingId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The blind index of the recognition key.
    pub recognition: Vec<u8>,
    pub account_id: AccountId,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub btw: Option<BtwTariefKind>,
    pub created_by: UserId,
    #[default]
    pub created_at: Timestamp,
}

/// How a movement books: the account, its kostenplaats and the btw tariff the amount includes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Coding {
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    pub btw: Option<BtwTariefKind>,
}

/// Where a proposed coding comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// A coding kept with Onthouden for the payment's recognition key.
    Rule,
    /// The last booked payment with the same recognition key.
    Last,
    /// The payment a refund or chargeback reverses.
    Original,
    /// A payment through the Congressus profile, which settles a Congressus invoice.
    Congressus,
}

/// The Mollie website profile Congressus takes its payments through, while the vereniging has a
/// Congressus API key, and the enabled Debiteuren account those payments settle.
// NOTE: owner decisions of 2026-12-18 on #61 and 2026-12-20 on #1171: with a Congressus key, a
// payment Congressus created books Mollie-saldo aan Debiteuren (`BVorDebHad`) and nowhere else, so
// the move off the member's relatie (#1120) leaves no account with an opposite remainder.
pub(crate) struct CongressusProfile {
    profile: String,
    pub(crate) debiteuren: Option<AccountId>,
}

impl CongressusProfile {
    /// The Congressus profile the penningmeester marked, with its Debiteuren account, the lowest
    /// number first; `None` without a marked profile or a Congressus key.
    pub(crate) async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        let Some(profile) = MollieConnection::of(vereniging)
            .await?
            .and_then(|connection| connection.congressus_profile)
        else {
            return Ok(None);
        };
        if CongressusKey::of(vereniging).await?.is_none() {
            return Ok(None);
        }
        let debiteuren = Account::query()
            .filter(
                Account::vereniging_id.eq(vereniging)
                    & Account::enabled.eq(true)
                    & Account::rgs_code.eq(DEBITEUREN.to_owned()),
            )
            .order_by(Account::number.asc())
            .first()
            .await?;

        Ok(Some(Self {
            profile,
            debiteuren: debiteuren.map(|account| account.id),
        }))
    }

    /// Says whether `movement` is a payment through the Congressus profile.
    fn takes(&self, movement: &MollieTransaction) -> bool {
        movement.kind == "payment" && movement.profile_id.as_deref() == Some(self.profile.as_str())
    }
}

/// A day with movements that wait for the proposal.
#[derive(Debug, Serialize)]
pub struct WaitingDay {
    pub on: Date,
    pub count: usize,
    /// What the day adds to the Mollie-saldo, before Mollie's deductions.
    pub cents: Cents,
}

/// A movement of a day's proposal with the coding OpenCash proposes for it.
#[derive(Debug, Serialize)]
pub struct ProposedRow {
    pub id: MollieTransactionId,
    pub kind: String,
    pub cents: Cents,
    pub description: Option<String>,
    pub coding: Option<Coding>,
    pub origin: Option<Origin>,
    /// Set on a refund or chargeback whose payment is booked, and on a payment through the
    /// Congressus profile: it takes that coding and no other.
    pub fixed: bool,
}

/// The day's proposal as the penningmeester confirms it.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct MollieDayBooking {
    #[validate(required.message("required"), max_items(5000).message("tooManyLines"))]
    pub rows: Vec<MollieDayRow>,
}

/// The coding of one movement; a refund or chargeback of a booked payment needs none.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct MollieDayRow {
    #[validate(required.message("required"))]
    pub transaction: MollieTransactionId,
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    pub btw: Option<BtwTariefKind>,
    /// Keeps the coding for the payment's recognition key.
    #[serde(default)]
    pub remember: bool,
}

impl MollieCoding {
    fn coding(&self) -> Coding {
        Coding {
            account: self.account_id,
            kostenplaats: self.kostenplaats_id,
            subkostenplaats: self.subkostenplaats_id,
            btw: self.btw,
        }
    }
}

impl MollieTransaction {
    /// Returns the coding the movement was booked with.
    #[must_use]
    pub fn coding(&self) -> Option<Coding> {
        self.account_id.map(|account| Coding {
            account,
            kostenplaats: self.kostenplaats_id,
            subkostenplaats: self.subkostenplaats_id,
            btw: self.btw,
        })
    }

    /// Lists the days of `vereniging` whose payments, refunds or chargebacks wait to be booked,
    /// oldest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and an overflow when a day's amounts do not add up.
    pub async fn waiting_days(vereniging: VerenigingId) -> laravel::Result<Vec<WaitingDay>> {
        let mut days: BTreeMap<Date, (usize, Cents)> = BTreeMap::new();
        for movement in waiting(vereniging).await? {
            let day = days.entry(movement.occurred_on).or_default();
            day.0 += 1;
            day.1 = day.1.checked_add(movement.cents)?;
        }

        Ok(days
            .into_iter()
            .map(|(on, (count, cents))| WaitingDay { on, count, cents })
            .collect())
    }

    /// Lists the movements of `vereniging` on `on` that wait to be booked, with the coding OpenCash
    /// proposes for each.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when a description does not decrypt.
    pub async fn proposal(vereniging: VerenigingId, on: Date) -> laravel::Result<Vec<ProposedRow>> {
        let movements = day(vereniging, on, false).await?;
        let congressus = CongressusProfile::of(vereniging).await?;
        let mut rows = Vec::with_capacity(movements.len());
        for movement in &movements {
            let through_congressus = congressus.as_ref().filter(|congressus| congressus.takes(movement));
            let (coding, origin, fixed) = match movement.kind.as_str() {
                "payment" if let Some(congressus) = through_congressus => (
                    congressus.debiteuren.map(|account| Coding {
                        account,
                        kostenplaats: None,
                        subkostenplaats: None,
                        btw: None,
                    }),
                    Some(Origin::Congressus),
                    congressus.debiteuren.is_some(),
                ),
                "payment" => {
                    let (coding, origin) = suggestion(movement).await?.unzip();
                    (coding, origin, false)
                }
                _ => match original(movement).await? {
                    Some(payment) if payment.journal_entry_id.is_some() => {
                        (payment.coding(), Some(Origin::Original), true)
                    }
                    Some(payment) => (
                        suggestion(&payment).await?.map(|found| found.0),
                        Some(Origin::Original),
                        false,
                    ),
                    None => (None, None, false),
                },
            };
            rows.push(ProposedRow {
                id: movement.id,
                kind: movement.kind.clone(),
                cents: movement.cents,
                description: movement.decrypt_description().await?,
                coding,
                origin: coding.and(origin),
                fixed,
            });
        }

        Ok(rows)
    }

    /// Books the movements of `on` as one entry: the Mollie-saldo against one line per coding and
    /// direction, with each movement marked with the entry and its coding, and keeps the codings
    /// marked with Onthouden; `automatic` names the rule that books it without a click.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a validation error on `rows` when the
    /// day has nothing to book or the rows are not the day's waiting movements, on a row's
    /// `account` when it has none or names the Mollie-saldo, the errors of the booking forms on the
    /// row of their line, and the database's error.
    // NOTE: decision of 2026-12-18 on #61: one proposal per day; Wet OB 1968 art. 29 lid 1 lowers
    // the btw of a refunded vergoeding, so a refund books on its payment's coding in its own day.
    pub async fn confirm_day(
        actor: &User,
        source: &str,
        on: Date,
        form: MollieDayBooking,
        description: String,
        automatic: Option<Automatic>,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let saldo = MollieConnection::of(vereniging)
            .await?
            .and_then(|connection| connection.account_id)
            .or_abort(404)?;
        let movements = day(vereniging, on, true).await?;
        if movements.is_empty() {
            invalid!(rows => "mollieDayBooked");
        }
        let index: HashMap<MollieTransactionId, usize> = form
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| (row.transaction, index))
            .collect();
        let waiting: HashSet<MollieTransactionId> = movements.iter().map(|movement| movement.id).collect();
        if index.len() != form.rows.len() || index.keys().copied().collect::<HashSet<_>>() != waiting {
            invalid!(rows => "mollieDayChanged");
        }

        let congressus = CongressusProfile::of(vereniging).await?;
        let mut codings: HashMap<MollieTransactionId, Coding> = HashMap::new();
        for movement in movements.iter().filter(|movement| movement.kind == "payment") {
            let row = index[&movement.id];
            let coding = chosen(&form.rows, row, saldo)?;
            if let Some(congressus) = congressus.as_ref().filter(|congressus| congressus.takes(movement))
                && (coding.btw.is_some() || congressus.debiteuren != Some(coding.account))
            {
                invalid!(format!("rows.{row}.account") => "mollieCongressusDebiteuren");
            }
            codings.insert(movement.id, coding);
        }
        for movement in movements.iter().filter(|movement| movement.kind != "payment") {
            let row = index[&movement.id];
            let coding = match original(movement).await? {
                Some(payment) if payment.journal_entry_id.is_some() => payment.coding().or_abort(500)?,
                Some(payment) if codings.contains_key(&payment.id) => codings[&payment.id],
                _ => chosen(&form.rows, row, saldo)?,
            };
            codings.insert(movement.id, coding);
        }

        // One group per coding and direction, with the first row that has it for its errors.
        let mut groups: Vec<(Coding, bool, i64, usize)> = Vec::new();
        for movement in movements.iter().filter(|movement| movement.cents != Cents::ZERO) {
            let coding = codings[&movement.id];
            let incoming = movement.cents > Cents::ZERO;
            let cents = movement.cents.magnitude().get();
            match groups.iter_mut().find(|group| group.0 == coding && group.1 == incoming) {
                Some(group) => group.2 = group.2.checked_add(cents).or_abort(500)?,
                None => groups.push((coding, incoming, cents, index[&movement.id])),
            }
        }
        let mut entries = Vec::with_capacity(groups.len());
        for (coding, incoming, cents, row) in groups {
            let booking = group_booking(on, &description, coding, incoming, cents, saldo)?;
            let built = match coding.btw {
                Some(_) => booking.entry_against(vereniging, Categories::Either, saldo).await,
                None => booking.entry(vereniging, Categories::Either).await,
            };
            entries.push(built.map_err(|error| on_row(error, row))?);
        }
        if entries.is_empty() {
            invalid!(rows => "mollieDayChanged");
        }
        let settlement = match congressus.as_ref().and_then(|congressus| congressus.debiteuren) {
            Some(mollie) => {
                let settlement = MollieSettlement::pending(vereniging, mollie).await?;
                if let Some(booking) = settlement.booking(on, description.clone())? {
                    entries.push(booking.entry(vereniging, Categories::Either).await?);
                }
                Some(settlement)
            }
            None => None,
        };
        let posted = JournalEntry::post(actor, source, NewEntry::joined(entries, saldo)?.automatic(automatic)).await?;
        if let Some(settlement) = settlement {
            settlement.record(vereniging).await?;
        }

        let remembered: Vec<(Vec<u8>, Coding)> = movements
            .iter()
            .filter(|movement| form.rows[index[&movement.id]].remember)
            .filter_map(|movement| Some((movement.recognition.clone()?, codings[&movement.id])))
            .collect();
        for mut movement in movements {
            let coding = codings[&movement.id];
            update!(movement {
                journal_entry_id: Some(posted.id),
                account_id: Some(coding.account),
                kostenplaats_id: coding.kostenplaats,
                subkostenplaats_id: coding.subkostenplaats,
                btw: coding.btw
            })
            .await?;
        }
        for (recognition, coding) in remembered {
            remember(actor, source, recognition, coding).await?;
        }
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieDayBooked,
            posted.id.into(),
            Some(source),
        )
        .await?;

        Ok(posted)
    }
}

/// The waiting movements of `vereniging` in the proposal, oldest first.
async fn waiting(vereniging: VerenigingId) -> laravel::Result<Vec<MollieTransaction>> {
    MollieTransaction::query()
        .filter(
            MollieTransaction::vereniging_id.eq(vereniging)
                & MollieTransaction::journal_entry_id.is_null()
                & MollieTransaction::kind.is_in(PROPOSED),
        )
        .order_by(MollieTransaction::occurred_on.asc())
        .order_by(MollieTransaction::id.asc())
        .get()
        .await
}

/// The waiting movements of `on`, locked for the booking when `lock` is set.
async fn day(vereniging: VerenigingId, on: Date, lock: bool) -> laravel::Result<Vec<MollieTransaction>> {
    let query = MollieTransaction::query()
        .filter(
            MollieTransaction::vereniging_id.eq(vereniging)
                & MollieTransaction::occurred_on.eq(on)
                & MollieTransaction::journal_entry_id.is_null()
                & MollieTransaction::kind.is_in(PROPOSED),
        )
        .order_by(MollieTransaction::id.asc());
    if lock {
        query.lock_for_update().get().await
    } else {
        query.get().await
    }
}

/// The payment a refund or chargeback reverses.
async fn original(movement: &MollieTransaction) -> laravel::Result<Option<MollieTransaction>> {
    let Some(payment) = &movement.payment_id else {
        return Ok(None);
    };
    MollieTransaction::query()
        .filter(
            MollieTransaction::vereniging_id.eq(movement.vereniging_id)
                & MollieTransaction::payment_id.eq(payment.clone())
                & MollieTransaction::kind.eq("payment"),
        )
        .first()
        .await
}

/// The coding OpenCash proposes for a payment: a rule kept with Onthouden for its recognition key,
/// else the coding of the last booked payment with that key.
async fn suggestion(payment: &MollieTransaction) -> laravel::Result<Option<(Coding, Origin)>> {
    let Some(recognition) = &payment.recognition else {
        return Ok(None);
    };
    let rule = MollieCoding::query()
        .filter(
            MollieCoding::vereniging_id.eq(payment.vereniging_id) & MollieCoding::recognition.eq(recognition.clone()),
        )
        .first()
        .await?;
    if let Some(rule) = rule {
        return Ok(Some((rule.coding(), Origin::Rule)));
    }
    let last = MollieTransaction::query()
        .filter(
            MollieTransaction::vereniging_id.eq(payment.vereniging_id)
                & MollieTransaction::recognition.eq(recognition.clone())
                & MollieTransaction::account_id.is_not_null(),
        )
        .order_by(MollieTransaction::occurred_on.desc())
        .order_by(MollieTransaction::id.desc())
        .first()
        .await?;

    Ok(last.and_then(|last| last.coding()).map(|coding| (coding, Origin::Last)))
}

/// The coding the penningmeester chose on row `index`.
fn chosen(rows: &[MollieDayRow], index: usize, saldo: AccountId) -> laravel::Result<Coding> {
    let row = rows.get(index).or_abort(500)?;
    let Some(account) = row.account else {
        invalid!(format!("rows.{index}.account") => "required");
    };
    if account == saldo {
        invalid!(format!("rows.{index}.account") => "mollieSaldoCoding");
    }

    Ok(Coding {
        account,
        kostenplaats: row.kostenplaats,
        subkostenplaats: row.subkostenplaats,
        btw: row.btw,
    })
}

/// The booking form of one group against the Mollie-saldo: Geld in or Geld uit with its btw
/// tariff, else a memoriaal of the coding's account and the Mollie-saldo.
fn group_booking(
    on: Date,
    description: &str,
    coding: Coding,
    incoming: bool,
    cents: i64,
    saldo: AccountId,
) -> laravel::Result<Booking> {
    let line = |account, kostenplaats, subkostenplaats, side: Side| BookingLine {
        account,
        kostenplaats,
        subkostenplaats,
        cents: None,
        debit: (side == Side::Debit).then_some(cents),
        credit: (side == Side::Credit).then_some(cents),
        btw: None,
        btw_cents: None,
        rubriek: None,
        rgs_mutatie: None,
        relatie: None,
        asset: None,
    };
    let (kind, lines) = match coding.btw {
        Some(btw) => (
            if incoming { BookingKind::In } else { BookingKind::Uit },
            vec![BookingLine {
                cents: Some(cents),
                debit: None,
                credit: None,
                btw: Some(btw),
                ..line(
                    coding.account,
                    coding.kostenplaats,
                    coding.subkostenplaats,
                    Side::Credit,
                )
            }],
        ),
        None => {
            // Money that reaches the Mollie balance is a debit on the Mollie-saldo.
            let side = if incoming { Side::Credit } else { Side::Debit };
            (
                BookingKind::Memoriaal,
                vec![
                    line(coding.account, coding.kostenplaats, coding.subkostenplaats, side),
                    line(saldo, None, None, side.opposite()),
                ],
            )
        }
    };

    Ok(Booking {
        kind,
        date: on,
        description: description.to_owned(),
        from: None,
        to: None,
        cents: None,
        lines,
        concept: None,
        recurring: None,
        reason: None,
        document: None,
        files: None,
    })
}

/// Keeps `coding` for a recognition key, in place of a coding kept before.
async fn remember(actor: &User, source: &str, recognition: Vec<u8>, coding: Coding) -> laravel::Result<()> {
    let kept = MollieCoding::query()
        .filter(MollieCoding::vereniging_id.eq(actor.vereniging_id) & MollieCoding::recognition.eq(recognition.clone()))
        .lock_for_update()
        .first()
        .await?;
    let id = match kept {
        Some(rule) if rule.coding() == coding => return Ok(()),
        Some(mut rule) => {
            let id = rule.id;
            update!(rule {
                account_id: coding.account,
                kostenplaats_id: coding.kostenplaats,
                subkostenplaats_id: coding.subkostenplaats,
                btw: coding.btw,
                created_by: actor.id
            })
            .await?;
            id
        }
        None => {
            create!(MollieCoding {
                vereniging_id: actor.vereniging_id,
                recognition,
                account_id: coding.account,
                kostenplaats_id: coding.kostenplaats,
                subkostenplaats_id: coding.subkostenplaats,
                btw: coding.btw,
                created_by: actor.id,
            })
            .await?
            .id
        }
    };

    AuditRecord::write(
        Some(actor.id),
        AuditAction::MollieCodingRemembered,
        id.into(),
        Some(source),
    )
    .await
}

/// Moves the errors of a group's first booking line to the row it came from.
fn on_row(error: laravel::Error, row: usize) -> laravel::Error {
    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        return error;
    };
    let mut moved = InvalidInput::new();
    for (field, messages) in invalid.errors() {
        let field = match field.strip_prefix("lines.0.") {
            Some(rest) => format!("rows.{row}.{rest}"),
            None if field == "lines" => format!("rows.{row}.account"),
            None => field.clone(),
        };
        for message in messages {
            moved.add(field.clone(), message.clone());
        }
    }

    moved.into()
}
