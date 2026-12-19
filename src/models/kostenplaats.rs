// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Managing the kostenplaatsen and naming their groups (docs/ARCHITECTURE.md 4.5).

use std::collections::{BTreeMap, HashMap};

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::encryption;
use crate::models::{
    Account, AccountChange, AccountId, AuditAction, AuditRecord, Kostenplaats, KostenplaatsId, LedgerPolicy,
    Subkostenplaats, User, VerenigingId,
};

super::id! {
    /// Identifies a group of kostenplaatsen.
    KostenplaatsgroepId
}

/// The name of one range of a hundred kostenplaats numbers, such as "300 Commissies", which the
/// reports show as a heading.
#[model(table = "kostenplaatsgroepen")]
pub struct Kostenplaatsgroep {
    pub id: KostenplaatsgroepId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The first number of the range: 100, 200 and so on to 900.
    pub start: i16,
    /// Encrypted under the vereniging's key, as record `kostenplaatsgroepen/<id>/name`.
    pub name: Vec<u8>,
}

impl Kostenplaats {
    /// Names every kostenplaats of the vereniging as a line shows it: "210 Borrel".
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when a name does not decrypt, and the database's error.
    pub async fn labels(vereniging: VerenigingId) -> laravel::Result<HashMap<KostenplaatsId, String>> {
        let places = Self::query().filter(Self::vereniging_id.eq(vereniging)).get().await?;
        let mut labels = HashMap::with_capacity(places.len());
        for place in places {
            labels.insert(place.id, format!("{:03} {}", place.number, place.decrypt_name().await?));
        }

        Ok(labels)
    }

    /// Adds a kostenplaats to the actor's vereniging under the number the user chose.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `name` when it
    /// is blank and on `number` outside 100 to 999 or when another kostenplaats has it, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn add(actor: &User, number: i32, name: &str) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let name = name.trim();
        if name.is_empty() {
            invalid!(name => "required");
        }
        vereniging.lock().await?;
        ensure_free(vereniging, None, number).await?;
        let added = Self::seed(vereniging, number, name).await?;
        AuditRecord::write(Some(actor.id), AuditAction::KostenplaatsAdded, added.id.into(), None).await?;

        Ok(added)
    }

    /// Finds a kostenplaats of the actor's vereniging and locks it for the change.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the vereniging has none with the id.
    pub async fn of(actor: &User, id: KostenplaatsId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Renames the kostenplaats; its history stays under it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on a blank
    /// `name`, and a [`KeyError`](encryption::KeyError).
    pub async fn rename(&mut self, actor: &User, name: &str) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let name = name.trim();
        if name.is_empty() {
            invalid!(name => "required");
        }
        let name = encryption::encrypt(
            self.vereniging_id,
            &encryption::record("kostenplaatsen", self.id, "name"),
            name.as_bytes(),
        )
        .await?;
        update!(self { name }).await?;

        self.audit(actor).await
    }

    /// Gives the kostenplaats another number; history follows the id.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on `number`
    /// outside 100 to 999 or when another kostenplaats has it.
    pub async fn renumber(&mut self, actor: &User, number: i32) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        self.vereniging_id.lock().await?;
        ensure_free(self.vereniging_id, Some(self.id), number).await?;
        update!(self { number }).await?;

        self.audit(actor).await
    }

    /// Switches the kostenplaats on or off for the booking selects; reports keep it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on `active`
    /// when this is Algemeen, which the database refuses as well.
    pub async fn set_active(&mut self, actor: &User, active: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if self.standard && !active {
            invalid!(active => "standardKostenplaats");
        }
        update!(self { active }).await?;

        self.audit(actor).await
    }

    /// Marks the kostenplaats as a commissie or not. The flag only groups the display: no policy,
    /// filter or role reads it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester.
    pub async fn set_commissie(&mut self, actor: &User, is_commissie: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        update!(self { is_commissie }).await?;

        self.audit(actor).await
    }

    /// Makes `accounts` the kostenplaats's own kas and bank accounts: it links each of them and
    /// unlinks every other account linked to it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on
    /// `accounts` for an account that is no kas or bank account of the vereniging, or that is
    /// another kostenplaats's own.
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): a kostenplaats's own kas or bank account
    // stays an account of the vereniging, linked to the kostenplaats; RGS 3.9 BLimKas and BLimBan
    // are the kas and bank accounts, as the accounts_kostenplaats_check of the database requires.
    pub async fn own_accounts(&self, actor: &User, accounts: &[AccountId]) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let id = Some(self.id);
        let touched = Account::query()
            .filter(
                Account::vereniging_id.eq(self.vereniging_id)
                    & (Account::id.is_in(accounts) | Account::kostenplaats_id.eq(id)),
            )
            .lock_for_update()
            .get()
            .await?;
        for wanted in accounts {
            let Some(account) = touched.iter().find(|account| account.id == *wanted) else {
                invalid!(accounts => "ownAccount");
            };
            if !account.rgs_code.starts_with("BLimKas") && !account.rgs_code.starts_with("BLimBan") {
                invalid!(accounts => "ownAccount");
            }
            if account.kostenplaats_id.is_some_and(|linked| linked != self.id) {
                invalid!(accounts => "ownAccountTaken");
            }
        }
        for mut account in touched {
            let linked = accounts.contains(&account.id);
            if (account.kostenplaats_id == id) != linked {
                let change = AccountChange {
                    kostenplaats_id: Sometimes::Present(id.filter(|_| linked)),
                    ..AccountChange::default()
                };
                Account::change(actor, &mut account, change).await?;
            }
        }

        Ok(())
    }

    /// Removes a kostenplaats that nothing refers to.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on
    /// `kostenplaats` for Algemeen, once a booking line uses it, or while a subkostenplaats or an
    /// account belongs to it; the database refuses the first two as well.
    pub async fn remove(self, actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if self.standard {
            invalid!(kostenplaats => "standardKostenplaats");
        }
        if self.used().await? {
            invalid!(kostenplaats => "kostenplaatsInUse");
        }
        let (vereniging, id) = (self.vereniging_id, self.id);
        let linked = Subkostenplaats::query()
            .filter(Subkostenplaats::vereniging_id.eq(vereniging) & Subkostenplaats::kostenplaats_id.eq(id))
            .exists()
            .await?
            || Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::kostenplaats_id.eq(Some(id)))
                .exists()
                .await?;
        if linked {
            invalid!(kostenplaats => "kostenplaatsLinked");
        }
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .delete()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::KostenplaatsRemoved, id.into(), None).await
    }

    /// Tells whether a booking line uses the kostenplaats.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn used(&self) -> laravel::Result<bool> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        db::query!(
            "SELECT EXISTS (SELECT FROM ledger_lines
                 WHERE vereniging_id = {vereniging} AND kostenplaats_id = {id})"
        )
        .scalar::<bool>()
        .await
        .map(|used| used.unwrap_or(false))
    }

    /// Proposes the number of a new kostenplaats among the `taken` ones: in the group that starts
    /// at `group`, the first free ten there, else its first free number; without a group, the
    /// next ten after the highest number, else the first free ten, else the first free number.
    /// `None` when the range is full.
    // NOTE: no specification governs this: our own design (owner, 2026-12-16; docs/ARCHITECTURE.md
    // 4.5), so nobody has to pick a number.
    pub fn next_number(taken: &[i32], group: Option<i16>) -> Option<i32> {
        let free = |number: &i32| !taken.contains(number);
        match group.map(i32::from) {
            Some(start) => (start + 10..start + 100)
                .step_by(10)
                .chain(start + 1..start + 100)
                .find(free),
            None => {
                let after = taken.iter().max().map_or(100, |highest| (highest / 10 + 1) * 10);
                (after..1000)
                    .step_by(10)
                    .chain((100..1000).step_by(10))
                    .chain(100..1000)
                    .find(free)
            }
        }
    }

    async fn audit(&self, actor: &User) -> laravel::Result<()> {
        AuditRecord::write(Some(actor.id), AuditAction::KostenplaatsChanged, self.id.into(), None).await
    }
}

impl Kostenplaatsgroep {
    /// Returns the named groups of the vereniging, keyed by their first number.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when a name does not decrypt, and the database's error.
    pub async fn names(vereniging: VerenigingId) -> laravel::Result<BTreeMap<i16, String>> {
        let groups = Self::query().filter(Self::vereniging_id.eq(vereniging)).get().await?;
        let mut names = BTreeMap::new();
        for group in groups {
            let name = encryption::decrypt_text(
                vereniging,
                &encryption::record("kostenplaatsgroepen", group.id, "name"),
                &group.name,
            )
            .await?;
            names.insert(group.start, name);
        }

        Ok(names)
    }

    /// Names the ranges of a hundred of the actor's vereniging: a blank or missing name takes the
    /// range's name away.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a [`KeyError`](encryption::KeyError).
    pub async fn name_all(actor: &User, names: &BTreeMap<i16, String>) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .get()
            .await?;
        for start in (100..=900).step_by(100) {
            let wanted = names.get(&start).map_or("", |name| name.trim());
            let group = existing.iter().find(|group| group.start == start);
            match (group, wanted.is_empty()) {
                (None, true) => {}
                (Some(group), true) => {
                    Self::query()
                        .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(group.id))
                        .delete()
                        .await?;
                }
                (Some(group), false) => {
                    let name = encryption::encrypt(
                        vereniging,
                        &encryption::record("kostenplaatsgroepen", group.id, "name"),
                        wanted.as_bytes(),
                    )
                    .await?;
                    let row = Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(group.id));
                    update!(row { name }).await?;
                }
                (None, false) => {
                    // The id comes first, because it is bound into the ciphertext.
                    let id = db::query!("SELECT nextval('kostenplaatsgroepen_id_seq')")
                        .scalar::<KostenplaatsgroepId>()
                        .await?
                        .or_abort(500)?;
                    let name = encryption::encrypt(
                        vereniging,
                        &encryption::record("kostenplaatsgroepen", id, "name"),
                        wanted.as_bytes(),
                    )
                    .await?;
                    create!(Self {
                        id,
                        vereniging_id: vereniging,
                        start,
                        name,
                    })
                    .await?;
                }
            }
        }

        AuditRecord::write(
            Some(actor.id),
            AuditAction::KostenplaatsgroepenNamed,
            vereniging.into(),
            None,
        )
        .await
    }
}

/// Refuses a number outside 100 to 999, or one that another kostenplaats of the vereniging has.
async fn ensure_free(vereniging: VerenigingId, except: Option<KostenplaatsId>, number: i32) -> laravel::Result<()> {
    if !(100..=999).contains(&number) {
        invalid!(number => "kostenplaatsNumber");
    }
    let mut taken =
        Kostenplaats::query().filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::number.eq(number));
    if let Some(id) = except {
        taken = taken.filter(Kostenplaats::id.ne(id));
    }
    if taken.exists().await? {
        invalid!(number => "numberTaken");
    }

    Ok(())
}
