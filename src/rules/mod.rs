// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Rules as code: tables generated from the vendored sources, each with its source and validity.

use laravel::time::civil::Date;

pub mod btw_rubrieken;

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
