// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The balans, the staat van baten en lasten and the figures beside them.

use laravel::db;
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::saldi::carrier;
use crate::models::account::decrypt_names;
use crate::models::{AccountId, Boekjaar, JournalEntryId, KostenplaatsId, VerenigingId};
use opencash_money::Cents;

/// The two sides of the saldibalans, each a sum of positive cents.
#[derive(Debug, db::FromRow)]
pub struct Sides {
    pub debit: Cents,
    pub credit: Cents,
}

/// Sums the debit and the credit side of the saldibalans of `boekjaar`: every account's saldo as
/// [`saldi`] gives it.
///
/// # Errors
///
/// Returns [`ReportError::NoResultAccount`] and the database's error.
pub async fn saldibalans_totals(boekjaar: &Boekjaar) -> laravel::Result<Sides> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    let target = carrier(boekjaar, boekjaar).await?;
    db::query!(
        "SELECT coalesce(sum(cents) FILTER (WHERE cents > 0), 0)::bigint AS debit,
                coalesce(-sum(cents) FILTER (WHERE cents < 0), 0)::bigint AS credit
           FROM (SELECT sum(l.amount) AS cents
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
                  GROUP BY CASE WHEN y.id = {id} OR coalesce(s.rgs_code, a.rgs_code) LIKE 'B%' THEN a.id
                                ELSE {target} END) saldi"
    )
    .select_as::<Sides>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}

/// The baten, the lasten and their saldo, in positive cents for baten and lasten.
#[derive(Clone, Copy, Debug, db::FromRow)]
pub struct Resultaat {
    pub baten: Cents,
    pub lasten: Cents,
    pub saldo: Cents,
}

/// Sums the baten, the lasten and the result of `boekjaar` over the result accounts.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9 (the D/C column of the workbook): each W code is debit or credit by nature.
pub async fn result(boekjaar: &Boekjaar) -> laravel::Result<Resultaat> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT coalesce(-sum(l.amount) FILTER (WHERE r.debit_credit = 'C'), 0)::bigint AS baten,
                coalesce(sum(l.amount) FILTER (WHERE r.debit_credit IS DISTINCT FROM 'C'), 0)::bigint AS lasten,
                coalesce(-sum(l.amount), 0)::bigint AS saldo
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_version, a.rgs_version) AS rgs_version,
                              coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
           JOIN rgs_codes r ON r.version = k.rgs_version AND r.code = k.rgs_code
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id} AND k.rgs_code LIKE 'W%'"
    )
    .select_as::<Resultaat>()
    .await?
    .into_iter()
    .next()
    .or_abort(500)
}

/// Sums the saldi of the kas and bank accounts at the end of `boekjaar`, debit positive.
///
/// # Errors
///
/// Returns the database's error.
pub async fn money(boekjaar: &Boekjaar) -> laravel::Result<i64> {
    let (vereniging, id, starts_on) = (boekjaar.vereniging_id, boekjaar.id, boekjaar.starts_on);
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND (y.id = {id} OR y.starts_on < {starts_on})
            AND left(coalesce(s.rgs_code, a.rgs_code), 7) IN ('BLimKas', 'BLimBan')"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// An entry as a list shows it: its debit total and the kostenplaats of its first line that has one.
#[derive(Debug, db::FromRow)]
pub struct EntrySummary {
    pub journal_entry_id: JournalEntryId,
    pub number: i64,
    pub booked_on: Date,
    pub kostenplaats_id: Option<KostenplaatsId>,
    pub cents: Cents,
}

/// Summarises the entries `ids` of the vereniging, the highest number first.
///
/// # Errors
///
/// Returns the database's error.
pub async fn entry_summaries(vereniging: VerenigingId, ids: &[JournalEntryId]) -> laravel::Result<Vec<EntrySummary>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    db::query!(
        "SELECT e.id AS journal_entry_id, e.number, e.booked_on,
                (array_agg(l.kostenplaats_id ORDER BY l.id) FILTER (WHERE l.kostenplaats_id IS NOT NULL))[1]
                    AS kostenplaats_id,
                coalesce(sum(l.amount) FILTER (WHERE l.amount > 0), 0)::bigint AS cents
           FROM journal_entries e
           JOIN journal_lines l ON l.vereniging_id = e.vereniging_id AND l.journal_entry_id = e.id
          WHERE e.vereniging_id = {vereniging} AND e.id IN ({...ids})
          GROUP BY e.id
          ORDER BY e.number DESC"
    )
    .select_as::<EntrySummary>()
    .await
}

/// The RGS codes of the accounts that make up Te ontvangen.
// NOTE: RGS 3.9: BVorDeb holds the handelsdebiteuren and BVorOvrLek ("Ledenrekeningen") the
// receivables from leden, 1200 and 1210 of the default chart.
pub const RECEIVABLE: [&str; 2] = ["BVorDeb", "BVorOvrLek"];

/// Sums the open debit saldi of the debiteuren on `on`, counting every boekjaar up to `boekjaar`:
/// each account's saldo, and only an account that is owed money.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: a voorziening on BVorDeb is credit and stays out.
pub async fn receivable(boekjaar: &Boekjaar, on: Date) -> laravel::Result<i64> {
    let (vereniging, starts_on) = (boekjaar.vereniging_id, boekjaar.starts_on);
    let [debiteuren, leden] = RECEIVABLE.map(|code| format!("{code}%"));
    db::query!(
        "SELECT coalesce(sum(greatest(cents, 0)), 0)::bigint
           FROM (SELECT sum(l.amount) AS cents
                   FROM ledger_lines l
                   JOIN boekjaren y ON y.vereniging_id = l.vereniging_id AND y.id = l.boekjaar_id
                   JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
                   LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                                AND s.account_id = l.account_id
                  WHERE l.vereniging_id = {vereniging} AND y.starts_on <= {starts_on} AND l.booked_on <= {on}
                    AND (coalesce(s.rgs_code, a.rgs_code) LIKE {debiteuren}
                         OR coalesce(s.rgs_code, a.rgs_code) LIKE {leden})
                  GROUP BY a.id) saldi"
    )
    .scalar::<i64>()
    .await
    .map(Option::unwrap_or_default)
}

/// The contributie booked in a boekjaar, credit positive, and the account a page links it to.
#[derive(Debug, db::FromRow)]
pub struct Contributie {
    pub account_id: AccountId,
    pub cents: Cents,
}

/// Sums the contributie booked in `boekjaar` over the accounts for the bijdragen van leden, and
/// names the lowest numbered of them; none when the vereniging has no such account.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: RGS 3.9, WOvbSgbBvlBvl "Bijdragen van leden": 8000 Contributie of the default chart.
pub async fn contributie(boekjaar: &Boekjaar) -> laravel::Result<Option<Contributie>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    db::query!(
        "SELECT (array_agg(a.id ORDER BY a.number))[1] AS account_id,
                coalesce(-sum(l.amount) FILTER (WHERE l.boekjaar_id = {id}), 0)::bigint AS cents
           FROM accounts a
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = a.vereniging_id AND s.boekjaar_id = {id}
                                        AND s.account_id = a.id
           LEFT JOIN ledger_lines l ON l.vereniging_id = a.vereniging_id AND l.account_id = a.id
          WHERE a.vereniging_id = {vereniging} AND coalesce(s.rgs_code, a.rgs_code) = 'WOvbSgbBvlBvl'
         HAVING count(a.id) > 0"
    )
    .select_as::<Contributie>()
    .await
    .map(|found| found.into_iter().next())
}

/// The categories the staat van baten en lasten groups its accounts under: a level-2 RGS W code
/// (the first four characters of an account's code) with OpenCash's own Dutch and English
/// heading, in the order of the RGS workbook.
// NOTE: the codes are those of level 2 in RGS 3.9; the headings are our own words, so no RGS text
// is redistributed (owner, 2026-12-17 on #329). tests/it/reports.rs checks every code has one.
pub const CATEGORIES: [(&str, &str, &str); 30] = [
    ("WOmz", "Opbrengsten", "Revenue"),
    ("WBat", "Baten uit zorg", "Care income"),
    ("WRev", "Resultaat vastgoedexploitatie", "Result of property operations"),
    (
        "WRvi",
        "Verkoop vastgoed in ontwikkeling",
        "Sale of property in development",
    ),
    ("WRgr", "Verkoop vastgoed", "Sale of property"),
    ("WRgn", "Opbrengst nieuwbouw", "New-build proceeds"),
    ("WWvv", "Waardeverandering vastgoed", "Change in property value"),
    ("WNoa", "Overige activiteiten", "Other activities"),
    ("WOok", "Sectorheffingen", "Sector levies"),
    ("WKol", "Leefbaarheid", "Liveability"),
    ("WVkf", "Verkoopkosten", "Selling costs"),
    ("WAkf", "Beheerskosten", "Administrative costs"),
    ("WWiv", "Voorraadmutatie", "Change in stock"),
    ("WKpr", "Kostprijs van de omzet", "Cost of sales"),
    ("WOvb", "Overige baten", "Other income"),
    ("WPer", "Personeelskosten", "Staff costs"),
    ("WAfs", "Afschrijvingen", "Depreciation"),
    (
        "WWvi",
        "Waardeverandering vaste activa",
        "Change in value of fixed assets",
    ),
    ("WBwv", "Overige waardeveranderingen", "Other changes in value"),
    ("WBed", "Bedrijfskosten", "Operating costs"),
    (
        "WOvt",
        "Opbrengst financiële vaste activa",
        "Income from financial fixed assets",
    ),
    ("WVhe", "Vrijgevallen herwaardering", "Released revaluation"),
    (
        "WWfa",
        "Waardeverandering financiële activa",
        "Change in value of financial assets",
    ),
    ("WFbe", "Financiële baten en lasten", "Financial income and expenses"),
    ("WBel", "Belastingen", "Taxes"),
    ("WRed", "Resultaat deelnemingen", "Result of participations"),
    ("WLbe", "Ledenbetalingen", "Member payments"),
    ("WAad", "Minderheidsbelang", "Minority interest"),
    ("WNer", "Nettoresultaat", "Net result"),
    ("WMfo", "Oudedagsreserve", "Old-age reserve"),
];

/// Returns the place of the category of a code in `categories`, such as [`CATEGORIES`], or none
/// for a code outside it.
pub fn category(categories: &[(&str, &str, &str)], rgs_code: &str) -> Option<usize> {
    let level2 = rgs_code.get(..4)?;
    categories.iter().position(|(code, ..)| *code == level2)
}

/// The groups of the balans: a level-2 RGS B code with OpenCash's own Dutch and English heading, in
/// the order of BW 2:364. A code outside the list shows under its own code.
// NOTE: BW 2:364 lid 1 to 4: vaste activa (immateriële, materiële, financiële), vlottende activa
// (voorraden, vorderingen, effecten, liquide middelen), then eigen vermogen, voorzieningen and
// schulden; BW 2:374 lid 4 and 2:375 lid 2 split the schulden by term. The codes are those of
// level 2 in RGS 3.9, in the workbook's order, which puts BOdb after BPro, BVfi after BVor and BEga
// after BEiv; the headings are our own words, as for [`CATEGORIES`].
pub const BALANS_CATEGORIES: [(&str, &str, &str); 16] = [
    ("BIva", "Immateriële vaste activa", "Intangible fixed assets"),
    ("BMva", "Materiële vaste activa", "Tangible fixed assets"),
    ("BVas", "Vastgoedbeleggingen", "Investment property"),
    ("BFva", "Financiële vaste activa", "Financial fixed assets"),
    ("BVrd", "Voorraden", "Inventories"),
    ("BPro", "Onderhanden projecten", "Work in progress"),
    (
        "BOdb",
        "Onderhanden DBC’s/ DBC-zorgproducten (activa)",
        "DBCs and DBC care products in progress (assets)",
    ),
    ("BVor", "Vorderingen", "Receivables"),
    (
        "BVfi",
        "Vorderingen uit hoofde van financieringstekort",
        "Receivables arising from a funding shortfall",
    ),
    ("BEff", "Effecten", "Securities"),
    ("BLim", "Liquide middelen", "Cash"),
    ("BEiv", "Eigen vermogen", "Equity"),
    ("BEga", "Egalisatierekening", "Equalisation account"),
    ("BVrz", "Voorzieningen", "Provisions"),
    ("BLas", "Langlopende schulden", "Long-term liabilities"),
    ("BSch", "Kortlopende schulden", "Current liabilities"),
];

/// What the entries of a boekjaar against the account of the result moved onto one other equity
/// account: an addition to a reserve positive, a withdrawal negative.
#[derive(Debug)]
pub struct Bestemming {
    pub account_id: AccountId,
    pub number: String,
    pub name: String,
    pub name_en: String,
    pub cents: Cents,
}

#[derive(db::FromRow)]
struct BestemmingRow {
    account_id: AccountId,
    number: String,
    name: Vec<u8>,
    name_en: Vec<u8>,
    cents: Cents,
}

/// Lists the resultaatbestemming booked in `boekjaar`: per equity account, what the entries with a
/// line on the account of the result (RGS `BEivOreRvh`) moved onto it, by number. The beginbalans
/// stays out.
///
/// # Errors
///
/// Returns the database's error, and a [`KeyError`](crate::encryption::KeyError) when a name does
/// not decrypt.
// NOTE: BW 2:373 lid 1 onder g: the result of the boekjaar shows apart "voor zover de bestemming
// daarvan niet in de balans is verwerkt"; a bestemmingsreserve is eigen vermogen (BW 2:373 lid 1,
// docs/ARCHITECTURE.md 4.8), so its addition is shown under the result and never as a cost.
pub async fn resultaatbestemming(boekjaar: &Boekjaar) -> laravel::Result<Vec<Bestemming>> {
    let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
    let rows = db::query!(
        "SELECT a.id AS account_id, a.number, a.name, a.name_en, (-sum(l.amount))::bigint AS cents
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
           CROSS JOIN LATERAL (SELECT coalesce(s.rgs_code, a.rgs_code) AS rgs_code) k
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {id} AND NOT l.opens
            AND k.rgs_code LIKE 'BEiv%' AND k.rgs_code <> 'BEivOreRvh'
            AND EXISTS (SELECT FROM ledger_lines r
                          JOIN accounts ra ON ra.vereniging_id = r.vereniging_id AND ra.id = r.account_id
                          LEFT JOIN boekjaar_accounts rs ON rs.vereniging_id = r.vereniging_id AND rs.boekjaar_id = {id}
                                                        AND rs.account_id = r.account_id
                         WHERE r.vereniging_id = l.vereniging_id AND r.entry_key = l.entry_key
                           AND coalesce(rs.rgs_code, ra.rgs_code) = 'BEivOreRvh')
          GROUP BY a.id
         HAVING sum(l.amount) <> 0
          ORDER BY a.number"
    )
    .select_as::<BestemmingRow>()
    .await?;

    let mut shown = Vec::with_capacity(rows.len());
    for row in rows {
        let (name, name_en) = decrypt_names(vereniging, row.account_id, &row.name, &row.name_en).await?;
        shown.push(Bestemming {
            account_id: row.account_id,
            number: row.number,
            name,
            name_en,
            cents: row.cents,
        });
    }

    Ok(shown)
}
