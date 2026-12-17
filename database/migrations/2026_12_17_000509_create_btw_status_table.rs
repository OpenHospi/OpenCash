// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// An account shows when the vereniging's status asks for it: the btw status in force on the date,
// and the vpb, voorraad and boekverkoop switches as they stand.
const RULES: &str = "
CREATE FUNCTION account_shown(kind text, on_date date) RETURNS boolean
    LANGUAGE sql STABLE STRICT PARALLEL SAFE
BEGIN ATOMIC
    SELECT CASE kind
               WHEN 'altijd' THEN true
               WHEN 'btw-plichtig' THEN coalesce((SELECT status = 'btw_plichtig' FROM btw_status
                                                   WHERE vereniging_id = v.id AND ingangsdatum <= on_date
                                                   ORDER BY ingangsdatum DESC LIMIT 1), false)
               WHEN 'vpb-plichtig' THEN v.vpb_plichtig
               WHEN 'voorraad' THEN v.voorraad
               WHEN 'boekverkoop' THEN v.boekverkoop
           END
      FROM verenigingen v
     WHERE v.id = current_vereniging();
END;

-- An account whose status no longer asks for it stays while it holds a balance in an open
-- boekjaar, so the last aangifte can still be settled on it.
CREATE FUNCTION account_shown(account accounts, on_date date) RETURNS boolean
    LANGUAGE sql STABLE STRICT PARALLEL SAFE
    RETURN account_shown(account.show_when, on_date) OR account_holds_balance(account);

ALTER TABLE btw_status ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON btw_status USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("btw_status", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("ingangsdatum");
            table.text("status");
            table.unique(["vereniging_id", "ingangsdatum"]);
            table.check(
                "btw_status_status_check",
                db::raw!("status IN ('btw_plichtig', 'kor', 'niet_btw_plichtig')"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
