// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::encryption::{self, KeyError};
use crate::models::{
    AccountId, AuditAction, AuditRecord, JournalEntryId, KostenplaatsId, MollieConnection, MollieSettlement,
    SubkostenplaatsId, VerenigingId,
};
use crate::mollie::{self, Access, BalanceTransaction, MollieError, Payment};
use crate::rules::BtwTariefKind;

super::id! {
    /// Identifies a movement on a vereniging's Mollie balance.
    MollieTransactionId
}

/// A movement on the vereniging's Mollie balance as the scheduled pull read it
/// (`docs/ARCHITECTURE.md` 5.1): a payment, refund or chargeback for the daily proposal, a transfer
/// or a fee for its settlement.
#[model(table = "mollie_transactions")]
pub struct MollieTransaction {
    pub id: MollieTransactionId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The balance transaction's id at Mollie, which books it once.
    pub mollie_id: String,
    /// Mollie's type, such as `payment`, `refund`, `chargeback` or `outgoing-transfer`.
    pub kind: String,
    pub payment_id: Option<String>,
    pub settlement_id: Option<String>,
    pub payment_link_id: Option<String>,
    pub profile_id: Option<String>,
    /// The amount that moved before Mollie's deductions, negative when it left the balance.
    pub cents: i64,
    pub deduction_cents: i64,
    /// The day in Europe/Amsterdam a payment was paid, else the day of the movement.
    pub occurred_on: Date,
    /// Mollie's description, encrypted as record `mollie_transactions/<id>/description`.
    pub description: Option<Vec<u8>>,
    /// The blind index of the recognition key, on a payment only.
    pub recognition: Option<Vec<u8>>,
    pub journal_entry_id: Option<JournalEntryId>,
    #[default]
    pub created_at: Timestamp,
    /// The coding the movement was booked with in its day's proposal.
    #[default]
    pub account_id: Option<AccountId>,
    #[default]
    pub kostenplaats_id: Option<KostenplaatsId>,
    #[default]
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    #[default]
    pub btw: Option<BtwTariefKind>,
}

/// The blind-index field of the recognition key.
const RECOGNITION: &str = "mollie_transactions.recognition";

/// The recognition key of a payment: its payment link, else its website profile with its
/// description normalised, so the payments of one sale share a key.
// NOTE: decision of 2026-12-18 on #61 (link, else profile and normalised description); the
// normalisation is our own design: lower case, single spaces, each run of digits as `#`.
#[must_use]
pub fn recognition_key(payment_link: Option<&str>, profile: &str, description: &str) -> String {
    if let Some(link) = payment_link {
        return format!("link\u{0}{link}");
    }
    let mut normalised = String::with_capacity(description.len());
    let mut in_digits = false;
    for word in description.split_whitespace() {
        if !normalised.is_empty() {
            normalised.push(' ');
        }
        for character in word.chars() {
            if character.is_ascii_digit() {
                if !in_digits {
                    normalised.push('#');
                }
                in_digits = true;
            } else {
                normalised.extend(character.to_lowercase());
                in_digits = false;
            }
        }
        in_digits = false;
    }

    format!("profile\u{0}{profile}\u{0}{normalised}")
}

impl MollieTransaction {
    /// Pulls the new movements of every vereniging with a Mollie connection.
    ///
    /// # Errors
    ///
    /// Returns the first vereniging's error after the others have been pulled, so one account
    /// Mollie refuses holds up nobody else.
    pub async fn pull_all() -> laravel::Result<()> {
        let verenigingen = db::query!("SELECT verenigingen_with_mollie()")
            .select_as::<VerenigingId>()
            .await?;
        let mut first = None;
        for vereniging in verenigingen {
            if let Err(error) = Self::pull(vereniging).await {
                // NOTE: reliability.md, "Fail loud, never guess": the run fails after the rest,
                // and the log names the vereniging and the error's kind only.
                tracing::warn!(vereniging = %vereniging, error = %error, "the Mollie pull failed");
                first.get_or_insert(error);
            }
        }

        first.map_or(Ok(()), Err)
    }

    /// Reads the movements on `vereniging`'s Mollie balance since the last pull and stores each
    /// once. The first pull reads back to the day the penningmeester chose; before that choice
    /// nothing is pulled.
    ///
    /// # Errors
    ///
    /// Returns a [`MollieError`] when Mollie refuses or does not answer, a [`KeyError`] and the
    /// database's error; nothing is stored then, and the next run reads the same movements.
    // NOTE: Mollie OpenAPI, operation `list-balance-transactions`: the balance holds every
    // payment, refund, chargeback, fee and transfer, so the pull is the source of truth.
    pub async fn pull(vereniging: VerenigingId) -> laravel::Result<()> {
        let Some(mut connection) = vereniging
            .scope(async || MollieConnection::of(vereniging).await)
            .await?
        else {
            return Ok(());
        };
        let Some(start) = connection.pull_from else {
            return Ok(());
        };
        let access = vereniging.scope(async || connection.access().await).await?;
        let movements = new_movements(&access, connection.pulled_until.as_deref(), start).await?;
        let Some(newest) = movements.last().map(|movement| movement.id.clone()) else {
            return Ok(());
        };
        let payments = payments(&access, &movements).await?;
        let links = links(&access, &payments).await?;
        let settlements = settlements(&access, &movements).await?;

        vereniging
            .scope(async || {
                let ids: Vec<String> = movements.iter().map(|movement| movement.id.clone()).collect();
                let known: HashSet<String> = MollieTransaction::query()
                    .filter(MollieTransaction::vereniging_id.eq(vereniging) & MollieTransaction::mollie_id.is_in(&ids))
                    .get()
                    .await?
                    .into_iter()
                    .map(|row| row.mollie_id)
                    .collect();
                for movement in movements.iter().filter(|movement| !known.contains(&movement.id)) {
                    store(vereniging, movement, &payments, &links).await?;
                }
                for (settlement, on) in &settlements {
                    MollieSettlement::store(vereniging, settlement, *on).await?;
                }
                let id = connection.id;
                update!(connection {
                    pulled_until: Some(newest)
                })
                .await?;

                AuditRecord::write(None, AuditAction::MolliePulled, id, Some("schedule:mollie-pull")).await
            })
            .await
    }

    /// Returns the blind index of a recognition key.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the data key cannot be unwrapped.
    pub(crate) async fn index_of_recognition(vereniging: VerenigingId, key: &str) -> laravel::Result<Vec<u8>> {
        encryption::blind_index(vereniging, RECOGNITION, key.as_bytes()).await
    }

    /// Decrypts Mollie's description.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this transaction.
    pub async fn decrypt_description(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.description else {
            return Ok(None);
        };
        let plain = encryption::decrypt(self.vereniging_id, &record(self.id), sealed).await?;

        String::from_utf8(plain)
            .map(Some)
            .map_err(|_| KeyError::Undecryptable.into())
    }
}

/// Reads the balance's movements newer than `until`, oldest first, and none from before the day
/// `start` in Europe/Amsterdam.
// NOTE: decision of 2026-12-18 on #61: the penningmeester picks the start date at connect, and
// the Mollie-saldo of the day before is the opening entry.
async fn new_movements(access: &Access, until: Option<&str>, start: Date) -> laravel::Result<Vec<BalanceTransaction>> {
    let mut movements = Vec::new();
    let mut from = None;
    'pages: loop {
        let page = mollie::balance_transactions(access, from.as_deref()).await?;
        from = page.next_from();
        for movement in page.into_items() {
            let day = timestamp(&movement.created_at)?.in_tz("Europe/Amsterdam")?.date();
            if until == Some(movement.id.as_str()) || day < start {
                break 'pages;
            }
            movements.push(movement);
        }
        if from.is_none() {
            break;
        }
    }
    movements.reverse();

    Ok(movements)
}

/// Reads the settlement behind each transfer to the bank, with the day the transfer left the
/// balance, which is the day its costs are booked.
// NOTE: Mollie OpenAPI, schema `entity-balance-transaction`: an `outgoing-transfer` names its
// `settlementId`; the settlement's periods give the costs Mollie withheld.
async fn settlements(
    access: &Access,
    movements: &[BalanceTransaction],
) -> laravel::Result<Vec<(mollie::Settlement, Date)>> {
    let mut settlements = Vec::new();
    // NOTE: Mollie OpenAPI, schema `settlement-mode`: "Settlements are always in live mode", so a
    // test-mode pull has none to read and never asks for a live one.
    if !access.live() {
        return Ok(settlements);
    }
    for movement in movements.iter().filter(|movement| movement.kind == "outgoing-transfer") {
        let Some(id) = &movement.context.settlement_id else {
            continue;
        };
        let on = timestamp(&movement.created_at)?.in_tz("Europe/Amsterdam")?.date();
        settlements.push((mollie::settlement(access, id).await?, on));
    }

    Ok(settlements)
}

/// Reads the payment behind each new payment movement, for the day it was paid and its profile.
async fn payments(access: &Access, movements: &[BalanceTransaction]) -> laravel::Result<HashMap<String, Payment>> {
    let mut payments = HashMap::new();
    for movement in movements.iter().filter(|movement| movement.kind == "payment") {
        let id = movement
            .context
            .payment_id
            .as_deref()
            .ok_or(MollieError::Unreadable("paymentId"))?;
        payments.insert(id.to_owned(), mollie::payment(access, id).await?);
    }

    Ok(payments)
}

/// Finds the payment link of each payment that came through one: every link's payments, newest
/// first, back to the oldest payment of this pull.
async fn links(access: &Access, payments: &HashMap<String, Payment>) -> laravel::Result<HashMap<String, String>> {
    let mut links = HashMap::new();
    let mut oldest = None;
    for payment in payments.values() {
        let created = timestamp(&payment.created_at)?;
        if oldest.is_none_or(|oldest| created < oldest) {
            oldest = Some(created);
        }
    }
    let Some(oldest) = oldest else {
        return Ok(links);
    };
    let mut from = None;
    loop {
        let page = mollie::payment_links(access, from.as_deref()).await?;
        from = page.next_from();
        for link in page.into_items() {
            let mut link_from = None;
            'payments: loop {
                let page = mollie::link_payments(access, &link.id, link_from.as_deref()).await?;
                link_from = page.next_from();
                for payment in page.into_items() {
                    if timestamp(&payment.created_at)? < oldest {
                        break 'payments;
                    }
                    if payments.contains_key(&payment.id) {
                        links.insert(payment.id, link.id.clone());
                    }
                }
                if link_from.is_none() {
                    break;
                }
            }
        }
        if from.is_none() {
            break;
        }
    }

    Ok(links)
}

async fn store(
    vereniging: VerenigingId,
    movement: &BalanceTransaction,
    payments: &HashMap<String, Payment>,
    links: &HashMap<String, String>,
) -> laravel::Result<()> {
    let context = &movement.context;
    // A refund or chargeback names its payment too, but counts on its own day and takes its
    // original's coding, so only a payment movement reads the payment.
    let payment = match movement.kind.as_str() {
        "payment" => context.payment_id.as_ref().and_then(|id| payments.get(id)),
        _ => None,
    };
    let occurred = match payment {
        Some(payment) => payment.paid_at.as_deref().ok_or(MollieError::Unreadable("paidAt"))?,
        None => &movement.created_at,
    };
    let occurred_on = timestamp(occurred)?.in_tz("Europe/Amsterdam")?.date();
    let description = context
        .chargeback_description
        .as_ref()
        .or(context.refund_description.as_ref())
        .or(context.payment_description.as_ref());
    let link = payment.and_then(|payment| links.get(&payment.id));
    let recognition = match payment {
        Some(payment) => {
            let key = recognition_key(
                link.map(String::as_str),
                &payment.profile_id,
                description.map_or("", String::as_str),
            );
            Some(MollieTransaction::index_of_recognition(vereniging, &key).await?)
        }
        None => None,
    };
    // The id comes first, because it is bound into the ciphertext.
    let id = db::query!("SELECT nextval('mollie_transactions_id_seq')")
        .scalar::<i64>()
        .await?
        .or_abort(500)?;
    let id = MollieTransactionId::from(id);
    let description = match description {
        Some(text) => Some(encryption::encrypt(vereniging, &record(id), text.as_bytes()).await?),
        None => None,
    };
    create!(MollieTransaction {
        id,
        vereniging_id: vereniging,
        mollie_id: movement.id.clone(),
        kind: movement.kind.clone(),
        payment_id: context.payment_id.clone(),
        settlement_id: context.settlement_id.clone(),
        payment_link_id: link.cloned(),
        profile_id: payment.map(|payment| payment.profile_id.clone()),
        cents: movement.initial_amount.cents()?,
        deduction_cents: movement.deductions.as_ref().map_or(Ok(0), mollie::Amount::cents)?,
        occurred_on,
        description,
        recognition,
        journal_entry_id: None,
    })
    .await?;

    Ok(())
}

fn timestamp(text: &str) -> Result<Timestamp, MollieError> {
    text.parse().map_err(|_| MollieError::Unreadable("timestamp"))
}

fn record(id: MollieTransactionId) -> String {
    format!("mollie_transactions/{id}/description")
}
