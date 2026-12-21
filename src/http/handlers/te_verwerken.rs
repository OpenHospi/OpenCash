// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Te verwerken: the imported bank lines that wait for a booking, under each bank account's bank
//! and ledger balance (docs/ARCHITECTURE.md 6).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use opencash_bank::Iban;
use serde_json::{Value, json};

use crate::http::handlers::{journal_entries, recurring_bookings};
use crate::models::Locale;
use crate::models::{
    Account, AccountId, Asset, BankAccount, BankAccountId, BankChange, BankLine, BankPaid, BankStatement, BankValues,
    BtwStatus, Collectable, Declaratie, ForeignLine, InvoiceProposal, LedgerPolicy, LineDetails, MollieConnection,
    MollieInvoice, MollieSettlement, MollieTransaction, Payouts, PontoAccount, PontoConnection, PontoConsent,
    RecurringBooking, UPLOAD, User, VerenigingId, receivables, relatie, today,
};
use crate::rules::{BtwTarief, BtwTariefKind};

/// The RGS code of Nog te verwerken, Tussenrekening vraagposten.
// NOTE: RGS 3.9: BVorTusTovTvp (1106020) holds the items that cannot be placed yet.
pub const NOG_TE_VERWERKEN: &str = "BVorTusTovTvp";

/// Picks the bank account whose lines alone are shown.
#[laravel::query]
pub struct TeVerwerkenQuery {
    rekening: Option<BankAccountId>,
}

/// Shows every bank account with its last statement and the waiting lines with their proposals,
/// of one account when `?rekening=` names it.
///
/// # Errors
///
/// Returns a `404` when `?rekening=` names no bank account of the vereniging.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<TeVerwerkenQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let ledger: HashMap<AccountId, Account> = Account::query()
        .filter(Account::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|account| (account.id, account))
        .collect();
    let waiting = BankLine::waiting(vereniging).await?;
    let mut accounts = Vec::new();
    let mut names: HashMap<BankAccountId, String> = HashMap::new();
    let ponto_read_at = PontoConnection::of(vereniging)
        .await?
        .and_then(|connection| connection.read_at);
    for bank in BankAccount::of(vereniging).await? {
        let account = ledger.get(&bank.account_id).or_abort(500)?;
        let (name, name_en) = account.names().await?;
        let label = format!("{} {}", account.number, if english { name_en } else { name });
        // NOTE: decision of 2026-12-19 on #181: an account Ponto reads is set against Ponto's
        // booked balance at its synchronization, and a difference warns; an uploaded one against
        // the closing balance of its last statement.
        let read = PontoAccount::query()
            .filter(PontoAccount::vereniging_id.eq(vereniging) & PontoAccount::bank_account_id.eq(bank.id))
            .first()
            .await?;
        // Only after OpenCash read every line up to Ponto's balance does a difference mean anything.
        let read_through = |at: Timestamp| ponto_read_at.is_some_and(|read_at| read_at >= at);
        let balance = match read
            .as_ref()
            .and_then(|read| read.current_balance_cents.zip(read.balance_at))
            .filter(|&(_, at)| read_through(at))
        {
            Some((cents, at)) => Some((at.in_tz("Europe/Amsterdam")?.date(), cents, false, true)),
            None => BankStatement::query()
                .filter(
                    BankStatement::vereniging_id.eq(vereniging)
                        & BankStatement::bank_account_id.eq(bank.id)
                        & BankStatement::source.eq(UPLOAD),
                )
                .order_by(BankStatement::closing_on.desc())
                .order_by(BankStatement::id.desc())
                .first()
                .await?
                .and_then(|statement| {
                    statement
                        .closing_cents
                        .map(|cents| (statement.closing_on, cents, statement.gap, false))
                }),
        };
        let figures = match balance {
            Some((on, cents, gap, ponto)) => {
                let booked = bank.ledger_on(on).await?;
                json!({
                    "statement": on,
                    "bank": cents,
                    "ledger": booked,
                    "difference": cents.checked_sub(booked)?,
                    "gap": gap,
                    "ponto": ponto,
                })
            }
            None => Value::Null,
        };
        let iban = bank.decrypt_iban().await?;
        accounts.push(json!({
            "id": bank.id,
            "name": label,
            "bankCode": bank_code(&iban),
            "iban": grouped(&iban),
            "open": waiting.iter().filter(|line| line.bank_account_id == bank.id).count(),
            "figures": figures,
        }));
        names.insert(bank.id, label);
    }
    let rekening = query.rekening;
    if rekening.is_some_and(|rekening| !names.contains_key(&rekening)) {
        return Err(laravel::abort(404));
    }
    let shown: Vec<BankLine> = waiting
        .into_iter()
        .filter(|line| rekening.is_none_or(|rekening| line.bank_account_id == rekening))
        .collect();
    // A bank account's label names it alone: each ledger account holds one bank account.
    let label = rekening.and_then(|rekening| names.get(&rekening));
    let of_account = |lines: Vec<Value>| -> Vec<Value> {
        lines
            .into_iter()
            .filter(|line| label.is_none_or(|label| line["account"] == *label))
            .collect()
    };
    let can_book = user.can(LedgerPolicy::configure, ()).await?;
    let mut due = Vec::new();
    if can_book {
        for template in RecurringBooking::due(vereniging, today()?).await? {
            due.push(recurring_bookings::summary(&template).await?);
        }
    }
    let mut mollie = Vec::new();
    for day in MollieTransaction::waiting_days(vereniging).await? {
        let percent = |kind| BtwTarief::on(kind, day.on).map(|tarief| tarief.percent);
        let tarieven = BtwStatus::plichtig_on(vereniging, day.on)
            .await?
            .then(|| json!({ "hoog": percent(BtwTariefKind::Hoog), "laag": percent(BtwTariefKind::Laag) }));
        mollie.push(json!({
            "tarieven": tarieven,
            "on": day.on,
            "count": day.count,
            "cents": day.cents,
            "rows": MollieTransaction::proposal(vereniging, day.on).await?,
        }));
    }
    let settlements = MollieSettlement::proposals(vereniging).await?;
    let mollie_invoices = MollieInvoice::proposals(vereniging).await?;
    let mollie_refused = MollieTransaction::refused(vereniging).await?;
    // Who turned automatic booking on, while it stands still because they lost the role.
    let automatic_still = match MollieConnection::of(vereniging).await? {
        Some(connection) => match connection.automatic().await? {
            Some((by, true)) => Some(by.person().await?.name),
            _ => None,
        },
        None => None,
    };
    Ok(inertia::render(
        "TeVerwerken/Index",
        props! {
            canBook => can_book,
            due,
            mollie,
            settlements,
            mollieInvoices => mollie_invoices,
            mollieRefused => mollie_refused,
            automaticStill => automatic_still,
            accounts,
            rekening,
            lines => lines(vereniging, &shown, &names).await?,
            foreignLines => of_account(foreign_lines(vereniging, &names).await?),
            changedByBank => of_account(changed_by_bank(vereniging, &names).await?),
            parked => parked(vereniging).await?,
            invoices => InvoiceProposal::waiting(vereniging).await?,
            receivables => receivables(vereniging).await?,
            ledgerAccounts => ledger_accounts(vereniging, english).await?,
            kostenplaatsen => journal_entries::kostenplaatsen(vereniging).await?,
            subkostenplaatsen => journal_entries::subkostenplaatsen(vereniging).await?,
            relaties => journal_entries::relaties(vereniging).await?,
            assetSettings => Asset::settings(vereniging).await?,
            pontoConsent => PontoConsent::banner(&user).await?,
        },
    ))
}

/// Describes each waiting line for the screen: its bank account, date, counterparty, texts, amount,
/// proposed booking, the Congressus invoices it collects or returns, the percent of each btw tariff
/// on its date while the vereniging is btw-plichtig then, and whether it waits for a decision as a
/// possible duplicate.
///
/// # Errors
///
/// Returns the database's error, or a key error when the details do not decrypt.
pub async fn lines(
    vereniging: VerenigingId,
    waiting: &[BankLine],
    names: &HashMap<BankAccountId, String>,
) -> laravel::Result<Vec<Value>> {
    let proposals = BankLine::proposals(vereniging).await?;
    let recurring = RecurringBooking::matching(vereniging, waiting).await?;
    let repayments = Declaratie::repayments(vereniging).await?;
    let known = relatie::by_iban(vereniging, today()?).await?;
    let collectable = if waiting.is_empty() {
        None
    } else {
        Some(Collectable::of(vereniging).await?)
    };
    let payouts = Payouts::of(vereniging).await?;
    let bank_paid = BankPaid::of(vereniging).await?;
    let mut plichtig: HashMap<Date, bool> = HashMap::new();
    let mut lines = Vec::with_capacity(waiting.len());
    for line in waiting {
        let day = line.booked_on;
        let btw = if let Some(&known) = plichtig.get(&day) {
            known
        } else {
            let known = BtwStatus::plichtig_on(vereniging, day).await?;
            plichtig.insert(day, known);
            known
        };
        let percent = |kind| BtwTarief::on(kind, day).map(|tarief| tarief.percent);
        let tarieven =
            btw.then(|| json!({ "hoog": percent(BtwTariefKind::Hoog), "laag": percent(BtwTariefKind::Laag) }));
        let details = line.decrypt_details().await?;
        // NOTE: docs/ARCHITECTURE.md 4.5: an outgoing line of a declaratie's amount to its IBAN
        // repays it, booked against the account its approval credited.
        let repayment = line
            .counterparty_index
            .as_ref()
            .and_then(|index| repayments.get(index))
            .zip(Some(line.cents.negated()))
            .and_then(|(amounts, cents)| amounts.get(&cents));
        // NOTE: docs/ARCHITECTURE.md 5.1: the transfer of a settlement books against the
        // Mollie-saldo from its bank line.
        let payout = payouts
            .as_ref()
            .and_then(|payouts| payouts.account_for(line.cents, &details.description));
        let known = line.counterparty_index.as_ref().and_then(|index| known.get(index));
        let proposal = match (bank_paid.proposal(line.cents, &details.description), payout, repayment) {
            (Some(invoice), _, _) => Some(json!(invoice)),
            (None, Some(saldo), _) => Some(json!({
                "account": saldo,
                "kostenplaats": null,
                "subkostenplaats": null,
            })),
            (None, None, Some(repayment)) => Some(json!({
                "account": repayment.account,
                "kostenplaats": null,
                "subkostenplaats": null,
                "declaratie": repayment.declaratie,
                "relatie": repayment.relatie,
            })),
            // An open item of the IBAN's relatie that the line settles comes before the way the
            // last line from that IBAN was booked.
            (None, None, None) => match known.and_then(|known| Some((known.relatie, known.settles(line.cents)?))) {
                Some((relatie, account)) => Some(json!({
                    "account": account,
                    "kostenplaats": null,
                    "subkostenplaats": null,
                    "relatie": relatie,
                })),
                None => line
                    .counterparty_index
                    .as_ref()
                    .and_then(|index| proposals.get(index))
                    .map(|proposal| {
                        let mut proposal = json!(proposal);
                        proposal["relatie"] = json!(known.map(|known| known.relatie));
                        proposal
                    }),
            },
        };
        lines.push(json!({
            "id": line.id,
            "account": names.get(&line.bank_account_id),
            "date": line.booked_on,
            "counterparty": details.counterparty,
            "iban": details.iban.as_deref().map(grouped),
            "description": details.description,
            "code": details.code,
            "cents": line.cents,
            "proposal": proposal,
            "recurring": match recurring.get(&line.id) {
                Some(template) => json!({
                    "id": template.id,
                    "description": template.draft().await?.description,
                    "due": template.next_on,
                }),
                None => Value::Null,
            },
            "congressus": collectable.as_ref().and_then(|collectable| collectable.proposal(line, &details)),
            "tarieven": tarieven,
            "possibleDuplicate": line.possible_duplicate_of.is_some() && line.duplicate.is_none(),
        }));
    }

    Ok(lines)
}

/// Describes each waiting line in another currency: its bank account, date, counterparty, texts,
/// currency and the amount in it as an exact decimal.
///
/// # Errors
///
/// Returns the database's error, or a key error when the details do not decrypt.
pub async fn foreign_lines(
    vereniging: VerenigingId,
    names: &HashMap<BankAccountId, String>,
) -> laravel::Result<Vec<Value>> {
    let mut lines = Vec::new();
    for line in ForeignLine::waiting(vereniging).await? {
        let details = line.decrypt_details().await?;
        let account = details
            .account
            .as_deref()
            .map(|account| Iban::parse(account).map_or_else(|_| account.to_owned(), |_| grouped(account)));
        lines.push(json!({
            "id": line.id,
            "account": names.get(&line.bank_account_id),
            "date": line.booked_on,
            "counterparty": details.counterparty,
            "iban": account,
            "description": details.description,
            "currency": line.currency,
            "amount": line.amount,
        }));
    }

    Ok(lines)
}

/// Describes each booked line the bank changed afterwards, with each part it changed as the line
/// has it and as the bank now gives it, and the entry it got, for the penningmeester to correct
/// with a new entry where needed.
///
/// # Errors
///
/// Returns the database's error, or a key error when the values do not decrypt.
pub async fn changed_by_bank(
    vereniging: VerenigingId,
    names: &HashMap<BankAccountId, String>,
) -> laravel::Result<Vec<Value>> {
    let party = |details: &LineDetails| {
        let parts: Vec<&str> = [&details.counterparty, &details.iban]
            .into_iter()
            .filter_map(Option::as_deref)
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    };
    let mut lines = Vec::new();
    for line in BankLine::changed_by_bank(vereniging).await? {
        let Some(bank) = line.bank_values().await? else {
            continue;
        };
        let own = BankValues {
            booked_on: line.booked_on,
            cents: line.cents,
            details: line.decrypt_details().await?,
        };
        let changes: Vec<Value> = own
            .changes(&bank)
            .into_iter()
            .map(|part| {
                let (old, new) = match part {
                    BankChange::Date => (json!(own.booked_on), json!(bank.booked_on)),
                    BankChange::Amount => (json!(own.cents), json!(bank.cents)),
                    BankChange::Counterparty => (json!(party(&own.details)), json!(party(&bank.details))),
                    BankChange::Description => (json!(own.details.description), json!(bank.details.description)),
                };
                json!({ "part": part, "old": old, "new": new })
            })
            .collect();
        lines.push(json!({
            "id": line.id,
            "account": names.get(&line.bank_account_id),
            "date": own.booked_on,
            "counterparty": own.details.counterparty,
            "description": own.details.description,
            "cents": own.cents,
            "changes": changes,
            "entry": line.journal_entry_id,
        }));
    }

    Ok(lines)
}

/// Lists the accounts a bank line may book against, by number, marking Nog te verwerken.
///
/// # Errors
///
/// Returns the database's error.
pub async fn ledger_accounts(vereniging: VerenigingId, english: bool) -> laravel::Result<Vec<Value>> {
    Ok(Account::bookable(vereniging, today()?)
        .await?
        .into_iter()
        .map(|account| {
            json!({
                "value": account.id,
                "number": account.number,
                "name": if english { account.name_en } else { account.name },
                "kind": account.kind,
                "parked": account.rgs_code == NOG_TE_VERWERKEN,
                "openItems": relatie::holds_open_items(&account.rgs_code),
                "asset": Asset::on_asset_account(&account.rgs_code),
                "small": Asset::on_small_purchases(&account.rgs_code),
            })
        })
        .collect())
}

/// Returns the balance on Nog te verwerken, debit positive, which shows as a warning while it is not
/// zero.
async fn parked(vereniging: VerenigingId) -> laravel::Result<i64> {
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND a.rgs_code = {NOG_TE_VERWERKEN}"
    )
    .scalar::<i64>()
    .await?
    .or_abort(500)
}

/// The bank code of a Dutch IBAN, by which the page shows the bank's logo.
pub fn bank_code(iban: &str) -> Option<String> {
    Iban::parse(iban).ok()?.dutch_bank_code().map(str::to_owned)
}

/// Writes an IBAN in groups of four, as a statement prints it.
pub fn grouped(iban: &str) -> String {
    let chars: Vec<char> = iban.chars().collect();
    chars
        .chunks(4)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}
