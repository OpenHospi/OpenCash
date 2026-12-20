// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The switch of a vereniging from another package to OpenCash on any date of its first boekjaar,
//! from the XAF of that boekjaar up to the switch date and of the last one it closed elsewhere
//! (docs/ARCHITECTURE.md 4.12).

mod confirm;
mod history;
mod relaties;

use std::collections::{BTreeSet, HashMap};

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{model, row};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::Cents;
use opencash_xaf::{AccountKind, ErrorKind, Imported};
use serde::{Deserialize, Serialize};

pub use confirm::{AccountChoice, CodeChoice, Confirmation, FiledChoice, FiledTijdvak, Mapping, Proposal};
pub use history::{HistoryRow, PriorYear, history, prior_year};

use crate::encryption;
use crate::models::beginbalans::first_boekjaar;
use crate::models::{
    AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, JournalEntryId, KostenplaatsId,
    LedgerPolicy, RelatieId, SubkostenplaatsId, User, UserId, Vereniging, VerenigingId,
};

super::id! {
    /// Identifies the switch of a vereniging.
    XafSwitchId
}

super::id! {
    /// Identifies a read-in audit file.
    XafFileId
}

super::id! {
    /// Identifies an account of the read-in files.
    XafAccountId
}

super::id! {
    /// Identifies a kostenplaats, project or btw code of the read-in files.
    XafCodeId
}

super::id! {
    /// Identifies a history line: a line of a read-in file.
    XafLineId
}

/// The switch of a vereniging to OpenCash. Pending while `journal_entry_id` is none; once its
/// opening entry is posted, the database keeps it and its files, mappings and lines as they are.
#[model(table = "xaf_switches")]
pub struct XafSwitch {
    pub id: XafSwitchId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    /// The first day OpenCash books; the lines before it come from the current file.
    pub switched_on: Date,
    pub number_length: i16,
    pub uploaded_by: UserId,
    #[default]
    pub uploaded_at: Timestamp,
    pub journal_entry_id: Option<JournalEntryId>,
}

/// Which boekjaar a read-in file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    /// The last boekjaar the vereniging closed elsewhere, for the prior-year figures.
    Afgesloten,
    /// The first boekjaar in OpenCash, up to the switch date.
    Lopend,
}

/// A read-in audit file. The file itself is only read on download (see [`XafFile::file`]).
#[model(table = "xaf_files")]
pub struct XafFile {
    pub id: XafFileId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub xaf_switch_id: XafSwitchId,
    pub kind: FileKind,
    /// The `fiscalYear` of the file, such as `2025-2026`.
    pub fiscal_year: String,
    pub starts_on: Date,
    pub ends_on: Date,
    pub rgs_version: Option<String>,
}

/// An account of the read-in files, and the OpenCash account it maps to once confirmed.
#[model(table = "xaf_accounts")]
pub struct XafAccount {
    pub id: XafAccountId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub xaf_switch_id: XafSwitchId,
    /// The `accID` of the files.
    pub acc_id: String,
    /// The `accID` at the switch's account number length.
    pub number: String,
    /// Encrypted under the vereniging's key, as record `xaf_accounts/<id>/name`.
    pub name: Vec<u8>,
    /// A balans account (`accTp` B); otherwise a result account.
    pub balans: bool,
    /// The `RGScode` of the files.
    pub rgs_code: Option<String>,
    pub account_id: Option<AccountId>,
    /// The kostenplaats of a result line that names none.
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// What a code of the read-in files stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CodeKind {
    /// A `cost` of the lines: a kostenplaats.
    Cost,
    /// A `project` of the lines: a subkostenplaats.
    Project,
    /// A `vatCode` of the general ledger: a btw code.
    Vat,
}

/// A code of the read-in files and what it maps to once confirmed.
#[model(table = "xaf_codes")]
pub struct XafCode {
    pub id: XafCodeId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub xaf_switch_id: XafSwitchId,
    pub kind: CodeKind,
    /// Encrypted under the vereniging's key, as record `xaf_codes/<id>/code`.
    pub code: Vec<u8>,
    /// The `vatDesc` of a btw code, encrypted as record `xaf_codes/<id>/description`.
    pub description: Option<Vec<u8>>,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub btw_code: Option<String>,
}

/// A line of a read-in file, and the OpenCash account, kostenplaats, subkostenplaats and btw code
/// the confirmation gives it.
#[model(table = "xaf_lines")]
pub struct XafLine {
    pub id: XafLineId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub xaf_file_id: XafFileId,
    pub journal: String,
    pub transaction: String,
    pub booked_on: Date,
    /// A line of the opening balance of its file.
    pub opening: bool,
    pub xaf_account_id: XafAccountId,
    pub cost_id: Option<XafCodeId>,
    pub project_id: Option<XafCodeId>,
    pub vat_id: Option<XafCodeId>,
    /// Cents, debit positive.
    pub amount: Cents,
    /// Encrypted under the vereniging's key, as record `xaf_lines/<id>/description`.
    pub description: Vec<u8>,
    pub account_id: Option<AccountId>,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub btw_code: Option<String>,
    /// The relatie carried over with an open saldo, on a debiteuren or crediteuren account.
    pub relatie_id: Option<RelatieId>,
}

/// The files the penningmeester reads in: the current boekjaar up to the switch date, the last
/// one closed elsewhere, or both.
pub struct Upload<'a> {
    pub closed: Option<&'a [u8]>,
    pub current: Option<&'a [u8]>,
    /// The first day OpenCash books, with the current file.
    pub switched_on: Option<Date>,
}

impl XafSwitch {
    /// Reads the files and keeps them, pending, in place of any pending switch.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error for a first
    /// boekjaar that is closed or holds an entry, no file, a file the reader refuses (naming the
    /// line and element), a closed file that does not end the day before the first boekjaar, a
    /// current file that is not the first boekjaar or has a line on or after the switch date, a
    /// switch date outside the boekjaar, a beginbalans of the current file that does not follow
    /// from the closed one, an account that is a balans account in one file and not in the other,
    /// and an account number that is no number of at most 6 digits; a [`KeyError`](encryption::KeyError) and the
    /// database's error.
    // NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #107 and #599): before the first entry
    // in OpenCash, on any date of the first boekjaar; 4.8 (2026-12-16): the longest number of the
    // files, 4 to 6 digits, sets the account number length.
    pub async fn read_in(actor: &User, upload: Upload<'_>) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let Some(boekjaar) = startable(vereniging).await? else {
            invalid!(files => "xafStarted");
        };
        if upload.closed.is_none() && upload.current.is_none() {
            invalid!(files => "xafNoFile");
        }
        let closed = upload.closed.map(|bytes| parse("closed", bytes)).transpose()?;
        if let Some(closed) = &closed
            && closed.ends_on.tomorrow().ok() != Some(boekjaar.starts_on)
        {
            invalid!(closed => format!("xafYear|{}", boekjaar.starts_on));
        }
        let current = upload.current.map(|bytes| parse("current", bytes)).transpose()?;
        let switched_on = match (&current, upload.switched_on) {
            (None, _) => boekjaar.starts_on,
            (Some(_), None) => invalid!(switched_on => "required"),
            (Some(_), Some(on)) if on < boekjaar.starts_on || on > boekjaar.ends_on => {
                invalid!(switched_on => format!("xafSwitchDate|{}|{}", boekjaar.starts_on, boekjaar.ends_on))
            }
            (Some(_), Some(on)) => on,
        };
        if let Some(current) = &current {
            if current.starts_on != boekjaar.starts_on || current.ends_on != boekjaar.ends_on {
                invalid!(current => format!("xafCurrentYear|{}|{}", boekjaar.starts_on, boekjaar.ends_on));
            }
            if let Some(late) = current.history.iter().find(|line| line.booked_on >= switched_on) {
                invalid!(current => format!("xafAfterSwitch|{}", late.transaction));
            }
        }
        let files: Vec<(FileKind, &Imported, &[u8])> = [
            (FileKind::Afgesloten, closed.as_ref(), upload.closed),
            (FileKind::Lopend, current.as_ref(), upload.current),
        ]
        .into_iter()
        .filter_map(|(kind, imported, bytes)| Some((kind, imported?, bytes?)))
        .collect();
        let accounts = chart(&files)?;
        if let (Some(closed), Some(current)) = (&closed, &current) {
            carried_over(closed, current, &accounts)?;
        }
        let current_length = Vereniging::find_or_fail(vereniging).await?.account_number_length;
        let mut length = current_length.max(4);
        for account in accounts.values() {
            if !account.id.bytes().all(|byte| byte.is_ascii_digit()) {
                invalid!(files => format!("xafNumberDigits|{}", account.id));
            }
            match i16::try_from(account.id.len()) {
                Ok(digits) if digits <= 6 => length = length.max(digits),
                _ => invalid!(files => format!("xafNumberLong|{}", account.id)),
            }
        }

        db::query!("DELETE FROM xaf_switches WHERE vereniging_id = {vereniging} AND journal_entry_id IS NULL")
            .delete()
            .await?;
        let (boekjaar_id, uploader) = (boekjaar.id, actor.id);
        let switch = db::query!(
            "INSERT INTO xaf_switches (boekjaar_id, switched_on, number_length, uploaded_by)
             VALUES ({boekjaar_id}, {switched_on}, {length}, {uploader}) RETURNING id"
        )
        .scalar::<XafSwitchId>()
        .await?
        .or_abort(500)?;
        let account_ids = store_accounts(vereniging, switch, &accounts, length).await?;
        let codes = store_codes(vereniging, switch, &files).await?;
        for (kind, imported, bytes) in &files {
            store_file(vereniging, switch, *kind, imported, bytes, &account_ids, &codes).await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::XafImportRead, switch.into(), None).await?;

        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(switch))
            .first_or_fail()
            .await
    }

    /// Returns the switch of `vereniging`, pending or confirmed.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Drops the pending switch of the actor's vereniging.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` without a pending switch,
    /// and the database's error.
    pub async fn discard(actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let pending = Self::of(vereniging)
            .await?
            .filter(|switch| switch.journal_entry_id.is_none())
            .or_abort(404)?;
        let id = pending.id;
        db::query!("DELETE FROM xaf_switches WHERE vereniging_id = {vereniging} AND id = {id}")
            .delete()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::XafImportDiscarded, id.into(), None).await
    }

    /// Lists the files of the switch, the closed boekjaar first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn files(&self) -> laravel::Result<Vec<XafFile>> {
        XafFile::query()
            .filter(XafFile::vereniging_id.eq(self.vereniging_id) & XafFile::xaf_switch_id.eq(self.id))
            .order_by(XafFile::starts_on)
            .get()
            .await
    }
}

impl XafFile {
    /// Decrypts the file as it came.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    pub async fn file(&self) -> laravel::Result<Vec<u8>> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        let sealed = db::query!("SELECT file FROM xaf_files WHERE vereniging_id = {vereniging} AND id = {id}")
            .scalar::<Vec<u8>>()
            .await?
            .or_abort(404)?;

        encryption::decrypt(vereniging, &encryption::record("xaf_files", id, "file"), &sealed).await
    }
}

impl XafAccount {
    /// Decrypts the name of the account in the files.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("xaf_accounts", self.id, "name"),
            &self.name,
        )
        .await
    }
}

impl XafCode {
    /// Decrypts the code as the files name it.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the code does not decrypt.
    pub async fn decrypt_code(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("xaf_codes", self.id, "code"),
            &self.code,
        )
        .await
    }

    /// Decrypts the `vatDesc` of a btw code.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the description does not decrypt.
    pub async fn decrypt_description(&self) -> laravel::Result<Option<String>> {
        match &self.description {
            Some(sealed) => Ok(Some(
                encryption::decrypt_text(
                    self.vereniging_id,
                    &encryption::record("xaf_codes", self.id, "description"),
                    sealed,
                )
                .await?,
            )),
            None => Ok(None),
        }
    }
}

impl XafLine {
    /// Decrypts the description of the line.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the description does not decrypt.
    pub async fn decrypt_description(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("xaf_lines", self.id, "description"),
            &self.description,
        )
        .await
    }
}

/// Finds the first boekjaar of `vereniging` when a switch may still start it: open, and without
/// an entry.
///
/// # Errors
///
/// Returns the database's error.
pub async fn startable(vereniging: VerenigingId) -> laravel::Result<Option<Boekjaar>> {
    let boekjaar = first_boekjaar(vereniging).await?;
    let id = boekjaar.id;
    let booked = db::query!(
        "SELECT EXISTS (SELECT FROM journal_entries WHERE vereniging_id = {vereniging} AND boekjaar_id = {id})"
    )
    .scalar::<bool>()
    .await?;

    Ok((boekjaar.state == BoekjaarState::Open && booked == Some(false)).then_some(boekjaar))
}

/// Reads one file, a refusal on its own field.
fn parse(field: &str, bytes: &[u8]) -> laravel::Result<Imported> {
    match opencash_xaf::read(bytes) {
        Ok(imported) => Ok(imported),
        Err(error) => {
            let place = format!("{}:{}", error.location.line, error.location.path);
            match error.kind {
                ErrorKind::Unbalanced | ErrorKind::TransactionUnbalanced => {
                    invalid!(field.to_owned() => format!("xafUnbalanced|{place}"))
                }
                ErrorKind::OlderVersion(version) => invalid!(field.to_owned() => format!("xafVersion|{version}")),
                _ => invalid!(field.to_owned() => format!("xafInvalid|{place}")),
            }
        }
    }
}

/// The accounts of both files by `accID`, the current file's name and code first.
fn chart<'a>(
    files: &[(FileKind, &'a Imported, &[u8])],
) -> laravel::Result<HashMap<&'a str, &'a opencash_xaf::LedgerAccount>> {
    let mut accounts: HashMap<&str, &opencash_xaf::LedgerAccount> = HashMap::new();
    for (_, imported, _) in files {
        for account in &imported.accounts {
            if let Some(known) = accounts.insert(account.id.as_str(), account)
                && known.kind != account.kind
            {
                invalid!(files => format!("xafAccountKind|{}", account.id));
            }
        }
    }

    Ok(accounts)
}

/// Checks that the beginbalans of the current file follows from the closing saldi of the closed
/// one: every balans account but the eigen vermogen opens with its closing saldo, and the eigen
/// vermogen together takes the result of the closed year.
// NOTE: BW 2:10 lid 1 and 2:362 lid 1: a boekjaar opens with the balans the one before closed with,
// its result added to the eigen vermogen (RGS BEiv).
fn carried_over(
    closed: &Imported,
    current: &Imported,
    accounts: &HashMap<&str, &opencash_xaf::LedgerAccount>,
) -> laravel::Result<()> {
    let mut closing: HashMap<&str, Cents> = HashMap::new();
    for line in closed.opening.iter().chain(&closed.movements) {
        add(closing.entry(line.account.as_str()).or_default(), line.cents)?;
    }
    let mut opening: HashMap<&str, Cents> = HashMap::new();
    for line in &current.opening {
        add(opening.entry(line.account.as_str()).or_default(), line.cents)?;
    }
    let (mut result, mut equity) = (Cents::ZERO, Cents::ZERO);
    let ids: BTreeSet<&str> = closing.keys().chain(opening.keys()).copied().collect();
    for id in ids {
        let Some(account) = accounts.get(id) else { continue };
        let (start, end) = (
            opening.get(id).copied().unwrap_or_default(),
            closing.get(id).copied().unwrap_or_default(),
        );
        if account.kind == AccountKind::ProfitAndLoss {
            add(&mut result, end)?;
        } else if account.rgs_code.as_deref().is_some_and(|code| code.starts_with("BEiv")) {
            let Ok(change) = start.checked_sub(end) else {
                invalid!(current => "amount");
            };
            add(&mut equity, change)?;
        } else if start != end {
            invalid!(current => format!("xafCarriedOver|{id}"));
        }
    }
    if equity != result {
        invalid!(current => "xafCarriedOverResult");
    }

    Ok(())
}

fn add(sum: &mut Cents, cents: Cents) -> laravel::Result<()> {
    match sum.checked_add(cents) {
        Ok(total) => *sum = total,
        Err(_) => invalid!(current => "amount"),
    }

    Ok(())
}

/// Stores the accounts, their names encrypted, and returns their ids by `accID`.
async fn store_accounts(
    vereniging: VerenigingId,
    switch: XafSwitchId,
    accounts: &HashMap<&str, &opencash_xaf::LedgerAccount>,
    length: i16,
) -> laravel::Result<HashMap<String, XafAccountId>> {
    let mut sorted: Vec<&opencash_xaf::LedgerAccount> = accounts.values().copied().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let ids = next_ids("xaf_accounts_id_seq", sorted.len()).await?;
    let width = usize::try_from(length)?;
    let mut rows = Vec::with_capacity(ids.len());
    let mut by_acc = HashMap::with_capacity(ids.len());
    for (id, account) in ids.into_iter().map(XafAccountId::from).zip(sorted) {
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("xaf_accounts", id, "name"),
            account.description.as_bytes(),
        )
        .await?;
        by_acc.insert(account.id.clone(), id);
        rows.push(row!(XafAccount {
            id,
            xaf_switch_id: switch,
            acc_id: account.id.clone(),
            number: format!("{:0<width$}", account.id),
            name,
            balans: account.kind == AccountKind::Balance,
            rgs_code: account.rgs_code.clone(),
            account_id: None,
            kostenplaats_id: None,
        }));
    }
    for chunk in chunks(rows) {
        XafAccount::insert(chunk).await?;
    }

    Ok(by_acc)
}

/// The ids of the stored codes by kind and code.
type Codes = HashMap<(CodeKind, String), XafCodeId>;

/// Stores every `cost` and `project` of the lines and every btw code of the general ledgers,
/// encrypted, each once.
async fn store_codes(
    vereniging: VerenigingId,
    switch: XafSwitchId,
    files: &[(FileKind, &Imported, &[u8])],
) -> laravel::Result<Codes> {
    let mut found: Vec<(CodeKind, &str, Option<&str>)> = Vec::new();
    let mut seen: BTreeSet<(CodeKind, &str)> = BTreeSet::new();
    // The current file comes last, so its btw description stands.
    for (_, imported, _) in files.iter().rev() {
        for code in &imported.vat_codes {
            if seen.insert((CodeKind::Vat, &code.id)) {
                found.push((CodeKind::Vat, &code.id, Some(&code.description)));
            }
        }
        for line in &imported.history {
            for (kind, code) in [(CodeKind::Cost, &line.cost), (CodeKind::Project, &line.project)] {
                if let Some(code) = code.as_deref()
                    && seen.insert((kind, code))
                {
                    found.push((kind, code, None));
                }
            }
        }
    }
    let ids = next_ids("xaf_codes_id_seq", found.len()).await?;
    let mut rows = Vec::with_capacity(ids.len());
    let mut codes = Codes::with_capacity(ids.len());
    for (id, (kind, code, description)) in ids.into_iter().map(XafCodeId::from).zip(found) {
        let sealed = encryption::encrypt(
            vereniging,
            &encryption::record("xaf_codes", id, "code"),
            code.as_bytes(),
        )
        .await?;
        let description = match description {
            Some(text) => Some(
                encryption::encrypt(
                    vereniging,
                    &encryption::record("xaf_codes", id, "description"),
                    text.as_bytes(),
                )
                .await?,
            ),
            None => None,
        };
        codes.insert((kind, code.to_owned()), id);
        rows.push(row!(XafCode {
            id,
            xaf_switch_id: switch,
            kind,
            code: sealed,
            description,
            kostenplaats_id: None,
            subkostenplaats_id: None,
            btw_code: None,
        }));
    }
    for chunk in chunks(rows) {
        XafCode::insert(chunk).await?;
    }

    Ok(codes)
}

/// Stores a file, encrypted as it came, with its opening balance and its transaction lines.
async fn store_file(
    vereniging: VerenigingId,
    switch: XafSwitchId,
    kind: FileKind,
    imported: &Imported,
    bytes: &[u8],
    accounts: &HashMap<String, XafAccountId>,
    codes: &Codes,
) -> laravel::Result<()> {
    // The id comes first, because it is bound into the ciphertext.
    let id = next_ids("xaf_files_id_seq", 1)
        .await?
        .into_iter()
        .next()
        .map(XafFileId::from)
        .or_abort(500)?;
    let file = encryption::encrypt(vereniging, &encryption::record("xaf_files", id, "file"), bytes).await?;
    db::query!(
        "INSERT INTO xaf_files (id, xaf_switch_id, kind, file, fiscal_year, starts_on, ends_on, rgs_version)
         VALUES ({id}, {switch}, {kind}, {file}, {imported.fiscal_year}, {imported.starts_on}, {imported.ends_on},
                 {imported.rgs_version})"
    )
    .insert()
    .await?;

    let account = |acc: &str| accounts.get(acc).copied().or_abort(500);
    let code = |kind: CodeKind, value: &Option<String>| -> Option<XafCodeId> {
        value
            .as_ref()
            .and_then(|value| codes.get(&(kind, value.clone())).copied())
    };
    let count = imported.opening.len().saturating_add(imported.history.len());
    let ids = next_ids("xaf_lines_id_seq", count).await?;
    let mut ids = ids.into_iter().map(XafLineId::from);
    let mut rows = Vec::with_capacity(count);
    for line in &imported.opening {
        let line_id = ids.next().or_abort(500)?;
        rows.push(row!(XafLine {
            id: line_id,
            xaf_file_id: id,
            journal: String::new(),
            transaction: String::new(),
            booked_on: imported.starts_on,
            opening: true,
            xaf_account_id: account(&line.account)?,
            cost_id: None,
            project_id: None,
            vat_id: None,
            amount: line.cents,
            description: encryption::encrypt(
                vereniging,
                &encryption::record("xaf_lines", line_id, "description"),
                b""
            )
            .await?,
            account_id: None,
            kostenplaats_id: None,
            subkostenplaats_id: None,
            btw_code: None,
            relatie_id: None,
        }));
    }
    for line in &imported.history {
        let line_id = ids.next().or_abort(500)?;
        let description = encryption::encrypt(
            vereniging,
            &encryption::record("xaf_lines", line_id, "description"),
            line.description.as_bytes(),
        )
        .await?;
        rows.push(row!(XafLine {
            id: line_id,
            xaf_file_id: id,
            journal: line.journal.clone(),
            transaction: line.transaction.clone(),
            booked_on: line.booked_on,
            opening: false,
            xaf_account_id: account(&line.account)?,
            cost_id: code(CodeKind::Cost, &line.cost),
            project_id: code(CodeKind::Project, &line.project),
            vat_id: code(CodeKind::Vat, &line.vat),
            amount: line.cents,
            description,
            account_id: None,
            kostenplaats_id: None,
            subkostenplaats_id: None,
            btw_code: None,
            relatie_id: None,
        }));
    }
    for chunk in chunks(rows) {
        XafLine::insert(chunk).await?;
    }

    Ok(())
}

/// Takes `count` ids of `sequence`, which go into the ciphertexts before the rows exist.
async fn next_ids(sequence: &str, count: usize) -> laravel::Result<Vec<i64>> {
    let count = i64::try_from(count)?;
    // The ids ascend in the order of the rows, which `relaties::carry` reads the lines back in.
    db::query!("SELECT nextval({sequence}::regclass) AS id FROM generate_series(1, {count}) ORDER BY id")
        .select_as::<i64>()
        .await
}

/// Splits rows into inserts that stay under PostgreSQL's 65,535 bound parameters.
fn chunks<T>(rows: Vec<T>) -> Vec<Vec<T>> {
    let mut chunks = Vec::new();
    let mut rows = rows.into_iter().peekable();
    while rows.peek().is_some() {
        chunks.push(rows.by_ref().take(2_000).collect());
    }
    chunks
}
