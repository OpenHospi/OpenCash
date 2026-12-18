// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-16): an asset comes from a debit line on an asset
// account, or from the beginbalans, never as a loose list; BW 2:10 lid 1 keeps what was booked, so
// an asset changes only by its disposal, and goes only while nothing was booked for it.
const RULES: &str = "
CREATE FUNCTION asset_line() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    line record;
BEGIN
    SELECT l.amount, e.booked_on, e.opening, a.rgs_code,
           e.reverses IS NOT NULL OR EXISTS (SELECT FROM journal_entries r
                                              WHERE r.vereniging_id = e.vereniging_id AND r.reverses = e.id) AS answered
      INTO line
      FROM journal_lines l
      JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
      JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
     WHERE l.vereniging_id = NEW.vereniging_id AND l.id = NEW.journal_line_id;
    IF NOT FOUND OR line.rgs_code !~ '^B(Mva|Iva)[A-Z][a-z]{2}Vvp$' OR line.amount <= 0 OR line.answered THEN
        RAISE EXCEPTION 'line % is no standing debit on an asset account', NEW.journal_line_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'assets_line';
    END IF;
    IF line.opening THEN
        IF NEW.in_use_on >= line.booked_on OR line.amount < (
                SELECT coalesce(sum(cost - depreciated_before), 0) + NEW.cost - NEW.depreciated_before FROM assets
                 WHERE vereniging_id = NEW.vereniging_id AND journal_line_id = NEW.journal_line_id) THEN
            RAISE EXCEPTION 'the assets of opening line % exceed it or start after it', NEW.journal_line_id
                USING ERRCODE = 'check_violation', CONSTRAINT = 'assets_opening';
        END IF;
    ELSIF NEW.cost <> line.amount OR NEW.in_use_on <> line.booked_on OR NEW.depreciated_before <> 0
        OR EXISTS (SELECT FROM assets WHERE vereniging_id = NEW.vereniging_id AND journal_line_id = NEW.journal_line_id) THEN
        RAISE EXCEPTION 'an asset takes the amount and date of line % once', NEW.journal_line_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'assets_line';
    END IF;
    NEW.booked_on := line.booked_on;

    RETURN NEW;
END $$;
CREATE TRIGGER line BEFORE INSERT ON assets FOR EACH ROW EXECUTE FUNCTION asset_line();

CREATE FUNCTION assets_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' AND OLD.disposed_on IS NULL THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.disposed_on IS NULL
        AND to_jsonb(OLD) - 'disposed_on' - 'proceeds' - 'sale_taxed' - 'disposal_entry_id'
            = to_jsonb(NEW) - 'disposed_on' - 'proceeds' - 'sale_taxed' - 'disposal_entry_id' THEN
        RETURN NEW;
    END IF;
    -- A replacement of the data key re-encrypts the name, as the rekey user only.
    IF TG_OP = 'UPDATE' AND current_user = 'opencash_rekey' AND to_jsonb(OLD) - 'name' = to_jsonb(NEW) - 'name' THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'asset % is booked and kept', OLD.id
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'assets_kept';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON assets FOR EACH ROW EXECUTE FUNCTION assets_kept();

CREATE FUNCTION asset_depreciations_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'a booked depreciation is kept' USING ERRCODE = 'integrity_constraint_violation';
END $$;
CREATE TRIGGER kept BEFORE UPDATE OR DELETE ON asset_depreciations
    FOR EACH ROW EXECUTE FUNCTION asset_depreciations_kept();

ALTER TABLE assets ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON assets USING (vereniging_id = current_vereniging());
ALTER TABLE asset_depreciations ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON asset_depreciations USING (vereniging_id = current_vereniging());

GRANT SELECT (id, vereniging_id, name), UPDATE (name) ON assets TO opencash_rekey;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The activeringsgrens and the default afschrijvingstermijn of a new asset, none until set.
    tx.schema()
        .alter("verenigingen", |table| {
            table.big_integer("activeringsgrens").nullable();
            table.small_integer("afschrijvingstermijn").nullable();
            table.check("verenigingen_activeringsgrens_check", db::raw!("activeringsgrens > 0"));
            table.check(
                "verenigingen_afschrijvingstermijn_check",
                db::raw!("afschrijvingstermijn BETWEEN 1 AND 50"),
            );
        })
        .await?;
    tx.schema()
        .alter("journal_lines", |table| {
            table.unique(["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("assets", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("journal_line_id");
            // Encrypted as record `assets/<id>/name`.
            table.binary("name");
            table.text("kind");
            table.foreign_id("kostenplaats_id");
            table.date("in_use_on");
            // The date of its line's entry, from which OpenCash depreciates it; the trigger sets it.
            table.date("booked_on");
            table.big_integer("cost");
            table.big_integer("residual").default(0);
            table.small_integer("life_years");
            // What the vereniging wrote off before its beginbalans in OpenCash.
            table.big_integer("depreciated_before").default(0);
            // The voorbelasting on the purchase and the part of it deducted.
            table.big_integer("btw").default(0);
            table.big_integer("btw_deducted").default(0);
            table.foreign_id("made_by");
            table.date("disposed_on").nullable();
            table.big_integer("proceeds").nullable();
            table.boolean("sale_taxed").default(false);
            table.foreign_id("disposal_entry_id").nullable();
            table.unique(["vereniging_id", "id"]);
            table.index(["vereniging_id", "journal_line_id"]);
            table
                .foreign(["vereniging_id", "journal_line_id"])
                .references("journal_lines", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "made_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "disposal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check(
                "assets_name_check",
                db::raw!("length(name) > 29 AND get_byte(name, 0) = 1"),
            );
            table.check(
                "assets_kind_check",
                db::raw!("kind IN ('onroerende_zaak', 'roerende_zaak', 'investeringsdienst')"),
            );
            table.check(
                "assets_amounts_check",
                db::raw!(
                    "cost > 0 AND residual BETWEEN 0 AND cost AND depreciated_before BETWEEN 0 AND cost - residual
                     AND btw >= 0 AND btw_deducted BETWEEN 0 AND btw AND proceeds >= 0"
                ),
            );
            table.check("assets_life_years_check", db::raw!("life_years BETWEEN 1 AND 50"));
            table.check(
                "assets_disposal_check",
                db::raw!(
                    "(disposed_on IS NULL) = (proceeds IS NULL) AND (disposed_on IS NULL) = (disposal_entry_id IS NULL)"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("asset_depreciations", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("asset_id");
            table.foreign_id("boekjaar_id");
            table.foreign_id("journal_entry_id");
            table.big_integer("amount");
            table.unique(["vereniging_id", "asset_id", "boekjaar_id"]);
            table
                .foreign(["vereniging_id", "asset_id"])
                .references("assets", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "boekjaar_id"])
                .references("boekjaren", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"]);
            table.check("asset_depreciations_amount_check", db::raw!("amount > 0"));
        })
        .await?;

    tx.query(RULES).unprepared().await.map(drop)
}
