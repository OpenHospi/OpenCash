// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties a switch carries over: those with an open saldo on the switch date.

use std::collections::{BTreeSet, HashMap, HashSet};

use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_bank::Iban;
use opencash_xaf::{CustomerSupplier, Imported};

use super::{FileKind, XafLine, XafLineId, XafSwitch};
use crate::models::boekjaar::today;
use crate::models::relatie::by_iban;
use crate::models::{AccountId, BankLine, Relatie, RelatieForm, RelatieId, RelatieKind, User};

/// What the beginbalans opens a carried relatie with on one account, in cents, debit positive.
pub(super) struct Carried {
    pub account: AccountId,
    pub relatie: RelatieId,
    pub cents: i64,
}

/// The OpenCash accounts of open items the confirmation maps the `accID`s of the files to.
pub(super) struct OpenItems<'a> {
    /// The OpenCash account of each `accID` whose account holds open items.
    pub accounts: &'a HashMap<String, AccountId>,
    /// The accounts among them of money owed to the vereniging.
    pub receivable: &'a HashSet<AccountId>,
}

impl OpenItems<'_> {
    fn of(&self, acc_id: &str) -> Option<AccountId> {
        self.accounts.get(acc_id).copied()
    }

    /// Returns the one account of open items on the side of `cents`, when there is one.
    fn only_on_side(&self, cents: i64) -> Option<AccountId> {
        let mut found = self
            .accounts
            .values()
            .filter(|account| self.receivable.contains(account) == (cents > 0))
            .collect::<HashSet<_>>()
            .into_iter();
        match (found.next(), found.next()) {
            (Some(account), None) => Some(*account),
            _ => None,
        }
    }
}

/// The saldo of one relatie on one account: what the beginbalans opens it with, and what the
/// lines of the file move after that.
#[derive(Default)]
struct Saldo {
    opening: i64,
    moved: i64,
}

impl XafSwitch {
    /// Carries over every relatie of the files with an open saldo on an account of open items on
    /// the switch date, with its IBAN, and gives the lines of the current file their relatie.
    /// Returns what the beginbalans opens each carried relatie with.
    ///
    /// The saldo is the relatie's opening of the file the beginbalans comes from, plus its lines
    /// in that file. A relatie whose IBAN another relatie of the vereniging carries is that one.
    ///
    /// # Errors
    ///
    /// Returns a validation error for an amount out of range, the errors of [`Relatie::add`], a
    /// [`KeyError`](crate::encryption::KeyError) and the database's error.
    // NOTE: #1181 (owner, 2026-12-20): only relaties with an open saldo on the switch date come
    // over, so Debiteuren and Crediteuren agree with the beginbalans (AVG art. 5 lid 1 onder c).
    pub(super) async fn carry_relaties(&self, actor: &User, open: &OpenItems<'_>) -> laravel::Result<Vec<Carried>> {
        let files = self.files().await?;
        let base = files
            .iter()
            .find(|file| file.kind == FileKind::Lopend)
            .or_else(|| files.first())
            .or_abort(500)?;
        let current = base.kind == FileKind::Lopend;
        let imported = opencash_xaf::read(&base.file().await?).ok().or_abort(500)?;

        let saldi = saldi(&imported, open)?;
        let mut open_saldo = BTreeSet::new();
        for ((relatie, _), saldo) in &saldi {
            let Some(total) = saldo.opening.checked_add(saldo.moved) else {
                invalid!(rows => "amount");
            };
            if total != 0 {
                open_saldo.insert(*relatie);
            }
        }
        let customers: HashMap<&str, &CustomerSupplier> = imported
            .relaties
            .iter()
            .map(|customer| (customer.id.as_str(), customer))
            .collect();
        let mut carried: HashMap<&str, RelatieId> = HashMap::with_capacity(open_saldo.len());
        let mut known = None;
        for relatie in open_saldo {
            let customer = customers.get(relatie).copied();
            let iban = customer
                .and_then(|customer| customer.bank_account.as_deref())
                .and_then(|number| Iban::parse(number).ok());
            let existing = match &iban {
                Some(iban) => {
                    let known = match &mut known {
                        Some(known) => known,
                        None => known.insert(by_iban(actor.vereniging_id, today()?).await?),
                    };
                    let index = BankLine::index_of_counterparty(actor.vereniging_id, iban.as_str()).await?;
                    known.get(&index).map(|known| known.relatie)
                }
                None => None,
            };
            let id = match existing {
                Some(id) => id,
                None => {
                    let name = customer
                        .and_then(|customer| customer.name.as_deref())
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or(relatie);
                    let kind = if customer.is_some_and(|customer| customer.supplier) {
                        RelatieKind::Leverancier
                    } else {
                        RelatieKind::Overig
                    };
                    let form = RelatieForm {
                        name,
                        kind,
                        iban: iban.as_ref(),
                    };
                    Relatie::add(actor, form).await?.id
                }
            };
            carried.insert(relatie, id);
        }

        if current {
            self.name_lines(base.id, &imported, open, &carried).await?;
        }

        Ok(saldi
            .into_iter()
            .filter_map(|((relatie, account), saldo)| {
                let cents = if current {
                    saldo.opening
                } else {
                    saldo.opening.checked_add(saldo.moved)?
                };
                let relatie = *carried.get(relatie)?;
                (cents != 0).then_some(Carried {
                    account,
                    relatie,
                    cents,
                })
            })
            .collect())
    }

    /// Gives each line of the current file on an account of open items the relatie carried over
    /// for its `custSupID`.
    async fn name_lines(
        &self,
        file: super::XafFileId,
        imported: &Imported,
        open: &OpenItems<'_>,
        carried: &HashMap<&str, RelatieId>,
    ) -> laravel::Result<()> {
        // The lines went in in the order of the file, each with a higher id (`store_file`).
        let ids: Vec<XafLineId> = XafLine::query()
            .filter(
                XafLine::vereniging_id.eq(self.vereniging_id)
                    & XafLine::xaf_file_id.eq(file)
                    & XafLine::opening.eq(false),
            )
            .order_by(XafLine::id)
            .pluck(XafLine::id)
            .await?;
        (ids.len() == imported.history.len()).then_some(()).or_abort(500)?;
        let mut named: HashMap<RelatieId, Vec<XafLineId>> = HashMap::new();
        for (id, line) in ids.into_iter().zip(&imported.history) {
            let relatie = line
                .relatie
                .as_deref()
                .filter(|_| open.of(&line.account).is_some())
                .and_then(|relatie| carried.get(relatie));
            if let Some(relatie) = relatie {
                named.entry(*relatie).or_default().push(id);
            }
        }
        for (relatie_id, ids) in named {
            for chunk in ids.chunks(10_000) {
                let relatie_id = Some(relatie_id);
                update!(XafLine::query().filter(XafLine::vereniging_id.eq(self.vereniging_id) & XafLine::id.is_in(chunk)) {
                    relatie_id
                })
                .await?;
            }
        }

        Ok(())
    }
}

/// Sums the opening and the lines of each relatie per account of open items. An opening that XAF
/// 4.0 gives without an account goes on the one account of open items its lines use, else on the
/// one on its side of the balans; with more than one it stays with the lines without a relatie.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie customerSupplier: opBalDesc names no account; no
// specification governs which one: our own design.
fn saldi<'a>(imported: &'a Imported, open: &OpenItems<'_>) -> laravel::Result<HashMap<(&'a str, AccountId), Saldo>> {
    let mut saldi: HashMap<(&str, AccountId), Saldo> = HashMap::new();
    let mut used: HashMap<&str, HashSet<AccountId>> = HashMap::new();
    for line in &imported.history {
        if let (Some(relatie), Some(account)) = (line.relatie.as_deref(), open.of(&line.account)) {
            let saldo = saldi.entry((relatie, account)).or_default();
            let Some(moved) = saldo.moved.checked_add(line.cents.get()) else {
                invalid!(rows => "amount");
            };
            saldo.moved = moved;
            used.entry(relatie).or_default().insert(account);
        }
    }
    for opening in &imported.relatie_opening {
        let cents = opening.cents.get();
        let account = match &opening.account {
            Some(acc_id) => open.of(acc_id),
            None => match used.get(opening.relatie.as_str()) {
                Some(accounts) if accounts.len() == 1 => accounts.iter().next().copied(),
                _ => open.only_on_side(cents),
            },
        };
        let Some(account) = account else { continue };
        let saldo = saldi.entry((&opening.relatie, account)).or_default();
        let Some(total) = saldo.opening.checked_add(cents) else {
            invalid!(rows => "amount");
        };
        saldo.opening = total;
    }

    Ok(saldi)
}
