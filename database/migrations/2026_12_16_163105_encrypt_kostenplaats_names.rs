// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

use crate::encryption;
use crate::models::{Kostenplaats, KostenplaatsId, VerenigingId};

// Every vereniging's names are read at once, so the policy steps aside until the names are sealed.
// The encrypted name has the shape of the person fields.
const OPEN: &str = "
ALTER TABLE kostenplaatsen NO FORCE ROW LEVEL SECURITY;
ALTER TABLE kostenplaatsen ADD sealed_name bytea;
";

const CLOSE: &str = "
ALTER TABLE kostenplaatsen FORCE ROW LEVEL SECURITY;
ALTER TABLE kostenplaatsen DROP name;
ALTER TABLE kostenplaatsen RENAME sealed_name TO name;
ALTER TABLE kostenplaatsen ALTER name SET NOT NULL,
    ADD CONSTRAINT kostenplaatsen_name_check CHECK (length(name) >= 29 AND get_byte(name, 0) = 1);

-- Every result line without a kostenplaats falls back to the standard one, so it stays.
CREATE FUNCTION kostenplaats_standard_kept() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'kostenplaats % is the standard kostenplaats and cannot be deleted', OLD.id
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'kostenplaatsen_standard_kept';
END $$;
CREATE TRIGGER standard_kept BEFORE DELETE ON kostenplaatsen
    FOR EACH ROW WHEN (OLD.standard) EXECUTE FUNCTION kostenplaats_standard_kept();
";

#[derive(db::FromRow)]
struct Plain {
    id: KostenplaatsId,
    vereniging_id: VerenigingId,
    name: String,
}

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(OPEN).unprepared().await?;
    let rows = db::query!("SELECT id, vereniging_id, name FROM kostenplaatsen")
        .select_as::<Plain>()
        .await?;
    for row in rows {
        let id = row.id;
        let sealed = encryption::encrypt(row.vereniging_id, &Kostenplaats::name_record(id), row.name.as_bytes()).await?;
        db::query!("UPDATE kostenplaatsen SET sealed_name = {sealed} WHERE id = {id}")
            .update()
            .await?;
    }
    tx.query(CLOSE).unprepared().await?;

    Ok(())
}
