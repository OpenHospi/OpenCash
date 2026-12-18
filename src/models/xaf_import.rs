// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XAF of the last boekjaar a vereniging closed elsewhere: read in for the beginbalans of its
//! first boekjaar in OpenCash and kept for the prior-year figures (docs/ARCHITECTURE.md 4.12).

use std::collections::{BTreeSet, HashMap};

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{model, row, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::{Sometimes, invalid};
use opencash_money::{Amount, Side, Signed};
use opencash_xaf::{ErrorKind, Imported};
use serde::Serialize;

use crate::encryption::{self, KeyError};
use crate::models::beginbalans::first_boekjaar;
use crate::models::report::{self, AccountSaldo, Resultaat, SaldoRow};
use crate::models::{
    Account, AccountChange, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, JournalEntry,
    JournalEntryId, Kostenplaats, KostenplaatsId, LedgerPolicy, NewAccount, NewEntry, NewLine, User, UserId,
    Vereniging, VerenigingId,
};

super::id! {
    /// Identifies a read-in audit file.
    XafImportId
}

super::id! {
    /// Identifies an account of a read-in audit file.
    XafImportAccountId
}

/// A read-in audit file of the boekjaar before the first one in OpenCash. Pending while
/// `journal_entry_id` is none; once its opening entry is posted, the database keeps it as it is.
/// The file itself is only read on download (see [`XafImport::file`]).
#[model(table = "xaf_imports")]
pub struct XafImport {
    pub id: XafImportId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    /// The `fiscalYear` of the file, such as `2025-2026`.
    pub fiscal_year: String,
    pub starts_on: Date,
    pub ends_on: Date,
    pub rgs_version: Option<String>,
    pub number_length: i16,
    pub uploaded_by: UserId,
    #[default]
    pub uploaded_at: Timestamp,
    pub journal_entry_id: Option<JournalEntryId>,
}

/// An account of the file with its saldi, and the OpenCash account it maps to once confirmed.
#[model(table = "xaf_import_accounts")]
pub struct XafImportAccount {
    pub id: XafImportAccountId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub xaf_import_id: XafImportId,
    /// The `accID` of the file.
    pub acc_id: String,
    /// The `accID` at the import's account number length.
    pub number: String,
    /// Encrypted under the vereniging's key, as record `xaf_import_accounts/<id>/name`.
    pub name: Vec<u8>,
    /// A balans account (`accTp` B); otherwise a result account.
    pub balans: bool,
    /// The `RGScode` of the file.
    pub rgs_code: Option<String>,
    /// The saldo at the start of the imported boekjaar, in cents, debit positive.
    pub opening: i64,
    /// The saldo at its end: the start plus every transaction line.
    pub closing: i64,
    pub account_id: Option<AccountId>,
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// An account of a pending import with what OpenCash proposes for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapping {
    pub id: XafImportAccountId,
    pub acc_id: String,
    pub name: String,
    pub balans: bool,
    /// The `RGScode` of the file.
    pub file_code: Option<String>,
    pub closing: i64,
    /// The OpenCash account with the proposed RGS code, the lowest numbered one.
    pub account: Option<AccountId>,
    /// The proposed RGS code: the file's own when the vereniging's RGS release books it.
    pub rgs_code: Option<String>,
    /// The number a new account gets: the file's, or the next free one.
    pub number: Option<String>,
}

/// The penningmeester's mapping of every account of the pending import.
#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(max_items(5000).message("tooManySaldi"))]
    #[serde(default)]
    pub rows: Vec<Choice>,
}

/// The mapping of one account of the file: an OpenCash account, or a new account under an RGS
/// code; a result account may name a kostenplaats.
#[laravel::input]
pub struct Choice {
    #[validate(required.message("required"))]
    pub id: XafImportAccountId,
    pub account: Option<AccountId>,
    pub rgs_code: Option<String>,
    pub kostenplaats: Option<KostenplaatsId>,
}

impl XafImport {
    /// Reads `bytes` as the audit file of the boekjaar right before the first one of the actor's
    /// vereniging and keeps it, pending, in place of any pending one.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `file` for a
    /// first boekjaar that is closed or holds an entry, a file the reader refuses (naming the line
    /// and element), a boekjaar that does not end the day before the first one starts, and an
    /// account number that is no number of at most 6 digits (naming the account); a
    /// [`KeyError`] and the database's error.
    // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107): only the file of the last
    // boekjaar closed elsewhere, before the first entry in OpenCash; 4.8 (2026-12-16): the longest
    // number of the file, 4 to 6 digits, sets the account number length.
    pub async fn upload(actor: &User, bytes: &[u8]) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let boekjaar = startable(vereniging).await?;
        let imported = match opencash_xaf::read(bytes) {
            Ok(imported) => imported,
            Err(error) => {
                let place = format!("{}:{}", error.location.line, error.location.path);
                match error.kind {
                    ErrorKind::Unbalanced | ErrorKind::TransactionUnbalanced => {
                        invalid!(file => format!("xafUnbalanced|{place}"))
                    }
                    _ => invalid!(file => format!("xafInvalid|{place}")),
                }
            }
        };
        if imported.ends_on.tomorrow().ok() != Some(boekjaar.starts_on) {
            invalid!(file => format!("xafYear|{}", boekjaar.starts_on));
        }
        let current = Vereniging::find_or_fail(vereniging).await?.account_number_length;
        let mut length = current.max(4);
        for account in &imported.accounts {
            if !account.id.bytes().all(|byte| byte.is_ascii_digit()) {
                invalid!(file => format!("xafNumberDigits|{}", account.id));
            }
            match i16::try_from(account.id.len()) {
                Ok(digits) if digits <= 6 => length = length.max(digits),
                _ => invalid!(file => format!("xafNumberLong|{}", account.id)),
            }
        }
        let saldi = saldi(&imported)?;

        db::query!("DELETE FROM xaf_imports WHERE vereniging_id = {vereniging} AND journal_entry_id IS NULL")
            .delete()
            .await?;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('xaf_imports_id_seq')")
            .scalar::<XafImportId>()
            .await?
            .or_abort(500)?;
        let file = encryption::encrypt(vereniging, &format!("xaf_imports/{id}/file"), bytes).await?;
        let (boekjaar_id, uploader) = (boekjaar.id, actor.id);
        db::query!(
            "INSERT INTO xaf_imports (id, boekjaar_id, file, fiscal_year, starts_on, ends_on, rgs_version,
                                      number_length, uploaded_by)
             VALUES ({id}, {boekjaar_id}, {file}, {imported.fiscal_year}, {imported.starts_on}, {imported.ends_on},
                     {imported.rgs_version}, {length}, {uploader})"
        )
        .insert()
        .await?;

        let count = i64::try_from(imported.accounts.len())?;
        let ids = db::query!("SELECT nextval('xaf_import_accounts_id_seq') FROM generate_series(1, {count})")
            .select_as::<XafImportAccountId>()
            .await?;
        let width = usize::try_from(length)?;
        let mut rows = Vec::with_capacity(ids.len());
        for (row_id, account) in ids.into_iter().zip(&imported.accounts) {
            let name = encryption::encrypt(vereniging, &name_record(row_id), account.description.as_bytes()).await?;
            let (opening, closing) = saldi.get(account.id.as_str()).copied().unwrap_or_default();
            rows.push(row!(XafImportAccount {
                id: row_id,
                xaf_import_id: id,
                acc_id: account.id.clone(),
                number: format!("{:0<width$}", account.id),
                name,
                balans: account.kind == opencash_xaf::AccountKind::Balance,
                rgs_code: account.rgs_code.clone(),
                opening,
                closing,
                account_id: None,
                kostenplaats_id: None,
            }));
        }
        if !rows.is_empty() {
            XafImportAccount::insert(rows).await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::XafImportRead, id.into(), None).await?;

        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .first_or_fail()
            .await
    }

    /// Returns the import of `vereniging`, pending or confirmed.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Drops the pending import of the actor's vereniging.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn discard(actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let pending = Self::of(vereniging)
            .await?
            .filter(|import| import.journal_entry_id.is_none())
            .or_abort(404)?;
        let id = pending.id;
        db::query!("DELETE FROM xaf_imports WHERE vereniging_id = {vereniging} AND id = {id}")
            .delete()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::XafImportDiscarded, id.into(), None).await
    }

    /// Decrypts the file as it came.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] and the database's error.
    pub async fn file(&self) -> laravel::Result<Vec<u8>> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        let sealed = db::query!("SELECT file FROM xaf_imports WHERE vereniging_id = {vereniging} AND id = {id}")
            .scalar::<Vec<u8>>()
            .await?
            .or_abort(404)?;

        encryption::decrypt(vereniging, &format!("xaf_imports/{id}/file"), &sealed).await
    }

    /// Lists the accounts of the import with what OpenCash proposes: the file's RGS code when the
    /// first boekjaar's release books it on the same side, the lowest numbered account of the
    /// chart with that code, and otherwise a new account under the file's number or the next free
    /// one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] and the database's error.
    // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #107, Q4): only the file's own code is
    // proposed, through the RGS release mapping when the file names an earlier release.
    pub async fn mappings(&self) -> laravel::Result<Vec<Mapping>> {
        let vereniging = self.vereniging_id;
        let boekjaar = first_boekjaar(vereniging).await?;
        let rows = self.accounts().await?;
        let codes = proposed_codes(self, &boekjaar).await?;
        let chart = Account::chart(vereniging, boekjaar.starts_on).await?;
        let mut taken = taken_numbers(vereniging, self.number_length).await?;
        let mut mappings = Vec::with_capacity(rows.len());
        for row in rows {
            let rgs_code = codes.get(&row.id).cloned();
            let account = rgs_code
                .as_ref()
                .and_then(|code| chart.iter().find(|account| &account.rgs_code == code))
                .map(|account| account.id);
            let number = next_free(&row.number, &taken);
            if account.is_none()
                && let Some(number) = &number
            {
                taken.insert(number.clone());
            }
            mappings.push(Mapping {
                name: row.decrypt_name().await?,
                id: row.id,
                acc_id: row.acc_id,
                balans: row.balans,
                file_code: row.rgs_code,
                closing: row.closing,
                account,
                rgs_code,
                number,
            });
        }

        Ok(mappings)
    }

    /// Confirms the mapping of every account of the pending import and posts the beginbalans:
    /// the vereniging takes the import's account number length, an account mapped to no OpenCash
    /// account becomes a new one, and each balans account opens with the closing saldi mapped to
    /// it. The result of the imported boekjaar opens on the account of the result.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` without a pending import, a
    /// validation error for a first boekjaar that is closed or holds an entry, an account of the
    /// file left out or mapped twice, an account that is not in the chart or on the other side of
    /// the balans, an RGS code the release does not book on that side, a kostenplaats on a balans
    /// account or one that is not active, no free number, and no account of the result; the
    /// errors of [`JournalEntry::post`].
    // NOTE: BW 2:48 lid 3 and 2:362 lid 1: the result of the boekjaar stays on the account of the
    // result (RGS BEivOreRvh) until the ALV decides its bestemming.
    pub async fn confirm(actor: &User, choices: Confirmation, description: String) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let import = Self::of(vereniging)
            .await?
            .filter(|import| import.journal_entry_id.is_none())
            .or_abort(404)?;
        let boekjaar = startable(vereniging).await?;
        let rows = import.accounts().await?;
        let by_id: HashMap<XafImportAccountId, usize> = choices
            .rows
            .iter()
            .enumerate()
            .map(|(index, choice)| (choice.id, index))
            .collect();
        if by_id.len() != choices.rows.len() || rows.iter().any(|row| !by_id.contains_key(&row.id)) {
            invalid!(rows => "xafRows");
        }
        if by_id.len() != rows.len() {
            invalid!(rows => "xafRows");
        }
        let chart = Account::chart(vereniging, boekjaar.starts_on).await?;
        let bookable: BTreeSet<String> = Account::rgs_codes().await?.into_iter().collect();

        let current = Vereniging::find_or_fail(vereniging).await?.account_number_length;
        let length = current.max(import.number_length);
        if length > current {
            Vereniging::lengthen_account_numbers(actor, length).await?;
        }
        let width = usize::try_from(length)?;
        let mut taken = taken_numbers(vereniging, length).await?;
        let mut sums: Vec<(AccountId, i64)> = Vec::new();
        let mut result = 0_i64;
        let overflow = || -> laravel::Result<()> { invalid!(rows => "amount") };
        for mut row in rows {
            let index = by_id.get(&row.id).copied().or_abort(500)?;
            let choice = choices.rows.get(index).or_abort(500)?;
            let side = if row.balans { 'B' } else { 'W' };
            let account = match choice.account {
                Some(id) => match chart.iter().find(|account| account.id == id) {
                    Some(account) if account.rgs_code.starts_with(side) => {
                        if !account.enabled && row.balans && row.closing != 0 {
                            enable(actor, id).await?;
                        }
                        id
                    }
                    _ => invalid!(format!("rows.{index}.account") => "xafAccount"),
                },
                None => {
                    let Some(code) = choice
                        .rgs_code
                        .as_ref()
                        .filter(|code| code.starts_with(side) && bookable.contains(code.as_str()))
                    else {
                        invalid!(format!("rows.{index}.rgs_code") => "rgsCode");
                    };
                    let Some(number) = next_free(&format!("{:0<width$}", row.acc_id), &taken) else {
                        invalid!(format!("rows.{index}.account") => "xafNumberFree");
                    };
                    taken.insert(number.clone());
                    let name = row.decrypt_name().await?;
                    Account::add(
                        actor,
                        NewAccount {
                            number,
                            name: name.clone(),
                            name_en: name,
                            rgs_code: code.clone(),
                            kostenplaats_id: None,
                        },
                    )
                    .await?
                    .id
                }
            };
            let kostenplaats = match choice.kostenplaats {
                None => None,
                Some(_) if row.balans => invalid!(format!("rows.{index}.kostenplaats") => "xafKostenplaats"),
                Some(id) => {
                    let active = Kostenplaats::query()
                        .filter(
                            Kostenplaats::vereniging_id.eq(vereniging)
                                & Kostenplaats::id.eq(id)
                                & Kostenplaats::active.eq(true),
                        )
                        .first()
                        .await?;
                    if active.is_none() {
                        invalid!(format!("rows.{index}.kostenplaats") => "kostenplaatsUnknown");
                    }
                    Some(id)
                }
            };
            if row.balans {
                let sum = saldo_of(&mut sums, account);
                match sum.checked_add(row.closing) {
                    Some(total) => *sum = total,
                    None => overflow()?,
                }
            } else {
                match result.checked_add(row.closing) {
                    Some(total) => result = total,
                    None => overflow()?,
                }
            }
            let (account_id, kostenplaats_id) = (Some(account), kostenplaats);
            update!(row {
                account_id,
                kostenplaats_id
            })
            .await?;
        }
        if result != 0 {
            let Some(carrier) = report::result_account(&boekjaar).await? else {
                invalid!(rows => "xafResultAccount");
            };
            if chart.iter().any(|account| account.id == carrier && !account.enabled) {
                enable(actor, carrier).await?;
            }
            let sum = saldo_of(&mut sums, carrier);
            match sum.checked_add(result) {
                Some(total) => *sum = total,
                None => overflow()?,
            }
        }

        let mut lines = Vec::with_capacity(sums.len());
        for (account, cents) in sums.into_iter().filter(|(_, cents)| *cents != 0) {
            let side = if cents > 0 { Side::Debit } else { Side::Credit };
            let Ok(amount) = Amount::new(cents.saturating_abs()) else {
                invalid!(rows => "amount");
            };
            lines.push(NewLine {
                account,
                booking: Signed::new(side, amount),
                kostenplaats: None,
                subkostenplaats: None,
                btw_code: None,
                rgs_mutatie: None,
            });
        }
        if lines.is_empty() {
            invalid!(rows => "xafEmpty");
        }
        let entry = NewEntry::new(boekjaar.starts_on, description, lines)?.opening();
        let posted = JournalEntry::post(actor, "POST /beginbalans/xaf/bevestiging", entry).await?;
        let mut import = import;
        let journal_entry_id = Some(posted.id);
        update!(import { journal_entry_id }).await?;
        AuditRecord::write(Some(actor.id), AuditAction::XafImportConfirmed, import.id.into(), None).await?;

        Ok(posted)
    }

    /// Lists the accounts of the import in the order of the file.
    async fn accounts(&self) -> laravel::Result<Vec<XafImportAccount>> {
        XafImportAccount::query()
            .filter(
                XafImportAccount::vereniging_id.eq(self.vereniging_id) & XafImportAccount::xaf_import_id.eq(self.id),
            )
            .order_by(XafImportAccount::id)
            .get()
            .await
    }
}

impl XafImportAccount {
    /// Decrypts the name of the account in the file.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the name does not decrypt.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        let plaintext = encryption::decrypt(self.vereniging_id, &name_record(self.id), &self.name).await?;
        String::from_utf8(plaintext).map_err(|_| KeyError::Undecryptable.into())
    }
}

/// The result accounts of the confirmed import before `boekjaar`, each mapped account with what
/// the imported boekjaar moved on it, and its result: the prior year of a first boekjaar.
pub struct PriorYear {
    /// The `fiscalYear` of the file.
    pub label: String,
    pub saldi: Vec<AccountSaldo>,
    pub result: Resultaat,
}

/// Returns the result accounts of the import confirmed before `boekjaar`, under the RGS codes
/// `boekjaar` holds, or none when no import came before it.
///
/// # Errors
///
/// Returns the database's error and a [`KeyError`] when a name does not decrypt.
pub async fn prior_year(boekjaar: &Boekjaar) -> laravel::Result<Option<PriorYear>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let Some(import) = XafImport::query()
        .filter(XafImport::vereniging_id.eq(vereniging) & XafImport::boekjaar_id.eq(id))
        .filter(XafImport::journal_entry_id.is_not_null())
        .first()
        .await?
    else {
        return Ok(None);
    };
    let import_id = import.id;
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, k.rgs_code, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit, r.omslagcode,
                o.debit_credit AS omslag_debit_credit, orubriek.debit_credit AS omslag_rubriek_debit_credit,
                sum(x.closing - x.opening)::bigint AS cents
           FROM xaf_import_accounts x
           JOIN accounts a ON a.vereniging_id = x.vereniging_id AND a.id = x.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                        AND s.account_id = a.id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = k.rgs_version AND rubriek.code = left(k.rgs_code, 4)
           LEFT JOIN rgs_codes o ON o.version = r.version AND o.code = r.omslagcode
           LEFT JOIN rgs_codes orubriek ON orubriek.version = r.version AND orubriek.code = left(r.omslagcode, 4)
          WHERE x.vereniging_id = {vereniging} AND x.xaf_import_id = {import_id} AND NOT x.balans
          GROUP BY a.id, k.rgs_code, r.debit_credit, rubriek.debit_credit, r.omslagcode, o.debit_credit, orubriek.debit_credit
          ORDER BY a.number"
    )
    .select_as::<SaldoRow>()
    .await?;
    let saldi = report::decrypted(vereniging, rows).await?;
    // NOTE: RGS 3.9 (the D/C column of the workbook), as report::result sums a boekjaar.
    let sum = |credit: Option<bool>| -> i64 {
        saldi
            .iter()
            .filter(|saldo| credit.is_none_or(|credit| (saldo.debit_credit.as_deref() == Some("C")) == credit))
            .map(|saldo| saldo.cents)
            .sum()
    };
    let result = Resultaat {
        baten: -sum(Some(true)),
        lasten: sum(Some(false)),
        saldo: -sum(None),
    };

    Ok(Some(PriorYear {
        label: import.fiscal_year,
        saldi,
        result,
    }))
}

/// Finds the first boekjaar of `vereniging` when an import may still start it: open, and without
/// an entry.
async fn startable(vereniging: VerenigingId) -> laravel::Result<Boekjaar> {
    let boekjaar = first_boekjaar(vereniging).await?;
    let id = boekjaar.id;
    let booked = db::query!(
        "SELECT EXISTS (SELECT FROM journal_entries WHERE vereniging_id = {vereniging} AND boekjaar_id = {id})"
    )
    .scalar::<bool>()
    .await?;
    if boekjaar.state != BoekjaarState::Open || booked != Some(false) {
        invalid!(file => "xafStarted");
    }

    Ok(boekjaar)
}

/// Returns the saldo at the start and at the end of each account of the file, in cents, debit
/// positive.
fn saldi(imported: &Imported) -> laravel::Result<HashMap<&str, (i64, i64)>> {
    let mut saldi: HashMap<&str, (i64, i64)> = HashMap::new();
    for (line, opening) in imported
        .opening
        .iter()
        .map(|line| (line, true))
        .chain(imported.movements.iter().map(|line| (line, false)))
    {
        let saldo = saldi.entry(line.account.as_str()).or_default();
        let cents = line.cents.get();
        let (Some(start), Some(end)) = (
            if opening {
                saldo.0.checked_add(cents)
            } else {
                Some(saldo.0)
            },
            saldo.1.checked_add(cents),
        ) else {
            invalid!(file => "amount");
        };
        *saldo = (start, end);
    }

    Ok(saldi)
}

/// Lists the numbers of every account of `vereniging` at `length` digits.
async fn taken_numbers(vereniging: VerenigingId, length: i16) -> laravel::Result<BTreeSet<String>> {
    Ok(
        db::query!("SELECT rpad(number, {length}, '0') FROM accounts WHERE vereniging_id = {vereniging}")
            .select_as::<String>()
            .await?
            .into_iter()
            .collect(),
    )
}

/// Returns `number` when no account has it, else the next higher number of the same length no
/// account has; none when every higher number is taken.
fn next_free(number: &str, taken: &BTreeSet<String>) -> Option<String> {
    let width = number.len();
    let end = 10_u32.checked_pow(u32::try_from(width).ok()?)?;
    let start: u32 = number.parse().ok()?;
    (start..end)
        .map(|candidate| format!("{candidate:0width$}"))
        .find(|candidate| !taken.contains(candidate))
}

/// Returns the saldo `sums` holds for `account`, a new one at zero first.
fn saldo_of(sums: &mut Vec<(AccountId, i64)>, account: AccountId) -> &mut i64 {
    let at = match sums.iter().position(|(id, _)| *id == account) {
        Some(at) => at,
        None => {
            sums.push((account, 0));
            sums.len() - 1
        }
    };
    &mut sums[at].1
}

/// Enables a disabled account of the chart that the beginbalans books on.
async fn enable(actor: &User, id: AccountId) -> laravel::Result<()> {
    let mut account = Account::query()
        .filter(Account::vereniging_id.eq(actor.vereniging_id) & Account::id.eq(id))
        .first_or_fail()
        .await?;
    Account::change(
        actor,
        &mut account,
        AccountChange {
            enabled: Sometimes::Present(true),
            ..AccountChange::default()
        },
    )
    .await
}

/// Finds the RGS code to propose per account of `import`: the file's own when the release of
/// `boekjaar` books it, else the one bookable code the release mapping gives it, on the side of
/// the balans the file puts the account.
async fn proposed_codes(
    import: &XafImport,
    boekjaar: &Boekjaar,
) -> laravel::Result<HashMap<XafImportAccountId, String>> {
    #[derive(db::FromRow)]
    struct Proposed {
        id: XafImportAccountId,
        code: String,
    }
    let (vereniging, id, release) = (import.vereniging_id, import.id, &boekjaar.rgs_version);
    let from = &import.rgs_version;
    let rows = db::query!(
        "SELECT x.id, coalesce(d.code, m.code) AS code
           FROM xaf_import_accounts x
           LEFT JOIN rgs_codes d ON d.version = {release} AND d.code = x.rgs_code AND d.bookable
           LEFT JOIN LATERAL (
                SELECT min(t.code) AS code
                  FROM rgs_mappings g
                  JOIN rgs_codes t ON t.version = g.to_version AND t.code = g.to_code AND t.bookable
                 WHERE g.from_version = {from} AND g.from_code = x.rgs_code AND g.to_version = {release}
                HAVING count(*) = 1) m ON true
          WHERE x.vereniging_id = {vereniging} AND x.xaf_import_id = {id}
            AND left(coalesce(d.code, m.code), 1) = CASE WHEN x.balans THEN 'B' ELSE 'W' END"
    )
    .select_as::<Proposed>()
    .await?;

    Ok(rows.into_iter().map(|row| (row.id, row.code)).collect())
}

fn name_record(id: XafImportAccountId) -> String {
    format!("xaf_import_accounts/{id}/name")
}
