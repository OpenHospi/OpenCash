// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, BoekjaarId, Kostenplaats, KostenplaatsId, LedgerPolicy, User, Vereniging, VerenigingId,
};
use opencash_money::Cents;

super::id! {
    /// Identifies a subkostenplaats.
    SubkostenplaatsId
}

/// A subkostenplaats (sub cost centre): a name with two digits under one kostenplaats, such as
/// "210.01 Borrel november", that a booking line may carry (docs/ARCHITECTURE.md 4.5).
#[model(table = "subkostenplaatsen")]
pub struct Subkostenplaats {
    pub id: SubkostenplaatsId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub kostenplaats_id: KostenplaatsId,
    /// 1 to 99, unique under the kostenplaats; shown with two digits.
    pub number: i16,
    /// Encrypted under the vereniging's key, as record `subkostenplaatsen/<id>/name`.
    pub name: Vec<u8>,
    /// Whether the booking selects offer it; reports show it either way.
    #[default]
    pub active: bool,
}

/// Baten, lasten and saldo of a kostenplaats's lines in one subkostenplaats, or in none, in cents.
#[derive(Debug, PartialEq, Eq, db::FromRow)]
pub struct Figures {
    /// `None` for the lines without a subkostenplaats.
    pub subkostenplaats_id: Option<SubkostenplaatsId>,
    pub baten: Cents,
    pub lasten: Cents,
    pub saldo: Cents,
}

impl Subkostenplaats {
    /// Adds a subkostenplaats under a kostenplaats of the actor's vereniging, with the first free
    /// number there.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for a kostenplaats of another vereniging,
    /// a validation error on `name` when the kostenplaats holds the name or all 99 numbers, and a
    /// [`KeyError`](encryption::KeyError).
    pub async fn add(actor: &User, kostenplaats: KostenplaatsId, name: &str) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        lock(vereniging, kostenplaats).await?;
        ensure_unique(vereniging, kostenplaats, None, name).await?;
        // NOTE: no specification governs this: our own design (owner, 2026-12-16), so nobody
        // has to pick a number.
        let Some(number) = db::query!(
            "SELECT min(n)::smallint FROM generate_series(1, 99) AS n
             WHERE NOT EXISTS (SELECT FROM subkostenplaatsen
                 WHERE vereniging_id = {vereniging} AND kostenplaats_id = {kostenplaats} AND number = n)"
        )
        .scalar::<Option<i16>>()
        .await?
        .flatten() else {
            invalid!(name => "subkostenplaatsenFull");
        };
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('subkostenplaatsen_id_seq')")
            .scalar::<SubkostenplaatsId>()
            .await?
            .or_abort(500)?;
        let added = create!(Self {
            id,
            vereniging_id: vereniging,
            kostenplaats_id: kostenplaats,
            number,
            name: encryption::encrypt(
                vereniging,
                &encryption::record("subkostenplaatsen", id, "name"),
                name.trim().as_bytes()
            )
            .await?,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::SubkostenplaatsAdded, id.into(), None).await?;

        Ok(added)
    }

    /// Finds a subkostenplaats of the actor's vereniging.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the vereniging has none with the id.
    pub async fn of(actor: &User, id: SubkostenplaatsId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Renames the subkostenplaats; its lines keep it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a validation error on `name` when another
    /// subkostenplaats of the kostenplaats has the name, and a [`KeyError`](encryption::KeyError).
    pub async fn rename(&mut self, actor: &User, name: &str) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        lock(self.vereniging_id, self.kostenplaats_id).await?;
        ensure_unique(self.vereniging_id, self.kostenplaats_id, Some(self.id), name).await?;
        let name = encryption::encrypt(
            self.vereniging_id,
            &encryption::record("subkostenplaatsen", self.id, "name"),
            name.trim().as_bytes(),
        )
        .await?;
        update!(self { name }).await?;

        self.audit(actor).await
    }

    /// Gives the subkostenplaats another number under its kostenplaats; history follows the id.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a validation error on `number` for a number
    /// outside 1 to 99 or one that another subkostenplaats of the kostenplaats has.
    pub async fn renumber(&mut self, actor: &User, number: i16) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        if !(1..=99).contains(&number) {
            invalid!(number => "subkostenplaatsNumber");
        }
        lock(self.vereniging_id, self.kostenplaats_id).await?;
        let taken = Self::query()
            .filter(
                Self::vereniging_id.eq(self.vereniging_id)
                    & Self::kostenplaats_id.eq(self.kostenplaats_id)
                    & Self::number.eq(number)
                    & Self::id.ne(self.id),
            )
            .exists()
            .await?;
        if taken {
            invalid!(number => "numberTaken");
        }
        update!(self { number }).await?;

        self.audit(actor).await
    }

    /// Switches the subkostenplaats on or off for the booking selects; reports keep it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book.
    pub async fn set_active(&mut self, actor: &User, active: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        update!(self { active }).await?;

        self.audit(actor).await
    }

    /// Removes a subkostenplaats that no line carries.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, and a validation error on `subkostenplaats` once
    /// a line carries it, which the database refuses as well.
    pub async fn remove(self, actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        if self.used().await? {
            invalid!(subkostenplaats => "subkostenplaatsInUse");
        }
        Self::query()
            .filter(Self::vereniging_id.eq(self.vereniging_id) & Self::id.eq(self.id))
            .delete()
            .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::SubkostenplaatsRemoved,
            self.id.into(),
            None,
        )
        .await
    }

    /// Tells whether a booking line carries the subkostenplaats.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn used(&self) -> laravel::Result<bool> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        db::query!(
            "SELECT EXISTS (SELECT FROM ledger_lines
                 WHERE vereniging_id = {vereniging} AND subkostenplaats_id = {id})"
        )
        .scalar::<bool>()
        .await
        .map(|used| used.unwrap_or(false))
    }

    /// Decrypts the name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt for this subkostenplaats.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("subkostenplaatsen", self.id, "name"),
            &self.name,
        )
        .await
    }

    /// Returns the number as a line shows it under its kostenplaats: "210.01".
    pub fn code(&self, kostenplaats: &Kostenplaats) -> String {
        format!("{:03}.{:02}", kostenplaats.number, self.number)
    }

    /// Sums the lines of a kostenplaats in a boekjaar per subkostenplaats, inactive ones included,
    /// and the lines without one, so the rows add up to the kostenplaats.
    ///
    /// Baten are the credit balance on result accounts whose RGS code is credit by nature, lasten
    /// the debit balance on the other result accounts.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
    pub async fn figures(
        vereniging: VerenigingId,
        kostenplaats: KostenplaatsId,
        boekjaar: BoekjaarId,
    ) -> laravel::Result<Vec<Figures>> {
        db::query!(
            "SELECT l.subkostenplaats_id,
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
              WHERE l.vereniging_id = {vereniging} AND l.kostenplaats_id = {kostenplaats}
                AND l.boekjaar_id = {boekjaar} AND k.rgs_code LIKE 'W%'
              GROUP BY l.subkostenplaats_id"
        )
        .select_as::<Figures>()
        .await
    }

    async fn audit(&self, actor: &User) -> laravel::Result<()> {
        AuditRecord::write(
            Some(actor.id),
            AuditAction::SubkostenplaatsChanged,
            self.id.into(),
            None,
        )
        .await
    }
}

impl Vereniging {
    /// Turns the layer of subkostenplaatsen on or off for the actor's vereniging. Off hides the
    /// selects; posted lines keep their subkostenplaats.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester.
    pub async fn set_subkostenplaatsen(actor: &User, on: bool) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET subkostenplaatsen = {on} WHERE id = {id}")
            .update()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::SubkostenplaatsenSwitched, id.into(), None).await
    }

    /// Tells whether the vereniging has the layer of subkostenplaatsen on.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn subkostenplaatsen(id: VerenigingId) -> laravel::Result<bool> {
        db::query!("SELECT subkostenplaatsen FROM verenigingen WHERE id = {id}")
            .scalar::<bool>()
            .await?
            .or_abort(404)
    }
}

/// Locks the kostenplaats, so the subkostenplaatsen under it take their names and numbers one at
/// a time.
async fn lock(vereniging: VerenigingId, kostenplaats: KostenplaatsId) -> laravel::Result<()> {
    Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.eq(kostenplaats))
        .lock_for_update()
        .first_or_fail()
        .await
        .map(drop)
}

/// Refuses a blank name, or one that another subkostenplaats of the kostenplaats has. The names are
/// encrypted, so the database cannot compare them.
async fn ensure_unique(
    vereniging: VerenigingId,
    kostenplaats: KostenplaatsId,
    except: Option<SubkostenplaatsId>,
    name: &str,
) -> laravel::Result<()> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        invalid!(name => "required");
    }
    let siblings = Subkostenplaats::query()
        .filter(Subkostenplaats::vereniging_id.eq(vereniging) & Subkostenplaats::kostenplaats_id.eq(kostenplaats))
        .get()
        .await?;
    for sibling in siblings.iter().filter(|sibling| Some(sibling.id) != except) {
        if sibling.decrypt_name().await?.to_lowercase() == wanted {
            invalid!(name => "nameTaken");
        }
    }

    Ok(())
}
