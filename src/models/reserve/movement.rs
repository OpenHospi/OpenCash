// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The movement of the reserves and of the eigen vermogen per boekjaar.

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::account::decrypt_names;
use crate::models::report;
use crate::models::{AccountId, Boekjaar, BoekjaarId, BoekjaarState, VerenigingId};

/// The RGS code of the algemene reserve, where a release goes and the rest of the result.
pub(super) const ALGEMENE_RESERVE: &str = "BEivOvrAlr";

/// The RGS code of the account of the result.
pub(super) const RESULT: &str = "BEivOreRvh";

/// A reserve account: an account of the eigen vermogen other than the account of the result.
#[derive(Debug)]
pub struct ReserveAccount {
    pub id: AccountId,
    pub rgs_code: String,
}

/// A reserve account with its number and names.
#[derive(Debug)]
pub struct NamedReserve {
    pub id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
}

#[derive(db::FromRow)]
struct NamedRow {
    id: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    rgs_code: String,
}

/// Lists the reserve accounts of the vereniging by number: each enabled one, and each disabled
/// one that holds a line.
///
/// # Errors
///
/// Returns the database's error, and a key error when a name does not decrypt.
// NOTE: BW 2:373 lid 1: the reserves are posts of the eigen vermogen; RGS 3.9 puts them under BEiv
// and the result of the boekjaar under BEivOreRvh.
pub async fn reserve_accounts(vereniging: VerenigingId) -> laravel::Result<Vec<NamedReserve>> {
    let rows = db::query!(
        "SELECT a.id, a.number, a.name, a.name_en, a.rgs_code FROM accounts a
          WHERE a.vereniging_id = {vereniging} AND a.rgs_code LIKE 'BEiv%' AND a.rgs_code <> 'BEivOreRvh'
            AND (a.enabled OR EXISTS (SELECT FROM ledger_lines l
                                       WHERE l.vereniging_id = a.vereniging_id AND l.account_id = a.id))
          ORDER BY a.number"
    )
    .select_as::<NamedRow>()
    .await?;
    let mut reserves = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.id, &row.name, &row.name_en).await?;
        reserves.push(NamedReserve {
            id: row.id,
            number: row.number,
            name,
            name_en,
            rgs_code: row.rgs_code,
        });
    }

    Ok(reserves)
}

/// Returns what a reserve account holds at the end of `on`, credit positive.
pub(super) async fn balance_on(vereniging: VerenigingId, account: AccountId, on: Date) -> laravel::Result<i64> {
    db::query!(
        "SELECT coalesce(-sum(amount), 0)::bigint FROM ledger_lines
          WHERE vereniging_id = {vereniging} AND account_id = {account} AND booked_on <= {on}"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// The movement of one account in one boekjaar, credit positive: the balance at its start, the
/// additions and withdrawals, what transfers between reserves moved in (out negative), and the
/// balance at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Movement {
    pub begin: i64,
    pub added: i64,
    pub withdrawn: i64,
    pub moved: i64,
    pub end: i64,
}

#[derive(db::FromRow)]
struct FlowRow {
    account_id: AccountId,
    boekjaar_id: BoekjaarId,
    opening: i64,
    added: i64,
    withdrawn: i64,
    moved: i64,
}

/// Reads per account and boekjaar what the lines did, credit positive: the opening lines (the
/// beginbalans and the saldi a deleted boekjaar carried), the additions and withdrawals, and the
/// transfers between reserves.
async fn flows(vereniging: VerenigingId) -> laravel::Result<Vec<FlowRow>> {
    db::query!(
        "SELECT l.account_id, l.boekjaar_id,
                coalesce(-sum(l.amount) FILTER (WHERE l.opens OR l.entry_key LIKE 'c%'), 0)::bigint AS opening,
                coalesce(-sum(l.amount) FILTER (WHERE NOT l.opens AND l.entry_key NOT LIKE 'c%' AND t.id IS NULL
                                                  AND l.amount < 0), 0)::bigint AS added,
                coalesce(sum(l.amount) FILTER (WHERE NOT l.opens AND l.entry_key NOT LIKE 'c%' AND t.id IS NULL
                                                 AND l.amount > 0), 0)::bigint AS withdrawn,
                coalesce(-sum(l.amount) FILTER (WHERE t.id IS NOT NULL), 0)::bigint AS moved
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN reserve_transfers t ON t.vereniging_id = l.vereniging_id AND t.journal_entry_id = l.journal_entry_id
          WHERE l.vereniging_id = {vereniging} AND a.rgs_code LIKE 'BEiv%' AND a.rgs_code <> 'BEivOreRvh'
          GROUP BY l.account_id, l.boekjaar_id"
    )
    .select_as::<FlowRow>()
    .await
}

/// The boekjaren of the vereniging, the oldest first, deleted ones included.
async fn boekjaren(vereniging: VerenigingId) -> laravel::Result<Vec<Boekjaar>> {
    Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .order_by(Boekjaar::starts_on)
        .get()
        .await
}

/// The movement of one reserve account in every boekjaar from the first with a line, and in every
/// open boekjaar, the oldest first; a deleted boekjaar only adds to the begin of the next.
///
/// # Errors
///
/// Returns the database's error.
pub async fn movements(
    vereniging: VerenigingId,
    accounts: &[AccountId],
) -> laravel::Result<Vec<(AccountId, Vec<(Boekjaar, Movement)>)>> {
    let flows = flows(vereniging).await?;
    let years = boekjaren(vereniging).await?;
    let mut all = Vec::with_capacity(accounts.len());
    for &account in accounts {
        let mut balance = 0_i64;
        let mut rows = Vec::new();
        for year in &years {
            let flow = flows
                .iter()
                .find(|flow| flow.account_id == account && flow.boekjaar_id == year.id);
            let (opening, added, withdrawn, moved) = flow.map_or((0, 0, 0, 0), |flow| {
                (flow.opening, flow.added, flow.withdrawn, flow.moved)
            });
            let begin = balance.checked_add(opening).or_abort(500)?;
            let end = begin
                .checked_add(added)
                .and_then(|end| end.checked_sub(withdrawn))
                .and_then(|end| end.checked_add(moved))
                .or_abort(500)?;
            balance = end;
            // An open boekjaar always shows, so a reserve without lines still has a row.
            let started = !rows.is_empty() || flow.is_some() || year.state == BoekjaarState::Open;
            if year.erased_on.is_none() && started {
                rows.push((
                    year.clone(),
                    Movement {
                        begin,
                        added,
                        withdrawn,
                        moved,
                        end,
                    },
                ));
            }
        }
        all.push((account, rows));
    }

    Ok(all)
}

/// A row of the movement of the eigen vermogen in a boekjaar: a reserve account, or the result.
#[derive(Debug, Serialize)]
pub struct EquityRow {
    /// None for the result of the boekjaar not yet appropriated.
    pub account: Option<AccountId>,
    pub number: String,
    pub name: String,
    pub name_en: String,
    #[serde(flatten)]
    pub movement: Movement,
}

/// Lists the movement of every reserve account in `boekjaar`, and last the result of the boekjaar:
/// what earlier boekjaren left unappropriated, the result as an addition (a loss as a withdrawal),
/// and the resultaatbestemming as its opposite.
///
/// # Errors
///
/// Returns the database's error, and a key error when a name does not decrypt.
// NOTE: BW 2:378 lid 1: per post the amount at the start, the additions and reductions by their
// nature, and the amount at the end; for a vereniging outside Titel 9 by analogy
// (docs/ARCHITECTURE.md 4.8).
pub async fn equity(boekjaar: &Boekjaar) -> laravel::Result<Vec<EquityRow>> {
    let vereniging = boekjaar.vereniging_id;
    let reserves = reserve_accounts(vereniging).await?;
    let ids: Vec<AccountId> = reserves.iter().map(|reserve| reserve.id).collect();
    let movements = movements(vereniging, &ids).await?;
    let mut rows = Vec::with_capacity(reserves.len() + 1);
    for (reserve, (_, years)) in reserves.into_iter().zip(movements) {
        let movement = years
            .iter()
            .find(|(year, _)| year.id == boekjaar.id)
            .map(|(_, movement)| *movement)
            .unwrap_or_else(|| {
                let end = years
                    .iter()
                    .rev()
                    .find(|(year, _)| year.starts_on < boekjaar.starts_on)
                    .map_or(0, |(_, movement)| movement.end);
                Movement {
                    begin: end,
                    end,
                    ..Movement::default()
                }
            });
        if movement != Movement::default() {
            rows.push(EquityRow {
                account: Some(reserve.id),
                number: reserve.number,
                name: reserve.name,
                name_en: reserve.name_en,
                movement,
            });
        }
    }
    let result = result_movement(boekjaar).await?;
    if result != Movement::default() {
        rows.push(EquityRow {
            account: report::result_account(boekjaar).await?,
            number: String::new(),
            name: String::new(),
            name_en: String::new(),
            movement: result,
        });
    }

    Ok(rows)
}

/// The movement of the result not yet appropriated in `boekjaar`, credit positive.
async fn result_movement(boekjaar: &Boekjaar) -> laravel::Result<Movement> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    // Before the boekjaar: every line on the account of the result, and the result of every
    // earlier boekjaar, which the balance carries there until it is appropriated.
    let begin = db::query!(
        "SELECT coalesce(-sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND y.starts_on < {starts_on}
            AND (coalesce(s.rgs_code, a.rgs_code) LIKE 'W%' OR coalesce(s.rgs_code, a.rgs_code) = 'BEivOreRvh')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or_default();
    let lines = db::query!(
        "SELECT coalesce(-sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
            AND coalesce(s.rgs_code, a.rgs_code) = 'BEivOreRvh'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or_default();
    let result = report::result(boekjaar).await?.saldo;
    let (mut added, mut withdrawn) = (result.max(0), (-result).max(0));
    // The lines on the account of the result appropriate it: a debit takes it off.
    if lines < 0 {
        withdrawn = withdrawn.checked_sub(lines).or_abort(500)?;
    } else {
        added = added.checked_add(lines).or_abort(500)?;
    }
    let end = begin
        .checked_add(added)
        .and_then(|end| end.checked_sub(withdrawn))
        .or_abort(500)?;

    Ok(Movement {
        begin,
        added,
        withdrawn,
        moved: 0,
        end,
    })
}
