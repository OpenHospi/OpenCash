// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The documents, opened with the vereniging's key.

use std::collections::HashMap;

use laravel::db;
use opencash_money::Cents;

use super::Archive;
use crate::models::{Boekjaar, Document, DocumentId};

#[derive(db::FromRow)]
struct DocumentRow {
    id: DocumentId,
    entry_id: Option<i64>,
    entry: Option<i64>,
    entry_on: Option<String>,
    uploaded_by: i64,
    uploaded_at: String,
}

/// Writes the documents of the entries of the boekjaar, every document still to link and those a
/// deleted boekjaar kept, each
/// under its docRef, and `index.csv`, which links each to its entry. Returns the docRefs per entry.
pub(super) async fn documents(
    archive: &mut Archive,
    boekjaar: &Boekjaar,
) -> laravel::Result<HashMap<i64, Vec<String>>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT d.id, e.id AS entry_id, e.number AS entry, e.booked_on::text AS entry_on, d.uploaded_by,
                to_char(d.uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS uploaded_at
           FROM documents d
           LEFT JOIN journal_entries e ON e.vereniging_id = d.vereniging_id AND e.id = d.journal_entry_id
          WHERE d.vereniging_id = {vereniging}
            AND (e.boekjaar_id = {id} OR d.journal_entry_id IS NULL
                 OR EXISTS (SELECT FROM kept_entries k
                             WHERE k.vereniging_id = d.vereniging_id AND k.journal_entry_id = d.journal_entry_id))
          ORDER BY d.id"
    )
    .select_as::<DocumentRow>()
    .await?;
    let mut refs: HashMap<i64, Vec<String>> = HashMap::new();
    let mut index = Vec::with_capacity(rows.len());
    for row in rows {
        let document = Document::query()
            .filter(Document::vereniging_id.eq(vereniging) & Document::id.eq(row.id))
            .first_or_fail()
            .await?;
        let (bytes, media_type) = document.original().await?;
        // NOTE: XAF 4.0 (XmlAuditfileFinancieel4.0.xsd, trLine/docRef, a string of at most 255):
        // the file carries the reference the audit file of #107 names.
        let doc_ref = format!("D{}", row.id);
        let extension = if media_type == "application/pdf" { "pdf" } else { "jpg" };
        let file = format!("documenten/{doc_ref}.{extension}");
        archive.add(&file, &bytes, false).await?;
        if let Some(entry) = row.entry_id {
            refs.entry(entry).or_default().push(doc_ref.clone());
        }
        index.push(vec![
            doc_ref,
            file,
            row.entry.map(|number| number.to_string()).unwrap_or_default(),
            row.entry_on.unwrap_or_default(),
            document.decrypt_name().await?,
            row.uploaded_by.to_string(),
            row.uploaded_at,
            document
                .cents
                .map(Cents::new)
                .transpose()?
                .map(Cents::decimal)
                .unwrap_or_default(),
            document.dated_on.map(|on| on.to_string()).unwrap_or_default(),
            document.decrypt_counterparty().await?.unwrap_or_default(),
        ]);
    }
    archive
        .csv(
            "index.csv",
            &[
                "docref",
                "bestand",
                "boeking",
                "boekingsdatum",
                "naam",
                "geupload_door",
                "geupload_op",
                "bedrag",
                "datum",
                "tegenpartij",
            ],
            &index,
        )
        .await?;

    Ok(refs)
}
