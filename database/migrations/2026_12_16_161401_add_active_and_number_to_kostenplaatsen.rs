// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::Transaction;

// An inactive kostenplaats leaves the booking selects and stays in every report. Lines and
// accounts refer to it by id without ON DELETE, so a used kostenplaats cannot be deleted, and a
// renumbered one keeps its history. Existing rows get numbers from 100 up, Algemeen first.
const SQL: &str = "
ALTER TABLE kostenplaatsen ADD active boolean NOT NULL DEFAULT true;
ALTER TABLE kostenplaatsen ADD CONSTRAINT kostenplaatsen_standard_active CHECK (active OR NOT standard);

ALTER TABLE kostenplaatsen ADD number integer;
UPDATE kostenplaatsen SET number = numbered.number
    FROM (SELECT id, 99 + row_number() OVER (PARTITION BY vereniging_id ORDER BY standard DESC, id) AS number
        FROM kostenplaatsen) AS numbered
    WHERE kostenplaatsen.id = numbered.id;
ALTER TABLE kostenplaatsen ALTER number SET NOT NULL;
ALTER TABLE kostenplaatsen ADD CONSTRAINT kostenplaatsen_number_digits CHECK (number BETWEEN 100 AND 999);
ALTER TABLE kostenplaatsen ADD CONSTRAINT kostenplaatsen_vereniging_id_number_key UNIQUE (vereniging_id, number);
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(SQL).unprepared().await?;

    Ok(())
}
