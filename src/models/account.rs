// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{Fill, create, model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Sometimes, invalid};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{AuditAction, AuditRecord, KostenplaatsId, LedgerPolicy, User, UserId, Vereniging, VerenigingId};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase")]
pub enum AccountKind {
    Bezitting,
    Schuld,
    EigenVermogen,
    Baten,
    Lasten,
}

impl AccountKind {
    /// Returns the kind of an account with `rgs_code`, from the side of that code and the side of
    /// its rubriek.
    // NOTE: RGS 3.9, the D/C column of the workbook: a W code credit by nature is baten, the other
    // W codes lasten. A B code takes the side of its rubriek (level 2), so a contra account such as
    // cumulatieve afschrijvingen stays a bezitting; BEiv is the eigen vermogen.
    pub fn of(rgs_code: &str, debit_credit: Option<&str>, rubriek_debit_credit: Option<&str>) -> Self {
        if rgs_code.starts_with('W') {
            if debit_credit == Some("C") {
                Self::Baten
            } else {
                Self::Lasten
            }
        } else if rgs_code.starts_with("BEiv") {
            Self::EigenVermogen
        } else if rubriek_debit_credit == Some("D") {
            Self::Bezitting
        } else {
            Self::Schuld
        }
    }

    /// Tells whether a debit saldo is on the kind's own side: a bezitting or lasten.
    pub fn debit_side(self) -> bool {
        matches!(self, Self::Bezitting | Self::Lasten)
    }
}

/// An account as the booking forms and the chart of accounts offer it.
#[derive(Debug)]
pub struct Bookable {
    pub id: AccountId,
    pub enabled: bool,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub rgs_code: String,
    pub rgs_description: String,
    pub kind: AccountKind,
    /// A kas or bank account, which Geld in and Geld uit book against.
    pub money: bool,
    pub kostenplaats_id: Option<KostenplaatsId>,
    /// Its omzet is exempt from btw (Wet OB 1968 art. 11), for the pro rata.
    pub vrijgesteld: bool,
}

#[derive(db::FromRow)]
struct BookableRow {
    id: AccountId,
    enabled: bool,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    kostenplaats_id: Option<KostenplaatsId>,
    rgs_code: String,
    rgs_description: String,
    debit_credit: Option<String>,
    rubriek_debit_credit: Option<String>,
    money: bool,
    vrijgesteld: bool,
}

/// A grootboekrekening: the number the penningmeester types, and the RGS code the reports use.
#[model]
pub struct Account {
    pub id: AccountId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Digits only, as long as the vereniging's account number length.
    pub number: String,
    /// Encrypted under the vereniging's key, as record `accounts/<id>/name`; see [`Self::names`].
    pub name: Vec<u8>,
    /// Encrypted under the vereniging's key, as record `accounts/<id>/name_en`.
    pub name_en: Vec<u8>,
    #[default]
    pub rgs_version: String,
    pub rgs_code: String,
    pub show_when: ShowWhen,
    pub enabled: bool,
    /// The kostenplaats whose own kas or bank account this is.
    pub kostenplaats_id: Option<KostenplaatsId>,
    /// Its omzet is exempt from btw (Wet OB 1968 art. 11), which the pro rata counts.
    #[default]
    pub vrijgesteld: bool,
}

/// An account the penningmeester adds under an RGS code.
#[derive(Fill)]
#[fills(Account)]
pub struct NewAccount {
    pub number: String,
    #[fill(skip)]
    pub name: String,
    #[fill(skip)]
    pub name_en: String,
    pub rgs_code: String,
    pub kostenplaats_id: Option<KostenplaatsId>,
}

/// What the penningmeester changes on an account; a missing field stays as it is.
#[derive(Default, Fill)]
#[fills(Account)]
pub struct AccountChange {
    pub number: Sometimes<String>,
    #[fill(skip)]
    pub name: Sometimes<String>,
    #[fill(skip)]
    pub name_en: Sometimes<String>,
    pub rgs_code: Sometimes<String>,
    pub enabled: Sometimes<bool>,
    pub kostenplaats_id: Sometimes<Option<KostenplaatsId>>,
    pub vrijgesteld: Sometimes<bool>,
}

/// A row of `docs/research/default-chart-of-accounts.csv`.
#[derive(Deserialize, Fill)]
#[fills(Account)]
struct DefaultAccount {
    #[serde(rename = "Nummer")]
    number: String,
    #[serde(rename = "Naam (NL)")]
    #[fill(skip)]
    name: String,
    #[serde(rename = "Name (EN)")]
    #[fill(skip)]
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
    /// Returns the database's error, the parser's when the default list is malformed, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn create_default(vereniging: VerenigingId) -> laravel::Result<()> {
        let defaults =
            csv::Reader::from_reader(include_str!("../../docs/research/default-chart-of-accounts.csv").as_bytes())
                .into_deserialize::<DefaultAccount>()
                .collect::<Result<Vec<_>, _>>()?;
        let count = i64::try_from(defaults.len())?;
        let ids = db::query!("SELECT nextval('accounts_id_seq') FROM generate_series(1, {count})")
            .select_as::<AccountId>()
            .await?;
        let mut rows = Vec::with_capacity(defaults.len());
        for (id, row) in ids.into_iter().zip(defaults) {
            let enabled = row.on == "ja";
            let name = encrypt_name(vereniging, id, "name", &row.name).await?;
            let name_en = encrypt_name(vereniging, id, "name_en", &row.name_en).await?;
            rows.push(row!(Account {
                id,
                name,
                name_en,
                enabled,
                ..row
            }));
        }

        Account::insert(rows).await.map(drop)
    }

    /// Adds an account, which shows always and starts enabled.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's refusal of a
    /// number or an RGS code an account may not carry.
    pub async fn add(actor: &User, account: NewAccount) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        Self::insert_new(actor.vereniging_id, actor.id, account, None).await
    }

    /// Adds an account to `vereniging` on behalf of `actor`, from `source` when no request made it;
    /// it shows always and starts enabled.
    ///
    /// # Errors
    ///
    /// Returns the database's refusal of a number or an RGS code an account may not carry, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn insert_new(
        vereniging: VerenigingId,
        actor: UserId,
        account: NewAccount,
        source: Option<&str>,
    ) -> laravel::Result<Self> {
        let id = next_id().await?;
        let name = encrypt_name(vereniging, id, "name", &account.name).await?;
        let name_en = encrypt_name(vereniging, id, "name_en", &account.name_en).await?;

        let account = create!(Account {
            id,
            vereniging_id: vereniging,
            name,
            name_en,
            show_when: ShowWhen::Always,
            enabled: true,
            ..account
        })
        .await?;
        AuditRecord::write(Some(actor), AuditAction::AccountAdded, account.id.into(), source).await?;

        Ok(account)
    }

    /// Returns the next free number after the highest bank account of the ledger (RGS 3.9
    /// `BLimBan`), at the vereniging's number length.
    ///
    /// # Errors
    ///
    /// Returns a `409` when the hundred numbers after it are taken or longer, and the database's
    /// error.
    pub async fn next_bank_number(vereniging: VerenigingId) -> laravel::Result<String> {
        db::query!(
            "WITH bank AS (SELECT max(number::bigint) AS top, max(number_length) AS len FROM accounts
                            WHERE vereniging_id = {vereniging} AND rgs_code LIKE 'BLimBan%')
             SELECT n::text FROM bank, generate_series(bank.top + 1, bank.top + 100) n
              WHERE length(n::text) = bank.len
                AND NOT EXISTS (SELECT 1 FROM accounts a WHERE a.vereniging_id = {vereniging} AND a.number = n::text)
              ORDER BY n LIMIT 1"
        )
        .scalar::<String>()
        .await?
        .or_abort(409)
    }

    /// Renames, translates, renumbers, moves to another RGS code, links, enables or disables
    /// an account.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for an account of another
    /// vereniging, a validation error on `enabled` when it would leave a marked Congressus profile
    /// without Debiteuren, and the database's refusal of the change.
    pub async fn change(actor: &User, account: &mut Self, change: AccountChange) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        laravel::abort_unless(account.vereniging_id == actor.vereniging_id, 404)?;
        let (vereniging, id) = (account.vereniging_id, account.id);
        if let Sometimes::Present(name) = &change.name {
            let name = encrypt_name(vereniging, id, "name", name).await?;
            update!(account { name }).await?;
        }
        if let Sometimes::Present(name_en) = &change.name_en {
            let name_en = encrypt_name(vereniging, id, "name_en", name_en).await?;
            update!(account { name_en }).await?;
        }
        update!(account { ..change }).await?;
        // NOTE: owner decision of 2026-12-20 on #1171: a payment through the marked Congressus
        // profile books on Debiteuren and nowhere else, so Debiteuren stays on while it is marked.
        let stranded = db::query!(
            "SELECT EXISTS (SELECT 1 FROM mollie_connections
                             WHERE vereniging_id = {vereniging} AND congressus_profile IS NOT NULL)
                AND NOT EXISTS (SELECT 1 FROM accounts
                                 WHERE vereniging_id = {vereniging} AND enabled AND rgs_code = 'BVorDebHad')"
        )
        .scalar::<bool>()
        .await?;
        if stranded == Some(true) {
            invalid!(enabled => "accountCongressusDebiteuren");
        }

        AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account.id.into(), None).await
    }

    /// Lists the enabled accounts of `vereniging` that its status shows on `on` or that hold a
    /// balance in an open boekjaar, by number, with their kind ([`AccountKind::of`]).
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`KeyError`](encryption::KeyError) when a name does not decrypt.
    pub async fn bookable(vereniging: VerenigingId, on: Date) -> laravel::Result<Vec<Bookable>> {
        listed(vereniging, on, false).await
    }

    /// Lists the accounts of `vereniging` the chart of accounts shows on `on`: those of
    /// [`Self::bookable`] and the disabled ones the penningmeester can enable.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a [`KeyError`](encryption::KeyError) when a name does not decrypt.
    pub async fn chart(vereniging: VerenigingId, on: Date) -> laravel::Result<Vec<Bookable>> {
        listed(vereniging, on, true).await
    }

    /// Lists the bookable codes of the RGS release a new account of the current vereniging takes,
    /// under their parent; a level 4 parent is headed with its own parent too, because the short
    /// descriptions of level 5 repeat under each (Investeringen).
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn rgs_codes() -> laravel::Result<Vec<RgsGroup>> {
        db::query!(
            "SELECT p.code, CASE p.level WHEN 3 THEN p.description ELSE g.description || ' · ' || p.description END AS description,
                    jsonb_agg(jsonb_build_object('code', c.code, 'description', c.description) ORDER BY c.code) AS codes
               FROM rgs_codes c
               JOIN rgs_codes p ON p.version = c.version AND p.code = c.parent
               JOIN rgs_codes g ON g.version = p.version AND g.code = p.parent
              WHERE c.version = current_rgs_version() AND c.bookable
              GROUP BY p.code, p.level, p.description, g.description
              ORDER BY p.code"
        )
        .select_as::<RgsGroup>()
        .await
    }

    /// Describes `codes` of RGS release `version`, by code.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn rgs_described(version: &str, codes: &[String]) -> laravel::Result<Vec<RgsCode>> {
        let codes = codes.join(",");
        db::query!(
            "SELECT code, description FROM rgs_codes
              WHERE version = {version} AND code = ANY(string_to_array({codes}, ',')) ORDER BY code"
        )
        .select_as::<RgsCode>()
        .await
    }

    /// Decrypts the Dutch and the English name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when a name does not decrypt.
    pub async fn names(&self) -> laravel::Result<(String, String)> {
        decrypt_names(self.vereniging_id, self.id, &self.name, &self.name_en).await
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

    /// Tells whether the first digit of `number` puts an account on the side of `rgs_code`: 0 to 3
    /// on the balans, 4 to 9 in the staat van baten en lasten.
    pub fn fits_side(number: &str, rgs_code: &str) -> bool {
        rgs_code.starts_with('B') == number.starts_with(['0', '1', '2', '3'])
    }
}

/// An RGS code with its Omschrijving (verkort) from the RGS workbook, in Dutch, the only language it has.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, db::FromRow)]
pub struct RgsCode {
    pub code: String,
    pub description: String,
}

/// A heading of an RGS release, such as WBedHui Huisvestingskosten, with the bookable codes under it.
#[derive(Debug, Serialize, db::FromRow)]
pub struct RgsGroup {
    pub code: String,
    pub description: String,
    #[db(json)]
    pub codes: Vec<RgsCode>,
}

/// An account on its way to a later RGS release: the bookable codes the mapping gives it, and the
/// code the penningmeester chose.
#[derive(Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct RgsChoice {
    pub id: AccountId,
    pub number: String,
    pub rgs_code: String,
    /// None, one, or more than one when the release split the code.
    #[db(json)]
    pub targets: Vec<String>,
    pub chosen: Option<String>,
}

impl RgsChoice {
    /// Tells whether the penningmeester has to choose: the mapping gives no single bookable code.
    pub fn needs_choice(&self) -> bool {
        self.targets.len() != 1
    }

    fn target(&self) -> Option<&String> {
        self.chosen
            .as_ref()
            .or_else(|| self.targets.first().filter(|_| !self.needs_choice()))
    }
}

/// The move of a vereniging's accounts to a later RGS release, as the Rekeningschema shows it.
#[derive(Debug)]
pub struct RgsMove {
    pub version: String,
    /// Confirmed with a code for every account, so it applies when the next boekjaar opens.
    pub confirmed: bool,
    /// The accounts that need a choice, chosen or not.
    pub choices: Vec<RgsChoice>,
}

/// The confirmed move went through a dry run, which rolls back.
#[derive(Debug, thiserror::Error)]
#[error("the RGS move was only tried")]
struct Tried;

impl Account {
    /// Returns the move to a later RGS release that waits for the vereniging: the confirmed one,
    /// or else the release a loaded mapping leads to from the vereniging's own.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn rgs_move(vereniging: VerenigingId) -> laravel::Result<Option<RgsMove>> {
        let confirmed = db::query!("SELECT to_version FROM rgs_moves WHERE vereniging_id = {vereniging} LIMIT 1")
            .scalar::<String>()
            .await?;
        let version = match &confirmed {
            Some(version) => Some(version.clone()),
            None => {
                db::query!(
                    "SELECT m.to_version FROM rgs_mappings m JOIN accounts a ON a.rgs_version = m.from_version
                      WHERE a.vereniging_id = {vereniging} ORDER BY m.to_version LIMIT 1"
                )
                .scalar::<String>()
                .await?
            }
        };
        let Some(version) = version else {
            return Ok(None);
        };
        let choices: Vec<_> = choices(vereniging, &version)
            .await?
            .into_iter()
            .filter(RgsChoice::needs_choice)
            .collect();

        Ok(Some(RgsMove {
            confirmed: confirmed.is_some() && choices.iter().all(|choice| choice.chosen.is_some()),
            version,
            choices,
        }))
    }

    /// Lists the bookable codes of RGS release `version` in the rubriek (level 2) of `rgs_code`:
    /// what the penningmeester chooses from when the mapping gives an account no code.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn rubriek_codes(version: &str, rgs_code: &str) -> laravel::Result<Vec<RgsCode>> {
        db::query!(
            "SELECT code, description FROM rgs_codes
              WHERE version = {version} AND bookable AND left(code, 4) = left({rgs_code}, 4) ORDER BY code"
        )
        .select_as::<RgsCode>()
        .await
    }

    /// Confirms the move of every account of the actor's vereniging to RGS release `version`,
    /// through the mapping of the release, from the next boekjaar on. `chosen` holds the
    /// penningmeester's code per account, which the mapping yields to. Returns the accounts the
    /// mapping moves to no single bookable code and `chosen` leaves open, and then confirms
    /// nothing.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when no mapping leads from
    /// the vereniging's release to `version`, a `422` for a chosen code the release cannot book on
    /// that account's side of the balans, and the database's refusal of the move, tried in full
    /// and rolled back.
    // NOTE: RGS 3.9 workbook, sheet RGS3.9def-versus-RGS3.8: a release maps each earlier code to
    // what it became, and a split code to several; a code is never guessed among them.
    pub async fn confirm_rgs_move(
        actor: &User,
        version: &str,
        chosen: &HashMap<AccountId, String>,
    ) -> laravel::Result<Vec<RgsChoice>> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let mapped = db::query!(
            "SELECT EXISTS (SELECT FROM rgs_mappings m JOIN accounts a ON a.rgs_version = m.from_version
                             WHERE a.vereniging_id = {vereniging} AND m.to_version = {version})"
        )
        .scalar::<bool>()
        .await?;
        laravel::abort_unless(mapped == Some(true), 404)?;
        let mut choices = choices(vereniging, version).await?;
        for choice in &mut choices {
            let Some(code) = chosen.get(&choice.id) else {
                continue;
            };
            let (id, current) = (choice.id, &choice.rgs_code);
            let bookable = db::query!(
                "SELECT EXISTS (SELECT FROM rgs_codes WHERE version = {version} AND code = {code} AND bookable
                                   AND left(code, 1) = left({current}, 1))"
            )
            .scalar::<bool>()
            .await?;
            if bookable != Some(true) {
                invalid!(format!("codes.{id}") => "rgsCode");
            }
            choice.chosen = Some(code.clone());
        }
        if choices.iter().any(|choice| choice.target().is_none()) {
            return Ok(choices.into_iter().filter(|choice| choice.target().is_none()).collect());
        }

        db::query!("DELETE FROM rgs_moves WHERE vereniging_id = {vereniging}")
            .delete()
            .await?;
        plan(vereniging, version, &choices).await?;
        let tried = db::transaction(async |_| {
            move_accounts(actor, vereniging).await?;
            Err::<(), laravel::Error>(Tried.into())
        })
        .await;
        if let Err(error) = tried
            && !error.is::<Tried>()
        {
            return Err(error);
        }

        AuditRecord::write(Some(actor.id), AuditAction::RgsMoveConfirmed, vereniging.into(), None).await?;

        Ok(Vec::new())
    }

    /// Moves the actor's vereniging to the RGS release the penningmeester confirmed, as its next
    /// boekjaar opens; each boekjaar still open keeps the codes of its own release. An account
    /// added since the confirmation follows the mapping when it gives one bookable code; otherwise
    /// the move waits for the next boekjaar after a new choice. A move the database refuses now is
    /// dropped, so the Rekeningschema asks for it again.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-18 on #515): a new RGS release applies from the
    // next boekjaar, and open boekjaren keep the codes they started with.
    pub(crate) async fn move_to_confirmed_rgs(actor: &User) -> laravel::Result<()> {
        let vereniging = actor.vereniging_id;
        let Some(RgsMove {
            version,
            confirmed: true,
            ..
        }) = Self::rgs_move(vereniging).await?
        else {
            return Ok(());
        };
        let choices = choices(vereniging, &version).await?;
        if choices.iter().any(|choice| choice.target().is_none()) {
            return Ok(());
        }
        plan(vereniging, &version, &choices).await?;
        if db::transaction(async |_| move_accounts(actor, vereniging).await)
            .await
            .is_err()
        {
            // NOTE: no specification governs this: our own design. The boekjaar still opens, on
            // the release it had, and the choice goes back to the penningmeester; the log names
            // the vereniging only, as the error may name an account.
            tracing::warn!(vereniging = %vereniging, "the confirmed RGS move was refused");
            db::query!("DELETE FROM rgs_moves WHERE vereniging_id = {vereniging}")
                .delete()
                .await?;
        }

        Ok(())
    }
}

/// Lists the accounts of `vereniging` that its status shows on `on` or that hold a balance in an
/// open boekjaar, by number, with their kind; the disabled ones only when `disabled` asks for them.
// NOTE: RGS 3.9: BLimKas and BLimBan are the kas and bank accounts.
async fn listed(vereniging: VerenigingId, on: Date, disabled: bool) -> laravel::Result<Vec<Bookable>> {
    let rows = db::query!(
        "SELECT a.id, a.enabled, a.number, a.name, a.name_en, a.kostenplaats_id, a.rgs_code,
                r.description AS rgs_description, r.debit_credit,
                rubriek.debit_credit AS rubriek_debit_credit,
                a.rgs_code LIKE 'BLimKas%' OR a.rgs_code LIKE 'BLimBan%' AS money, a.vrijgesteld
           FROM accounts a
           JOIN rgs_codes r ON r.version = a.rgs_version AND r.code = a.rgs_code
           JOIN rgs_codes rubriek ON rubriek.version = a.rgs_version AND rubriek.code = left(a.rgs_code, 4)
          WHERE a.vereniging_id = {vereniging} AND (a.enabled OR {disabled}) AND account_shown(a, {on})
          ORDER BY a.number"
    )
    .select_as::<BookableRow>()
    .await?;

    let mut listed = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.id, &row.name, &row.name_en).await?;
        listed.push(Bookable {
            kind: AccountKind::of(
                &row.rgs_code,
                row.debit_credit.as_deref(),
                row.rubriek_debit_credit.as_deref(),
            ),
            rgs_code: row.rgs_code,
            rgs_description: row.rgs_description,
            id: row.id,
            enabled: row.enabled,
            number: row.number,
            name,
            name_en,
            money: row.money,
            kostenplaats_id: row.kostenplaats_id,
            vrijgesteld: row.vrijgesteld,
        });
    }

    Ok(listed)
}

/// Lists every account of `vereniging` not on RGS release `version`, by number, with the bookable
/// codes the mapping gives it and the code the penningmeester confirmed.
async fn choices(vereniging: VerenigingId, version: &str) -> laravel::Result<Vec<RgsChoice>> {
    db::query!(
        "SELECT a.id, a.number, a.rgs_code,
                coalesce(jsonb_agg(m.to_code ORDER BY m.to_code) FILTER (WHERE r.bookable), '[]') AS targets,
                c.to_code AS chosen
           FROM accounts a
           LEFT JOIN rgs_mappings m ON m.from_version = a.rgs_version AND m.from_code = a.rgs_code
                                   AND m.to_version = {version}
           LEFT JOIN rgs_codes r ON r.version = m.to_version AND r.code = m.to_code
           LEFT JOIN rgs_moves c ON c.vereniging_id = a.vereniging_id AND c.account_id = a.id
                                AND c.to_version = {version}
          WHERE a.vereniging_id = {vereniging} AND a.rgs_version <> {version}
          GROUP BY a.id, c.to_code
          ORDER BY a.number"
    )
    .select_as::<RgsChoice>()
    .await
}

/// Stores the code each account moves to: the chosen one, or else the single one the mapping gives.
async fn plan(vereniging: VerenigingId, version: &str, choices: &[RgsChoice]) -> laravel::Result<()> {
    for choice in choices {
        let (id, code) = (choice.id, choice.target().or_abort(500)?);
        db::query!(
            "INSERT INTO rgs_moves (vereniging_id, account_id, to_version, to_code)
             VALUES ({vereniging}, {id}, {version}, {code})
             ON CONFLICT (vereniging_id, account_id) DO UPDATE SET to_version = EXCLUDED.to_version, to_code = EXCLUDED.to_code"
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// Moves each account to the code `rgs_moves` holds for it, after each open boekjaar on the
/// account's release took the account's code as its own.
async fn move_accounts(actor: &User, vereniging: VerenigingId) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO boekjaar_accounts (vereniging_id, boekjaar_id, account_id, rgs_version, rgs_code)
         SELECT a.vereniging_id, b.id, a.id, a.rgs_version, a.rgs_code
           FROM accounts a
           JOIN boekjaren b ON b.vereniging_id = a.vereniging_id AND b.state = 'open' AND b.rgs_version = a.rgs_version
          WHERE a.vereniging_id = {vereniging}
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;
    let moved = db::query!(
        "UPDATE accounts a SET rgs_version = m.to_version, rgs_code = m.to_code
           FROM rgs_moves m
          WHERE m.vereniging_id = {vereniging} AND a.vereniging_id = m.vereniging_id AND a.id = m.account_id
         RETURNING a.id"
    )
    .select_as::<AccountId>()
    .await?;
    db::query!("DELETE FROM rgs_moves WHERE vereniging_id = {vereniging}")
        .delete()
        .await?;
    for id in moved {
        AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, id.into(), None).await?;
    }

    Ok(())
}

impl Vereniging {
    /// Lengthens every account number of the actor's vereniging by adding zeros on the right.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on `length`
    /// for a length outside 4 to 6 or shorter than the current one.
    pub async fn lengthen_account_numbers(actor: &User, length: i16) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let id = actor.vereniging_id;
        let changed = db::query!(
            "UPDATE verenigingen SET account_number_length = {length}
             WHERE id = {id} AND account_number_length <= {length} AND {length} BETWEEN 4 AND 6"
        )
        .update()
        .await?;
        if changed != 1 {
            invalid!(length => "accountNumberLength");
        }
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

/// Decrypts the Dutch and the English name of account `id`, as the reports and forms show them.
///
/// # Errors
///
/// Returns a [`KeyError`](encryption::KeyError) when a name does not decrypt.
pub async fn decrypt_names(
    vereniging: VerenigingId,
    id: AccountId,
    name: &[u8],
    name_en: &[u8],
) -> laravel::Result<(String, String)> {
    let open = async |column: &str, ciphertext: &[u8]| -> laravel::Result<String> {
        encryption::decrypt_text(vereniging, &encryption::record("accounts", id, column), ciphertext).await
    };

    Ok((open("name", name).await?, open("name_en", name_en).await?))
}

async fn encrypt_name(vereniging: VerenigingId, id: AccountId, column: &str, name: &str) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(vereniging, &encryption::record("accounts", id, column), name.as_bytes()).await
}

// The id comes first, because it is bound into the ciphertext.
async fn next_id() -> laravel::Result<AccountId> {
    db::query!("SELECT nextval('accounts_id_seq')")
        .scalar::<AccountId>()
        .await?
        .or_abort(500)
}
