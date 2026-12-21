// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What the register shows: each asset's figures, the reconciliation with the balans, the lines
//! still waiting for an asset, and the retention date of an entry's documents.

use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::schedule::{self, Kept};
use super::{Asset, AssetDepreciation, AssetKind};
use crate::models::{AccountId, BtwPlicht, BtwStatus, JournalEntry, JournalEntryId, VerenigingId};
use opencash_money::Cents;

/// An asset on the balance sheet with what was written off it.
#[derive(Debug)]
pub struct Registered {
    pub asset: Asset,
    /// The cost account's number and the asset group's RGS prefix, such as `BMvaBei`.
    pub account: String,
    pub group: String,
    pub account_id: AccountId,
    /// The group's account of the cumulatieve afschrijvingen, by id and number, where the chart has one.
    pub contra: Option<(AccountId, String)>,
    /// The entry of the line it was made from.
    pub entry: JournalEntryId,
    pub depreciated: Cents,
    pub book_value: Cents,
}

/// One asset group's register total against its saldo in the ledger.
#[derive(Debug)]
pub struct Reconciled {
    pub group: String,
    /// The numbers of the group's cost accounts.
    pub accounts: Vec<String>,
    pub register: Cents,
    pub ledger: Cents,
}

impl Reconciled {
    /// Whether the register meets the balans.
    pub fn matches(&self) -> bool {
        self.register == self.ledger
    }

    /// Returns the balans minus the register, and whether the lines on the group's accounts that
    /// no asset was made of yet are that whole difference.
    ///
    /// # Errors
    ///
    /// Returns an overflow for sums beyond the range of cents.
    pub fn difference(&self, pending: &[Pending]) -> Result<(Cents, bool), opencash_money::Overflow> {
        let difference = self.ledger.checked_sub(self.register)?;
        let waiting = pending
            .iter()
            .filter(|line| self.accounts.contains(&line.account))
            .try_fold(Cents::ZERO, |sum, line| sum.checked_add(line.cents))?;
        Ok((difference, difference != Cents::ZERO && difference == waiting))
    }
}

/// A debit line on an asset account that no asset was made of yet.
#[derive(Debug, db::FromRow)]
pub struct Pending {
    pub line: i64,
    pub entry: JournalEntryId,
    pub booked_on: Date,
    pub cents: Cents,
    pub account: String,
    pub opening: bool,
}

#[derive(db::FromRow)]
struct Placed {
    id: super::AssetId,
    entry: JournalEntryId,
    account: String,
    group_code: String,
    account_id: AccountId,
    contra_id: Option<AccountId>,
    contra_number: Option<String>,
}

#[derive(db::FromRow)]
struct Saldo {
    group_code: String,
    number: String,
    vvp: bool,
    saldo: Cents,
}

impl Asset {
    /// Lists the assets on the balance sheet, the oldest first, each with what is written off it in
    /// booked entries and its book value.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn register(vereniging: VerenigingId) -> laravel::Result<Vec<Registered>> {
        let placed = db::query!(
            "SELECT s.id, l.journal_entry_id AS entry, a.number AS account, left(a.rgs_code, length(a.rgs_code) - 3) AS group_code,
                    a.id AS account_id, c.id AS contra_id, c.number AS contra_number
               FROM assets s
               JOIN journal_lines l ON l.vereniging_id = s.vereniging_id AND l.id = s.journal_line_id
               JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
               LEFT JOIN LATERAL (SELECT c.id, c.number FROM accounts c
                                   WHERE c.vereniging_id = a.vereniging_id
                                     AND c.rgs_code = left(a.rgs_code, length(a.rgs_code) - 3) || 'Cae'
                                   ORDER BY c.number LIMIT 1) c ON true
              WHERE s.vereniging_id = {vereniging} AND s.disposed_on IS NULL
              ORDER BY s.in_use_on, s.id"
        )
        .select_as::<Placed>()
        .await?;
        let mut assets: HashMap<_, _> = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::disposed_on.is_null())
            .get()
            .await?
            .into_iter()
            .map(|asset| (asset.id, asset))
            .collect();
        let booked = AssetDepreciation::query()
            .filter(AssetDepreciation::vereniging_id.eq(vereniging))
            .get()
            .await?;
        let mut register = Vec::with_capacity(placed.len());
        for place in placed {
            let asset = assets.remove(&place.id).or_abort(500)?;
            let depreciated = booked
                .iter()
                .filter(|row| row.asset_id == asset.id)
                .try_fold(asset.depreciated_before, |sum, row| sum.checked_add(row.amount))?;
            register.push(Registered {
                book_value: asset.cost.checked_sub(depreciated)?,
                depreciated,
                entry: place.entry,
                account: place.account,
                group: place.group_code,
                account_id: place.account_id,
                contra: place.contra_id.zip(place.contra_number),
                asset,
            });
        }

        Ok(register)
    }

    /// Sets each asset group's register total, cost minus what is written off, against the saldo
    /// of its cost and cumulatieve-afschrijvingen accounts in every booked entry.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn reconcile(vereniging: VerenigingId, register: &[Registered]) -> laravel::Result<Vec<Reconciled>> {
        let saldi = db::query!(
            "SELECT left(a.rgs_code, length(a.rgs_code) - 3) AS group_code, a.number, a.rgs_code LIKE '%Vvp' AS vvp,
                    coalesce(sum(l.amount), 0)::bigint AS saldo
               FROM accounts a
               LEFT JOIN journal_lines l ON l.vereniging_id = a.vereniging_id AND l.account_id = a.id
              WHERE a.vereniging_id = {vereniging} AND a.rgs_code ~ '^B(Mva|Iva)[A-Z][a-z]{{2}}(Vvp|Cae)$'
              GROUP BY a.id
              ORDER BY a.number"
        )
        .select_as::<Saldo>()
        .await?;
        let mut groups: Vec<Reconciled> = Vec::new();
        for saldo in saldi {
            let index = match groups.iter().position(|group| group.group == saldo.group_code) {
                Some(index) => index,
                None => {
                    groups.push(Reconciled {
                        group: saldo.group_code,
                        accounts: Vec::new(),
                        register: Cents::ZERO,
                        ledger: Cents::ZERO,
                    });
                    groups.len() - 1
                }
            };
            let group = groups.get_mut(index).or_abort(500)?;
            group.ledger = group.ledger.checked_add(saldo.saldo)?;
            if saldo.vvp {
                group.accounts.push(saldo.number);
            }
        }
        for asset in register {
            let group = groups
                .iter_mut()
                .find(|group| group.group == asset.group)
                .or_abort(500)?;
            group.register = group.register.checked_add(asset.book_value)?;
        }
        // A group with neither a saldo nor an asset has nothing to reconcile.
        groups.retain(|group| group.ledger != Cents::ZERO || group.register != Cents::ZERO);

        Ok(groups)
    }

    /// Lists the standing debit lines on an asset account no asset was made of yet: a purchase
    /// without its asset, or a beginbalans line without any.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn pending(vereniging: VerenigingId) -> laravel::Result<Vec<Pending>> {
        db::query!(
            "SELECT l.id AS line, e.id AS entry, e.booked_on, l.amount AS cents, a.number AS account, e.opening
               FROM journal_lines l
               JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
               JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
              WHERE l.vereniging_id = {vereniging} AND l.amount > 0
                AND a.rgs_code ~ '^B(Mva|Iva)[A-Z][a-z]{{2}}Vvp$'
                AND e.reverses IS NULL
                AND NOT EXISTS (SELECT FROM journal_entries r WHERE r.vereniging_id = e.vereniging_id AND r.reverses = e.id)
                AND NOT EXISTS (SELECT FROM assets s WHERE s.vereniging_id = l.vereniging_id AND s.journal_line_id = l.id)
              ORDER BY e.booked_on, l.id"
        )
        .select_as::<Pending>()
        .await
    }

    /// Returns until when the documents of `entry` are kept, or `None` while an asset it bought,
    /// wrote off or disposed of is still on the balance sheet.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and an overflow past the calendar's end.
    pub async fn retention(entry: &JournalEntry, boekjaar_ends_on: Date) -> laravel::Result<Option<Date>> {
        let vereniging = entry.vereniging_id;
        let id = entry.id;
        let assets = db::query!(
            "SELECT s.id FROM assets s
               JOIN journal_lines l ON l.vereniging_id = s.vereniging_id AND l.id = s.journal_line_id
              WHERE s.vereniging_id = {vereniging}
                AND (l.journal_entry_id = {id} OR s.disposal_entry_id = {id}
                     OR EXISTS (SELECT FROM asset_depreciations d
                                 WHERE d.vereniging_id = s.vereniging_id AND d.asset_id = s.id
                                   AND d.journal_entry_id = {id}))"
        )
        .select_as::<super::AssetId>()
        .await?;
        let mut kept = Vec::with_capacity(assets.len());
        for asset in assets {
            let asset = Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(asset))
                .first_or_fail()
                .await?;
            let left_in = match asset.disposed_on {
                Some(on) => db::query!(
                    "SELECT ends_on FROM boekjaren WHERE vereniging_id = {vereniging} AND {on} BETWEEN starts_on AND ends_on"
                )
                .scalar::<Date>()
                .await?,
                None => None,
            };
            kept.push(Kept {
                onroerend: asset.kind == AssetKind::OnroerendeZaak,
                ondernemer: ondernemer_on(vereniging, asset.in_use_on).await?,
                in_use_on: asset.in_use_on,
                left_in,
            });
        }

        Ok(schedule::retention(boekjaar_ends_on, &kept)?)
    }
}

/// Whether the vereniging was a btw-ondernemer on `day`: btw-plichtig or under the KOR, which
/// keeps the ondernemer an ondernemer (Wet OB 1968 art. 7 lid 1, art. 25a).
///
/// # Errors
///
/// Returns the database's error.
pub async fn ondernemer_on(vereniging: VerenigingId, day: Date) -> laravel::Result<bool> {
    let status = BtwStatus::query()
        .filter(BtwStatus::vereniging_id.eq(vereniging) & BtwStatus::ingangsdatum.le(day))
        .order_by(BtwStatus::ingangsdatum.desc())
        .first()
        .await?;

    Ok(status.is_some_and(|status| status.status != BtwPlicht::NietBtwPlichtig))
}
