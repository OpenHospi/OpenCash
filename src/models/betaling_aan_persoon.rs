// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register "Betalingen aan personen": what the vereniging pays people, counted per calendar
//! year against the limits of the vrijwilligersregeling. It reports and warns; it computes no loon
//! and files nothing (docs/ARCHITECTURE.md 6.1).

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::encryption::{self, KeyError};
use crate::models::{
    AuditAction, AuditRecord, Declaratie, DeclaratieKind, DeclaratieStatus, LedgerPolicy, User, UserId, VerenigingId,
};
use opencash_money::Cents;

mod overview;

pub use overview::{Jaaroverzicht, Line, Warning, ubd_cents};

super::id! {
    /// Identifies a person the vereniging pays.
    OntvangerId
}

super::id! {
    /// Identifies a payment in the register.
    BetalingId
}

/// What a payment to a person was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BetalingKind {
    Vrijwilligersvergoeding,
    /// What a bestuurslid gets for the office; within the limits a vrijwilligersvergoeding.
    Vacatiegeld,
    /// Valued at the invoice amount including btw.
    Natura,
    Kostenvergoeding,
    /// A purchase for the vereniging, repaid; never a vergoeding.
    Aankoop,
    FactuurMetBtw,
    FactuurZonderBtw,
    /// Loon from an external payroll.
    Loon,
}

impl BetalingKind {
    /// Tells whether the payment is a vergoeding or verstrekking that always counts toward the
    /// limits.
    // NOTE: Belastingdienst, "Vrijwilligersregeling": financiële vergoedingen (vacatiegeld
    // included) and tegemoetkomingen in natura count; an onkostenvergoeding only beside them.
    pub fn is_allowance(self) -> bool {
        matches!(self, Self::Vrijwilligersvergoeding | Self::Vacatiegeld | Self::Natura)
    }

    /// Tells whether the payment may be by the hour, which the hourly norm judges.
    pub fn is_paid_by_the_hour(self) -> bool {
        matches!(self, Self::Vrijwilligersvergoeding | Self::Vacatiegeld)
    }
}

/// Why the vereniging may use the vrijwilligersregeling in a calendar year, or that it may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Grond {
    Anbi,
    Sportorganisatie,
    /// Not subject to vennootschapsbelasting, or exempt from it (Wet Vpb 1969 art. 6).
    GeenVpb,
    /// None of the three.
    Geen,
}

/// A person the vereniging pays: a member, or someone outside OpenCash by name.
#[model(table = "ontvangers")]
pub struct Ontvanger {
    pub id: OntvangerId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: Option<UserId>,
    /// Encrypted as record `ontvangers/<id>/name`.
    pub name: Option<Vec<u8>>,
    /// Encrypted as record `ontvangers/<id>/address`, only for uitbetalingen aan derden.
    pub address: Option<Vec<u8>>,
    /// Encrypted as record `ontvangers/<id>/birth_date`, only for uitbetalingen aan derden.
    pub birth_date: Option<Vec<u8>>,
}

/// Whether a person is 21 or older in a calendar year.
#[model(table = "ontvanger_jaren")]
pub struct OntvangerJaar {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ontvanger_id: OntvangerId,
    pub year: i16,
    pub adult: bool,
}

/// One payment to a person.
#[model(table = "betalingen_aan_personen")]
pub struct Betaling {
    pub id: BetalingId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ontvanger_id: OntvangerId,
    pub paid_on: Date,
    pub cents: Cents,
    pub first_month: Date,
    pub last_month: Date,
    pub kind: BetalingKind,
    pub minutes: Option<i32>,
    pub recorded_by: UserId,
}

/// What the vereniging records about itself for the vrijwilligersregeling in a calendar year.
#[model(table = "vrijwilligersregeling_jaren")]
pub struct RegelingJaar {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub year: i16,
    pub grond: Option<Grond>,
    pub inhoudingsplichtig: bool,
}

/// A payment to record. The person is one already in the register, a member, or a new name.
// NOTE: UAVG art. 46: a BSN is never taken, so a body with a field this struct does not name is
// refused whole.
#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct NewBetaling {
    pub ontvanger: Option<OntvangerId>,
    pub member: Option<UserId>,
    #[validate(max_length(100).message("nameLength"))]
    pub name: Option<String>,
    #[validate(required.message("required"), invalid = "date")]
    pub date: Date,
    #[validate(required.message("required"), min_value(1).message("amount"))]
    pub cents: i64,
    #[validate(required.message("required"), invalid = "date")]
    pub first_month: Date,
    #[validate(required.message("required"), invalid = "date")]
    pub last_month: Date,
    #[validate(required.message("required"))]
    pub kind: BetalingKind,
    #[validate(min_value(1).message("minutes"), max_value(100_000).message("minutes"))]
    pub minutes: Option<i32>,
}

/// What the vereniging records about a calendar year.
#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct YearChoice {
    #[validate(required.message("required"), min_value(2000).message("year"), max_value(2100).message("year"))]
    pub year: i16,
    pub grond: Option<Grond>,
    #[serde(default)]
    pub inhoudingsplichtig: bool,
}

/// The address and date of birth of a person in the overview of uitbetalingen aan derden.
#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct UbdDetails {
    #[validate(required.message("required"), min_value(2000).message("year"), max_value(2100).message("year"))]
    pub year: i16,
    #[validate(required.message("required"), max_length(300).message("addressLength"))]
    pub address: String,
    #[validate(required.message("required"), invalid = "date")]
    pub birth_date: Date,
}

/// Whether a person is 21 or older in a calendar year.
#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct AdultChoice {
    #[validate(required.message("required"), min_value(2000).message("year"), max_value(2100).message("year"))]
    pub year: i16,
    #[serde(default)]
    pub adult: bool,
}

/// One person of the register with the payments that count for them in a calendar year.
#[derive(Debug)]
pub struct PersonYear {
    pub ontvanger: Ontvanger,
    pub name: String,
    pub adult: bool,
    pub lines: Vec<Line>,
}

impl Betaling {
    /// Records a payment to a person, adding the person to the register when new.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error for a payment without a
    /// person or with months out of order, and the database's error.
    pub async fn record(actor: &User, form: NewBetaling) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        if form.first_month.day() != 1 || form.last_month.day() != 1 || form.last_month < form.first_month {
            invalid!(last_month => "months");
        }
        let ontvanger = match (form.ontvanger, form.member, form.name.as_deref().map(str::trim)) {
            (Some(id), None, None) => Ontvanger::find_in(actor.vereniging_id, id).await?.id,
            (None, Some(member), None) => Ontvanger::of_member(actor, member).await?,
            (None, None, Some(name)) if !name.is_empty() => Ontvanger::named(actor, name).await?,
            _ => invalid!(ontvanger => "required"),
        };
        let betaling = create!(Self {
            vereniging_id: actor.vereniging_id,
            ontvanger_id: ontvanger,
            paid_on: form.date,
            cents: Cents::new(form.cents)?,
            first_month: form.first_month,
            last_month: form.last_month,
            kind: form.kind,
            minutes: form.minutes,
            recorded_by: actor.id,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::BetalingRecorded, betaling.id.into(), None).await?;

        Ok(betaling)
    }

    /// Removes a payment recorded in error.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a payment of no register of the
    /// actor's vereniging, and the database's error.
    pub async fn remove(actor: &User, id: BetalingId) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let removed = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .delete()
            .await?;
        if removed == 0 {
            return Err(laravel::abort(404));
        }

        AuditRecord::write(Some(actor.id), AuditAction::BetalingRemoved, id.into(), None).await
    }

    fn line(&self) -> Line {
        Line {
            kind: self.kind,
            paid_on: self.paid_on,
            cents: self.cents.get(),
            first_month: self.first_month,
            last_month: self.last_month,
            minutes: self.minutes,
        }
    }
}

impl Ontvanger {
    /// Returns the person `id` of the register of `vereniging`.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a person of no register of `vereniging`, and the database's error.
    pub async fn find_in(vereniging: VerenigingId, id: OntvangerId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .first_or_fail()
            .await
    }

    /// Returns the name: the member's, or the one recorded.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when the name does not decrypt, and the database's error.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        match (&self.name, self.user_id) {
            (Some(name), _) => self.open("name", name).await,
            (None, Some(user)) => Ok(User::find_or_fail(user).await?.person().await?.name),
            (None, None) => Err(KeyError::Undecryptable.into()),
        }
    }

    /// Returns the address and date of birth, where recorded.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when a field does not decrypt.
    pub async fn ubd_details(&self) -> laravel::Result<(Option<String>, Option<String>)> {
        let address = match &self.address {
            Some(value) => Some(self.open("address", value).await?),
            None => None,
        };
        let birth_date = match &self.birth_date {
            Some(value) => Some(self.open("birth_date", value).await?),
            None => None,
        };

        Ok((address, birth_date))
    }

    /// Records the address and date of birth of a person the overview of uitbetalingen aan derden
    /// of `details.year` names.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a person of no register of the actor's
    /// vereniging or one the overview of that year does not name, and the database's error.
    // NOTE: Uitvoeringsbesluit IB 2001 art. 22a lid 3 onder a: name, address and date of birth of
    // the payee; AVG art. 5 lid 1 onder c: only for the payees the overview names.
    pub async fn set_ubd_details(actor: &User, id: OntvangerId, details: UbdDetails) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let named = Register::of(actor.vereniging_id, details.year)
            .await?
            .ubd()?
            .is_some_and(|rows| rows.iter().any(|(person, _)| person.ontvanger.id == id));
        if !named {
            return Err(laravel::abort(404));
        }
        let mut ontvanger = Self::find_in(actor.vereniging_id, id).await?;
        let address = ontvanger.seal("address", details.address.trim()).await?;
        let birth_date = ontvanger.seal("birth_date", &details.birth_date.to_string()).await?;
        update!(ontvanger { address, birth_date }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::OntvangerChanged, id.into(), None).await
    }

    /// Records whether a person is 21 or older in a calendar year.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a person of no register of the actor's
    /// vereniging, and the database's error.
    pub async fn set_adult(actor: &User, id: OntvangerId, choice: AdultChoice) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let ontvanger = Self::find_in(actor.vereniging_id, id).await?;
        OntvangerJaar::upsert(
            row!([OntvangerJaar {
                ontvanger_id: ontvanger.id,
                year: choice.year,
                adult: choice.adult,
            }]),
            (
                OntvangerJaar::vereniging_id,
                OntvangerJaar::ontvanger_id,
                OntvangerJaar::year,
            ),
            (OntvangerJaar::adult,),
        )
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::OntvangerChanged, id.into(), None).await
    }

    async fn of_member(actor: &User, member: UserId) -> laravel::Result<OntvangerId> {
        let user = User::query()
            .filter(User::vereniging_id.eq(actor.vereniging_id) & User::id.eq(member))
            .first()
            .await?;
        let Some(user) = user else {
            invalid!(member => "member");
        };
        let known = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::user_id.eq(user.id))
            .first()
            .await?;
        if let Some(known) = known {
            return Ok(known.id);
        }

        Ok(create!(Self {
            vereniging_id: actor.vereniging_id,
            user_id: user.id,
        })
        .await?
        .id)
    }

    async fn named(actor: &User, name: &str) -> laravel::Result<OntvangerId> {
        let vereniging = actor.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('ontvangers_id_seq')")
            .scalar::<OntvangerId>()
            .await?
            .or_abort(500)?;
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("ontvangers", id, "name"),
            name.as_bytes(),
        )
        .await?;

        Ok(create!(Self {
            id,
            vereniging_id: vereniging,
            name,
        })
        .await?
        .id)
    }

    async fn seal(&self, column: &str, value: &str) -> laravel::Result<Vec<u8>> {
        encryption::encrypt(
            self.vereniging_id,
            &encryption::record("ontvangers", self.id, column),
            value.as_bytes(),
        )
        .await
    }

    async fn open(&self, column: &str, value: &[u8]) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("ontvangers", self.id, column),
            value,
        )
        .await
    }
}

impl RegelingJaar {
    /// Records why the vereniging may use the vrijwilligersregeling in a year, and whether it is
    /// inhoudingsplichtig then.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn set(actor: &User, choice: YearChoice) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        Self::upsert(
            row!([Self {
                year: choice.year,
                grond: choice.grond,
                inhoudingsplichtig: choice.inhoudingsplichtig,
            }]),
            (Self::vereniging_id, Self::year),
            (Self::grond, Self::inhoudingsplichtig),
        )
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::RegelingJaarSet,
            i64::from(choice.year),
            None,
        )
        .await
    }
}

/// The register of a vereniging for one calendar year: every person paid with a payment for that
/// year, or in it.
#[derive(Debug)]
pub struct Register {
    pub year: i16,
    pub regeling: Option<RegelingJaar>,
    pub people: Vec<PersonYear>,
    pub betalingen: Vec<Betaling>,
}

impl Register {
    /// Gathers the register of `vereniging` for `year`. A member's own costs from an approved
    /// declaratie count as a kostenvergoeding.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when a name does not decrypt, and the database's error.
    // NOTE: Handboek Loonheffingen §18.20 and Belastingdienst, "Vrijwilligersregeling": reiskosten
    // a volunteer declares are a kostenvergoeding; a purchase for the vereniging is not.
    pub async fn of(vereniging: VerenigingId, year: i16) -> laravel::Result<Self> {
        let start = Date::new(year, 1, 1).ok().or_abort(400)?;
        let end = Date::new(year, 12, 31).ok().or_abort(400)?;
        let regeling = RegelingJaar::query()
            .filter(RegelingJaar::vereniging_id.eq(vereniging) & RegelingJaar::year.eq(year))
            .first()
            .await?;
        let betalingen = Betaling::query()
            .filter(
                Betaling::vereniging_id.eq(vereniging)
                    & ((Betaling::first_month.le(end) & Betaling::last_month.ge(start))
                        | (Betaling::paid_on.ge(start) & Betaling::paid_on.le(end))),
            )
            .order_by(Betaling::paid_on.desc())
            .order_by(Betaling::id.desc())
            .get()
            .await?;
        let mut lines: HashMap<OntvangerId, Vec<Line>> = HashMap::new();
        for betaling in &betalingen {
            lines.entry(betaling.ontvanger_id).or_default().push(betaling.line());
        }
        let ontvangers = Ontvanger::query()
            .filter(Ontvanger::vereniging_id.eq(vereniging))
            .get()
            .await?;
        let adults: HashMap<OntvangerId, bool> = OntvangerJaar::query()
            .filter(OntvangerJaar::vereniging_id.eq(vereniging) & OntvangerJaar::year.eq(year))
            .get()
            .await?
            .into_iter()
            .map(|row| (row.ontvanger_id, row.adult))
            .collect();
        let mut people = Vec::new();
        for ontvanger in ontvangers {
            let mut own = lines.remove(&ontvanger.id).unwrap_or_default();
            if own.is_empty() {
                continue;
            }
            if let Some(user) = ontvanger.user_id {
                own.extend(eigen_kosten(vereniging, user, start, end).await?);
            }
            people.push(PersonYear {
                name: ontvanger.decrypt_name().await?,
                adult: adults.get(&ontvanger.id).copied().unwrap_or(false),
                ontvanger,
                lines: own,
            });
        }
        people.sort_by_cached_key(|person| person.name.to_lowercase());

        Ok(Self {
            year,
            regeling,
            people,
            betalingen,
        })
    }

    /// Tells whether the vereniging recorded that it may not use the regeling this year.
    pub fn not_eligible(&self) -> bool {
        self.regeling.as_ref().and_then(|regeling| regeling.grond) == Some(Grond::Geen)
    }

    /// Returns the people the overview of uitbetalingen aan derden names, with their amounts, or
    /// none when the vereniging is not inhoudingsplichtig this year.
    ///
    /// # Errors
    ///
    /// Returns a `500` when a sum leaves the range of cents.
    pub fn ubd(&self) -> laravel::Result<Option<Vec<(&PersonYear, i64)>>> {
        if !self
            .regeling
            .as_ref()
            .is_some_and(|regeling| regeling.inhoudingsplichtig)
        {
            return Ok(None);
        }
        // NOTE: Uitvoeringsbesluit IB 2001 art. 22a lid 2 onder b: a volunteer as Wet LB 1964 art. 2
        // lid 6 defines one, so only where the vereniging may use the regeling.
        let eligible = self
            .regeling
            .as_ref()
            .and_then(|regeling| regeling.grond)
            .is_some_and(|grond| grond != Grond::Geen);
        let mut rows = Vec::new();
        for person in &self.people {
            let overview = Jaaroverzicht::of(self.year, person.adult, &person.lines)
                .ok()
                .or_abort(500)?;
            let cents = ubd_cents(self.year, eligible && overview.within(), &person.lines)
                .ok()
                .or_abort(500)?;
            if cents > 0 {
                rows.push((person, cents));
            }
        }

        Ok(Some(rows))
    }
}

/// The member's own costs from approved declaraties in the year, each as a kostenvergoeding of the
/// month spent.
async fn eigen_kosten(vereniging: VerenigingId, user: UserId, start: Date, end: Date) -> laravel::Result<Vec<Line>> {
    let declaraties = Declaratie::query()
        .filter(
            Declaratie::vereniging_id.eq(vereniging)
                & Declaratie::submitted_by.eq(user)
                & Declaratie::kind.eq(DeclaratieKind::EigenKosten)
                & Declaratie::status.is_in([DeclaratieStatus::Goedgekeurd, DeclaratieStatus::Uitbetaald])
                & Declaratie::spent_on.ge(start)
                & Declaratie::spent_on.le(end),
        )
        .get()
        .await?;

    declaraties
        .into_iter()
        .map(|declaratie| {
            let month = declaratie.spent_on.first_of_month();
            Ok(Line {
                kind: BetalingKind::Kostenvergoeding,
                paid_on: declaratie.spent_on,
                cents: declaratie.cents.get(),
                first_month: month,
                last_month: month,
                minutes: None,
            })
        })
        .collect()
}
