// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The begroting of a boekjaar: begrote baten and lasten per kostenplaats, plus Onvoorzien, in
//! versions dated by the ALV (docs/ARCHITECTURE.md 4.5).

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::Amount;

use crate::encryption::{self, KeyError};
use crate::models::{
    AuditAction, AuditRecord, Boekjaar, BoekjaarId, Kostenplaats, KostenplaatsId, LedgerPolicy, User, VerenigingId,
};

super::id! {
    /// Identifies a version of a begroting.
    BegrotingId
}

/// One version of the begroting of a boekjaar. The first is the begroting, every later one a
/// herbegroting; a version is voorlopig until the ALV adopts it, and never changes after.
#[model(table = "begrotingen")]
pub struct Begroting {
    pub id: BegrotingId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    /// 1 for the begroting, counting up for each herbegroting.
    pub version: i16,
    /// Encrypted under the vereniging's key, as record `begrotingen/<id>/name`.
    pub name: Vec<u8>,
    /// The day the ALV adopted this version; `None` while it is voorlopig.
    pub adopted_on: Option<Date>,
    /// The begrote lasten that belong to no kostenplaats, in cents.
    #[default]
    pub onvoorzien: i64,
}

/// The begrote baten and lasten of one kostenplaats in a version, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, db::FromRow)]
pub struct BudgetLine {
    pub kostenplaats_id: KostenplaatsId,
    pub baten: i64,
    pub lasten: i64,
}

impl Begroting {
    /// Lists the versions of the begroting of `boekjaar`, the begroting first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn versions(boekjaar: &Boekjaar) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(boekjaar.vereniging_id) & Self::boekjaar_id.eq(boekjaar.id))
            .order_by(Self::version)
            .get()
            .await
    }

    /// Starts a new version of the begroting of a boekjaar of the actor's vereniging, as a copy of
    /// the version before it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a boekjaar of another
    /// vereniging, a validation error on `name` when it is blank or the version before is still
    /// voorlopig, and a [`KeyError`].
    // NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): voorlopig until the ALV adopts it, and
    // only after that can a herbegroting follow.
    pub async fn add(
        actor: &User,
        boekjaar: BoekjaarId,
        name: &str,
        adopted_on: Option<Date>,
    ) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let name = name.trim();
        if name.is_empty() {
            invalid!(name => "required");
        }
        let boekjaar = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let before = Self::versions(&boekjaar).await?.pop();
        if before.as_ref().is_some_and(|before| before.adopted_on.is_none()) {
            invalid!(name => "begrotingVoorlopig");
        }
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('begrotingen_id_seq')")
            .scalar::<BegrotingId>()
            .await?
            .or_abort(500)?;
        let mut added = create!(Self {
            id,
            vereniging_id: vereniging,
            boekjaar_id: boekjaar.id,
            version: before
                .as_ref()
                .map_or(Some(1), |before| before.version.checked_add(1))
                .or_abort(500)?,
            name: encryption::encrypt(vereniging, &name_record(id), name.as_bytes()).await?,
            adopted_on: None,
            onvoorzien: before.as_ref().map_or(0, |before| before.onvoorzien),
        })
        .await?;
        if let Some(before) = before.map(|before| before.id) {
            db::query!(
                "INSERT INTO begroting_regels (vereniging_id, begroting_id, kostenplaats_id, baten, lasten)
                 SELECT vereniging_id, {id}, kostenplaats_id, baten, lasten FROM begroting_regels
                  WHERE vereniging_id = {vereniging} AND begroting_id = {before}"
            )
            .statement()
            .await?;
        }
        AuditRecord::write(Some(actor.id), AuditAction::BegrotingAdded, id.into(), None).await?;
        if let Some(on) = adopted_on {
            added.adopt(actor, on).await?;
        }

        Ok(added)
    }

    /// Finds a version of the actor's vereniging and locks it for the change.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the vereniging has none with the id.
    pub async fn of(actor: &User, id: BegrotingId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Sets the begrote baten and lasten of the kostenplaatsen given, and Onvoorzien; the others
    /// keep theirs.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `begroting`
    /// once the ALV adopted this version, which the database refuses as well, and on
    /// `kostenplaatsen` for a kostenplaats of another vereniging.
    pub async fn set(
        &mut self,
        actor: &User,
        lines: &HashMap<KostenplaatsId, (Amount, Amount)>,
        onvoorzien: Amount,
    ) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        self.ensure_voorlopig()?;
        let (vereniging, id) = (self.vereniging_id, self.id);
        let ids: Vec<KostenplaatsId> = lines.keys().copied().collect();
        let known = Kostenplaats::query()
            .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::id.is_in(&ids))
            .count()
            .await?;
        if usize::try_from(known).ok() != Some(ids.len()) {
            invalid!(kostenplaatsen => "kostenplaatsUnknown");
        }
        for (&kostenplaats, &(baten, lasten)) in lines {
            let (baten, lasten) = (baten.get(), lasten.get());
            db::query!(
                "INSERT INTO begroting_regels (vereniging_id, begroting_id, kostenplaats_id, baten, lasten)
                 VALUES ({vereniging}, {id}, {kostenplaats}, {baten}, {lasten})
                 ON CONFLICT (begroting_id, kostenplaats_id)
                 DO UPDATE SET baten = excluded.baten, lasten = excluded.lasten"
            )
            .statement()
            .await?;
        }
        let onvoorzien = onvoorzien.get();
        update!(self { onvoorzien }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::BegrotingChanged, id.into(), None).await
    }

    /// Records the day the ALV adopted this version, after which it never changes.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on
    /// `begroting` when the ALV adopted it already.
    pub async fn adopt(&mut self, actor: &User, on: Date) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        self.ensure_voorlopig()?;
        update!(self { adopted_on: Some(on) }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::BegrotingAdopted, self.id.into(), None).await
    }

    /// Returns the begrote baten and lasten per kostenplaats of this version.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn lines(&self) -> laravel::Result<HashMap<KostenplaatsId, BudgetLine>> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        Ok(db::query!(
            "SELECT kostenplaats_id, baten, lasten FROM begroting_regels
              WHERE vereniging_id = {vereniging} AND begroting_id = {id}"
        )
        .select_as::<BudgetLine>()
        .await?
        .into_iter()
        .map(|line| (line.kostenplaats_id, line))
        .collect())
    }

    /// Decrypts the name of the version, such as "Herbegroting H-ALV".
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the name does not decrypt.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        let plaintext = encryption::decrypt(self.vereniging_id, &name_record(self.id), &self.name).await?;

        String::from_utf8(plaintext).map_err(|_| KeyError::Undecryptable.into())
    }

    fn ensure_voorlopig(&self) -> laravel::Result<()> {
        if self.adopted_on.is_some() {
            invalid!(begroting => "begrotingAdopted");
        }

        Ok(())
    }
}

fn name_record(id: BegrotingId) -> String {
    format!("begrotingen/{id}/name")
}
