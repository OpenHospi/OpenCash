// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year end of a boekjaar: the checklist people tick, the term of the jaarstukken and the
//! grondslagen of their toelichting.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::{
    AuditAction, AuditRecord, BankLine, Boekjaar, BoekjaarId, BoekjaarPolicy, BoekjaarState, User, UserId, Vereniging,
    VerenigingId,
};
use opencash_money::Cents;

/// A point of the year-end checklist that a person ticks.
// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-15): the checklist only warns; "Te verwerken is
// empty" is not ticked, because Boekjaar::close refuses while a bank line waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CheckItem {
    Kasopname,
    /// Only for a vereniging that keeps stock.
    Voorraadtelling,
    Debiteuren,
    OverlopendePosten,
    Afschrijvingen,
    Resultaatbestemming,
}

impl CheckItem {
    const ALL: [Self; 6] = [
        Self::Kasopname,
        Self::Voorraadtelling,
        Self::Debiteuren,
        Self::OverlopendePosten,
        Self::Afschrijvingen,
        Self::Resultaatbestemming,
    ];
}

/// A ticked point of the checklist of a boekjaar: who ticked it and when.
#[model(table = "year_end_checks")]
pub struct YearEndCheck {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub item: CheckItem,
    pub ticked_by: UserId,
    #[default]
    pub ticked_at: Timestamp,
}

/// One point as the checklist shows it.
#[derive(Debug, Serialize)]
pub struct ChecklistItem {
    pub item: CheckItem,
    pub ticked: bool,
}

/// The checklist of a boekjaar: the points that apply, which are ticked, and what OpenCash counts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checklist {
    pub items: Vec<ChecklistItem>,
    /// The bank lines up to the last day that wait in Te verwerken.
    pub te_verwerken: u64,
    /// The saldo of the debiteuren accounts at the end of the boekjaar, debit positive.
    pub debiteuren: Cents,
}

impl Checklist {
    /// Reads the checklist of `boekjaar`; the voorraadtelling only applies with stock.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(boekjaar: &Boekjaar) -> laravel::Result<Self> {
        let vereniging = boekjaar.vereniging_id;
        let stock = Vereniging::find_or_fail(vereniging).await?.voorraad;
        let ticked = YearEndCheck::query()
            .filter(YearEndCheck::vereniging_id.eq(vereniging) & YearEndCheck::boekjaar_id.eq(boekjaar.id))
            .get()
            .await?;
        let items = CheckItem::ALL
            .into_iter()
            .filter(|item| stock || *item != CheckItem::Voorraadtelling)
            .map(|item| ChecklistItem {
                item,
                ticked: ticked.iter().any(|check| check.item == item),
            })
            .collect();

        Ok(Self {
            items,
            te_verwerken: BankLine::waiting_until(vereniging, boekjaar.ends_on).await?,
            debiteuren: debiteuren(boekjaar).await?,
        })
    }

    /// Counts the points nobody ticked.
    pub fn open(&self) -> usize {
        self.items.iter().filter(|item| !item.ticked).count()
    }
}

// NOTE: RGS 3.9: BVorDeb holds the debiteuren (vorderingen op handelsdebiteuren).
async fn debiteuren(boekjaar: &Boekjaar) -> laravel::Result<Cents> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
            AND coalesce(s.rgs_code, a.rgs_code) LIKE 'BVorDeb%'"
    )
    .scalar::<Cents>()
    .await
    .map(Option::unwrap_or_default)
}

impl YearEndCheck {
    /// Ticks `item` of the open boekjaar `boekjaar`, or takes the tick off.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the boekjaar is not an
    /// open one of the vereniging, and the database's error.
    pub async fn set(actor: &User, boekjaar: BoekjaarId, item: CheckItem, ticked: bool) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let vereniging = actor.vereniging_id;
        Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar))
            .filter(Boekjaar::state.eq(BoekjaarState::Open))
            .first_or_fail()
            .await?;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::boekjaar_id.eq(boekjaar) & Self::item.eq(item));
        let action = if ticked {
            if existing.exists().await? {
                return Ok(());
            }
            create!(Self {
                boekjaar_id: boekjaar,
                item,
                ticked_by: actor.id,
            })
            .await?;
            AuditAction::YearEndCheckTicked
        } else {
            if existing.delete().await? == 0 {
                return Ok(());
            }
            AuditAction::YearEndCheckUnticked
        };

        AuditRecord::write(Some(actor.id), action, boekjaar.into(), None).await
    }
}

/// An extension of the term of the jaarstukken of a boekjaar, which the ALV decided.
#[model(table = "jaarstukken_extensions")]
pub struct JaarstukkenExtension {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub until: Date,
    pub alv_on: Date,
    pub recorded_by: UserId,
}

/// The term of the jaarstukken of a boekjaar: the day they are due and the ALV extension behind it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JaarstukkenTerm {
    pub months: i16,
    pub due: Date,
    pub extension: Option<Extension>,
}

/// The extension the term shows: until when, and the ALV that decided it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub until: Date,
    pub alv_on: Date,
}

/// Why an extension of the term cannot be recorded.
#[derive(Debug, thiserror::Error, Status)]
pub enum ExtensionError {
    #[error("an extension ends after the term of the statuten, {0}")]
    #[status(422)]
    NotLater(Date),
    #[error("the ALV that extends the term meets after the boekjaar")]
    #[status(422)]
    AlvBeforeEnd,
}

impl JaarstukkenTerm {
    /// Reads the term of `boekjaar`: the months of the statuten after its end, unless the ALV
    /// extended it, then the last extension.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and an error when the date leaves the calendar.
    // NOTE: BW 2:48 lid 1: "binnen zes maanden na afloop van het boekjaar, behoudens verlenging van
    // deze termijn door de algemene vergadering"; an extension is recorded and never blocks.
    pub async fn of(boekjaar: &Boekjaar) -> laravel::Result<Self> {
        let months = months(boekjaar.vereniging_id).await?;
        let extension = JaarstukkenExtension::query()
            .filter(JaarstukkenExtension::vereniging_id.eq(boekjaar.vereniging_id))
            .filter(JaarstukkenExtension::boekjaar_id.eq(boekjaar.id))
            .order_by(JaarstukkenExtension::id.desc())
            .first()
            .await?;
        let statutory = statutory_due(boekjaar, months)?;

        Ok(Self {
            months,
            due: extension.as_ref().map_or(statutory, |extension| extension.until),
            extension: extension.map(|extension| Extension {
                until: extension.until,
                alv_on: extension.alv_on,
            }),
        })
    }

    /// Sets how many months after the boekjaar the statuten give for the jaarstukken.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `422` outside 1 to 6, which the
    /// database refuses as well, and the database's error.
    // NOTE: BW 2:25: the statuten may not set a longer term than the six months of BW 2:48 lid 1.
    pub async fn set_months(actor: &User, months: i16) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        (1..=6).contains(&months).then_some(()).or_abort(422)?;
        let id = actor.vereniging_id;
        db::query!("UPDATE verenigingen SET jaarstukken_months = {months} WHERE id = {id}")
            .update()
            .await?;

        AuditRecord::write(Some(actor.id), AuditAction::JaarstukkenTermSet, id.into(), None).await
    }

    /// Records that the ALV of `alv_on` extended the term of `boekjaar` to `until`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a boekjaar of another
    /// vereniging, an [`ExtensionError`] and the database's error.
    pub async fn extend(actor: &User, boekjaar: BoekjaarId, until: Date, alv_on: Date) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let vereniging = actor.vereniging_id;
        let boekjaar = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar))
            .first_or_fail()
            .await?;
        let statutory = statutory_due(&boekjaar, months(vereniging).await?)?;
        if until <= statutory {
            return Err(ExtensionError::NotLater(statutory).into());
        }
        if alv_on <= boekjaar.ends_on {
            return Err(ExtensionError::AlvBeforeEnd.into());
        }
        create!(JaarstukkenExtension {
            boekjaar_id: boekjaar.id,
            until,
            alv_on,
            recorded_by: actor.id,
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::JaarstukkenTermExtended,
            boekjaar.id.into(),
            None,
        )
        .await
    }
}

impl Vereniging {
    /// Sets the grondslagen of the toelichting of the actor's vereniging, or with `None` goes back
    /// to OpenCash's sentence.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a
    /// [`KeyError`](crate::encryption::KeyError) when the data key cannot be unwrapped, and the
    /// database's error.
    // NOTE: BW 2:384 lid 1: the rechtspersoon picks its grondslagen, the verkrijgings- of
    // vervaardigingsprijs or the actuele waarde; decision on #961 (2026-12-19): OpenCash proposes a
    // sentence the penningmeester may rewrite.
    pub async fn set_grondslagen(actor: &User, text: Option<&str>) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let id = actor.vereniging_id;
        let grondslagen = match text {
            Some(text) => Some(
                encryption::encrypt(
                    id,
                    &encryption::record("verenigingen", id, "grondslagen"),
                    text.as_bytes(),
                )
                .await?,
            ),
            None => None,
        };
        let vereniging = Self::query().filter(Self::id.eq(id));
        update!(vereniging { grondslagen }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::GrondslagenSet, id.into(), None).await
    }

    /// Decrypts the grondslagen the penningmeester wrote for `vereniging`; none while OpenCash's
    /// sentence holds.
    ///
    /// # Errors
    ///
    /// Returns a `404` for another vereniging, a [`KeyError`](crate::encryption::KeyError) when
    /// the text does not decrypt, and the database's error.
    pub async fn own_grondslagen(vereniging: VerenigingId) -> laravel::Result<Option<String>> {
        let row = Self::query().filter(Self::id.eq(vereniging)).first_or_fail().await?;
        let Some(ciphertext) = row.grondslagen else {
            return Ok(None);
        };
        encryption::decrypt_text(
            vereniging,
            &encryption::record("verenigingen", vereniging, "grondslagen"),
            &ciphertext,
        )
        .await
        .map(Some)
    }
}

async fn months(vereniging: VerenigingId) -> laravel::Result<i16> {
    db::query!("SELECT jaarstukken_months FROM verenigingen WHERE id = {vereniging}")
        .scalar::<i16>()
        .await?
        .or_abort(500)
}

/// The last day of the term the statuten give, `months` after the end of `boekjaar`.
fn statutory_due(boekjaar: &Boekjaar, months: i16) -> laravel::Result<Date> {
    Ok(boekjaar
        .ends_on
        .checked_add(1.day())?
        .checked_add(i64::from(months).months())?
        .checked_sub(1.day())?)
}
