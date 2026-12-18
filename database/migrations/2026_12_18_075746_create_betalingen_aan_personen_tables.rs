// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE ontvangers ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON ontvangers USING (vereniging_id = current_vereniging());
ALTER TABLE ontvanger_jaren ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON ontvanger_jaren USING (vereniging_id = current_vereniging());
ALTER TABLE betalingen_aan_personen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON betalingen_aan_personen USING (vereniging_id = current_vereniging());
ALTER TABLE vrijwilligersregeling_jaren ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON vrijwilligersregeling_jaren USING (vereniging_id = current_vereniging());
";

// The register "Betalingen aan personen": who was paid, when, how much, for which months and of
// which kind, with what the vereniging records per calendar year about itself and each person.
// NOTE: UAVG art. 46: no column holds a BSN. Uitvoeringsbesluit IB 2001 art. 22a lid 3: the address
// and date of birth exist only for the overview of uitbetalingen aan derden, encrypted like a name.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ontvangers", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // A member, whose name is the user's; or someone outside OpenCash by name.
            table.foreign_id("user_id").nullable();
            // Encrypted as records `ontvangers/<id>/<column>`.
            table.binary("name").nullable();
            table.binary("address").nullable();
            table.binary("birth_date").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "user_id"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.check("ontvangers_who_check", db::raw!("(user_id IS NULL) <> (name IS NULL)"));
            table.check(
                "ontvangers_encrypted_check",
                db::raw!(
                    "(name IS NULL OR length(name) > 29 AND get_byte(name, 0) = 1)
                     AND (address IS NULL OR length(address) > 29 AND get_byte(address, 0) = 1)
                     AND (birth_date IS NULL OR length(birth_date) > 29 AND get_byte(birth_date, 0) = 1)"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("ontvanger_jaren", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("ontvanger_id");
            table.small_integer("year");
            // "21 of ouder" in this calendar year, in place of a date of birth.
            table.boolean("adult");
            table.unique(["vereniging_id", "ontvanger_id", "year"]);
            table
                .foreign(["vereniging_id", "ontvanger_id"])
                .references("ontvangers", ["vereniging_id", "id"]);
            table.check("ontvanger_jaren_year_check", db::raw!("year BETWEEN 2000 AND 2100"));
        })
        .await?;
    tx.schema()
        .create("betalingen_aan_personen", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("ontvanger_id");
            table.date("paid_on");
            table.big_integer("cents");
            // The first and last month the payment is for, each as its first day.
            table.date("first_month");
            table.date("last_month");
            table.text("kind");
            // The hours worked, in minutes, when the vereniging records them.
            table.integer("minutes").nullable();
            table.foreign_id("recorded_by");
            table.timestamp_tz("recorded_at").use_current();
            table.index(["vereniging_id", "paid_on"]);
            table.index(["vereniging_id", "ontvanger_id"]);
            table
                .foreign(["vereniging_id", "ontvanger_id"])
                .references("ontvangers", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "recorded_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check("betalingen_aan_personen_cents_check", db::raw!("cents > 0"));
            table.check(
                "betalingen_aan_personen_months_check",
                db::raw!(
                    "extract(day FROM first_month) = 1 AND extract(day FROM last_month) = 1
                     AND first_month <= last_month AND last_month < first_month + interval '5 years'"
                ),
            );
            table.check(
                "betalingen_aan_personen_minutes_check",
                db::raw!("minutes IS NULL OR minutes > 0"),
            );
            table.check(
                "betalingen_aan_personen_kind_check",
                db::raw!(
                    "kind IN ('vrijwilligersvergoeding', 'vacatiegeld', 'natura', 'kostenvergoeding', 'aankoop',
                              'factuur_met_btw', 'factuur_zonder_btw', 'loon')"
                ),
            );
        })
        .await?;
    tx.schema()
        .create("vrijwilligersregeling_jaren", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.small_integer("year");
            // Why the vereniging may use the regeling this year, or `geen`; unset until recorded.
            table.text("grond").nullable();
            table.boolean("inhoudingsplichtig").default(false);
            table.unique(["vereniging_id", "year"]);
            table.check(
                "vrijwilligersregeling_jaren_year_check",
                db::raw!("year BETWEEN 2000 AND 2100"),
            );
            table.check(
                "vrijwilligersregeling_jaren_grond_check",
                db::raw!("grond IN ('anbi', 'sportorganisatie', 'geen_vpb', 'geen')"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
