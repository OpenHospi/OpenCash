// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The herziening figures of a boekjaar for the assets whose btw was deducted, as a report only.

use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;

use super::schedule::{self, Herzien};
use super::{Asset, AssetId, AssetKind, Ratios};
use crate::models::{Boekjaar, VerenigingId};
use crate::rules::Herziening;
use opencash_money::Cents;

/// One asset's herziening in the boekjaar.
#[derive(Debug)]
pub struct HerzieningRow {
    pub asset: AssetId,
    pub kind: AssetKind,
    /// Which boekjaar after the year of ingebruikname this is, from 1.
    pub year: i32,
    /// The boekjaren the term counts.
    pub term: i32,
    /// For a levering in the boekjaar, the boekjaren left of the term, herzien at once.
    pub levering: Option<i64>,
    /// `None` until the boekjaar's deduction ratio is given, except for a levering.
    pub figures: Option<Herzien>,
}

/// Returns how many boekjaren of twelve months lie between the one holding `in_use_on` and the
/// one ending on `ends_on`; zero when it holds the day itself.
fn years_after(in_use_on: Date, ends_on: Date) -> laravel::Result<i32> {
    let mut years = 0;
    loop {
        let earlier = ends_on.checked_sub((years + 1).years()).ok().or_abort(500)?;
        if earlier < in_use_on {
            return Ok(years);
        }
        years += 1;
    }
}

impl Asset {
    /// Lists the herziening of `boekjaar` for every asset with voorbelasting in its term, under
    /// the rule of the boekjaar's last day, with the deduction ratios the penningmeester set for
    /// the boekjaar: the omzet ratio for movable assets and services, the onroerend one for
    /// onroerende zaken (UB OB 1968 art. 11 lid 4).
    ///
    /// # Errors
    ///
    /// Returns the database's error and an overflow.
    // NOTE: Uitvoeringsbeschikking OB 1968 art. 13 lid 1 to 4 and art. 13a. A disposal without
    // proceeds is taken as no levering, so art. 13a does not apply to it: our own reading.
    pub async fn herziening(
        vereniging: VerenigingId,
        boekjaar: &Boekjaar,
        ratios: Ratios,
    ) -> laravel::Result<(Option<&'static Herziening>, Vec<HerzieningRow>)> {
        let Some(rule) = Herziening::on(boekjaar.ends_on) else {
            return Ok((None, Vec::new()));
        };
        let assets = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::btw.gt(Cents::ZERO))
            .filter(Self::in_use_on.le(boekjaar.ends_on))
            .order_by(Self::in_use_on)
            .get()
            .await?;
        let mut rows = Vec::new();
        for asset in assets {
            let (term, share_of, percent) = match asset.kind {
                AssetKind::OnroerendeZaak => (rule.onroerend_years, rule.onroerend_share, ratios.onroerend),
                AssetKind::RoerendeZaak | AssetKind::Investeringsdienst => {
                    (rule.roerend_years, rule.roerend_share, ratios.omzet)
                }
            };
            let vergoeding = asset.cost.checked_sub(asset.btw.checked_sub(asset.btw_deducted)?)?;
            if asset.kind == AssetKind::Investeringsdienst && vergoeding.get() < rule.investeringsdienst_cents {
                continue;
            }
            if asset.disposed_on.is_some_and(|on| on < boekjaar.starts_on) {
                continue;
            }
            let year = years_after(asset.in_use_on, boekjaar.ends_on)?;
            if year > term {
                continue;
            }
            let gone = asset.disposed_on.is_some_and(|on| on <= boekjaar.ends_on);
            let levering = gone && asset.proceeds.is_some_and(|proceeds| proceeds > Cents::ZERO);
            let row = if levering {
                let left = i64::from(term - year.max(1) + 1);
                let sold = if asset.sale_taxed { 100 } else { 0 };
                HerzieningRow {
                    asset: asset.id,
                    kind: asset.kind,
                    year,
                    term,
                    levering: Some(left),
                    figures: Some(schedule::herzien(
                        rule,
                        share_of,
                        left,
                        asset.btw.get(),
                        asset.btw_deducted.get(),
                        sold,
                    )?),
                }
            } else if year >= 1 && !gone {
                HerzieningRow {
                    asset: asset.id,
                    kind: asset.kind,
                    year,
                    term,
                    levering: None,
                    figures: percent
                        .map(|percent| {
                            schedule::herzien(rule, share_of, 1, asset.btw.get(), asset.btw_deducted.get(), percent)
                        })
                        .transpose()?,
                }
            } else {
                continue;
            };
            rows.push(row);
        }

        Ok((Some(rule), rows))
    }
}
