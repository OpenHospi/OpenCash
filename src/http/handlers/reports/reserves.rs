// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The page Reserves: per reserve its purpose and decision, and its movement over every boekjaar
//! (docs/ARCHITECTURE.md 4.8).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::account_name;
use crate::http::handlers::journal_entries;
use crate::models::Locale;
use crate::models::{
    Boekjaar, BoekjaarState, JournalEntry, JournalLine, LedgerPolicy, Movement, Reserve, ReserveTransfer, User,
    Vereniging, movements, reserve_accounts, today,
};
use opencash_money::Cents;

/// The RGS code of the algemene reserve.
const ALGEMENE_RESERVE: &str = "BEivOvrAlr";

/// Closed boekjaren without a movement after which a bestemmingsreserve gets a reminder.
// NOTE: decision on #108 (2026-12-19): two closed boekjaren; a reminder, never a block.
const QUIET_YEARS: usize = 2;

/// Shows every reserve with its decision and its movement per boekjaar, and the transfers between
/// reserves, to every role that reads the books.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let locale = Locale::of(&request);
    let accounts = reserve_accounts(vereniging).await?;
    let ids: Vec<_> = accounts.iter().map(|account| account.id).collect();
    let all = movements(vereniging, &ids).await?;
    let details = Reserve::query()
        .filter(Reserve::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let floor = Vereniging::buffer_floor(vereniging).await?;
    let mut reserves = Vec::with_capacity(accounts.len());
    for (account, (_, years)) in accounts.iter().zip(&all) {
        let general = account.rgs_code == ALGEMENE_RESERVE;
        let detail = details.iter().find(|detail| detail.account_id == account.id);
        let balance = years.last().map_or(Cents::ZERO, |(_, movement)| movement.end);
        let decided = match detail {
            Some(detail) => json!({
                "purpose": detail.decrypt_purpose().await?,
                "by": detail.decided_by,
                "on": detail.decided_on,
                "kostenplaats": detail.kostenplaats_id.map(|id| id.to_string()),
            }),
            None => Value::Null,
        };
        reserves.push(json!({
            "account": account.id,
            "number": account.number,
            "name": account_name(locale, &account.name, &account.name_en),
            "general": general,
            "decided": decided,
            "balance": balance,
            "unusedSince": if general { None } else { unused_since(years) },
            "floor": floor.filter(|_| general).map(|floor| json!({ "cents": floor, "below": balance.get() < floor })),
            "movements": years.iter().map(|(year, movement)| json!({
                "year": year.label(),
                "open": year.state == BoekjaarState::Open,
                "begin": movement.begin,
                "added": movement.added,
                "withdrawn": movement.withdrawn,
                "moved": movement.moved,
                "end": movement.end,
            })).collect::<Vec<_>>(),
        }));
    }
    let mut transfers = Vec::new();
    let rows = ReserveTransfer::query()
        .filter(ReserveTransfer::vereniging_id.eq(vereniging))
        .order_by(ReserveTransfer::id.desc())
        .get()
        .await?;
    for transfer in rows {
        let entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(transfer.journal_entry_id))
            .first_or_fail()
            .await?;
        let name = |id| {
            accounts
                .iter()
                .find(|account| account.id == id)
                .map(|account| account_name(locale, &account.name, &account.name_en).to_owned())
        };
        let cents = journal_lines_total(&entry).await?;
        transfers.push(json!({
            "id": transfer.id,
            "kind": transfer.kind,
            "from": name(transfer.from_account),
            "to": name(transfer.to_account),
            "cents": cents,
            "date": entry.booked_on,
            "by": transfer.decided_by,
            "reason": transfer.decrypt_reason().await?,
            "entry": entry.id,
        }));
    }
    let can_edit = user.can(LedgerPolicy::configure, ()).await?;

    Ok(inertia::render(
        "Rapporten/Reserves",
        props! {
            reserves,
            transfers,
            kostenplaatsen => if can_edit { journal_entries::kostenplaatsen(vereniging).await? } else { Vec::new() },
            today => today()?,
            canEdit => can_edit,
        },
    ))
}

/// Returns the boekjaar since which a reserve did not move, once at least [`QUIET_YEARS`] closed
/// boekjaren went by without a movement and none moved it since.
fn unused_since(years: &[(Boekjaar, Movement)]) -> Option<String> {
    let moved = |movement: &Movement| {
        movement.added != Cents::ZERO || movement.withdrawn != Cents::ZERO || movement.moved != Cents::ZERO
    };
    let last = years.iter().rposition(|(_, movement)| moved(movement)).unwrap_or(0);
    let (since, _) = years.get(last)?;
    let closed = years[last + 1..]
        .iter()
        .filter(|(year, _)| year.state != BoekjaarState::Open)
        .count();

    (closed >= QUIET_YEARS).then(|| since.label())
}

/// The amount of a transfer: the debit side of its entry.
async fn journal_lines_total(entry: &JournalEntry) -> laravel::Result<Cents> {
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(entry.vereniging_id))
        .filter(JournalLine::journal_entry_id.eq(entry.id))
        .get()
        .await?;

    Ok(lines
        .iter()
        .try_fold(Cents::ZERO, |sum, line| sum.checked_add(line.amount.max(Cents::ZERO)))?)
}
