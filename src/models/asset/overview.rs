// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The movement of the fixed assets per asset group in a boekjaar, read from the ledger lines.

use laravel::db;
use laravel::prelude::*;

use super::Asset;
use crate::models::account::decrypt_names;
use crate::models::{AccountId, Boekjaar};

/// The movement of one asset group in a boekjaar, each amount positive: the book value at the
/// start, what was bought, the book value of what was disposed of, the depreciation, the book value
/// at the end, and the cumulative depreciation at the end.
#[derive(Debug, PartialEq, Eq)]
pub struct GroupMovement {
    /// The asset group's RGS prefix, such as `BMvaBei`.
    pub group: String,
    /// The number and names of the group's first cost account.
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub begin: i64,
    pub bought: i64,
    pub disposed: i64,
    pub depreciated: i64,
    pub end: i64,
    pub cumulative: i64,
}

#[derive(db::FromRow)]
struct GroupRow {
    group_code: String,
    account: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    cost_before: i64,
    bought: i64,
    cost_disposed: i64,
    depreciation_before: i64,
    depreciated: i64,
    depreciation_disposed: i64,
}

impl Asset {
    /// Lists the movement of every asset group with a line up to the end of `boekjaar`, by the
    /// number of its cost account.
    ///
    /// # Errors
    ///
    /// Returns the database's error, a key error when a name does not decrypt, and a `500` when an
    /// amount overflows.
    // NOTE: BW 2:368 lid 1 onder a, b, d and e and lid 2 onder b. The disposals and the year's
    // depreciation are told apart by the RGS mutatie codes Des and Dca the disposal books
    // (docs/ARCHITECTURE.md 4.12); OpenCash books no revaluation (lid 1 onder c). Lines before the
    // boekjaar and its opening lines (the beginbalans, the saldi a deleted boekjaar carried) make
    // the start.
    pub async fn overview(boekjaar: &Boekjaar) -> laravel::Result<Vec<GroupMovement>> {
        let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
        let rows = db::query!(
            "WITH lines AS (
                 SELECT left(a.rgs_code, length(a.rgs_code) - 3) AS group_code, right(a.rgs_code, 3) AS side,
                        l.amount, coalesce(l.rgs_mutatie, '') AS mutatie,
                        y.starts_on < {starts_on} OR (l.boekjaar_id = {id} AND (l.opens OR l.entry_key LIKE 'c%')) AS before
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND y.starts_on <= {starts_on}
                    AND a.rgs_code ~ '^B(Mva|Iva)[A-Z][a-z]{{2}}(Vvp|Cae)$'
             ),
             cost AS (
                 SELECT DISTINCT ON (left(a.rgs_code, length(a.rgs_code) - 3))
                        left(a.rgs_code, length(a.rgs_code) - 3) AS group_code, a.id, a.number, a.name, a.name_en
                   FROM accounts a
                  WHERE a.vereniging_id = {vereniging} AND a.rgs_code ~ '^B(Mva|Iva)[A-Z][a-z]{{2}}Vvp$'
                  ORDER BY left(a.rgs_code, length(a.rgs_code) - 3), a.number
             )
             SELECT g.group_code, c.id AS account, c.number, c.name, c.name_en,
                    coalesce(sum(g.amount) FILTER (WHERE g.side = 'Vvp' AND g.before), 0)::bigint AS cost_before,
                    coalesce(sum(g.amount) FILTER (WHERE g.side = 'Vvp' AND NOT g.before
                                                     AND g.mutatie NOT LIKE '%Des'), 0)::bigint AS bought,
                    coalesce(-sum(g.amount) FILTER (WHERE g.side = 'Vvp' AND NOT g.before
                                                      AND g.mutatie LIKE '%Des'), 0)::bigint AS cost_disposed,
                    coalesce(-sum(g.amount) FILTER (WHERE g.side = 'Cae' AND g.before), 0)::bigint AS depreciation_before,
                    coalesce(-sum(g.amount) FILTER (WHERE g.side = 'Cae' AND NOT g.before
                                                      AND g.mutatie NOT LIKE '%Dca'), 0)::bigint AS depreciated,
                    coalesce(sum(g.amount) FILTER (WHERE g.side = 'Cae' AND NOT g.before
                                                     AND g.mutatie LIKE '%Dca'), 0)::bigint AS depreciation_disposed
               FROM lines g
               JOIN cost c ON c.group_code = g.group_code
              GROUP BY g.group_code, c.id, c.number, c.name, c.name_en
              ORDER BY c.number"
        )
        .select_as::<GroupRow>()
        .await?;
        let mut groups = Vec::with_capacity(rows.len());
        for row in rows {
            let (name, name_en) = decrypt_names(vereniging, row.account, &row.name, &row.name_en).await?;
            let begin = row.cost_before.checked_sub(row.depreciation_before).or_abort(500)?;
            let disposed = row.cost_disposed.checked_sub(row.depreciation_disposed).or_abort(500)?;
            let end = begin
                .checked_add(row.bought)
                .and_then(|end| end.checked_sub(disposed))
                .and_then(|end| end.checked_sub(row.depreciated))
                .or_abort(500)?;
            let cumulative = row
                .depreciation_before
                .checked_add(row.depreciated)
                .and_then(|sum| sum.checked_sub(row.depreciation_disposed))
                .or_abort(500)?;
            let quiet = begin == 0 && row.bought == 0 && disposed == 0 && row.depreciated == 0 && end == 0;
            if !quiet || cumulative != 0 {
                groups.push(GroupMovement {
                    group: row.group_code,
                    number: row.number,
                    name,
                    name_en,
                    begin,
                    bought: row.bought,
                    disposed,
                    depreciated: row.depreciated,
                    end,
                    cumulative,
                });
            }
        }

        Ok(groups)
    }
}
