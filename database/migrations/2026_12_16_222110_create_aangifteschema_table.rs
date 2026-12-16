// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: Uitvoeringsregeling AWR 1994 art. 25 lid 1 to 3 set the tijdvak: a calendar quarter or
// month, boekjaarkwartalen or -maanden for a twelve-month boekjaar that is not the calendar
// year, or what the inspecteur designates; the aangiftebrief lists them, so each row holds them
// from its ingangsdatum on. Lid 4 shortens a tijdvak only when belastingplicht ends, and no source
// cuts one at the end of a boekjaar. ODB OB aangifte rules 1029331 and 1029337: a tijdvak is a
// run of whole calendar months (#146).
const RULES: &str = "
CREATE FUNCTION btw_tijdvakken(from_on date, to_on date) RETURNS SETOF daterange
    LANGUAGE sql STABLE STRICT PARALLEL SAFE
BEGIN ATOMIC
    SELECT tijdvak
      FROM (SELECT daterange(start::date, (start + s.length)::date) * daterange(s.ingangsdatum, s.until) AS tijdvak
              FROM (SELECT ingangsdatum,
                           lead(ingangsdatum, 1, 'infinity') OVER (ORDER BY ingangsdatum) AS until,
                           make_interval(months => CASE periode WHEN 'maand' THEN 1 ELSE 3 END) AS length,
                           make_interval(months => coalesce((extract(month FROM ingangsdatum)::integer - eerste_maand + 12) % 3, 0)) AS behind
                      FROM aangifteschema
                     WHERE vereniging_id = current_vereniging()) s,
                   generate_series(s.ingangsdatum - s.behind, least(s.until, to_on + 1) - 1, s.length) start) t
     WHERE tijdvak && daterange(from_on, to_on, '[]')
     ORDER BY tijdvak;
END;

ALTER TABLE aangifteschema ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON aangifteschema USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("aangifteschema", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.date("ingangsdatum");
            table.text("periode");
            // The month that opens a quarter; none for a maand.
            table.small_integer("eerste_maand").nullable();
            table.unique(["vereniging_id", "ingangsdatum"]);
            table.check(
                "aangifteschema_ingangsdatum_check",
                db::raw!("extract(day FROM ingangsdatum) = 1"),
            );
            table.check(
                "aangifteschema_periode_check",
                db::raw!(
                    "periode IN ('maand', 'kwartaal') AND (periode = 'maand') = (eerste_maand IS NULL)
                     AND coalesce(eerste_maand BETWEEN 1 AND 12, true)"
                ),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
