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
use serde::Serialize;

use crate::encryption;
use crate::models::report;
use crate::models::{
    AuditAction, AuditRecord, Boekjaar, BoekjaarId, Kostenplaats, KostenplaatsId, LedgerPolicy, User, Vereniging,
    VerenigingId,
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

/// How far a kostenplaats has booked its begrote lasten: past the vereniging's threshold, or over
/// budget above 100%.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetWarning {
    Near,
    Over,
}

impl BudgetWarning {
    /// Judges `booked` lasten against `begroot` lasten at the threshold `percent`; a kostenplaats
    /// without begrote lasten gets no warning.
    // NOTE: docs/ARCHITECTURE.md 4.5 and the owner's answer on #391: at the threshold it is near,
    // above 100% over budget; the products are exact in i128, so no rounding enters.
    pub fn of(begroot: i64, booked: i64, percent: i16) -> Option<Self> {
        if begroot <= 0 {
            None
        } else if booked > begroot {
            Some(Self::Over)
        } else if i128::from(booked) * 100 >= i128::from(begroot) * i128::from(percent) {
            Some(Self::Near)
        } else {
            None
        }
    }

    /// The lasten a booking may still add before it reaches the threshold and before it goes over
    /// budget, as `(near, over)`: the threshold is reached at `near` cents or more, and the
    /// budget is passed above `over`. `None` once the kostenplaats is over budget or has no begrote
    /// lasten; `near` is `None` once it is past the threshold.
    pub fn room(begroot: i64, booked: i64, percent: i16) -> Option<(Option<i64>, i64)> {
        if begroot <= 0 || booked > begroot {
            return None;
        }
        // The least whole cents at or above begroot * percent / 100, rounded up.
        let mark = (i128::from(begroot) * i128::from(percent) + 99) / 100;
        let near = i64::try_from(mark)
            .ok()
            .map(|mark| mark - booked)
            .filter(|near| *near > 0);
        Some((near, begroot - booked))
    }
}

/// The warnings of the kostenplaatsen of a boekjaar, and what a booking may still add to each.
#[derive(Debug)]
pub struct BudgetWarnings {
    pub percent: i16,
    /// Per kostenplaats with begrote lasten: its begrote and its booked lasten, in cents.
    pub lasten: HashMap<KostenplaatsId, (i64, i64)>,
}

impl BudgetWarnings {
    /// Reads the lasten of every kostenplaats against the [`Begroting::current`] version.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(boekjaar: &Boekjaar) -> laravel::Result<Self> {
        let percent = Vereniging::budget_warning_percent(boekjaar.vereniging_id).await?;
        let Some(version) = Begroting::current(boekjaar).await? else {
            return Ok(Self {
                percent,
                lasten: HashMap::new(),
            });
        };
        let booked: HashMap<KostenplaatsId, i64> = report::kostenplaats_saldi(boekjaar)
            .await?
            .into_iter()
            .map(|saldo| (saldo.kostenplaats_id, saldo.lasten))
            .collect();
        let lasten = version
            .lines()
            .await?
            .into_values()
            .filter(|line| line.lasten > 0)
            .map(|line| {
                let booked = booked.get(&line.kostenplaats_id).copied().unwrap_or(0);
                (line.kostenplaats_id, (line.lasten, booked))
            })
            .collect();

        Ok(Self { percent, lasten })
    }

    /// Returns the warning of one kostenplaats.
    pub fn of_kostenplaats(&self, id: KostenplaatsId) -> Option<BudgetWarning> {
        let &(begroot, booked) = self.lasten.get(&id)?;
        BudgetWarning::of(begroot, booked, self.percent)
    }
}

impl Vereniging {
    /// Returns the share of its begrote lasten at which OpenCash warns about a kostenplaats.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn budget_warning_percent(id: VerenigingId) -> laravel::Result<i16> {
        db::query!("SELECT budget_warning_percent FROM verenigingen WHERE id = {id}")
            .scalar::<i16>()
            .await?
            .or_abort(404)
    }

    /// Sets the share of its begrote lasten at which OpenCash warns about a kostenplaats.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on `percent`
    /// outside 1 to 100, which the database refuses as well.
    pub async fn set_budget_warning_percent(actor: &User, percent: i16) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if !(1..=100).contains(&percent) {
            invalid!(percent => "budgetWarningPercent");
        }
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET budget_warning_percent = {percent} WHERE id = {id}")
            .update()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::BudgetWarningSet, id.into(), None).await
    }

    /// Returns the floor of the algemene reserve in cents, below which the balans warns.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn buffer_floor(id: VerenigingId) -> laravel::Result<Option<i64>> {
        db::query!("SELECT buffer_floor FROM verenigingen WHERE id = {id}")
            .scalar::<Option<i64>>()
            .await
            .map(Option::flatten)
    }

    /// Sets the floor of the algemene reserve, or clears it with `None`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a validation error on a negative
    /// floor, which the database refuses as well.
    pub async fn set_buffer_floor(actor: &User, cents: Option<i64>) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if cents.is_some_and(|cents| cents < 0) {
            invalid!(cents => "bufferFloor");
        }
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET buffer_floor = {cents} WHERE id = {id}")
            .update()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::BufferFloorSet, id.into(), None).await
    }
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

    /// Returns the version the budget figures follow: the latest the ALV adopted, else the latest
    /// voorlopig one; `None` without a begroting.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: the owner's answer on #391: the warnings follow the adopted version, or the latest.
    pub async fn current(boekjaar: &Boekjaar) -> laravel::Result<Option<Self>> {
        let mut versions = Self::versions(boekjaar).await?;
        let adopted = versions.iter().rposition(|version| version.adopted_on.is_some());

        Ok(match adopted {
            Some(index) => Some(versions.swap_remove(index)),
            None => versions.pop(),
        })
    }

    /// Starts a new version of the begroting of a boekjaar of the actor's vereniging, as a copy of
    /// the version before it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a boekjaar of another
    /// vereniging, a validation error on `name` when it is blank or the version before is still
    /// voorlopig, and a [`KeyError`](encryption::KeyError).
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
            name: encryption::encrypt(
                vereniging,
                &encryption::record("begrotingen", id, "name"),
                name.as_bytes()
            )
            .await?,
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
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("begrotingen", self.id, "name"),
            &self.name,
        )
        .await
    }

    fn ensure_voorlopig(&self) -> laravel::Result<()> {
        if self.adopted_on.is_some() {
            invalid!(begroting => "begrotingAdopted");
        }

        Ok(())
    }
}
