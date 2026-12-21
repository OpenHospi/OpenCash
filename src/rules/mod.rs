// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Rules as code: tables generated from the vendored sources, each with its source and validity.

use std::num::NonZeroI64;

use laravel::prelude::Enum;
use laravel::time::civil::Date;
use opencash_money::{Amount, Cents, Overflow};
use serde::{Deserialize, Serialize};

pub mod btw_rubrieken;
pub mod btw_tarieven;
pub mod herziening;
pub mod vrijwilligersregeling;

/// One version of the aangifte omzetbelasting, as one ODB package lays it out.
#[derive(Debug)]
pub struct BtwForm {
    /// The ODB package under `docs/specs/belastingdienst/odb/`.
    pub package: &'static str,
    /// The first day of the tijdvakken the package serves.
    pub valid_from: Date,
    /// The last day of the tijdvakken the package serves.
    pub valid_until: Date,
    /// Every file the generator read, with its sha256.
    pub sources: &'static [(&'static str, &'static str)],
    pub sections: &'static [BtwSection],
}

/// One numbered section of the form, such as 1 "Leveringen en/of diensten binnenland".
#[derive(Debug)]
pub struct BtwSection {
    pub number: &'static str,
    pub label: &'static str,
    pub rubrieken: &'static [BtwRubriek],
}

/// One rubriek, with the GSP element numbers of its omzet and btw fields where the form has them.
#[derive(Debug)]
pub struct BtwRubriek {
    pub code: &'static str,
    pub label: &'static str,
    pub omzet: Option<u32>,
    pub btw: Option<u32>,
}

impl BtwForm {
    /// Returns the form whose tijdvakken include `day`.
    pub fn on(day: Date) -> Option<&'static Self> {
        btw_rubrieken::FORMS
            .iter()
            .find(|form| form.valid_from <= day && day <= form.valid_until)
    }

    /// Returns every rubriek of the form, in the order of the form.
    pub fn rubrieken(&self) -> impl Iterator<Item = &'static BtwRubriek> {
        self.sections.iter().flat_map(|section| section.rubrieken)
    }
}

// NOTE: Belastingdienst, "Invullen rubrieken" (pages/sv-invullen-rubrieken.html, ROUNDING_SOURCE):
// "Als je de btw-aangifte invult, rond je alle bedragen af op hele euro's. Dit mag je in het
// voordeel van de stichting of vereniging doen." Omzet and btw owed round toward minus infinity and
// the voorbelasting (5b) toward plus infinity, so a negative amount also lowers what is owed.
impl BtwRubriek {
    /// Returns the omzet as the aangifte takes it: whole euros, rounded down, in cents.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for an amount within a euro of the range's end.
    pub fn aangifte_omzet(&self, omzet: Cents) -> Result<Cents, Overflow> {
        euros_down(omzet)
    }

    /// Returns the btw as the aangifte takes it: whole euros, rounded up for the voorbelasting and
    /// down for the rest, in cents.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for an amount within a euro of the range's end.
    pub fn aangifte_btw(&self, btw: Cents) -> Result<Cents, Overflow> {
        if self.code == "5b" {
            Ok(euros_down(btw.negated())?.negated())
        } else {
            euros_down(btw)
        }
    }
}

fn euros_down(cents: Cents) -> Result<Cents, Overflow> {
    Cents::new(cents.get().div_euclid(100).checked_mul(100).ok_or(Overflow)?)
}

/// The two btw tariffs a booking line names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub enum BtwTariefKind {
    /// The general tariff, Wet OB 1968 art. 9 lid 1.
    Hoog,
    /// The reduced tariff of tabel I, Wet OB 1968 art. 9 lid 2 onder a.
    Laag,
}

/// A btw tariff in percent, with the days it applies to.
#[derive(Debug)]
pub struct BtwTarief {
    pub kind: BtwTariefKind,
    pub percent: i64,
    pub valid_from: Date,
    /// The last day, or `None` while the vendored law still holds it.
    pub valid_until: Option<Date>,
    /// The article and the vendored file it comes from.
    pub source: &'static str,
}

impl BtwTarief {
    /// Returns the tariff of `kind` that applies on `day`.
    pub fn on(kind: BtwTariefKind, day: Date) -> Option<&'static Self> {
        btw_tarieven::TARIEVEN.iter().find(|tarief| {
            tarief.kind == kind && tarief.valid_from <= day && tarief.valid_until.is_none_or(|until| day < until)
        })
    }

    /// Returns the btw inside an amount that includes it: `incl × percent / (100 + percent)`,
    /// rounded to whole cents with a half cent up.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for an amount too large to multiply by the tariff.
    // NOTE: Uitvoeringsbesluit OB 1968 art. 5a: the tax is rounded arithmetically to cents, a third
    // decimal of 5 or more up; an amount is never negative here, so half away from zero is half up.
    pub fn btw_in(&self, incl: Amount) -> Result<Amount, Overflow> {
        let product = incl.get().checked_mul(self.percent).ok_or(Overflow)?;
        let divisor = NonZeroI64::new(100 + self.percent).ok_or(Overflow)?;
        let btw = Cents::new(product)?.div_round_half_away_from_zero(divisor)?;

        Ok(btw.magnitude())
    }

    /// Returns the btw over an amount without it, `excl × percent / 100`, rounded to whole cents
    /// with a half cent away from zero, so a negative amount gives the btw that lowers it.
    ///
    /// # Errors
    ///
    /// Returns [`Overflow`] for an amount too large to multiply by the tariff.
    // NOTE: Uitvoeringsbesluit OB 1968 art. 5a: the tax is rounded arithmetically to cents.
    pub fn btw_over(&self, excl: Cents) -> Result<Cents, Overflow> {
        let product = excl.get().checked_mul(self.percent).ok_or(Overflow)?;
        let hundred = NonZeroI64::new(100).ok_or(Overflow)?;

        Cents::new(product)?.div_round_half_away_from_zero(hundred)
    }
}

/// The herziening of the deduction of the btw on a fixed asset (Uitvoeringsbeschikking OB 1968
/// art. 13), with the days it applies to.
#[derive(Debug)]
pub struct Herziening {
    /// The boekjaren after the year of ingebruikname in which an onroerende zaak is herzien (lid 2).
    pub onroerend_years: i32,
    /// The share of the voorbelasting each of those years herziet: a tenth is 10.
    pub onroerend_share: i64,
    /// The same for a roerende zaak and an investeringsdienst (lid 3).
    pub roerend_years: i32,
    pub roerend_share: i64,
    /// The least vergoeding of an investeringsdienst the herziening takes (lid 1 onder c).
    pub investeringsdienst_cents: i64,
    /// The herziening stays out while the deduction differs by no more than this percent (lid 4).
    pub tolerance_percent: i64,
    /// Below this amount the herziening at the start or end of the KOR stays out (lid 4).
    pub kor_cents: i64,
    pub valid_from: Date,
    /// The last day, or `None` while the vendored law still holds it.
    pub valid_until: Option<Date>,
    pub source: &'static str,
}

impl Herziening {
    /// Returns the rule that applies to a boekjaar ending on `day`, whose last aangifte herziet.
    pub fn on(day: Date) -> Option<&'static Self> {
        herziening::HERZIENING
            .iter()
            .find(|rule| rule.valid_from <= day && rule.valid_until.is_none_or(|until| day < until))
    }
}

/// The years after the year of ingebruikname that the records of an onroerende zaak are kept
/// (Wet OB 1968 art. 34a), with the days it applies to.
#[derive(Debug)]
pub struct OnroerendBewaren {
    pub years: i16,
    pub valid_from: Date,
    pub valid_until: Option<Date>,
    pub source: &'static str,
}

impl OnroerendBewaren {
    /// Returns the rule for an onroerende zaak taken into use on `day`.
    pub fn on(day: Date) -> Option<&'static Self> {
        herziening::ONROEREND_BEWAREN
            .iter()
            .find(|rule| rule.valid_from <= day && rule.valid_until.is_none_or(|until| day < until))
    }
}

/// The limits of the vrijwilligersregeling in one calendar year, in cents.
#[derive(Debug)]
pub struct VrijwilligersGrenzen {
    pub year: i16,
    pub month_cents: i64,
    pub year_cents: i64,
    /// The article and the vendored file it comes from.
    pub source: &'static str,
}

impl VrijwilligersGrenzen {
    /// Returns the limits of `year`, or none for a year whose limits are not published.
    pub fn of(year: i16) -> Option<&'static Self> {
        vrijwilligersregeling::GRENZEN
            .iter()
            .find(|grenzen| grenzen.year == year)
    }
}

/// The hourly allowance the Belastingdienst still sees as a volunteer's in one calendar year, in
/// cents, for a volunteer of 21 or older and for a younger one.
#[derive(Debug)]
pub struct Uurnorm {
    pub year: i16,
    pub adult_cents: i64,
    pub young_cents: i64,
    /// The publication and the vendored file it comes from.
    pub source: &'static str,
}

impl Uurnorm {
    /// Returns the hourly norms of `year`, or none for a year no vendored page describes.
    pub fn of(year: i16) -> Option<&'static Self> {
        vrijwilligersregeling::UURNORMEN.iter().find(|norm| norm.year == year)
    }
}
