// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties a switch carries over from the XAF: only those with an open saldo on the switch
//! date, with their open items (#1181).

use app::models::relatie::{last_relaties, open_lines};
use app::models::xaf_switch::XafLine;
use app::models::{
    AuditAction, AuditRecord, BtwPlicht, BtwStatus, Grant, JournalLine, Kostenplaats, Relatie, RelatieForm,
    RelatieKind, XafSwitch,
};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_bank::Iban;
use serde_json::{Value, json};

use super::database::check_now;
use super::retention::run_on;
use super::verenigingen::{give_role, member, vereniging};
use super::xaf_import::{confirm, current, get, prop, proposed, session, switch, with_vat};

/// A synthetic XAF 3.2 file of boekjaar 2026-2027 up to the switch on 2027-01-01. The beginbalans
/// has D001 owing 100.00 and D002 50.00 on Debiteuren, and the vereniging owing C001 80.00. D002
/// pays, D003 is invoiced 30.00 and D001 pays 40.00; D004 has nothing.
const LOPEND: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<auditfile xmlns="http://www.auditfiles.nl/XAF/3.2">
	<header>
		<fiscalYear>2026-2027</fiscalYear>
		<startDate>2026-09-01</startDate>
		<endDate>2027-08-31</endDate>
		<curCode>EUR</curCode>
		<dateCreated>2027-01-02</dateCreated>
		<softwareDesc>Pakket</softwareDesc>
		<softwareVersion>1</softwareVersion>
	</header>
	<company>
		<companyName>Studievereniging Voorbeeld</companyName>
		<taxRegistrationCountry>NL</taxRegistrationCountry>
		<taxRegIdent></taxRegIdent>
		<customersSuppliers>
			<customerSupplier><custSupID>C001</custSupID><custSupName>Synthetische Drukker</custSupName><custSupTp>S</custSupTp><bankAccount><bankAccNr>NL05TEST0417164300</bankAccNr></bankAccount></customerSupplier>
			<customerSupplier><custSupID>D001</custSupID><custSupName>Synthetisch Lid Een</custSupName><custSupTp>C</custSupTp></customerSupplier>
			<customerSupplier><custSupID>D002</custSupID><custSupName>Synthetisch Lid Twee</custSupName><custSupTp>C</custSupTp></customerSupplier>
			<customerSupplier><custSupID>D003</custSupID><custSupTp>C</custSupTp></customerSupplier>
			<customerSupplier><custSupID>D004</custSupID><custSupName>Synthetisch Lid Vier</custSupName><custSupTp>C</custSupTp></customerSupplier>
		</customersSuppliers>
		<generalLedger>
			<ledgerAccount><accID>0500</accID><accDesc>Algemene reserve</accDesc><accTp>B</accTp><taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>BEivOvrAlr</conceptRef></entryPoint></taxonomy></ledgerAccount>
			<ledgerAccount><accID>1100</accID><accDesc>Bank</accDesc><accTp>B</accTp><taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>BLimBanRba</conceptRef></entryPoint></taxonomy></ledgerAccount>
			<ledgerAccount><accID>1300</accID><accDesc>Debiteuren</accDesc><accTp>B</accTp><taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>BVorDebHad</conceptRef></entryPoint></taxonomy></ledgerAccount>
			<ledgerAccount><accID>1400</accID><accDesc>Crediteuren</accDesc><accTp>B</accTp><taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>BSchCreHac</conceptRef></entryPoint></taxonomy></ledgerAccount>
			<ledgerAccount><accID>8000</accID><accDesc>Contributie</accDesc><accTp>P</accTp><taxonomy><taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef><entryPoint><entryPointRef>rgs</entryPointRef><conceptRef>WOvbSgbBvlBvl</conceptRef></entryPoint></taxonomy></ledgerAccount>
		</generalLedger>
		<openingBalance>
			<opBalDate>2026-09-01</opBalDate>
			<linesCount>4</linesCount>
			<totalDebit>650.00</totalDebit>
			<totalCredit>650.00</totalCredit>
			<obLine><nr>1</nr><accID>1100</accID><amnt>500.00</amnt><amntTp>D</amntTp></obLine>
			<obLine><nr>2</nr><accID>1300</accID><amnt>150.00</amnt><amntTp>D</amntTp></obLine>
			<obLine><nr>3</nr><accID>1400</accID><amnt>80.00</amnt><amntTp>C</amntTp></obLine>
			<obLine><nr>4</nr><accID>0500</accID><amnt>570.00</amnt><amntTp>C</amntTp></obLine>
			<obSubledgers>
				<obSubledger>
					<sbType>CU</sbType>
					<linesCount>2</linesCount>
					<totalDebit>150.00</totalDebit>
					<totalCredit>0.00</totalCredit>
					<obSbLine><nr>1</nr><obLineNr>2</obLineNr><amnt>100.00</amnt><amntTp>D</amntTp><custSupID>D001</custSupID></obSbLine>
					<obSbLine><nr>2</nr><obLineNr>2</obLineNr><amnt>50.00</amnt><amntTp>D</amntTp><custSupID>D002</custSupID></obSbLine>
				</obSubledger>
				<obSubledger>
					<sbType>SU</sbType>
					<linesCount>1</linesCount>
					<totalDebit>0.00</totalDebit>
					<totalCredit>80.00</totalCredit>
					<obSbLine><nr>1</nr><obLineNr>3</obLineNr><amnt>80.00</amnt><amntTp>C</amntTp><custSupID>C001</custSupID></obSbLine>
				</obSubledger>
			</obSubledgers>
		</openingBalance>
		<transactions>
			<linesCount>6</linesCount>
			<totalDebit>120.00</totalDebit>
			<totalCredit>120.00</totalCredit>
			<journal>
				<jrnID>MEM</jrnID>
				<desc>Memoriaal</desc>
				<jrnTp>M</jrnTp>
				<transaction>
					<nr>1</nr>
					<desc>Betaling D002</desc>
					<periodNumber>2</periodNumber>
					<trDt>2026-10-01</trDt>
					<trLine><nr>1</nr><accID>1100</accID><docRef>1</docRef><effDate>2026-10-01</effDate><amnt>50.00</amnt><amntTp>D</amntTp></trLine>
					<trLine><nr>2</nr><accID>1300</accID><docRef>1</docRef><effDate>2026-10-01</effDate><amnt>50.00</amnt><amntTp>C</amntTp><custSupID>D002</custSupID></trLine>
				</transaction>
				<transaction>
					<nr>2</nr>
					<desc>Contributie D003</desc>
					<periodNumber>3</periodNumber>
					<trDt>2026-11-01</trDt>
					<trLine><nr>1</nr><accID>1300</accID><docRef>2</docRef><effDate>2026-11-01</effDate><amnt>30.00</amnt><amntTp>D</amntTp><custSupID>D003</custSupID></trLine>
					<trLine><nr>2</nr><accID>8000</accID><docRef>2</docRef><effDate>2026-11-01</effDate><amnt>30.00</amnt><amntTp>C</amntTp><custSupID>D003</custSupID></trLine>
				</transaction>
				<transaction>
					<nr>3</nr>
					<desc>Betaling D001</desc>
					<periodNumber>4</periodNumber>
					<trDt>2026-12-01</trDt>
					<trLine><nr>1</nr><accID>1100</accID><docRef>3</docRef><effDate>2026-12-01</effDate><amnt>40.00</amnt><amntTp>D</amntTp></trLine>
					<trLine><nr>2</nr><accID>1300</accID><docRef>3</docRef><effDate>2026-12-01</effDate><amnt>40.00</amnt><amntTp>C</amntTp><custSupID>D001</custSupID></trLine>
				</transaction>
			</journal>
		</transactions>
	</company>
</auditfile>
"#;

/// The mapping OpenCash proposes, with the file's own RGS code for an account it has no match for.
async fn mapping() -> laravel::Result<Value> {
    let switch = XafSwitch::query().first_or_fail().await?;
    let mut rows = Vec::new();
    for mapping in switch.mappings().await? {
        rows.push(json!({
            "id": mapping.id.to_string(),
            "account": mapping.account.map(|id| id.to_string()),
            "rgs_code": mapping.account.is_none().then_some(mapping.rgs_code),
        }));
    }

    Ok(json!({ "rows": rows, "codes": [] }))
}

/// Names and open items per relatie on the switch date, as the ALV list shows them.
async fn open_on_switch() -> laravel::Result<Vec<(Option<String>, i64, i64)>> {
    let vereniging = XafSwitch::query().first_or_fail().await?.vereniging_id;
    Ok(open_lines(vereniging, date(2027, 1, 1))
        .await?
        .into_iter()
        .map(|line| (line.name, line.open.receivable, line.open.payable))
        .collect())
}

// NOTE: #1181 (owner, 2026-12-20): only relaties with an open saldo on the switch date come over,
// with their open items, so Debiteuren and Crediteuren agree from day one (AVG art. 5 lid 1 onder c).
#[laravel::test]
async fn only_the_relaties_with_an_open_saldo_on_the_switch_date_come_over(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let bestuur = a
        .scope(async || {
            let user = member("bestuur").await?;
            give_role(&pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;

    switch(&app, a, &pen, None, LOPEND.as_bytes().to_vec(), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(mapping).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");
    a.scope(check_now).await?;

    let d001 = a
        .scope(async || {
            assert_eq!(
                open_on_switch().await?,
                [
                    (Some("D003".to_owned()), 3_000, 0),
                    (Some("Synthetisch Lid Een".to_owned()), 6_000, 0),
                    (Some("Synthetische Drukker".to_owned()), 0, 8_000),
                ]
            );
            let relaties = Relatie::query().order_by(Relatie::id).get().await?;
            assert_eq!(relaties.len(), 3);
            let mut found = Vec::new();
            for relatie in &relaties {
                found.push((
                    relatie.decrypt_name().await?,
                    relatie.kind,
                    relatie.decrypt_iban().await?,
                ));
            }
            found.sort_by(|left, right| left.0.cmp(&right.0));
            assert_eq!(
                found,
                [
                    ("D003".to_owned(), RelatieKind::Overig, None),
                    ("Synthetisch Lid Een".to_owned(), RelatieKind::Overig, None),
                    (
                        "Synthetische Drukker".to_owned(),
                        RelatieKind::Leverancier,
                        Some("NL05TEST0417164300".to_owned())
                    ),
                ]
            );
            let added = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::RelatieAdded))
                .count()
                .await?;
            assert_eq!(added, 3);

            let mut opening: Vec<i64> = JournalLine::query()
                .filter(!JournalLine::relatie_id.is_null())
                .get()
                .await?
                .into_iter()
                .map(|line| line.amount.get())
                .collect();
            opening.sort_unstable();
            assert_eq!(opening, [-8_000, 10_000]);
            let named = XafLine::query().filter(!XafLine::relatie_id.is_null()).count().await?;
            assert_eq!(named, 2, "the lines of D003 and D001; D002 settled");

            let mut d001 = None;
            for relatie in &relaties {
                if relatie.decrypt_name().await? == "Synthetisch Lid Een" {
                    d001 = Some(relatie.id);
                }
            }
            Ok(d001.expect("D001 came over"))
        })
        .await?;

    let page = get(&app, &format!("/relaties/{d001}"), a, &bestuur).await;
    let lines = prop(&page, "lines");
    assert_eq!(lines.as_array().map(Vec::len), Some(2), "{lines}");
    assert_eq!(lines[0]["cents"], 10_000);
    assert_eq!(lines[1]["entry"], Value::Null);
    assert_eq!(lines[1]["description"], "Betaling D001");
    assert_eq!(lines[1]["cents"], -4_000);

    get(&app, &format!("/relaties/{d001}"), b, &pen_b)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_relatie_whose_iban_the_vereniging_knows_keeps_its_open_items(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let known = a
        .scope(async || {
            let iban = Iban::parse("NL05TEST0417164300").expect("a synthetic IBAN");
            let form = RelatieForm {
                name: "Drukkerij",
                kind: RelatieKind::Leverancier,
                iban: Some(&iban),
            };
            Ok(Relatie::add(&pen, form).await?.id)
        })
        .await?;

    switch(&app, a, &pen, None, LOPEND.as_bytes().to_vec(), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(mapping).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");

    a.scope(async || {
        check_now().await?;
        assert_eq!(Relatie::query().count().await?, 3);
        let drukker = JournalLine::query()
            .filter(JournalLine::relatie_id.eq(known))
            .get()
            .await?;
        assert_eq!(drukker.len(), 1);
        assert_eq!(drukker[0].amount.get(), -8_000);
        Ok(())
    })
    .await
}

// NOTE: XMLAuditfileFinancieel_4.0_FunHie customerSupplier: opBalDesc and opBalTp give what a
// relatie has open at the start, without an account.
#[laravel::test]
async fn an_opening_of_4_0_goes_on_the_one_account_of_its_side(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || {
        BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
        Kostenplaats::add(&pen, 210, "Acie").await.map(drop)
    })
    .await?;
    let xml = String::from_utf8(with_vat(&current())).expect("UTF-8");
    let customer = "<customersSuppliers><customerSupplier><custSupID>S01</custSupID>\
        <custSupName>Synthetische Leverancier</custSupName><custSupTp>S</custSupTp>\
        <opBalDesc>30.00</opBalDesc><opBalTp>C</opBalTp></customerSupplier>\
        <customerSupplier><custSupID>S02</custSupID><custSupTp>S</custSupTp>\
        <opBalDesc>0.00</opBalDesc><opBalTp>C</opBalTp></customerSupplier></customersSuppliers><generalLedger>";
    assert!(xml.contains("<generalLedger>"));
    let xml = xml.replacen("<generalLedger>", customer, 1);

    switch(&app, a, &pen, None, xml.into_bytes(), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(async || proposed(None).await).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");

    a.scope(async || {
        check_now().await?;
        assert_eq!(
            open_on_switch().await?,
            [(Some("Synthetische Leverancier".to_owned()), 0, 3_000)]
        );
        assert_eq!(Relatie::query().count().await?, 1);
        Ok(())
    })
    .await
}

// NOTE: AVG art. 5 lid 1 onder e: a carried relatie keeps its name only while a line needs it, so it
// goes with the first boekjaar when that boekjaar's retention ends (docs/ARCHITECTURE.md 4.11).
#[laravel::test]
async fn a_carried_relatie_goes_with_the_boekjaar_of_its_lines(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switch(&app, a, &pen, None, LOPEND.as_bytes().to_vec(), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(mapping).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");
    assert_eq!(a.scope(async || Relatie::query().count().await).await?, 3);

    let _queue = queue::fake();
    for on in [
        date(2035, 5, 31),
        date(2035, 7, 31),
        date(2035, 8, 24),
        date(2035, 9, 1),
    ] {
        run_on(&app, on).await?;
    }

    a.scope(async || {
        assert!(!XafLine::query().exists().await?);
        assert_eq!(Relatie::query().count().await?, 0, "D003 named only XAF lines");
        Ok(())
    })
    .await
}

/// [`LOPEND`] with the payment of D001 before the invoice of D003, so the last history line on
/// Debiteuren names D003 while the beginbalans names D001.
fn d003_last() -> String {
    let first = LOPEND
        .find("\t\t\t\t<transaction>\n\t\t\t\t\t<nr>2</nr>")
        .expect("transaction 2");
    let second = LOPEND
        .find("\t\t\t\t<transaction>\n\t\t\t\t\t<nr>3</nr>")
        .expect("transaction 3");
    let end = LOPEND.find("\t\t\t</journal>").expect("the journal end");
    format!(
        "{}{}{}{}",
        &LOPEND[..first],
        &LOPEND[second..end],
        &LOPEND[first..second],
        &LOPEND[end..]
    )
}

#[laravel::test]
async fn a_booking_proposes_the_relatie_of_the_last_history_line_until_one_is_booked(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    switch(&app, a, &pen, None, d003_last().into_bytes(), "2027-01-01")
        .await
        .assert_redirect_to("/beginbalans");
    let body = a.scope(mapping).await?;
    confirm(&app, a, &pen, body).await.assert_redirect_to("/beginbalans");

    let (debiteuren, d001, d003) = a
        .scope(async || {
            let d003 = XafLine::query()
                .filter(!XafLine::relatie_id.is_null())
                .order_by(XafLine::id.desc())
                .first_or_fail()
                .await?;
            let d001 = JournalLine::query()
                .filter(
                    !JournalLine::relatie_id.is_null() & JournalLine::account_id.eq(d003.account_id.expect("mapped")),
                )
                .first_or_fail()
                .await?;
            Ok((
                d001.account_id,
                d001.relatie_id.expect("named"),
                d003.relatie_id.expect("named"),
            ))
        })
        .await?;
    assert_ne!(d001, d003);
    let proposed = a.scope(async || last_relaties(a).await).await?;
    assert_eq!(proposed.get(&debiteuren), Some(&d003));

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({
            "kind": "memoriaal",
            "date": "2027-01-05",
            "description": "Correctie",
            "lines": [
                { "account": debiteuren, "debit": "1000", "relatie": d001.to_string() },
                { "account": debiteuren, "credit": "1000", "relatie": d001.to_string() },
            ],
        }))
        .await
        .assert_redirect_to("/boekingen");
    let proposed = a.scope(async || last_relaties(a).await).await?;
    assert_eq!(proposed.get(&debiteuren), Some(&d001));
    Ok(())
}
