// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The figures of the reports under Rapporten. The database sums the posted lines and the history
//! of a switch (`ledger_lines`); nothing here adds amounts up itself.
//!
//! A balance account carries its saldo from one boekjaar into the next; a result account starts
//! every boekjaar at zero.

use std::collections::HashMap;

use laravel::db;
use laravel::errors::Status;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::account::decrypt_names;
use crate::models::{
    AccountId, AccountKind, Boekjaar, JournalEntry, JournalEntryId, KostenplaatsId, SubkostenplaatsId, VerenigingId,
    XafLine, XafLineId,
};

/// The entry a listed line belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A journal entry posted in OpenCash.
    Entry { id: JournalEntryId, number: i64 },
    /// A transaction of the XAF the vereniging switched to OpenCash with: history, kept as it came.
    Xaf { line: XafLineId, transaction: String },
}

impl Source {
    /// Returns the posted entry, none for history.
    #[must_use]
    pub fn entry(&self) -> Option<JournalEntryId> {
        match self {
            Self::Entry { id, .. } => Some(*id),
            Self::Xaf { .. } => None,
        }
    }

    /// Returns the number the reports show: the entry's number in `boekjaar`, or the transaction
    /// of the XAF marked as such.
    #[must_use]
    pub fn label(&self, boekjaar: Option<&Boekjaar>) -> String {
        match (self, boekjaar) {
            (Self::Entry { number, .. }, Some(boekjaar)) => boekjaar.entry_number(*number),
            (Self::Entry { number, .. }, None) => number.to_string(),
            (Self::Xaf { transaction, .. }, _) => format!("XAF {transaction}"),
        }
    }
}

/// The decrypted descriptions of the entries and history lines a report lists.
#[derive(Debug, Default)]
pub struct Descriptions {
    entries: HashMap<JournalEntryId, String>,
    lines: HashMap<XafLineId, String>,
}

impl Descriptions {
    /// Decrypts the description of each source: the entry's, or the history line's.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a
    /// description does not decrypt.
    pub async fn of<'a>(vereniging: VerenigingId, sources: impl Iterator<Item = &'a Source>) -> laravel::Result<Self> {
        let (mut entries, mut lines) = (Vec::new(), Vec::new());
        for source in sources {
            match source {
                Source::Entry { id, .. } => entries.push(*id),
                Source::Xaf { line, .. } => lines.push(*line),
            }
        }
        let mut found = Self::default();
        for entry in JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.is_in(&entries))
            .get()
            .await?
        {
            found.entries.insert(entry.id, entry.decrypt_description().await?);
        }
        for line in XafLine::query()
            .filter(XafLine::vereniging_id.eq(vereniging) & XafLine::id.is_in(&lines))
            .get()
            .await?
        {
            found.lines.insert(line.id, line.decrypt_description().await?);
        }

        Ok(found)
    }

    /// Returns the description of `source`.
    ///
    /// # Errors
    ///
    /// Returns a `500` for a source [`Self::of`] did not read.
    pub fn get(&self, source: &Source) -> laravel::Result<&str> {
        match source {
            Source::Entry { id, .. } => self.entries.get(id),
            Source::Xaf { line, .. } => self.lines.get(line),
        }
        .map(String::as_str)
        .or_abort(500)
    }
}

/// Returns where a line of `ledger_lines` comes from, as the view gives it: an entry with its
/// number, or a history line with its transaction.
fn source(
    entry: Option<JournalEntryId>,
    number: Option<i64>,
    line: Option<XafLineId>,
    transaction: Option<String>,
) -> laravel::Result<Source> {
    match (entry, number, line, transaction) {
        (Some(id), Some(number), None, None) => Ok(Source::Entry { id, number }),
        (None, None, Some(line), Some(transaction)) => Ok(Source::Xaf { line, transaction }),
        _ => None.or_abort(500),
    }
}

/// The saldo of one account at the end of a boekjaar, in cents, debit positive.
#[derive(Debug)]
pub struct AccountSaldo {
    pub account_id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
    pub debit_credit: Option<String>,
    pub rubriek_debit_credit: Option<String>,
    /// Where the account shows when its saldo lies on the other side of its RGS code.
    pub omslag: Option<Nature>,
    pub cents: i64,
}

#[derive(db::FromRow)]
pub(crate) struct SaldoRow {
    account_id: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    rgs_code: String,
    debit_credit: Option<String>,
    rubriek_debit_credit: Option<String>,
    omslagcode: Option<String>,
    omslag_debit_credit: Option<String>,
    omslag_rubriek_debit_credit: Option<String>,
    cents: i64,
}

impl AccountSaldo {
    /// Returns the account's kind.
    pub fn kind(&self) -> AccountKind {
        AccountKind::of(
            &self.rgs_code,
            self.debit_credit.as_deref(),
            self.rubriek_debit_credit.as_deref(),
        )
    }

    /// Returns the RGS code and the kind the balans and the staat show the account under: its
    /// omslagcode while its saldo lies on the other side of its own code, else its own.
    // NOTE: RGS 3.9, the omslagcode column of the workbook: a code whose balance changes side
    // reports on its omslagcode, such as a bank account in overdraft on BSchSakRba; BW 2:363 lid 2
    // forbids netting it against the activa.
    pub fn shown(&self) -> (&str, AccountKind) {
        let flipped = match self.debit_credit.as_deref() {
            Some("D") => self.cents < 0,
            Some("C") => self.cents > 0,
            _ => false,
        };
        match &self.omslag {
            Some(omslag) if flipped => (&omslag.rgs_code, omslag.kind()),
            _ => (&self.rgs_code, self.kind()),
        }
    }
}

/// What decides an account's kind: its RGS code, that code's side and the side of its rubriek.
#[derive(Debug, db::FromRow)]
pub struct Nature {
    pub rgs_code: String,
    pub debit_credit: Option<String>,
    pub rubriek_debit_credit: Option<String>,
}

impl Nature {
    /// Returns the account's kind.
    pub fn kind(&self) -> AccountKind {
        AccountKind::of(
            &self.rgs_code,
            self.debit_credit.as_deref(),
            self.rubriek_debit_credit.as_deref(),
        )
    }

    /// Reads the nature of one account of the vereniging under the RGS code `boekjaar` holds.
    ///
    /// # Errors
    ///
    /// Returns a `404` for an account of another vereniging, and the database's error.
    pub async fn of(boekjaar: &Boekjaar, account: AccountId) -> laravel::Result<Self> {
        let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
        db::query!(
            "SELECT k.rgs_code, r.debit_credit, rubriek.debit_credit AS rubriek_debit_credit
               FROM accounts a
               LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                            AND s.account_id = a.id
               CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                                  coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
               JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
               JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
              WHERE a.vereniging_id = {vereniging} AND a.id = {account}"
        )
        .select_as::<Self>()
        .await?
        .into_iter()
        .next()
        .or_abort(404)
    }
}

/// A line of an account in a boekjaar, with the saldo after it, debit positive.
#[derive(Debug)]
pub struct AccountLine {
    pub source: Source,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub amount: i64,
    pub saldo: i64,
    /// The entry reverses another, or another reverses it.
    pub corrected: bool,
}

#[derive(db::FromRow)]
struct AccountLineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    kostenplaats_id: Option<KostenplaatsId>,
    amount: i64,
    saldo: i64,
    corrected: bool,
}

/// What the lines of one kostenplaats on result accounts add up to in a boekjaar.
#[derive(Debug, db::FromRow)]
pub struct KostenplaatsSaldo {
    pub kostenplaats_id: KostenplaatsId,
    pub baten: i64,
    pub lasten: i64,
    pub saldo: i64,
}

/// A line of a kostenplaats on a result account, as its effect on the saldo: baten positive.
#[derive(Debug)]
pub struct KostenplaatsLine {
    pub source: Source,
    pub booked_on: Date,
    pub account_number: String,
    pub account_name: String,
    pub account_name_en: String,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub cents: i64,
}

#[derive(db::FromRow)]
struct LineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    account_id: AccountId,
    account_number: String,
    account_name: Vec<u8>,
    account_name_en: Vec<u8>,
    subkostenplaats_id: Option<SubkostenplaatsId>,
    cents: i64,
}

/// Which lines of a kostenplaats to list.
#[derive(Clone, Copy, Debug)]
pub enum Lines {
    All,
    Without,
    Of(SubkostenplaatsId),
}

/// Lists the saldo of every account with a line up to the end of `boekjaar`, by number, each
/// under the RGS code `codes` holds. Whether a line is a balance or a result line goes by the code
/// its own boekjaar holds: a balance account counts the lines of the boekjaren before, a result
/// account only its own. The result of the boekjaren before, until a resultaatbestemming books it,
/// counts on the account of the result of the boekjaar ([`result_account`]).
///
/// # Errors
///
/// Returns [`ReportError::NoResultAccount`] when an earlier result has no account to show on, the
/// database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does not decrypt.
// NOTE: #495: a closed boekjaar keeps the RGS code each account had when it closed
// (boekjaar_accounts), so its reports never move; #88: the prior year beside a boekjaar follows
// the account to the code that boekjaar holds.
pub async fn saldi(boekjaar: &Boekjaar, codes: &Boekjaar) -> laravel::Result<Vec<AccountSaldo>> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let target = carrier(boekjaar, codes).await?;
    let codes = codes.id;
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, k.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, r.omslagcode,
                o.debit_credit AS omslag_debit_credit, orubriek.debit_credit AS omslag_rubriek_debit_credit,
                sum(m.amount)::bigint AS cents
           FROM (SELECT CASE WHEN y.id = {id} OR coalesce(s.rgs_code, a.rgs_code) LIKE 'B%' THEN l.account_id
                             ELSE {target} END AS account_id,
                        l.amount
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})) m
           JOIN accounts a ON a.vereniging_id = {vereniging} AND a.id = m.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {codes}
                                        AND s.account_id = a.id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
           LEFT JOIN rgs_codes o ON o.version = r.version AND o.code = r.omslagcode
           LEFT JOIN rgs_codes orubriek ON orubriek.version = r.version AND orubriek.code = left(r.omslagcode, 4)
          GROUP BY a.id, k.rgs_code, r.debit_credit, rubriek.debit_credit, r.omslagcode, o.debit_credit,
                   orubriek.debit_credit
          ORDER BY a.number"
    )
    .select_as::<SaldoRow>()
    .await?;

    decrypted(vereniging, rows).await
}

/// Lists the saldo of every account in the beginbalans of `boekjaar`, its opening entry with any
/// correction of it, by number: the balans the vereniging ended its boekjaar before OpenCash with.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does
/// not decrypt.
pub async fn beginbalans(boekjaar: &Boekjaar) -> laravel::Result<Vec<AccountSaldo>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, k.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, r.omslagcode,
                o.debit_credit AS omslag_debit_credit, orubriek.debit_credit AS omslag_rubriek_debit_credit,
                sum(l.amount)::bigint AS cents
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
           LEFT JOIN rgs_codes o ON o.version = r.version AND o.code = r.omslagcode
           LEFT JOIN rgs_codes orubriek ON orubriek.version = r.version AND orubriek.code = left(r.omslagcode, 4)
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id} AND l.opens
          GROUP BY a.id, k.rgs_code, r.debit_credit, rubriek.debit_credit, r.omslagcode, o.debit_credit, orubriek.debit_credit
          ORDER BY a.number"
    )
    .select_as::<SaldoRow>()
    .await?;

    decrypted(vereniging, rows).await
}

/// Decrypts the names of the accounts of `rows`.
pub(crate) async fn decrypted(vereniging: VerenigingId, rows: Vec<SaldoRow>) -> laravel::Result<Vec<AccountSaldo>> {
    let mut saldi = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.account_id, &row.name, &row.name_en).await?;
        saldi.push(AccountSaldo {
            account_id: row.account_id,
            number: row.number,
            name,
            name_en,
            rgs_code: row.rgs_code,
            debit_credit: row.debit_credit,
            rubriek_debit_credit: row.rubriek_debit_credit,
            omslag: row.omslagcode.map(|rgs_code| Nature {
                rgs_code,
                debit_credit: row.omslag_debit_credit,
                rubriek_debit_credit: row.omslag_rubriek_debit_credit,
            }),
            cents: row.cents,
        });
    }

    Ok(saldi)
}

/// Why a report cannot be made.
#[derive(Debug, thiserror::Error, Status)]
pub enum ReportError {
    #[error("no account carries RGS BEivOreRvh for the result of earlier boekjaren")]
    #[status(500)]
    NoResultAccount,
}

/// Returns the account of the result of the boekjaar (RGS `BEivOreRvh`, 0590 in the default
/// chart) under the codes `boekjaar` holds, the lowest numbered one when there are more.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9, BEivOreRvh "Resultaat van het boekjaar": the result stays there until the ALV
// decides its bestemming (BW 2:48 lid 3, 2:362 lid 1); settled for the reports on #272.
pub async fn result_account(boekjaar: &Boekjaar) -> laravel::Result<Option<AccountId>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT a.id FROM accounts a
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                        AND s.account_id = a.id
          WHERE a.vereniging_id = {vereniging} AND coalesce(s.rgs_code, a.rgs_code) = 'BEivOreRvh'
          ORDER BY a.number LIMIT 1"
    )
    .scalar::<AccountId>()
    .await
}

/// Returns the account the earlier result of `boekjaar` shows on under the codes `codes` holds, or
/// none when there is no earlier result.
async fn carrier(boekjaar: &Boekjaar, codes: &Boekjaar) -> laravel::Result<Option<AccountId>> {
    let target = result_account(codes).await?;
    if target.is_none() && earlier_result(boekjaar).await? != 0 {
        return Err(ReportError::NoResultAccount.into());
    }

    Ok(target)
}

/// Sums the result accounts of the boekjaren before `boekjaar`, debit positive: the result the
/// balance carries until a resultaatbestemming books it into the eigen vermogen.
///
/// # Errors
///
/// Returns the database's error.
pub async fn earlier_result(boekjaar: &Boekjaar) -> laravel::Result<i64> {
    let (vereniging, starts_on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND coalesce(s.rgs_code, a.rgs_code) LIKE 'W%'
            AND y.starts_on < {starts_on}"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// Which lines of an account the page shows: a period of the boekjaar, one kostenplaats, and
/// whether corrected entries stay out.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub from: Date,
    pub to: Date,
    pub kostenplaats: Option<KostenplaatsId>,
    pub hide_corrected: bool,
}

impl Selection {
    /// Selects every line of the boekjaar.
    pub fn whole(boekjaar: &Boekjaar) -> Self {
        Self {
            from: boekjaar.starts_on,
            to: boekjaar.ends_on,
            kostenplaats: None,
            hide_corrected: false,
        }
    }
}

/// Returns the saldo of the selected lines of an account before `selection.from`, debit
/// positive: those of the boekjaren before for a balance account, with the earlier result on the
/// account of the result of the boekjaar, the beginbalans, and those of the boekjaar before the
/// period.
///
/// # Errors
///
/// Returns the database's error.
pub async fn opening(boekjaar: &Boekjaar, account: AccountId, selection: &Selection) -> laravel::Result<i64> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let carries = result_account(boekjaar).await? == Some(account);
    let Selection {
        from,
        kostenplaats,
        hide_corrected,
        ..
    } = *selection;
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
          WHERE l.vereniging_id = {vereniging}
            AND ((y.starts_on < {starts_on}
                  AND ((l.account_id = {account} AND k.rgs_code LIKE 'B%') OR ({carries} AND k.rgs_code LIKE 'W%')))
                 OR (y.id = {id} AND l.account_id = {account} AND (l.booked_on < {from} OR l.opens)))
            AND ({kostenplaats}::bigint IS NULL OR l.kostenplaats_id = {kostenplaats})
            AND NOT ({hide_corrected} AND l.corrected)"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// Lists the selected lines of an account in `boekjaar` by date and entry number, each with the
/// saldo after it, starting from `begin`; the beginbalans is in `begin`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn account_lines(
    boekjaar: &Boekjaar,
    account: AccountId,
    selection: &Selection,
    begin: i64,
) -> laravel::Result<Vec<AccountLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let Selection {
        from,
        to,
        kostenplaats,
        hide_corrected,
    } = *selection;
    let rows = db::query!(
        "SELECT journal_entry_id, number, xaf_line_id, transaction, booked_on, kostenplaats_id, amount,
                ({begin} + sum(amount) OVER (ORDER BY booked_on, number NULLS FIRST, id))::bigint AS saldo,
                corrected
           FROM ledger_lines l
          WHERE l.vereniging_id = {vereniging} AND l.account_id = {account} AND l.boekjaar_id = {id}
            AND NOT l.opens AND l.booked_on BETWEEN {from} AND {to}
            AND ({kostenplaats}::bigint IS NULL OR l.kostenplaats_id = {kostenplaats})
            AND NOT ({hide_corrected} AND l.corrected)
          ORDER BY booked_on, number NULLS FIRST, id"
    )
    .select_as::<AccountLineRow>()
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(AccountLine {
                source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
                booked_on: row.booked_on,
                kostenplaats_id: row.kostenplaats_id,
                amount: row.amount,
                saldo: row.saldo,
                corrected: row.corrected,
            })
        })
        .collect()
}

/// Sums baten, lasten and saldo per kostenplaats in `boekjaar`, over the result accounts, as
/// [`Subkostenplaats::figures`](crate::models::Subkostenplaats::figures) splits them.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
pub async fn kostenplaats_saldi(boekjaar: &Boekjaar) -> laravel::Result<Vec<KostenplaatsSaldo>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT l.kostenplaats_id,
                coalesce(-sum(l.amount) FILTER (WHERE r.debit_credit = 'C'), 0)::bigint AS baten,
                coalesce(sum(l.amount) FILTER (WHERE r.debit_credit IS DISTINCT FROM 'C'), 0)::bigint AS lasten,
                (-sum(l.amount))::bigint AS saldo
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
            AND k.rgs_code LIKE 'W%' AND l.kostenplaats_id IS NOT NULL
          GROUP BY l.kostenplaats_id"
    )
    .select_as::<KostenplaatsSaldo>()
    .await
}

/// Lists the lines of a kostenplaats on result accounts in `boekjaar`, the newest first.
///
/// # Errors
///
/// Returns the database's error.
pub async fn kostenplaats_lines(
    boekjaar: &Boekjaar,
    kostenplaats: KostenplaatsId,
    lines: Lines,
) -> laravel::Result<Vec<KostenplaatsLine>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let (all, sub) = match lines {
        Lines::All => (true, None),
        Lines::Without => (false, None),
        Lines::Of(sub) => (false, Some(sub)),
    };
    let rows = db::query!(
        "SELECT l.journal_entry_id, l.number, l.xaf_line_id, l.transaction, l.booked_on, a.id AS account_id,
                a.number AS account_number, a.name AS account_name, a.name_en AS account_name_en,
                l.subkostenplaats_id, (-l.amount)::bigint AS cents
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id}
            AND l.kostenplaats_id = {kostenplaats} AND coalesce(s.rgs_code, a.rgs_code) LIKE 'W%'
            AND ({all} OR l.subkostenplaats_id IS NOT DISTINCT FROM {sub})
          ORDER BY l.booked_on DESC, l.number DESC NULLS LAST, l.id DESC"
    )
    .select_as::<LineRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (account_name, account_name_en) =
            decrypt_names(vereniging, row.account_id, &row.account_name, &row.account_name_en).await?;
        shown.push(KostenplaatsLine {
            source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
            booked_on: row.booked_on,
            account_number: row.account_number,
            account_name,
            account_name_en,
            subkostenplaats_id: row.subkostenplaats_id,
            cents: row.cents,
        });
    }

    Ok(shown)
}

/// The two sides of the saldibalans, each a sum of positive cents.
#[derive(Debug, db::FromRow)]
pub struct Sides {
    pub debit: i64,
    pub credit: i64,
}

/// Sums the debit and the credit side of the saldibalans of `boekjaar`: every account's saldo as
/// [`saldi`] gives it.
///
/// # Errors
///
/// Returns [`ReportError::NoResultAccount`] and the database's error.
pub async fn saldibalans_totals(boekjaar: &Boekjaar) -> laravel::Result<Sides> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let target = carrier(boekjaar, boekjaar).await?;
    db::query!(
        "SELECT coalesce(sum(cents) FILTER (WHERE cents > 0), 0)::bigint AS debit,
                coalesce(-sum(cents) FILTER (WHERE cents < 0), 0)::bigint AS credit
           FROM (SELECT sum(l.amount) AS cents
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
                  GROUP BY CASE WHEN y.id = {id} OR coalesce(s.rgs_code, a.rgs_code) LIKE 'B%' THEN a.id
                                ELSE {target} END) saldi"
    )
    .select_as::<Sides>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}

/// The baten, the lasten and their saldo, in positive cents for baten and lasten.
#[derive(Clone, Copy, Debug, db::FromRow)]
pub struct Resultaat {
    pub baten: i64,
    pub lasten: i64,
    pub saldo: i64,
}

/// Sums the baten, the lasten and the result of `boekjaar` over the result accounts.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
pub async fn result(boekjaar: &Boekjaar) -> laravel::Result<Resultaat> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT coalesce(-sum(l.amount) FILTER (WHERE r.debit_credit = 'C'), 0)::bigint AS baten,
                coalesce(sum(l.amount) FILTER (WHERE r.debit_credit IS DISTINCT FROM 'C'), 0)::bigint AS lasten,
                coalesce(-sum(l.amount), 0)::bigint AS saldo
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id} AND k.rgs_code LIKE 'W%'"
    )
    .select_as::<Resultaat>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}

/// Sums the saldi of the kas and bank accounts at the end of `boekjaar`, debit positive.
///
/// # Errors
///
/// Returns the database's error.
pub async fn money(boekjaar: &Boekjaar) -> laravel::Result<i64> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
            AND left(coalesce(s.rgs_code, a.rgs_code), 7) IN ('BLimKas', 'BLimBan')"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// An entry as a list shows it: its debit total and the kostenplaats of its first line that has one.
#[derive(Debug, db::FromRow)]
pub struct EntrySummary {
    pub journal_entry_id: JournalEntryId,
    pub number: i64,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub cents: i64,
}

/// Summarises the entries `ids` of the vereniging, the highest number first.
///
/// # Errors
///
/// Returns the database's error.
pub async fn entry_summaries(vereniging: VerenigingId, ids: &[JournalEntryId]) -> laravel::Result<Vec<EntrySummary>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    db::query!(
        "SELECT e.id AS journal_entry_id, e.number, e.booked_on,
                (array_agg(l.kostenplaats_id ORDER BY l.id) FILTER (WHERE l.kostenplaats_id IS NOT NULL))[1]
                    AS kostenplaats_id,
                coalesce(sum(l.amount) FILTER (WHERE l.amount > 0), 0)::bigint AS cents
           FROM journal_entries e
           JOIN journal_lines l ON l.vereniging_id = e.vereniging_id AND l.journal_entry_id = e.id
          WHERE e.vereniging_id = {vereniging} AND e.id IN ({...ids})
          GROUP BY e.id
          ORDER BY e.number DESC"
    )
    .select_as::<EntrySummary>()
    .await
}

/// Sums the open debit saldi of the debiteuren on `on`, counting every boekjaar up to `boekjaar`:
/// each account's saldo, and only an account that is owed money.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9: BVorDeb holds the handelsdebiteuren and BVorOvrLek ("Ledenrekeningen") the
// receivables from leden, 1200 and 1210 of the default chart; a voorziening on BVorDeb is credit
// and stays out.
pub async fn receivable(boekjaar: &Boekjaar, on: Date) -> laravel::Result<i64> {
    let (vereniging, starts_on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(greatest(cents, 0)), 0)::bigint
           FROM (SELECT sum(l.amount) AS cents
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND y.starts_on <= {starts_on} AND l.booked_on <= {on}
                    AND (coalesce(s.rgs_code, a.rgs_code) LIKE 'BVorDeb%'
                         OR coalesce(s.rgs_code, a.rgs_code) LIKE 'BVorOvrLek%')
                  GROUP BY a.id) saldi"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// The contributie booked in a boekjaar, credit positive, and the account a page links it to.
#[derive(Debug, db::FromRow)]
pub struct Contributie {
    pub account_id: AccountId,
    pub cents: i64,
}

/// Sums the contributie booked in `boekjaar` over the accounts for the bijdragen van leden, and
/// names the lowest numbered of them; none when the vereniging has no such account.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9, WOvbSgbBvlBvl "Bijdragen van leden": 8000 Contributie of the default chart.
pub async fn contributie(boekjaar: &Boekjaar) -> laravel::Result<Option<Contributie>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT (array_agg(a.id ORDER BY a.number))[1] AS account_id,
                coalesce(-sum(l.amount) FILTER (WHERE l.boekjaar_id = {id}), 0)::bigint AS cents
           FROM accounts a
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                        AND s.account_id = a.id
           LEFT JOIN ledger_lines l ON l.vereniging_id = a.vereniging_id AND l.account_id = a.id
          WHERE a.vereniging_id = {vereniging} AND coalesce(s.rgs_code, a.rgs_code) = 'WOvbSgbBvlBvl'
         HAVING count(a.id) > 0"
    )
    .select_as::<Contributie>()
    .await
    .map(|found| found.into_iter().next())
}

/// The categories the staat van baten en lasten groups its accounts under: a level-2 RGS W code
/// (the first four characters of an account's code) with OpenCash's own Dutch and English
/// heading, in the order of the RGS workbook.
// NOTE: the codes are those of level 2 in RGS 3.9; the headings are our own words, so no RGS text
// is redistributed (owner, 2026-12-17 on #329). tests/it/reports.rs checks every code has one.
pub const CATEGORIES: [(&str, &str, &str); 30] = [
    ("WOmz", "Opbrengsten", "Revenue"),
    ("WBat", "Baten uit zorg", "Care income"),
    ("WRev", "Resultaat vastgoedexploitatie", "Result of property operations"),
    (
        "WRvi",
        "Verkoop vastgoed in ontwikkeling",
        "Sale of property in development",
    ),
    ("WRgr", "Verkoop vastgoed", "Sale of property"),
    ("WRgn", "Opbrengst nieuwbouw", "New-build proceeds"),
    ("WWvv", "Waardeverandering vastgoed", "Change in property value"),
    ("WNoa", "Overige activiteiten", "Other activities"),
    ("WOok", "Sectorheffingen", "Sector levies"),
    ("WKol", "Leefbaarheid", "Liveability"),
    ("WVkf", "Verkoopkosten", "Selling costs"),
    ("WAkf", "Beheerskosten", "Administrative costs"),
    ("WWiv", "Voorraadmutatie", "Change in stock"),
    ("WKpr", "Kostprijs van de omzet", "Cost of sales"),
    ("WOvb", "Overige baten", "Other income"),
    ("WPer", "Personeelskosten", "Staff costs"),
    ("WAfs", "Afschrijvingen", "Depreciation"),
    (
        "WWvi",
        "Waardeverandering vaste activa",
        "Change in value of fixed assets",
    ),
    ("WBwv", "Overige waardeveranderingen", "Other changes in value"),
    ("WBed", "Bedrijfskosten", "Operating costs"),
    (
        "WOvt",
        "Opbrengst financiële vaste activa",
        "Income from financial fixed assets",
    ),
    ("WVhe", "Vrijgevallen herwaardering", "Released revaluation"),
    (
        "WWfa",
        "Waardeverandering financiële activa",
        "Change in value of financial assets",
    ),
    ("WFbe", "Financiële baten en lasten", "Financial income and expenses"),
    ("WBel", "Belastingen", "Taxes"),
    ("WRed", "Resultaat deelnemingen", "Result of participations"),
    ("WLbe", "Ledenbetalingen", "Member payments"),
    ("WAad", "Minderheidsbelang", "Minority interest"),
    ("WNer", "Nettoresultaat", "Net result"),
    ("WMfo", "Oudedagsreserve", "Old-age reserve"),
];

/// Returns the place of the category of a code in `categories`, such as [`CATEGORIES`], or none
/// for a code outside it.
pub fn category(categories: &[(&str, &str, &str)], rgs_code: &str) -> Option<usize> {
    let level2 = rgs_code.get(..4)?;
    categories.iter().position(|(code, ..)| *code == level2)
}

/// The groups of the balans: a level-2 RGS B code with OpenCash's own Dutch and English heading, in
/// the order of BW 2:364. A code outside the list shows under its own code.
// NOTE: BW 2:364 lid 1 to 4: vaste activa (immateriële, materiële, financiële), vlottende activa
// (voorraden, vorderingen, effecten, liquide middelen), then eigen vermogen, voorzieningen and
// schulden; BW 2:374 lid 4 and 2:375 lid 2 split the schulden by term. The codes are those of
// level 2 in RGS 3.9, in the workbook's order, which puts BOdb after BPro, BVfi after BVor and BEga
// after BEiv; the headings are our own words, as for [`CATEGORIES`].
pub const BALANS_CATEGORIES: [(&str, &str, &str); 16] = [
    ("BIva", "Immateriële vaste activa", "Intangible fixed assets"),
    ("BMva", "Materiële vaste activa", "Tangible fixed assets"),
    ("BVas", "Vastgoedbeleggingen", "Investment property"),
    ("BFva", "Financiële vaste activa", "Financial fixed assets"),
    ("BVrd", "Voorraden", "Inventories"),
    ("BPro", "Onderhanden projecten", "Work in progress"),
    (
        "BOdb",
        "Onderhanden DBC’s/ DBC-zorgproducten (activa)",
        "DBCs and DBC care products in progress (assets)",
    ),
    ("BVor", "Vorderingen", "Receivables"),
    (
        "BVfi",
        "Vorderingen uit hoofde van financieringstekort",
        "Receivables arising from a funding shortfall",
    ),
    ("BEff", "Effecten", "Securities"),
    ("BLim", "Liquide middelen", "Cash"),
    ("BEiv", "Eigen vermogen", "Equity"),
    ("BEga", "Egalisatierekening", "Equalisation account"),
    ("BVrz", "Voorzieningen", "Provisions"),
    ("BLas", "Langlopende schulden", "Long-term liabilities"),
    ("BSch", "Kortlopende schulden", "Current liabilities"),
];

/// What the entries of a boekjaar against the account of the result moved onto one other equity
/// account: an addition to a reserve positive, a withdrawal negative.
#[derive(Debug)]
pub struct Bestemming {
    pub account_id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub cents: i64,
}

#[derive(db::FromRow)]
struct BestemmingRow {
    account_id: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    cents: i64,
}

/// Lists the resultaatbestemming booked in `boekjaar`: per equity account, what the entries with a
/// line on the account of the result (RGS `BEivOreRvh`) moved onto it, by number. The beginbalans
/// stays out.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does
/// not decrypt.
// NOTE: BW 2:373 lid 1 onder g: the result of the boekjaar shows apart "voor zover de bestemming
// daarvan niet in de balans is verwerkt"; a bestemmingsreserve is eigen vermogen (BW 2:373 lid 1,
// docs/ARCHITECTURE.md 4.8), so its addition is shown under the result and never as a cost.
pub async fn resultaatbestemming(boekjaar: &Boekjaar) -> laravel::Result<Vec<Bestemming>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, (-sum(l.amount))::bigint AS cents
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id} AND NOT l.opens
            AND k.rgs_code LIKE 'BEiv%' AND k.rgs_code <> 'BEivOreRvh'
            AND EXISTS (SELECT FROM ledger_lines r
                          JOIN accounts ra ON ra.vereniging_id = r.vereniging_id AND ra.id = r.account_id
                          LEFT JOIN boekjaar_accounts rs ON rs.vereniging_id = r.vereniging_id AND rs.boekjaar_id = {id}
                                                        AND rs.account_id = r.account_id
                         WHERE r.vereniging_id = l.vereniging_id AND r.entry_key = l.entry_key
                           AND coalesce(rs.rgs_code, ra.rgs_code) = 'BEivOreRvh')
          GROUP BY a.id
         HAVING sum(l.amount) <> 0
          ORDER BY a.number"
    )
    .select_as::<BestemmingRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.account_id, &row.name, &row.name_en).await?;
        shown.push(Bestemming {
            account_id: row.account_id,
            number: row.number,
            name,
            name_en,
            cents: row.cents,
        });
    }

    Ok(shown)
}

/// The omzet and the btw of one rubriek of the aangifte in a tijdvak, in cents.
#[derive(Debug, db::FromRow)]
pub struct BtwFigure {
    pub rubriek: String,
    pub omzet: i64,
    pub btw: i64,
}

/// Sums the lines with a btw-code dated from `from` to `to` per rubriek. A line on the account of
/// the btw owed (RGS `BSchBepBtw`) or of the voorbelasting (`BSchBepBoo`) counts as btw, any other
/// line as omzet. Sales (rubriek 1 and 3) and the btw owed count credit positive; purchases
/// (rubriek 2 and 4) and the voorbelasting (5b) debit positive.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: GSP OB aangifte & Suppletie 2025_3: rubrieken 1a to 4b hold the omzet and the btw owed on
// it, 5b the voorbelasting; Wet OB 1968 art. 12 lid 2 makes the btw of rubriek 2a and 4 owed by
// the buyer, who deducts it again under art. 15 lid 1.
pub async fn btw_figures(vereniging: VerenigingId, from: Date, to: Date) -> laravel::Result<Vec<BtwFigure>> {
    db::query!(
        "SELECT c.rubriek,
                coalesce(sum(CASE WHEN left(c.rubriek, 1) IN ('2', '4') THEN l.amount ELSE -l.amount END)
                         FILTER (WHERE k.rgs_code NOT IN ('BSchBepBtw', 'BSchBepBoo')), 0)::bigint AS omzet,
                coalesce(sum(CASE WHEN c.rubriek = '5b' THEN l.amount ELSE -l.amount END)
                         FILTER (WHERE k.rgs_code IN ('BSchBepBtw', 'BSchBepBoo')), 0)::bigint AS btw
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN btw_codes c ON c.code = l.btw_code
          WHERE l.vereniging_id = {vereniging} AND l.booked_on BETWEEN {from} AND {to}
          GROUP BY c.rubriek"
    )
    .select_as::<BtwFigure>()
    .await
}

/// A line behind a btw figure: its entry, the account and its omzet or btw as [`btw_figures`]
/// counts it.
#[derive(Debug)]
pub struct BtwLine {
    pub source: Source,
    pub booked_on: Date,
    pub account_number: String,
    pub account_name: String,
    pub account_name_en: String,
    pub omzet: i64,
    pub btw: i64,
}

#[derive(db::FromRow)]
struct BtwLineRow {
    journal_entry_id: Option<JournalEntryId>,
    number: Option<i64>,
    xaf_line_id: Option<XafLineId>,
    transaction: Option<String>,
    booked_on: Date,
    account_id: AccountId,
    account_number: String,
    account_name: Vec<u8>,
    account_name_en: Vec<u8>,
    omzet: i64,
    btw: i64,
}

/// Lists the lines of one rubriek dated from `from` to `to`, by date and entry number.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does
/// not decrypt.
pub async fn btw_lines(vereniging: VerenigingId, rubriek: &str, from: Date, to: Date) -> laravel::Result<Vec<BtwLine>> {
    let rows = db::query!(
        "SELECT l.journal_entry_id, l.number, l.xaf_line_id, l.transaction, l.booked_on, a.id AS account_id,
                a.number AS account_number, a.name AS account_name, a.name_en AS account_name_en,
                CASE WHEN k.rgs_code IN ('BSchBepBtw', 'BSchBepBoo') THEN 0
                     WHEN left(c.rubriek, 1) IN ('2', '4') THEN l.amount ELSE -l.amount END::bigint AS omzet,
                CASE WHEN k.rgs_code NOT IN ('BSchBepBtw', 'BSchBepBoo') THEN 0
                     WHEN c.rubriek = '5b' THEN l.amount ELSE -l.amount END::bigint AS btw
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN btw_codes c ON c.code = l.btw_code
          WHERE l.vereniging_id = {vereniging} AND c.rubriek = {rubriek}
            AND l.booked_on BETWEEN {from} AND {to}
          ORDER BY l.booked_on, l.number NULLS FIRST, l.id"
    )
    .select_as::<BtwLineRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (account_name, account_name_en) =
            decrypt_names(vereniging, row.account_id, &row.account_name, &row.account_name_en).await?;
        shown.push(BtwLine {
            source: source(row.journal_entry_id, row.number, row.xaf_line_id, row.transaction)?,
            booked_on: row.booked_on,
            account_number: row.account_number,
            account_name,
            account_name_en,
            omzet: row.omzet,
            btw: row.btw,
        });
    }

    Ok(shown)
}

/// The btw tijdvakken of the vereniging from `from` to `to`, each as its first and its last day.
///
/// # Errors
///
/// Returns the database's error.
pub async fn btw_tijdvakken(from: Date, to: Date) -> laravel::Result<Vec<(Date, Date)>> {
    #[derive(db::FromRow)]
    struct Tijdvak {
        starts_on: Date,
        ends_on: Date,
    }
    let rows = db::query!(
        "SELECT lower(t)::date AS starts_on, (upper(t) - 1)::date AS ends_on
           FROM btw_tijdvakken({from}, {to}) t"
    )
    .select_as::<Tijdvak>()
    .await?;

    Ok(rows.into_iter().map(|row| (row.starts_on, row.ends_on)).collect())
}

/// The saldo of one account at the start of a boekjaar, in cents, debit positive.
#[derive(Debug, db::FromRow)]
pub struct OpeningSaldo {
    pub number: String,
    pub cents: i64,
}

/// Returns the beginbalans of `boekjaar` per account: the saldi carried from the boekjaren before
/// it, the result of those on the account of the result of the boekjaar, and the opening entry of
/// the first boekjaar. With the lines of the boekjaar outside its opening entry they make the
/// saldibalans.
///
/// # Errors
///
/// Returns [`ReportError::NoResultAccount`] and the database's error.
pub async fn opening_saldi(boekjaar: &Boekjaar) -> laravel::Result<Vec<OpeningSaldo>> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let target = carrier(boekjaar, boekjaar).await?;
    db::query!(
        "SELECT a.number, sum(m.amount)::bigint AS cents
           FROM (SELECT CASE WHEN y.id = {id} OR coalesce(s.rgs_code, a.rgs_code) LIKE 'B%' THEN l.account_id
                             ELSE {target} END AS account_id,
                        l.amount
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND (y.starts_on < {starts_on} OR (y.id = {id} AND l.opening))) m
           JOIN accounts a ON a.vereniging_id = {vereniging} AND a.id = m.account_id
          GROUP BY a.number
          ORDER BY a.number"
    )
    .select_as::<OpeningSaldo>()
    .await
}
