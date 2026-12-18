// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// PostgreSQL refuses a new column on a table whose row type a SQL-standard function body uses,
// so the two account functions are dropped around the column and created again unchanged.
const DROP_ROW_FUNCTIONS: &str = "
DROP FUNCTION account_shown(accounts, date);
DROP FUNCTION account_holds_balance(accounts);
";

const ROW_FUNCTIONS: &str = "
CREATE FUNCTION account_holds_balance(account accounts) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
BEGIN ATOMIC
    SELECT EXISTS (
        SELECT FROM boekjaren b
         WHERE b.vereniging_id = account.vereniging_id AND b.state = 'open'
           AND (SELECT coalesce(sum(l.amount), 0)
                  FROM ledger_lines l
                 WHERE l.vereniging_id = account.vereniging_id AND l.account_id = account.id
                   AND l.xaf_line_id IS NULL AND l.booked_on <= b.ends_on
                   AND (account.rgs_code LIKE 'B%' OR l.booked_on >= b.starts_on)) <> 0);
END;

CREATE FUNCTION account_shown(account accounts, on_date date) RETURNS boolean
    LANGUAGE sql STABLE STRICT PARALLEL SAFE
    RETURN account_shown(account.show_when, on_date) OR account_holds_balance(account);
";

const RULES: &str = "
ALTER TABLE herziening_ratios ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON herziening_ratios USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // NOTE: Wet OB 1968 art. 11 lid 1 names the exempt handelingen; the penningmeester marks the
    // accounts their omzet goes to, so the pro rata can count it (UB OB 1968 art. 11 lid 1 onder c).
    tx.query(DROP_ROW_FUNCTIONS).unprepared().await?;
    tx.schema()
        .alter("accounts", |table| {
            table.boolean("vrijgesteld").default(false);
        })
        .await?;
    tx.query(ROW_FUNCTIONS).unprepared().await?;
    tx.schema()
        .create("herziening_ratios", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("boekjaar_id");
            // `omzet` for movable assets and services, `onroerend` for the werkelijk gebruik of
            // onroerende zaken (UB OB 1968 art. 11 lid 4).
            table.text("basis");
            table.small_integer("percentage");
            // The omzet pro rata OpenCash computed when the penningmeester set it, if any.
            table.small_integer("proposed").nullable();
            // Encrypted as record `herziening_ratios/<id>/reason`; needed unless it follows the
            // proposal.
            table.binary("reason").nullable();
            table.foreign_id("set_by");
            table.timestamp_tz("set_at").use_current();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "boekjaar_id", "basis"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "set_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "herziening_ratios_basis_check",
                db::raw!("basis IN ('omzet', 'onroerend')"),
            );
            table.check(
                "herziening_ratios_percentage_check",
                db::raw!("percentage BETWEEN 0 AND 100 AND (proposed IS NULL OR proposed BETWEEN 0 AND 100)"),
            );
            table.check(
                "herziening_ratios_reason_check",
                db::raw!(
                    "CASE WHEN reason IS NULL THEN percentage = proposed
                          ELSE length(reason) > 29 AND get_byte(reason, 0) = 1 END"
                ),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
