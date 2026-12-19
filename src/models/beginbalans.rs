// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The beginbalans of a vereniging's first boekjaar: one opening entry on balans accounts
//! (docs/ARCHITECTURE.md 4.12).

use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::validation::invalid;
use opencash_money::{Cents, Side, Signed};
use serde::Serialize;

use crate::models::account::decrypt_names;
use crate::models::{
    AccountId, AccountKind, Boekjaar, BoekjaarState, JournalEntry, NewEntry, NewLine, PostingError, VerenigingId,
};

/// The saldi of the beginbalans as the penningmeester types them, one per balans account.
#[laravel::input]
#[derive(Serialize)]
#[validate(authenticated)]
pub struct Beginbalans {
    #[validate(max_items(1000).message("tooManySaldi"))]
    #[serde(default)]
    pub saldi: Vec<StartSaldo>,
}

/// The start saldo of one balans account, in cents on the side the account stands by nature; a
/// negative saldo stands on the other side.
#[laravel::input]
#[derive(Serialize)]
pub struct StartSaldo {
    #[validate(required.message("required"))]
    pub account: AccountId,
    pub cents: Option<i64>,
}

/// A balans account with its saldo in the opening entry.
#[derive(Debug)]
pub struct BalansSaldo {
    pub account: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub kind: AccountKind,
    /// The side the account stands on by nature: the D/C of its RGS code.
    pub side: Side,
    /// The saldo on `side`, negative on the other side.
    pub cents: Cents,
}

#[derive(db::FromRow)]
struct SaldoRow {
    id: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    rgs_code: String,
    debit_credit: Option<String>,
    rubriek_debit_credit: Option<String>,
    amount: Cents,
}

/// Finds the vereniging's first boekjaar, the one without a boekjaar before it.
///
/// # Errors
///
/// Returns a `404` when the vereniging has no boekjaar, and the database's error.
pub async fn first_boekjaar(vereniging: VerenigingId) -> laravel::Result<Boekjaar> {
    Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::follows.is_null())
        .first_or_fail()
        .await
}

/// Finds the opening entry of `boekjaar`, if it is posted.
///
/// # Errors
///
/// Returns the database's error.
pub async fn opening_entry(boekjaar: &Boekjaar) -> laravel::Result<Option<JournalEntry>> {
    JournalEntry::query()
        .filter(
            JournalEntry::vereniging_id.eq(boekjaar.vereniging_id)
                & JournalEntry::boekjaar_id.eq(boekjaar.id)
                & JournalEntry::opening.eq(true),
        )
        .first()
        .await
}

/// Lists the balans accounts of the beginbalans by number: with a posted `entry` its lines,
/// otherwise every enabled balans account the vereniging shows on the first day of `boekjaar`,
/// at zero.
///
/// # Errors
///
/// Returns the database's error.
pub async fn saldi(boekjaar: &Boekjaar, entry: Option<&JournalEntry>) -> laravel::Result<Vec<BalansSaldo>> {
    let (vereniging, on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    let entry = entry.map(|entry| entry.id);
    let rows = db::query!(
        "SELECT a.id, a.number, a.name, a.name_en, a.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, coalesce(l.amount, 0)::bigint AS amount
           FROM accounts a
           JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = a.rgs_version AND rubriek.code = left(a.rgs_code, 4)
           LEFT JOIN journal_lines l
             ON l.vereniging_id = a.vereniging_id AND l.account_id = a.id AND l.journal_entry_id = {entry}
          WHERE a.vereniging_id = {vereniging} AND a.rgs_code LIKE 'B%'
            AND (l.id IS NOT NULL OR ({entry}::bigint IS NULL AND a.enabled AND account_shown(a, {on})))
          ORDER BY a.number"
    )
    .select_as::<SaldoRow>()
    .await?;

    let mut saldi = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.id, &row.name, &row.name_en).await?;
        saldi.push({
            // NOTE: RGS 3.9, the D/C column of the workbook: a contra account such as cumulatieve
            // afschrijvingen (BMvaBeiCae) is credit by nature inside a debit rubriek.
            let side = match row.debit_credit.as_deref().or(row.rubriek_debit_credit.as_deref()) {
                Some("C") => Side::Credit,
                _ => Side::Debit,
            };
            BalansSaldo {
                kind: AccountKind::of(
                    &row.rgs_code,
                    row.debit_credit.as_deref(),
                    row.rubriek_debit_credit.as_deref(),
                ),
                account: row.id,
                number: row.number,
                name,
                name_en,
                side,
                cents: if side == Side::Credit {
                    row.amount.negated()
                } else {
                    row.amount
                },
            }
        });
    }

    Ok(saldi)
}

impl Beginbalans {
    /// Turns the saldi into the opening entry of `boekjaar`, dated its first day; a saldo of zero
    /// is left out.
    ///
    /// # Errors
    ///
    /// Returns a validation error for a boekjaar that is not open or holds its beginbalans
    /// already, an account that is no enabled balans account or comes twice, no saldo at all,
    /// and saldi whose debits and credits differ.
    pub async fn entry(self, boekjaar: &Boekjaar, description: String) -> laravel::Result<NewEntry> {
        if boekjaar.state != BoekjaarState::Open {
            invalid!(saldi => "boekjaarClosed");
        }
        if opening_entry(boekjaar).await?.is_some() {
            invalid!(saldi => "beginbalansPosted");
        }
        let accounts: HashMap<AccountId, Side> = saldi(boekjaar, None)
            .await?
            .into_iter()
            .map(|saldo| (saldo.account, saldo.side))
            .collect();
        let mut seen = HashSet::with_capacity(self.saldi.len());
        let mut lines = Vec::with_capacity(self.saldi.len());
        for (index, saldo) in self.saldi.into_iter().enumerate() {
            let Some(&side) = accounts.get(&saldo.account) else {
                invalid!(format!("saldi.{index}.account") => "balansAccount");
            };
            if !seen.insert(saldo.account) {
                invalid!(format!("saldi.{index}.account") => "balansAccount");
            }
            let Ok(cents) = Cents::new(saldo.cents.unwrap_or(0)) else {
                invalid!(format!("saldi.{index}.cents") => "amount");
            };
            if cents.get() == 0 {
                continue;
            }
            lines.push(NewLine {
                account: saldo.account,
                booking: Signed::new(if cents.get() > 0 { side } else { side.opposite() }, cents.magnitude()),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
                relatie: None,
            });
        }
        if lines.is_empty() {
            invalid!(saldi => "required");
        }

        match NewEntry::new(boekjaar.starts_on, description, lines) {
            Ok(entry) => Ok(entry.opening()),
            Err(PostingError::Unbalanced(_)) => invalid!(saldi => "unbalanced"),
            Err(PostingError::Overflow(_)) => invalid!(saldi => "amount"),
            Err(other) => Err(other.into()),
        }
    }
}
