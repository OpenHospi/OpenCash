// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's mapping of a switch and its confirmation, which posts the beginbalans and
//! keeps the history.

use std::collections::{BTreeSet, HashMap, HashSet};

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Sometimes, invalid};
use opencash_money::{Amount, Cents, Side, Signed};
use serde::Serialize;

use super::relaties::OpenItems;
use super::{CodeKind, FileKind, XafAccount, XafAccountId, XafCode, XafCodeId, XafSwitch, startable};
use crate::models::boekjaar::today;

use crate::models::relatie::holds_open_items;
use crate::models::report::{self, RECEIVABLE};
use crate::models::{
    Account, AccountChange, AccountId, AuditAction, AuditRecord, Boekjaar, BtwAangifte, BtwPlicht, JournalEntry,
    Kostenplaats, KostenplaatsId, LedgerPolicy, NewAccount, NewEntry, NewLine, RelatieId, Subkostenplaats,
    SubkostenplaatsId, User, Vereniging,
};

/// An account of a pending switch with what OpenCash proposes for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapping {
    pub id: XafAccountId,
    pub acc_id: String,
    pub name: String,
    pub balans: bool,
    /// The `RGScode` of the files.
    pub file_code: Option<String>,
    /// The saldo the beginbalans opens it with, in cents, debit positive.
    pub opening: Cents,
    /// The OpenCash account with the proposed RGS code, the lowest numbered one.
    pub account: Option<AccountId>,
    /// The proposed RGS code: the file's own when the vereniging's RGS release books it.
    pub rgs_code: Option<String>,
    /// The number a new account gets: the file's, or the next free one.
    pub number: Option<String>,
}

/// A kostenplaats, project or btw code of a pending switch with what OpenCash proposes for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: XafCodeId,
    pub kind: CodeKind,
    pub code: String,
    pub description: Option<String>,
    /// The kostenplaats with the code as its number.
    pub kostenplaats: Option<KostenplaatsId>,
}

/// The penningmeester's mapping of every account and code of the pending switch.
#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(max_items(5000).message("tooManySaldi"))]
    #[serde(default)]
    pub rows: Vec<AccountChoice>,
    #[validate(max_items(5000).message("tooManySaldi"))]
    #[serde(default)]
    pub codes: Vec<CodeChoice>,
    #[validate(max_items(60).message("tooManySaldi"))]
    #[serde(default)]
    pub filed: Vec<FiledChoice>,
}

/// The date a btw tijdvak before the switch was filed from the package before, when the
/// penningmeester knows it.
#[laravel::input]
pub struct FiledChoice {
    #[validate(required.message("required"))]
    pub starts_on: Date,
    pub aangegeven_on: Option<Date>,
}

/// A btw tijdvak that ends before the switch date while the vereniging was btw-plichtig, which
/// the vereniging filed from the package before.
#[derive(Clone, Copy, Debug, db::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiledTijdvak {
    pub starts_on: Date,
    pub ends_on: Date,
}

/// The mapping of one account of the files: an OpenCash account, or a new account under an RGS
/// code; a result account may name a kostenplaats.
#[laravel::input]
pub struct AccountChoice {
    #[validate(required.message("required"))]
    pub id: XafAccountId,
    pub account: Option<AccountId>,
    pub rgs_code: Option<String>,
    pub kostenplaats: Option<KostenplaatsId>,
}

/// The mapping of one code of the files: a kostenplaats for a `cost`, a subkostenplaats for a
/// `project`, an OpenCash btw code for a btw code, or nothing.
#[laravel::input]
pub struct CodeChoice {
    #[validate(required.message("required"))]
    pub id: XafCodeId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    pub btw_code: Option<String>,
}

impl XafSwitch {
    /// Lists the accounts of the switch with what OpenCash proposes: the file's RGS code when the
    /// first boekjaar's release books it on the same side, the lowest numbered account of the
    /// chart with that code, and otherwise a new account under the file's number or the next free
    /// one.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] and the database's error.
    // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #107, Q4): only the file's own code is
    // proposed, through the RGS release mapping when the file names an earlier release.
    pub async fn mappings(&self) -> laravel::Result<Vec<Mapping>> {
        let vereniging = self.vereniging_id;
        let boekjaar = self.boekjaar().await?;
        let rows = self.accounts().await?;
        let codes = proposed_codes(self, &boekjaar).await?;
        let opening = self.opening_saldi().await?;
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
                opening: opening.get(&row.id).copied().unwrap_or_default(),
                id: row.id,
                acc_id: row.acc_id,
                balans: row.balans,
                file_code: row.rgs_code,
                account,
                rgs_code,
                number,
            });
        }

        Ok(mappings)
    }

    /// Lists the kostenplaatsen, projects and btw codes of the files, in the order they came, with
    /// the kostenplaats whose number a `cost` code is.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] and the database's error.
    pub async fn proposals(&self) -> laravel::Result<Vec<Proposal>> {
        let vereniging = self.vereniging_id;
        let kostenplaatsen = Kostenplaats::query()
            .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::active.eq(true))
            .get()
            .await?;
        let mut proposals = Vec::new();
        for row in self.codes().await? {
            let code = row.decrypt_code().await?;
            let kostenplaats = match row.kind {
                CodeKind::Cost => code
                    .parse::<i32>()
                    .ok()
                    .and_then(|number| kostenplaatsen.iter().find(|k| k.number == number))
                    .map(|k| k.id),
                CodeKind::Project | CodeKind::Vat => None,
            };
            proposals.push(Proposal {
                description: row.decrypt_description().await?,
                id: row.id,
                kind: row.kind,
                code,
                kostenplaats,
            });
        }

        Ok(proposals)
    }

    /// Confirms the mapping of every account and code of the pending switch, posts the
    /// beginbalans and keeps the history: the vereniging takes the switch's account number length,
    /// an account mapped to no OpenCash account becomes a new one, each line of the current file
    /// takes its account, kostenplaats, subkostenplaats and btw code, and every btw tijdvak that
    /// ends before the switch date is recorded as aangegeven.
    ///
    /// The beginbalans is the opening balance of the current file; without one, the closing saldi
    /// of the closed file, its result on the account of the result.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` without a pending switch, a
    /// validation error for a first boekjaar that is closed or holds an entry, an account or code
    /// left out or mapped twice, an account that is not in the chart or on the other side of the
    /// balans, an RGS code the release does not book on that side, a kostenplaats on a balans
    /// account or one that is not active, a subkostenplaats that is not active, a btw code
    /// OpenCash does not know, a line whose kostenplaats and project disagree, no free number,
    /// and no account of the result; the errors of [`JournalEntry::post`].
    // NOTE: BW 2:48 lid 3 and 2:362 lid 1: the result of the boekjaar stays on the account of the
    // result (RGS BEivOreRvh) until the ALV decides its bestemming.
    pub async fn confirm(actor: &User, choices: Confirmation, description: String) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut switch = Self::of(vereniging)
            .await?
            .filter(|switch| switch.journal_entry_id.is_none())
            .or_abort(404)?;
        let Some(boekjaar) = startable(vereniging).await? else {
            invalid!(files => "xafStarted");
        };
        let rows = switch.accounts().await?;
        let by_id = indexed(
            choices.rows.iter().map(|choice| choice.id),
            rows.iter().map(|row| row.id),
            "rows",
        )?;
        let codes = switch.codes().await?;
        let code_index = indexed(
            choices.codes.iter().map(|choice| choice.id),
            codes.iter().map(|code| code.id),
            "codes",
        )?;
        let chart = Account::chart(vereniging, boekjaar.starts_on).await?;
        let bookable: BTreeSet<String> =
            db::query!("SELECT code FROM rgs_codes WHERE version = current_rgs_version() AND bookable")
                .select_as::<String>()
                .await?
                .into_iter()
                .collect();
        let opening = switch.opening_saldi().await?;
        let filed = filing_dates(&switch.filed_tijdvakken().await?, &choices.filed)?;

        for code in codes {
            let index = code_index.get(&code.id).copied().or_abort(500)?;
            let choice = choices.codes.get(index).or_abort(500)?;
            map_code(vereniging, code, choice, index).await?;
        }

        let current = Vereniging::find_or_fail(vereniging).await?.account_number_length;
        let length = current.max(switch.number_length);
        if length > current {
            Vereniging::lengthen_account_numbers(actor, length).await?;
        }
        let width = usize::try_from(length)?;
        let mut taken = taken_numbers(vereniging, length).await?;
        let mut sums: Vec<(AccountId, i64)> = Vec::new();
        let mut result = 0_i64;
        let mut open_accounts: HashMap<String, AccountId> = HashMap::new();
        let mut receivable: HashSet<AccountId> = HashSet::new();
        for mut row in rows {
            let index = by_id.get(&row.id).copied().or_abort(500)?;
            let choice = choices.rows.get(index).or_abort(500)?;
            let side = if row.balans { 'B' } else { 'W' };
            let saldo = opening.get(&row.id).copied().map_or(0, Cents::get);
            let (account, rgs_code) = match choice.account {
                Some(id) => match chart.iter().find(|account| account.id == id) {
                    Some(account) if account.rgs_code.starts_with(side) => {
                        if !account.enabled {
                            enable(actor, id).await?;
                        }
                        (id, account.rgs_code.as_str())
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
                    let id = Account::add(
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
                    .id;
                    (id, code.as_str())
                }
            };
            if row.balans && holds_open_items(rgs_code) {
                if RECEIVABLE.iter().any(|code| rgs_code.starts_with(code)) {
                    receivable.insert(account);
                }
                open_accounts.insert(row.acc_id.clone(), account);
            }
            let kostenplaats = match choice.kostenplaats {
                None => None,
                Some(_) if row.balans => invalid!(format!("rows.{index}.kostenplaats") => "xafKostenplaats"),
                Some(id) => Some(active_kostenplaats(vereniging, id, format!("rows.{index}.kostenplaats")).await?),
            };
            let total = if row.balans {
                saldo_of(&mut sums, account)
            } else {
                &mut result
            };
            let Some(sum) = total.checked_add(saldo) else {
                invalid!(rows => "amount");
            };
            *total = sum;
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
            let Some(total) = sum.checked_add(result) else {
                invalid!(rows => "amount");
            };
            *sum = total;
        }
        switch.map_lines().await?;
        let open = OpenItems {
            accounts: &open_accounts,
            receivable: &receivable,
        };
        let carried = switch.carry_relaties(actor, &open).await?;

        let mut lines = Vec::with_capacity(sums.len() + carried.len());
        for (account, cents) in sums {
            let mut rest = cents;
            for relatie in carried.iter().filter(|relatie| relatie.account == account) {
                let Some(left) = rest.checked_sub(relatie.cents) else {
                    invalid!(rows => "amount");
                };
                rest = left;
                lines.push(opening_line(account, relatie.cents, Some(relatie.relatie))?);
            }
            if rest != 0 {
                lines.push(opening_line(account, rest, None)?);
            }
        }
        if lines.is_empty() {
            invalid!(rows => "xafEmpty");
        }
        let entry = NewEntry::new(boekjaar.starts_on, description, lines)?.opening();
        let posted = JournalEntry::post(actor, "POST /beginbalans/xaf/bevestiging", entry).await?;
        switch.mark_filed(&filed).await?;
        let journal_entry_id = Some(posted.id);
        update!(switch { journal_entry_id }).await?;
        AuditRecord::write(Some(actor.id), AuditAction::XafImportConfirmed, switch.id.into(), None).await?;

        Ok(posted)
    }

    async fn boekjaar(&self) -> laravel::Result<Boekjaar> {
        Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(self.vereniging_id) & Boekjaar::id.eq(self.boekjaar_id))
            .first_or_fail()
            .await
    }

    /// Lists the accounts of the switch by number.
    async fn accounts(&self) -> laravel::Result<Vec<XafAccount>> {
        XafAccount::query()
            .filter(XafAccount::vereniging_id.eq(self.vereniging_id) & XafAccount::xaf_switch_id.eq(self.id))
            .order_by(XafAccount::id)
            .get()
            .await
    }

    /// Lists the codes of the switch in the order they came.
    async fn codes(&self) -> laravel::Result<Vec<XafCode>> {
        XafCode::query()
            .filter(XafCode::vereniging_id.eq(self.vereniging_id) & XafCode::xaf_switch_id.eq(self.id))
            .order_by(XafCode::id)
            .get()
            .await
    }

    /// Returns what the beginbalans opens each account with: the opening balance of the current
    /// file, or without one every line of the closed file.
    async fn opening_saldi(&self) -> laravel::Result<HashMap<XafAccountId, Cents>> {
        #[derive(db::FromRow)]
        struct Saldo {
            id: XafAccountId,
            cents: Cents,
        }
        let (vereniging, id, lopend) = (self.vereniging_id, self.id, FileKind::Lopend);
        let rows = db::query!(
            "SELECT x.xaf_account_id AS id, sum(x.amount)::bigint AS cents
               FROM xaf_lines x
               JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id
              WHERE x.vereniging_id = {vereniging} AND f.xaf_switch_id = {id}
                AND CASE WHEN EXISTS (SELECT FROM xaf_files c
                                       WHERE c.vereniging_id = f.vereniging_id AND c.xaf_switch_id = f.xaf_switch_id
                                         AND c.kind = {lopend})
                         THEN f.kind = {lopend} AND x.opening ELSE true END
              GROUP BY x.xaf_account_id"
        )
        .select_as::<Saldo>()
        .await?;

        Ok(rows.into_iter().map(|row| (row.id, row.cents)).collect())
    }

    /// Gives every line its OpenCash account, its btw code and, on a result account, the
    /// kostenplaats of its `cost`, of its project, of its account in the files, of its OpenCash
    /// account, or the standard one, with the subkostenplaats of its project.
    // NOTE: XAF 4.0 (XSD trLine): `cost` and `project` are codes of the line; a balans line keeps
    // neither, as a journal line on a balans account carries no kostenplaats here.
    async fn map_lines(&self) -> laravel::Result<()> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        let clash = db::query!(
            "SELECT p.id FROM xaf_lines x
               JOIN xaf_files f ON f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id
               JOIN xaf_codes c ON c.vereniging_id = x.vereniging_id AND c.id = x.cost_id
               JOIN xaf_codes p ON p.vereniging_id = x.vereniging_id AND p.id = x.project_id
              WHERE x.vereniging_id = {vereniging} AND f.xaf_switch_id = {id}
                AND c.kostenplaats_id <> p.kostenplaats_id
              LIMIT 1"
        )
        .scalar::<XafCodeId>()
        .await?;
        if let Some(project) = clash {
            invalid!(codes => format!("xafProjectKostenplaats|{project}"));
        }
        db::query!(
            "UPDATE xaf_lines x
                SET account_id = a.account_id,
                    kostenplaats_id = CASE WHEN a.balans THEN NULL ELSE coalesce(
                        (SELECT c.kostenplaats_id FROM xaf_codes c
                          WHERE c.vereniging_id = x.vereniging_id AND c.id = x.cost_id),
                        (SELECT p.kostenplaats_id FROM xaf_codes p
                          WHERE p.vereniging_id = x.vereniging_id AND p.id = x.project_id),
                        a.kostenplaats_id, o.kostenplaats_id,
                        (SELECT k.id FROM kostenplaatsen k WHERE k.vereniging_id = x.vereniging_id AND k.standard)) END,
                    subkostenplaats_id = CASE WHEN a.balans THEN NULL ELSE
                        (SELECT p.subkostenplaats_id FROM xaf_codes p
                          WHERE p.vereniging_id = x.vereniging_id AND p.id = x.project_id) END,
                    btw_code = (SELECT v.btw_code FROM xaf_codes v
                                 WHERE v.vereniging_id = x.vereniging_id AND v.id = x.vat_id)
               FROM xaf_files f, xaf_accounts a
               JOIN accounts o ON o.vereniging_id = a.vereniging_id AND o.id = a.account_id
              WHERE x.vereniging_id = {vereniging} AND f.vereniging_id = x.vereniging_id AND f.id = x.xaf_file_id
                AND f.xaf_switch_id = {id} AND a.vereniging_id = x.vereniging_id AND a.id = x.xaf_account_id"
        )
        .update()
        .await?;

        Ok(())
    }

    /// Lists every btw tijdvak of the boekjaar that ends by the switch date while the vereniging
    /// was btw-plichtig and is not marked yet: it filed those from the package before.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: Wet OB 1968 art. 14 lid 1 and AWR art. 19 lid 1: an aangifte per tijdvak; the one
    // filed elsewhere takes no new btw line in OpenCash, as a marked tijdvak does (AWR art. 10a).
    pub async fn filed_tijdvakken(&self) -> laravel::Result<Vec<FiledTijdvak>> {
        let boekjaar = self.boekjaar().await?;
        let (starts_on, switched_on) = (boekjaar.starts_on, self.switched_on);
        let plichtig = BtwPlicht::BtwPlichtig;
        db::query!(
            "SELECT lower(t)::date AS starts_on, (upper(t) - 1)::date AS ends_on
               FROM btw_tijdvakken({starts_on}, {switched_on}) t
              WHERE upper(t) <= {switched_on}
                AND (SELECT b.status FROM btw_status b
                      WHERE b.vereniging_id = current_vereniging() AND b.ingangsdatum < upper(t)
                      ORDER BY b.ingangsdatum DESC LIMIT 1) = {plichtig}
                AND NOT EXISTS (SELECT FROM btw_aangiften a
                                 WHERE a.vereniging_id = current_vereniging() AND a.starts_on = lower(t))
              ORDER BY 1"
        )
        .select_as::<FiledTijdvak>()
        .await
    }

    /// Records the tijdvakken of [`Self::filed_tijdvakken`] as filed elsewhere, each on the date
    /// the penningmeester gave or on an unknown date.
    async fn mark_filed(&self, filed: &[(FiledTijdvak, Option<Date>)]) -> laravel::Result<()> {
        for (tijdvak, aangegeven_on) in filed {
            create!(BtwAangifte {
                starts_on: tijdvak.starts_on,
                ends_on: tijdvak.ends_on,
                aangegeven_on: *aangegeven_on,
                elsewhere: true,
            })
            .await?;
        }

        Ok(())
    }
}

/// Pairs each tijdvak filed elsewhere with the date the penningmeester gave for it, if any.
///
/// # Errors
///
/// Returns a validation error on `filed.<n>.starts_on` for a choice of no such tijdvak and on
/// `filed.<n>.aangegeven_on` for a date after today.
fn filing_dates(
    tijdvakken: &[FiledTijdvak],
    choices: &[FiledChoice],
) -> laravel::Result<Vec<(FiledTijdvak, Option<Date>)>> {
    let today = today()?;
    let mut dates: HashMap<Date, Date> = HashMap::new();
    for (index, choice) in choices.iter().enumerate() {
        if !tijdvakken.iter().any(|tijdvak| tijdvak.starts_on == choice.starts_on) {
            let field = format!("filed.{index}.starts_on");
            invalid!(field.as_str() => "btwTijdvak");
        }
        if let Some(on) = choice.aangegeven_on {
            if on > today {
                let field = format!("filed.{index}.aangegeven_on");
                invalid!(field.as_str() => "xafFiledFuture");
            }
            dates.insert(choice.starts_on, on);
        }
    }

    Ok(tijdvakken
        .iter()
        .map(|tijdvak| (*tijdvak, dates.get(&tijdvak.starts_on).copied()))
        .collect())
}

/// Indexes the choices by id and checks that they name each of `ids` once.
fn indexed<T: Copy + Eq + std::hash::Hash>(
    chosen: impl ExactSizeIterator<Item = T>,
    ids: impl Iterator<Item = T>,
    field: &str,
) -> laravel::Result<HashMap<T, usize>> {
    let count = chosen.len();
    let by_id: HashMap<T, usize> = chosen.enumerate().map(|(index, id)| (id, index)).collect();
    let mut seen = 0_usize;
    for id in ids {
        if !by_id.contains_key(&id) {
            invalid!(field.to_owned() => "xafRows");
        }
        seen += 1;
    }
    if by_id.len() != count || seen != count {
        invalid!(field.to_owned() => "xafRows");
    }

    Ok(by_id)
}

/// Stores what the penningmeester maps one code to, checked against its kind.
async fn map_code(
    vereniging: crate::models::VerenigingId,
    mut code: XafCode,
    choice: &CodeChoice,
    index: usize,
) -> laravel::Result<()> {
    let field = |name: &str| format!("codes.{index}.{name}");
    let (mut kostenplaats_id, mut subkostenplaats_id, mut btw_code) = (None, None, None);
    match code.kind {
        CodeKind::Cost => {
            if let Some(id) = choice.kostenplaats {
                kostenplaats_id = Some(active_kostenplaats(vereniging, id, field("kostenplaats")).await?);
            }
        }
        CodeKind::Project => {
            if let Some(id) = choice.subkostenplaats {
                let Some(sub) = Subkostenplaats::query()
                    .filter(
                        Subkostenplaats::vereniging_id.eq(vereniging)
                            & Subkostenplaats::id.eq(id)
                            & Subkostenplaats::active.eq(true),
                    )
                    .first()
                    .await?
                else {
                    invalid!(field("subkostenplaats") => "subkostenplaatsUnknown");
                };
                kostenplaats_id = Some(sub.kostenplaats_id);
                subkostenplaats_id = Some(id);
            }
        }
        CodeKind::Vat => {
            if let Some(chosen) = &choice.btw_code {
                let known = db::query!("SELECT EXISTS (SELECT FROM btw_codes WHERE code = {chosen})")
                    .scalar::<bool>()
                    .await?;
                if known != Some(true) {
                    invalid!(field("btw_code") => "btwCode");
                }
                btw_code = Some(chosen.clone());
            }
        }
    }
    update!(code {
        kostenplaats_id,
        subkostenplaats_id,
        btw_code
    })
    .await
}

async fn active_kostenplaats(
    vereniging: crate::models::VerenigingId,
    id: KostenplaatsId,
    field: String,
) -> laravel::Result<KostenplaatsId> {
    let active = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.eq(id) & Kostenplaats::active.eq(true))
        .exists()
        .await?;
    if !active {
        invalid!(field.as_str() => "kostenplaatsUnknown");
    }

    Ok(id)
}

/// Lists the numbers of every account of `vereniging` at `length` digits.
async fn taken_numbers(vereniging: crate::models::VerenigingId, length: i16) -> laravel::Result<BTreeSet<String>> {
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

/// Enables a disabled account of the chart that the switch books on.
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

/// Finds the RGS code to propose per account of `switch`: the file's own when the release of
/// `boekjaar` books it, else the one bookable code the release mapping gives it, on the side of
/// the balans the file puts the account.
async fn proposed_codes(switch: &XafSwitch, boekjaar: &Boekjaar) -> laravel::Result<HashMap<XafAccountId, String>> {
    #[derive(db::FromRow)]
    struct Proposed {
        id: XafAccountId,
        code: String,
    }
    let (vereniging, id, release) = (switch.vereniging_id, switch.id, &boekjaar.rgs_version);
    let rows = db::query!(
        "SELECT x.id, coalesce(d.code, m.code) AS code
           FROM xaf_accounts x
           LEFT JOIN rgs_codes d ON d.version = {release} AND d.code = x.rgs_code AND d.bookable
           LEFT JOIN LATERAL (
                SELECT min(t.code) AS code
                  FROM xaf_files f
                  JOIN rgs_mappings g ON g.from_version = f.rgs_version AND g.from_code = x.rgs_code
                                     AND g.to_version = {release}
                  JOIN rgs_codes t ON t.version = g.to_version AND t.code = g.to_code AND t.bookable
                 WHERE f.vereniging_id = x.vereniging_id AND f.xaf_switch_id = x.xaf_switch_id
                HAVING count(DISTINCT t.code) = 1) m ON true
          WHERE x.vereniging_id = {vereniging} AND x.xaf_switch_id = {id}
            AND left(coalesce(d.code, m.code), 1) = CASE WHEN x.balans THEN 'B' ELSE 'W' END"
    )
    .select_as::<Proposed>()
    .await?;

    Ok(rows.into_iter().map(|row| (row.id, row.code)).collect())
}

/// Returns a line of the beginbalans of `cents`, debit positive, for `relatie` when given.
fn opening_line(account: AccountId, cents: i64, relatie: Option<RelatieId>) -> laravel::Result<NewLine> {
    let side = if cents > 0 { Side::Debit } else { Side::Credit };
    let Ok(amount) = Amount::new(cents.saturating_abs()) else {
        invalid!(rows => "amount");
    };

    Ok(NewLine {
        account,
        booking: Signed::new(side, amount),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie: None,
        relatie,
    })
}
