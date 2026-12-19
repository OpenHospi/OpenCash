// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The saldo of every account at the end of a boekjaar, in its beginbalans and at its opening.

use laravel::db;

use super::{Nature, ReportError};
use crate::models::account::decrypt_names;
use crate::models::{AccountId, AccountKind, Boekjaar, VerenigingId};
use opencash_money::Cents;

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
    pub cents: Cents,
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
    cents: Cents,
}

impl AccountSaldo {
    /// Whether the account counts for Te ontvangen.
    pub fn receivable(&self) -> bool {
        super::statements::RECEIVABLE
            .iter()
            .any(|code| self.rgs_code.starts_with(code))
    }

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
            Some("D") => self.cents < Cents::ZERO,
            Some("C") => self.cents > Cents::ZERO,
            _ => false,
        };
        match &self.omslag {
            Some(omslag) if flipped => (&omslag.rgs_code, omslag.kind()),
            _ => (&self.rgs_code, self.kind()),
        }
    }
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
pub(super) async fn carrier(boekjaar: &Boekjaar, codes: &Boekjaar) -> laravel::Result<Option<AccountId>> {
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

/// The saldo of one account at the start of a boekjaar, in cents, debit positive.
#[derive(Debug, db::FromRow)]
pub struct OpeningSaldo {
    pub number: String,
    pub cents: Cents,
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
