// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Switching from e-Boekhouden.nl: its auditfile, as its own page describes the export, reads in
//! and opens the first boekjaar (#1376).

use app::models::relatie::open_lines;
use app::models::{Account, AccountId, JournalEntry, JournalLine, VerenigingId, XafSwitch};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::{Date, date};
use serde_json::{Value, json};

use super::database::check_now;
use super::verenigingen::accepted;
use super::xaf_import::{confirm, session};

/// The two layouts the export offers: "per week (52 weken)" or "per maand (12 maanden)".
#[derive(Clone, Copy)]
enum Indeling {
    Week,
    Maand,
}

impl Indeling {
    /// The period of `on`: weeks of seven days from 1 January, the last of the 52 up to 31 December.
    fn period(self, on: Date) -> i16 {
        match self {
            Self::Week => ((on.day_of_year() - 1) / 7 + 1).min(52),
            Self::Maand => i16::from(on.month()),
        }
    }

    fn periods(self) -> String {
        let (count, year_end) = (
            match self {
                Self::Week => 52,
                Self::Maand => 12,
            },
            date(2026, 12, 31),
        );
        let mut start = date(2026, 1, 1);
        let mut xml = String::new();
        for number in 1..=count {
            let end = match self {
                Self::Week if number < count => start.checked_add(6.days()).expect("a day in 2026"),
                Self::Week => year_end,
                Self::Maand => start.last_of_month(),
            };
            xml.push_str(&format!(
                "<period><periodNumber>{number}</periodNumber><startDatePeriod>{start}</startDatePeriod><endDatePeriod>{end}</endDatePeriod></period>"
            ));
            start = end.tomorrow().expect("a day after");
        }
        xml
    }
}

fn rgs(code: &str) -> String {
    format!(
        "<taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>{code}</conceptRef></entryPoint></taxonomy>"
    )
}

/// A booking of two lines, the first debit and the second credit, each with its account, amount
/// and relatie if any.
fn booking(indeling: Indeling, nr: u8, on: Date, desc: &str, lines: [(&str, &str, Option<&str>); 2]) -> String {
    let mut xml = format!(
        "<transaction><nr>{nr}</nr><desc>{desc}</desc><periodNumber>{}</periodNumber><trDt>{on}</trDt>",
        indeling.period(on)
    );
    for (line, (account, amount, relatie)) in lines.into_iter().enumerate() {
        let side = if line == 0 { "D" } else { "C" };
        let relatie = relatie
            .map(|id| format!("<custSupID>{id}</custSupID>"))
            .unwrap_or_default();
        xml.push_str(&format!(
            "<trLine><nr>{}</nr><accID>{account}</accID><docRef>{nr}</docRef><effDate>{on}</effDate><amnt>{amount}</amnt><amntTp>{side}</amntTp>{relatie}</trLine>",
            line + 1
        ));
    }
    xml.push_str("</transaction>");
    xml
}

/// A synthetic auditfile of calendar year 2026 in XAF 3.2, the version e-Boekhouden.nl offers
/// besides 2.0, with the parts its page names: the company, the grootboekrekeningen, the
/// debiteuren and crediteuren and the bookings per period. D001 owes 25.00 at the start and pays,
/// D002 is invoiced 30.00 and C001 sends an 80.00 invoice; neither is paid at the year end.
fn auditfile(indeling: Indeling) -> String {
    let accounts = [
        ("0500", "Algemene reserve", "B", "BEivOvrAlr"),
        ("1100", "Bank", "B", "BLimBanRba"),
        ("1300", "Debiteuren", "B", "BVorDebHad"),
        ("1400", "Crediteuren", "B", "BSchCreHac"),
        ("4300", "Drukwerk", "P", "WBedKanDru"),
        ("8000", "Contributie", "P", "WOvbSgbBvlBvl"),
    ]
    .map(|(id, desc, kind, code)| {
        format!(
            "<ledgerAccount><accID>{id}</accID><accDesc>{desc}</accDesc><accTp>{kind}</accTp>{}</ledgerAccount>",
            rgs(code)
        )
    })
    .concat();
    let bookings = [
        booking(
            indeling,
            1,
            date(2026, 2, 2),
            "Contributie D002",
            [("1300", "30.00", Some("D002")), ("8000", "30.00", None)],
        ),
        booking(
            indeling,
            2,
            date(2026, 3, 10),
            "Betaling D001",
            [("1100", "25.00", None), ("1300", "25.00", Some("D001"))],
        ),
        booking(
            indeling,
            3,
            date(2026, 10, 15),
            "Drukwerk almanak",
            [("4300", "80.00", None), ("1400", "80.00", Some("C001"))],
        ),
    ]
    .concat();
    let periods = indeling.periods();

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<auditfile xmlns="http://www.auditfiles.nl/XAF/3.2">
<header><fiscalYear>2026</fiscalYear><startDate>2026-01-01</startDate><endDate>2026-12-31</endDate><curCode>EUR</curCode><dateCreated>2027-01-05</dateCreated></header>
<company>
<companyName>Studentenvereniging Voorbeeld</companyName><taxRegistrationCountry>NL</taxRegistrationCountry><taxRegIdent></taxRegIdent>
<customersSuppliers>
<customerSupplier><custSupID>C001</custSupID><custSupName>Synthetische Drukker</custSupName><custSupTp>S</custSupTp></customerSupplier>
<customerSupplier><custSupID>D001</custSupID><custSupName>Synthetisch Lid Een</custSupName><custSupTp>C</custSupTp></customerSupplier>
<customerSupplier><custSupID>D002</custSupID><custSupName>Synthetisch Lid Twee</custSupName><custSupTp>C</custSupTp></customerSupplier>
</customersSuppliers>
<generalLedger>{accounts}</generalLedger>
<periods>{periods}</periods>
<openingBalance><opBalDate>2026-01-01</opBalDate><linesCount>3</linesCount><totalDebit>525.00</totalDebit><totalCredit>525.00</totalCredit>
<obLine><nr>1</nr><accID>1100</accID><amnt>500.00</amnt><amntTp>D</amntTp></obLine>
<obLine><nr>2</nr><accID>1300</accID><amnt>25.00</amnt><amntTp>D</amntTp></obLine>
<obLine><nr>3</nr><accID>0500</accID><amnt>525.00</amnt><amntTp>C</amntTp></obLine>
<obSubledgers><obSubledger><sbType>CU</sbType><linesCount>1</linesCount><totalDebit>25.00</totalDebit><totalCredit>0.00</totalCredit>
<obSbLine><nr>1</nr><obLineNr>2</obLineNr><amnt>25.00</amnt><amntTp>D</amntTp><custSupID>D001</custSupID></obSbLine>
</obSubledger></obSubledgers>
</openingBalance>
<transactions><linesCount>6</linesCount><totalDebit>135.00</totalDebit><totalCredit>135.00</totalCredit>
<journal><jrnID>MEM</jrnID><desc>Memoriaal</desc><jrnTp>M</jrnTp>{bookings}</journal>
</transactions>
</company>
</auditfile>
"#
    )
}

/// A vereniging whose first boekjaar in OpenCash is calendar year 2027.
async fn vereniging(app: &Application, name: &str) -> laravel::Result<(VerenigingId, app::models::User)> {
    app.command_args(["vereniging:create", name, "Pen", "pen@example.test", "2027-01-01"])
        .await
        .assert_successful();
    let id = db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value");
    let user = id
        .scope(async || {
            let user = app::models::User::query().first_or_fail().await?;
            accepted(user.id).await?;
            Ok(user)
        })
        .await?;

    Ok((id, user))
}

async fn number_of(id: AccountId) -> laravel::Result<String> {
    Ok(Account::query()
        .filter(Account::id.eq(id))
        .first_or_fail()
        .await?
        .number)
}

/// The beginbalans the switch posted, by account number, and what is open per relatie.
async fn opened(vereniging: VerenigingId) -> laravel::Result<(Vec<(String, i64)>, Vec<(Option<String>, i64, i64)>)> {
    check_now().await?;
    let entry = JournalEntry::query().first_or_fail().await?;
    assert!(entry.opening);
    assert_eq!(entry.booked_on, date(2027, 1, 1));
    let mut lines = Vec::new();
    for line in JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry.id))
        .get()
        .await?
    {
        lines.push((number_of(line.account_id).await?, line.amount.get()));
    }
    lines.sort();
    let open = open_lines(vereniging, date(2027, 1, 1))
        .await?
        .into_iter()
        .map(|line| (line.name, line.open.receivable, line.open.payable))
        .collect();

    Ok((lines, open))
}

// NOTE: e-Boekhouden.nl, "Auditfile" (www.e-boekhouden.nl/boekhoudtermen/auditfile, 2026-12-21):
// "Per week (52 weken) of Per maand (12 maanden)", "Versie 2.0 of Versie 3.2". The layout only
// numbers the periods, so both open the first boekjaar with the same saldi and open relaties.
#[laravel::test]
async fn an_e_boekhouden_auditfile_opens_the_first_boekjaar_in_either_layout(app: Application) -> laravel::Result<()> {
    for (name, indeling) in [("Week", Indeling::Week), ("Maand", Indeling::Maand)] {
        let (vereniging, pen) = vereniging(&app, name).await?;
        app.post("/beginbalans/xaf")
            .acting_as(&pen)
            .with_session(session(vereniging))
            .attach(
                "closed[]",
                laravel::http::client::Attachment::from_data(auditfile(indeling).into_bytes(), "2026.xaf"),
            )
            .await
            .assert_redirect_to("/beginbalans");
        app.get("/beginbalans")
            .acting_as(&pen)
            .with_session(session(vereniging))
            .await
            .assert_ok()
            .assert_inertia()
            .equals("xaf.files.0.fiscalYear", "2026")
            .equals("xaf.files.0.kind", "afgesloten")
            .equals("xaf.switchedOn", "2027-01-01")
            .equals("xaf.result", -5_000)
            .has_count("xaf.rows", 6);

        let body = vereniging
            .scope(async || {
                let switch = XafSwitch::query().first_or_fail().await?;
                let mut rows = Vec::new();
                for mapping in switch.mappings().await? {
                    assert!(mapping.account.is_some(), "{} has an RGS match", mapping.acc_id);
                    rows.push(
                        json!({ "id": mapping.id.to_string(), "account": mapping.account.map(|id| id.to_string()) }),
                    );
                }
                Ok(json!({ "rows": rows, "codes": Value::Array(Vec::new()) }))
            })
            .await?;
        confirm(&app, vereniging, &pen, body)
            .await
            .assert_redirect_to("/beginbalans");

        let (lines, open) = vereniging.scope(async || opened(vereniging).await).await?;
        assert_eq!(
            lines,
            [
                ("0500".to_owned(), -52_500),
                ("0590".to_owned(), 5_000),
                ("1100".to_owned(), 52_500),
                ("1200".to_owned(), 3_000),
                ("1400".to_owned(), -8_000),
            ]
        );
        assert_eq!(
            open,
            [
                (Some("Synthetisch Lid Twee".to_owned()), 3_000, 0),
                (Some("Synthetische Drukker".to_owned()), 0, 8_000),
            ]
        );
    }

    Ok(())
}
