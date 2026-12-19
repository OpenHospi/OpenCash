// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The declaraties of the boekjaar with their decisions.

use laravel::db;

use super::Archive;
use crate::encryption;
use crate::http::handlers::reports::export::decimal;
use crate::models::Boekjaar;

#[derive(db::FromRow)]
struct DeclaratieRow {
    id: i64,
    submitted_by: i64,
    submitted_at: String,
    spent_on: String,
    cents: i64,
    description: Vec<u8>,
    iban: Option<Vec<u8>>,
    holder: Option<Vec<u8>>,
    new_iban: bool,
    document_id: Option<i64>,
    status: String,
    kind: Option<String>,
    kostenplaats: Option<i32>,
    subkostenplaats: Option<i16>,
    decided_by: Option<i64>,
    decided_at: Option<String>,
    reason: Option<Vec<u8>>,
    entry: Option<i64>,
    paid_entry: Option<i64>,
}

/// Writes every declaratie whose expense falls in the boekjaar, whatever its status, as the list
/// Alle declaraties shows them. The receipt is in `documenten/` under the docRef in the row; a
/// rejected declaratie past its retention has none and no IBAN.
// NOTE: Verordening (EU) 2023/2854 art. 25 lid 2 onder a and BW 2:10 lid 1: an open or rejected
// declaratie is data of the vereniging too, so it goes along with what was handed in and decided.
pub(super) async fn declaraties(archive: &mut Archive, boekjaar: &Boekjaar) -> laravel::Result<()> {
    let (vereniging, starts_on, ends_on) = (boekjaar.vereniging_id, boekjaar.starts_on, boekjaar.ends_on);
    let rows = db::query!(
        "SELECT d.id, d.submitted_by,
                to_char(d.submitted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS submitted_at,
                d.spent_on::text AS spent_on, d.cents, d.description, d.iban, d.holder, d.new_iban, d.document_id,
                d.status, d.kind, cost.kostenplaats, cost.subkostenplaats, d.decided_by,
                to_char(d.decided_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS decided_at,
                d.reason, e.number AS entry, p.number AS paid_entry
           FROM declaraties d
           LEFT JOIN journal_entries e ON e.vereniging_id = d.vereniging_id AND e.id = d.journal_entry_id
           LEFT JOIN journal_entries p ON p.vereniging_id = d.vereniging_id AND p.id = d.paid_entry_id
           LEFT JOIN LATERAL (
                SELECT k.number AS kostenplaats, s.number AS subkostenplaats
                  FROM journal_lines l
                  JOIN kostenplaatsen k ON k.vereniging_id = l.vereniging_id AND k.id = l.kostenplaats_id
                  LEFT JOIN subkostenplaatsen s ON s.vereniging_id = l.vereniging_id AND s.id = l.subkostenplaats_id
                 WHERE l.vereniging_id = d.vereniging_id AND l.journal_entry_id = d.journal_entry_id
                 ORDER BY l.id LIMIT 1) cost ON true
          WHERE d.vereniging_id = {vereniging} AND d.spent_on BETWEEN {starts_on} AND {ends_on}
          ORDER BY d.spent_on, d.id"
    )
    .select_as::<DeclaratieRow>()
    .await?;
    let mut table = Vec::with_capacity(rows.len());
    for row in rows {
        let record = |column: &str| encryption::record("declaraties", row.id, column);
        let iban = match &row.iban {
            Some(sealed) => encryption::decrypt_text(vereniging, &record("iban"), sealed).await?,
            None => String::new(),
        };
        let holder = match &row.holder {
            Some(sealed) => encryption::decrypt_text(vereniging, &record("holder"), sealed).await?,
            None => String::new(),
        };
        let reason = match &row.reason {
            Some(sealed) => encryption::decrypt_text(vereniging, &record("reason"), sealed).await?,
            None => String::new(),
        };
        table.push(vec![
            row.id.to_string(),
            row.submitted_by.to_string(),
            row.submitted_at,
            row.spent_on,
            encryption::decrypt_text(vereniging, &record("description"), &row.description).await?,
            decimal(row.cents),
            iban,
            holder,
            row.new_iban.to_string(),
            row.document_id.map(|id| format!("D{id}")).unwrap_or_default(),
            row.status,
            row.kind.unwrap_or_default(),
            row.kostenplaats
                .map(|number| format!("{number:03}"))
                .unwrap_or_default(),
            row.kostenplaats
                .zip(row.subkostenplaats)
                .map(|(kostenplaats, number)| format!("{kostenplaats:03}.{number:02}"))
                .unwrap_or_default(),
            row.decided_by.map(|id| id.to_string()).unwrap_or_default(),
            row.decided_at.unwrap_or_default(),
            reason,
            row.entry.map(|number| number.to_string()).unwrap_or_default(),
            row.paid_entry.map(|number| number.to_string()).unwrap_or_default(),
        ]);
    }

    archive
        .csv(
            "declaraties.csv",
            &[
                "id",
                "ingediend_door",
                "ingediend_op",
                "datum",
                "omschrijving",
                "bedrag",
                "iban",
                "rekeninghouder",
                "nieuw_iban",
                "docref",
                "status",
                "soort",
                "kostenplaats",
                "subkostenplaats",
                "besloten_door",
                "besloten_op",
                "reden",
                "boeking",
                "uitbetaald_in",
            ],
            &table,
        )
        .await
}
