// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{Fill, create, model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::Sometimes;
use serde::{Deserialize, Serialize};

use crate::models::{AuditAction, AuditRecord, KostenplaatsId, LedgerPolicy, User, Vereniging, VerenigingId};

super::id! {
    /// Identifies a grootboekrekening.
    AccountId
}

/// When an account shows: always, or only when the vereniging's status asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum ShowWhen {
    #[serde(rename = "altijd")]
    Always,
    BtwPlichtig,
    VpbPlichtig,
    Voorraad,
    Boekverkoop,
}

/// How the screens name an account: bezitting, schuld, eigen vermogen, baten or lasten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "camelCase")]
pub enum AccountKind {
    Bezitting,
    Schuld,
    EigenVermogen,
    Baten,
    Lasten,
}

/// An enabled account as the booking forms offer it.
#[derive(Debug, db::FromRow)]
pub struct Bookable {
    pub id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
    pub kind: AccountKind,
    /// A kas or bank account, which Geld in and Geld uit book against.
    pub money: bool,
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// A grootboekrekening: the number the penningmeester types, and the RGS code the reports use.
#[model]
pub struct Account {
    pub id: AccountId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Digits only, as long as the vereniging's account number length.
    pub number: String,
    pub name: String,
    pub name_en: String,
    #[default]
    pub rgs_version: String,
    pub rgs_code: String,
    pub show_when: ShowWhen,
    pub enabled: bool,
    /// The kostenplaats whose own kas or bank account this is.
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// An account the penningmeester adds under an RGS code.
#[derive(Fill)]
#[fills(Account)]
pub struct NewAccount {
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// What the penningmeester changes on an account; a missing field stays as it is.
#[derive(Default, Fill)]
#[fills(Account)]
pub struct AccountChange {
    pub number: Sometimes<String>,
    pub name: Sometimes<String>,
    pub name_en: Sometimes<String>,
    pub rgs_code: Sometimes<String>,
    pub enabled: Sometimes<bool>,
    pub kostenplaats_id: Sometimes<Option<KostenplaatsId>>,
}

/// A row of `docs/research/default-chart-of-accounts.csv`.
#[derive(Deserialize, Fill)]
#[fills(Account)]
struct DefaultAccount {
    #[serde(rename = "Nummer")]
    number: String,
    #[serde(rename = "Naam (NL)")]
    name: String,
    #[serde(rename = "Name (EN)")]
    name_en: String,
    #[serde(rename = "RGS code")]
    rgs_code: String,
    #[serde(rename = "Voorwaarde")]
    show_when: ShowWhen,
    #[serde(rename = "Standaard aan")]
    #[fill(skip)]
    on: String,
}

impl Account {
    /// Gives the current vereniging the default chart of accounts the owner agreed on 2026-12-15.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or the parser's when the default list is malformed.
    pub async fn create_default() -> laravel::Result<()> {
        let rows =
            csv::Reader::from_reader(include_str!("../../docs/research/default-chart-of-accounts.csv").as_bytes())
                .into_deserialize::<DefaultAccount>()
                .map(|row| {
                    row.map(|row| {
                        let enabled = row.on == "ja";
                        row!(Account { enabled, ..row })
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;

        Account::insert(rows).await.map(drop)
    }

    /// Adds an account, which shows always and starts enabled.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and the database's refusal of a number or an
    /// RGS code an account may not carry.
    pub async fn add(actor: &User, account: NewAccount) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;

        let account = create!(Account {
            show_when: ShowWhen::Always,
            enabled: true,
            ..account
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::AccountAdded, account.id.into(), None).await?;

        Ok(account)
    }

    /// Renames, translates, renumbers, moves to another RGS code, links, enables or disables
    /// an account.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for an account of another vereniging,
    /// and the database's refusal of the change.
    pub async fn change(actor: &User, account: &mut Self, change: AccountChange) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        laravel::abort_unless(account.vereniging_id == actor.vereniging_id, 404)?;

        update!(account { ..change }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account.id.into(), None).await
    }

    /// Lists the enabled accounts of `vereniging` that its status shows on `on` or that hold a
    /// balance in an open boekjaar, by number, with their kind.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: RGS 3.9, the D/C column of the workbook: a W code that is credit by nature is baten,
    // the other W codes lasten; a B code that is debit by nature is a bezitting, BEiv is the eigen
    // vermogen and the rest are schulden. BLimKas and BLimBan are the kas and bank accounts.
    pub async fn bookable(vereniging: VerenigingId, on: Date) -> laravel::Result<Vec<Bookable>> {
        db::query!(
            "SELECT a.id, a.number, a.name, a.name_en, a.rgs_code, a.kostenplaats_id,
                    CASE WHEN a.rgs_code LIKE 'W%' THEN
                             CASE WHEN r.debit_credit = 'C' THEN 'baten' ELSE 'lasten' END
                         WHEN r.debit_credit = 'D' THEN 'bezitting'
                         WHEN a.rgs_code LIKE 'BEiv%' THEN 'eigenVermogen'
                         ELSE 'schuld' END AS kind,
                    a.rgs_code LIKE 'BLimKas%' OR a.rgs_code LIKE 'BLimBan%' AS money
               FROM accounts a
               JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
              WHERE a.vereniging_id = {vereniging} AND a.enabled AND account_shown(a, {on})
              ORDER BY a.number"
        )
        .select_as::<Bookable>()
        .await
    }

    /// Lists the enabled accounts of the current vereniging whose status shows them on `on`, or
    /// that hold a balance in an open boekjaar: the accounts the pickers and the chart offer.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn shown(on: Date) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::enabled.eq(true))
            .filter(db::raw!("account_shown(accounts, {on})"))
            .order_by(Self::number)
            .get()
            .await
    }

    /// Tells whether the first digit puts the account on the side of its RGS code: 0 to 3 on the
    /// balans, 4 to 9 in the staat van baten en lasten.
    pub fn fits_its_side(&self) -> bool {
        self.rgs_code.starts_with('B') == self.number.starts_with(['0', '1', '2', '3'])
    }
}

impl Vereniging {
    /// Lengthens every account number of the actor's vereniging by adding zeros on the right.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a `422` for a length outside 4 to 6 or
    /// shorter than the current one.
    pub async fn lengthen_account_numbers(actor: &User, length: i16) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let id = actor.vereniging_id;
        let changed = db::query!(
            "UPDATE verenigingen SET account_number_length = {length}
             WHERE id = {id} AND account_number_length <= {length} AND {length} BETWEEN 4 AND 6"
        )
        .update()
        .await?;
        laravel::abort_unless(changed == 1, 422)?;
        // A deferred foreign key checks every number against the new length at commit.
        db::query!(
            "UPDATE accounts SET number = rpad(number, {length}, '0'), number_length = {length}
             WHERE vereniging_id = {id}"
        )
        .update()
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::AccountNumbersLengthened, id.into(), None).await
    }
}
