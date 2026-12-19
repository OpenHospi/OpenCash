// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kostenplaatsen, their subkostenplaatsen, groups and budgets.

use laravel::db;
use opencash_money::Cents;

use super::Archive;
use crate::encryption;
use crate::models::Boekjaar;

#[derive(db::FromRow)]
struct NamedRow {
    id: i64,
    number: i32,
    name: Vec<u8>,
    is_commissie: bool,
    active: bool,
}

#[derive(db::FromRow)]
struct SubRow {
    id: i64,
    kostenplaats: i32,
    number: i16,
    name: Vec<u8>,
    active: bool,
}

#[derive(db::FromRow)]
struct GroupRow {
    id: i64,
    start: i16,
    name: Vec<u8>,
}

#[derive(db::FromRow)]
struct BegrotingRow {
    id: i64,
    version: i16,
    name: Vec<u8>,
    adopted_on: Option<String>,
    onvoorzien: i64,
}

#[derive(db::FromRow)]
struct BudgetRow {
    version: i16,
    kostenplaats: i32,
    baten: i64,
    lasten: i64,
}

/// Writes the kostenplaatsen, their groups and subkostenplaatsen, and every version of the
/// begroting of the boekjaar with its budget per kostenplaats.
pub(super) async fn kostenplaatsen_and_budgets(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let places = db::query!(
        "SELECT id, number, name, is_commissie, active FROM kostenplaatsen
          WHERE vereniging_id = {vereniging} ORDER BY number"
    )
    .select_as::<NamedRow>()
    .await?;
    let mut table = Vec::with_capacity(places.len());
    for place in places {
        table.push(vec![
            format!("{:03}", place.number),
            encryption::decrypt_text(
                vereniging,
                &encryption::record("kostenplaatsen", place.id, "name"),
                &place.name,
            )
            .await?,
            place.is_commissie.to_string(),
            place.active.to_string(),
        ]);
    }
    archive
        .csv("kostenplaatsen.csv", &["nummer", "naam", "commissie", "actief"], &table)
        .await?;

    let groups =
        db::query!("SELECT id, start, name FROM kostenplaatsgroepen WHERE vereniging_id = {vereniging} ORDER BY start")
            .select_as::<GroupRow>()
            .await?;
    let mut table = Vec::with_capacity(groups.len());
    for group in groups {
        table.push(vec![
            group.start.to_string(),
            encryption::decrypt_text(
                vereniging,
                &encryption::record("kostenplaatsgroepen", group.id, "name"),
                &group.name,
            )
            .await?,
        ]);
    }
    archive
        .csv("kostenplaatsgroepen.csv", &["vanaf", "naam"], &table)
        .await?;

    let subs = db::query!(
        "SELECT s.id, k.number AS kostenplaats, s.number, s.name, s.active
           FROM subkostenplaatsen s
           JOIN kostenplaatsen k ON k.vereniging_id = s.vereniging_id AND k.id = s.kostenplaats_id
          WHERE s.vereniging_id = {vereniging}
          ORDER BY k.number, s.number"
    )
    .select_as::<SubRow>()
    .await?;
    let mut table = Vec::with_capacity(subs.len());
    for sub in subs {
        table.push(vec![
            format!("{:03}.{:02}", sub.kostenplaats, sub.number),
            encryption::decrypt_text(
                vereniging,
                &encryption::record("subkostenplaatsen", sub.id, "name"),
                &sub.name,
            )
            .await?,
            sub.active.to_string(),
        ]);
    }
    archive
        .csv("subkostenplaatsen.csv", &["nummer", "naam", "actief"], &table)
        .await?;

    let versions = db::query!(
        "SELECT id, version, name, adopted_on::text AS adopted_on, onvoorzien FROM begrotingen
          WHERE vereniging_id = {vereniging} AND boekjaar_id = {id} ORDER BY version"
    )
    .select_as::<BegrotingRow>()
    .await?;
    let mut table = Vec::with_capacity(versions.len());
    for version in versions {
        table.push(vec![
            version.version.to_string(),
            encryption::decrypt_text(
                vereniging,
                &encryption::record("begrotingen", version.id, "name"),
                &version.name,
            )
            .await?,
            version.adopted_on.unwrap_or_default(),
            Cents::new(version.onvoorzien)?.decimal(),
        ]);
    }
    archive
        .csv(
            "begrotingen.csv",
            &["versie", "naam", "vastgesteld_op", "onvoorzien_lasten"],
            &table,
        )
        .await?;
    let budgets = db::query!(
        "SELECT b.version, k.number AS kostenplaats, r.baten, r.lasten
           FROM begroting_regels r
           JOIN begrotingen b ON b.vereniging_id = r.vereniging_id AND b.id = r.begroting_id
           JOIN kostenplaatsen k ON k.vereniging_id = r.vereniging_id AND k.id = r.kostenplaats_id
          WHERE r.vereniging_id = {vereniging} AND b.boekjaar_id = {id}
          ORDER BY b.version, k.number"
    )
    .select_as::<BudgetRow>()
    .await?;
    let table: Vec<_> = budgets
        .into_iter()
        .map(|row| -> laravel::Result<Vec<String>> {
            Ok(vec![
                row.version.to_string(),
                format!("{:03}", row.kostenplaats),
                Cents::new(row.baten)?.decimal(),
                Cents::new(row.lasten)?.decimal(),
            ])
        })
        .collect::<laravel::Result<_>>()?;

    archive
        .csv(
            "begrotingsregels.csv",
            &["versie", "kostenplaats", "baten", "lasten"],
            &table,
        )
        .await
}
