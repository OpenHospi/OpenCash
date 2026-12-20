// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reading XAF 3.2, against the structure and the rules its functional specification states
//! ("XML Auditfile Financieel 3.2", 1 September 2017, the struck text of the ODB package 4.0.3's
//! XMLAuditfileXAF_4.0_met_revisie_naar_XAF_3.2.pdf).

use jiff::civil::date;
use opencash_money::Cents;
use opencash_xaf::{AccountKind, ErrorKind, read};

use super::{edit, refused_at};

/// A synthetic XAF 3.2 boekjaar of a vereniging, with the parts e-Boekhouden.nl and SnelStart
/// fill: a debiteur, RGS concepts in the taxonomy, a mixed account, a basic, a btw code, a
/// period, an opening balance and two journals with a kostenplaats and btw on a line.
pub(super) const FILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<auditfile xmlns="http://www.auditfiles.nl/XAF/3.2">
	<header>
		<fiscalYear>2025-2026</fiscalYear>
		<startDate>2025-09-01</startDate>
		<endDate>2026-08-31</endDate>
		<curCode>EUR</curCode>
		<dateCreated>2026-09-15</dateCreated>
		<softwareDesc>Synthetisch pakket</softwareDesc>
		<softwareVersion>1.0</softwareVersion>
	</header>
	<company>
		<companyIdent>A-001</companyIdent>
		<companyName>Studievereniging Voorbeeld</companyName>
		<taxRegistrationCountry>NL</taxRegistrationCountry>
		<taxRegIdent>NL000000000B00</taxRegIdent>
		<streetAddress>
			<streetname>Voorbeeldstraat</streetname>
			<number>1</number>
			<city>Voorbeeld</city>
			<postalCode>9999 ZZ</postalCode>
			<country>NL</country>
		</streetAddress>
		<customersSuppliers>
			<customerSupplier>
				<custSupID>D001</custSupID>
				<custSupName>Synthetisch Lid</custSupName>
				<custSupTp>C</custSupTp>
				<changeInfo>
					<changeDateTime>2025-09-01T10:00:00</changeDateTime>
				</changeInfo>
			</customerSupplier>
		</customersSuppliers>
		<generalLedger>
			<ledgerAccount>
				<accID>0500</accID>
				<accDesc>Algemene reserve</accDesc>
				<accTp>M</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BEivOvrAlr</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>1000</accID>
				<accDesc>Kas</accDesc>
				<accTp>B</accTp>
				<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/10.0/basis/rgs/items/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BLimKasKas</conceptRef>
					</entryPoint>
				</taxonomy>
			</ledgerAccount>
			<ledgerAccount>
				<accID>1100</accID>
				<accDesc>Bank</accDesc>
				<accTp>B</accTp>
			</ledgerAccount>
			<ledgerAccount>
				<accID>1610</accID>
				<accDesc>Te vorderen btw</accDesc>
				<accTp>B</accTp>
			</ledgerAccount>
			<ledgerAccount>
				<accID>4000</accID>
				<accDesc>Activiteiten</accDesc>
				<accTp>P</accTp>
			</ledgerAccount>
			<ledgerAccount>
				<accID>8000</accID>
				<accDesc>Contributie</accDesc>
				<accTp>P</accTp>
				<leadCode>8000</leadCode>
			</ledgerAccount>
			<basics>
				<basic>
					<basicType>02</basicType>
					<basicID>210</basicID>
					<basicDesc>Activiteitencommissie</basicDesc>
				</basic>
			</basics>
		</generalLedger>
		<vatCodes>
			<vatCode>
				<vatID>H</vatID>
				<vatDesc>Voorbelasting hoog</vatDesc>
				<vatToClaimAccID>1610</vatToClaimAccID>
			</vatCode>
		</vatCodes>
		<periods>
			<period>
				<periodNumber>1</periodNumber>
				<startDatePeriod>2025-09-01</startDatePeriod>
				<startTimePeriod>00:00:00</startTimePeriod>
				<endDatePeriod>2025-09-30</endDatePeriod>
			</period>
		</periods>
		<openingBalance>
			<opBalDate>2025-09-01</opBalDate>
			<linesCount>2</linesCount>
			<totalDebit>250.00</totalDebit>
			<totalCredit>250.00</totalCredit>
			<obLine>
				<nr>1</nr>
				<accID>1100</accID>
				<amnt>250.00</amnt>
				<amntTp>D</amntTp>
			</obLine>
			<obLine>
				<nr>2</nr>
				<accID>0500</accID>
				<amnt>250.00</amnt>
				<amntTp>C</amntTp>
			</obLine>
		</openingBalance>
		<transactions>
			<linesCount>5</linesCount>
			<totalDebit>181.00</totalDebit>
			<totalCredit>181.00</totalCredit>
			<journal>
				<jrnID>BNK</jrnID>
				<desc>Bank</desc>
				<jrnTp>B</jrnTp>
				<offsetAccID>1100</offsetAccID>
				<transaction>
					<nr>1</nr>
					<desc>Contributie</desc>
					<periodNumber>1</periodNumber>
					<trDt>2025-09-10</trDt>
					<trLine>
						<nr>1</nr>
						<accID>1100</accID>
						<docRef>BNK-1</docRef>
						<effDate>2025-09-10</effDate>
						<amnt>60.00</amnt>
						<amntTp>D</amntTp>
					</trLine>
					<trLine>
						<nr>2</nr>
						<accID>8000</accID>
						<docRef>BNK-1</docRef>
						<effDate>2025-09-10</effDate>
						<amnt>60.00</amnt>
						<amntTp>C</amntTp>
						<custSupID>D001</custSupID>
					</trLine>
				</transaction>
			</journal>
			<journal>
				<jrnID>MEM</jrnID>
				<desc>Memoriaal</desc>
				<jrnTp>M</jrnTp>
				<transaction>
					<nr>1</nr>
					<desc>Borrel</desc>
					<periodNumber>1</periodNumber>
					<trDt>2025-09-20</trDt>
					<trLine>
						<nr>1</nr>
						<accID>4000</accID>
						<docRef>MEM-1</docRef>
						<effDate>2025-09-20</effDate>
						<desc>Borrel bier</desc>
						<amnt>100.00</amnt>
						<amntTp>D</amntTp>
						<costID>210</costID>
						<projID>01</projID>
						<vat>
							<vatID>H</vatID>
							<vatPerc>21.000</vatPerc>
							<vatAmnt>21.00</vatAmnt>
							<vatAmntTp>D</vatAmntTp>
						</vat>
					</trLine>
					<trLine>
						<nr>2</nr>
						<accID>1610</accID>
						<docRef>MEM-1</docRef>
						<effDate>2025-09-20</effDate>
						<amnt>21.00</amnt>
						<amntTp>D</amntTp>
					</trLine>
					<trLine>
						<nr>3</nr>
						<accID>1000</accID>
						<docRef>MEM-1</docRef>
						<effDate>2025-09-20</effDate>
						<amnt>121.00</amnt>
						<amntTp>C</amntTp>
					</trLine>
				</transaction>
			</journal>
		</transactions>
	</company>
</auditfile>
"#;

/// A journal of jrnTp O that carries the opening balance of [`FILE`] as transactions of period 0.
const OPENING_JOURNAL: &str = "<journal>
				<jrnID>BEG</jrnID>
				<desc>Beginbalans</desc>
				<jrnTp>O</jrnTp>
				<transaction>
					<nr>0</nr>
					<periodNumber>0</periodNumber>
					<trDt>2025-09-01</trDt>
					<trLine>
						<nr>1</nr>
						<accID>1100</accID>
						<docRef>BEG</docRef>
						<effDate>2025-09-01</effDate>
						<amnt>250.00</amnt>
						<amntTp>D</amntTp>
					</trLine>
					<trLine>
						<nr>2</nr>
						<accID>0500</accID>
						<docRef>BEG</docRef>
						<effDate>2025-09-01</effDate>
						<amnt>250.00</amnt>
						<amntTp>C</amntTp>
					</trLine>
				</transaction>
			</journal>
			<journal>
				<jrnID>BNK</jrnID>";

fn cents(value: i64) -> Cents {
    Cents::new(value).unwrap()
}

/// [`FILE`] with its opening balance as a journal of period 0 instead of `openingBalance`.
fn opening_in_transactions() -> String {
    let start = FILE.find("<openingBalance>").unwrap();
    let end = FILE.find("<transactions>").unwrap();
    let xml = format!("{}{}", &FILE[..start], &FILE[end..]);
    let xml = edit(&xml, "<journal>\n\t\t\t\t<jrnID>BNK</jrnID>", OPENING_JOURNAL);
    let xml = edit(&xml, "<linesCount>5</linesCount>", "<linesCount>7</linesCount>");
    let xml = edit(
        &xml,
        "<totalDebit>181.00</totalDebit>",
        "<totalDebit>431.00</totalDebit>",
    );
    edit(
        &xml,
        "<totalCredit>181.00</totalCredit>",
        "<totalCredit>431.00</totalCredit>",
    )
}

#[test]
fn reads_a_3_2_file() {
    let imported = read(FILE.as_bytes()).unwrap();

    assert_eq!(imported.fiscal_year, "2025-2026");
    assert_eq!(imported.starts_on, date(2025, 9, 1));
    assert_eq!(imported.ends_on, date(2026, 8, 31));
    assert_eq!(imported.rgs_version, None);
    assert_eq!(imported.company_name, "Studievereniging Voorbeeld");
    let accounts: Vec<_> = imported
        .accounts
        .iter()
        .map(|account| (account.id.as_str(), account.kind, account.rgs_code.as_deref()))
        .collect();
    assert_eq!(
        accounts,
        [
            ("0500", AccountKind::Balance, Some("BEivOvrAlr")),
            ("1000", AccountKind::Balance, Some("BLimKasKas")),
            ("1100", AccountKind::Balance, None),
            ("1610", AccountKind::Balance, None),
            ("4000", AccountKind::ProfitAndLoss, None),
            // NOTE: XAF 3.2 (2017), leadCode: "Dit element NIET gebruiken voor RGS".
            ("8000", AccountKind::ProfitAndLoss, None),
        ]
    );
    let opening: Vec<_> = imported
        .opening
        .iter()
        .map(|line| (line.account.as_str(), line.cents))
        .collect();
    assert_eq!(opening, [("1100", cents(25_000)), ("0500", cents(-25_000))]);
    let movements: Vec<_> = imported
        .movements
        .iter()
        .map(|line| (line.account.as_str(), line.cents))
        .collect();
    assert_eq!(
        movements,
        [
            ("1000", cents(-12_100)),
            ("1100", cents(6_000)),
            ("1610", cents(2_100)),
            ("4000", cents(10_000)),
            ("8000", cents(-6_000)),
        ]
    );
    assert_eq!(imported.history.len(), 5);
    let borrel = &imported.history[2];
    assert_eq!((borrel.journal.as_str(), borrel.transaction.as_str()), ("MEM", "1"));
    assert_eq!(borrel.description, "Borrel bier");
    assert_eq!(borrel.cost.as_deref(), Some("210"));
    assert_eq!(borrel.project.as_deref(), Some("01"));
    assert_eq!(borrel.vat.as_deref(), Some("H"));
    assert_eq!(imported.history[3].vat.as_deref(), Some("H"));
    assert_eq!(imported.history[4].description, "Borrel");
}

#[test]
fn reads_an_opening_balance_carried_as_transactions_of_period_zero() {
    let imported = read(opening_in_transactions().as_bytes()).unwrap();
    let expected = read(FILE.as_bytes()).unwrap();

    assert_eq!(imported.opening, expected.opening);
    assert_eq!(imported.movements, expected.movements);
    assert_eq!(imported.history, expected.history);
}

#[test]
fn refuses_an_opening_balance_given_twice() {
    // NOTE: XAF 3.2 (2017), openingBalance: "OF onder het element openingsbalans of onder
    // transactions".
    let xml = edit(
        &opening_in_transactions(),
        "<transactions>",
        "<openingBalance>
			<opBalDate>2025-09-01</opBalDate>
			<linesCount>0</linesCount>
			<totalDebit>0</totalDebit>
			<totalCredit>0</totalCredit>
		</openingBalance>
		<transactions>",
    );

    refused_at(&xml, ErrorKind::SecondOpeningBalance, "journal[1]/transaction");
}

#[test]
fn reads_period_zero_as_an_ordinary_period_in_4_0() {
    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, openingBalance: XAF 4.0 carries the opening balance
    // only under openingBalance, so a 4.0 transaction of period 0 is a mutation.
    let xml = edit(
        &super::ODB_TEST,
        "<periodNumber>1</periodNumber>\n\t\t\t\t\t<trDt>",
        "<periodNumber>0</periodNumber>\n\t\t\t\t\t<trDt>",
    );

    assert!(!read(xml.as_bytes()).unwrap().history.is_empty());
}

#[test]
fn refuses_an_element_of_4_0_in_a_3_2_file() {
    let xml = edit(FILE, "<leadCode>8000</leadCode>", "<RGScode>WOmzNopOni</RGScode>");

    refused_at(
        &xml,
        ErrorKind::UnexpectedElement("RGScode".into()),
        "ledgerAccount[6]/RGScode",
    );
}

#[test]
fn refuses_an_element_in_the_namespace_of_4_0() {
    let xml = edit(
        FILE,
        "<softwareDesc>",
        "<softwareDesc xmlns=\"http://www.odb.belastingdienst.nl/Belastingdienst/BCPP/1.1/structures/XmlauditfileXAF_4.0\">",
    );

    refused_at(&xml, ErrorKind::Namespace, "header/softwareDesc");
}

#[test]
fn refuses_a_missing_required_element() {
    // NOTE: XAF 3.2 (2017): dateCreated and the docRef and effDate of a trLine are "V".
    let xml = edit(FILE, "<dateCreated>2026-09-15</dateCreated>", "");
    refused_at(
        &xml,
        ErrorKind::MissingElement("dateCreated".into()),
        "auditfile/header",
    );

    let xml = edit(FILE, "<docRef>BNK-1</docRef>", "");
    refused_at(
        &xml,
        ErrorKind::MissingElement("docRef".into()),
        "transaction/trLine[1]",
    );
}

#[test]
fn refuses_an_element_out_of_order() {
    let xml = edit(
        FILE,
        "<curCode>EUR</curCode>\n\t\t<dateCreated>2026-09-15</dateCreated>",
        "<dateCreated>2026-09-15</dateCreated>\n\t\t<curCode>EUR</curCode>",
    );

    refused_at(&xml, ErrorKind::MissingElement("curCode".into()), "auditfile/header");
}

#[test]
fn refuses_a_value_outside_its_code_list() {
    for (from, to, kind) in [
        ("<accTp>P</accTp>", "<accTp>X</accTp>", "code list Accounttype"),
        ("<jrnTp>B</jrnTp>", "<jrnTp>Q</jrnTp>", "code list Journal type"),
        (
            "<basicType>02</basicType>",
            "<basicType>99</basicType>",
            "code list Basic Type",
        ),
        (
            "<custSupTp>C</custSupTp>",
            "<custSupTp>X</custSupTp>",
            "code list Customer Supplier Code",
        ),
        ("<amntTp>D</amntTp>", "<amntTp>d</amntTp>", "code list DebitCredit"),
    ] {
        let error = super::refusal(&edit(FILE, from, to));

        assert_eq!(error.kind, ErrorKind::InvalidValue(kind.into()), "{to}");
    }
}

#[test]
fn takes_an_opening_balance_journal() {
    assert!(read(edit(FILE, "<jrnTp>M</jrnTp>", "<jrnTp>O</jrnTp>").as_bytes()).is_ok());
}

#[test]
fn holds_the_length_restrictions_of_2017() {
    // NOTE: XAF 3.2 (2017), accDesc an..999: "Nadere specificatie 2017: Lengte restrictie van 255
    // hanteren"; vatDesc "100".
    let at_limit = edit(
        FILE,
        "<accDesc>Kas</accDesc>",
        &format!("<accDesc>{}</accDesc>", "k".repeat(255)),
    );
    assert!(read(at_limit.as_bytes()).is_ok());

    let over = edit(
        FILE,
        "<accDesc>Kas</accDesc>",
        &format!("<accDesc>{}</accDesc>", "k".repeat(256)),
    );
    refused_at(
        &over,
        ErrorKind::InvalidValue("an..255".into()),
        "ledgerAccount[2]/accDesc",
    );

    let over = edit(
        FILE,
        "<vatDesc>Voorbelasting hoog</vatDesc>",
        &format!("<vatDesc>{}</vatDesc>", "v".repeat(101)),
    );
    refused_at(&over, ErrorKind::InvalidValue("an..100".into()), "vatCode/vatDesc");
}

#[test]
fn refuses_a_code_with_digits_where_letters_are_asked() {
    let xml = edit(FILE, "<country>NL</country>", "<country>N1</country>");

    refused_at(&xml, ErrorKind::InvalidValue("a2".into()), "streetAddress/country");
}

#[test]
fn refuses_a_time_that_is_no_w3c_time() {
    let xml = edit(
        FILE,
        "<startTimePeriod>00:00:00</startTimePeriod>",
        "<startTimePeriod>24:00:00</startTimePeriod>",
    );

    refused_at(&xml, ErrorKind::InvalidValue("n..14".into()), "period/startTimePeriod");
}

#[test]
fn refuses_an_amount_with_more_than_two_decimals() {
    let xml = edit(FILE, "<amnt>60.00</amnt>", "<amnt>60.001</amnt>");

    refused_at(&xml, ErrorKind::InvalidValue("n..20,2".into()), "trLine[1]/amnt");
}

#[test]
fn reads_the_side_of_a_mixed_account_from_its_rgs_code() {
    // NOTE: XAF 3.2 (2017), accTp: code list Accounttype holds M, Mixed.
    let result = edit(
        FILE,
        "<accTp>P</accTp>\n\t\t\t\t<leadCode>",
        "<accTp>M</accTp>\n\t\t\t\t<leadCode>",
    );
    let result = edit(
        &result,
        "<leadCode>8000</leadCode>",
        "<taxonomy>
					<taxoRef>http://www.nltaxonomie.nl/rgs/nt11/rgs/20160919.a/dictionary/rekeningen</taxoRef>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>WOmzNopOni</conceptRef>
					</entryPoint>
				</taxonomy>",
    );

    let contributie = read(result.as_bytes()).unwrap().accounts.pop().unwrap();

    assert_eq!(contributie.kind, AccountKind::ProfitAndLoss);
    assert_eq!(contributie.rgs_code.as_deref(), Some("WOmzNopOni"));
}

#[test]
fn refuses_a_mixed_account_without_an_rgs_code() {
    let xml = edit(
        FILE,
        "<accTp>P</accTp>\n\t\t\t\t<leadCode>",
        "<accTp>M</accTp>\n\t\t\t\t<leadCode>",
    );

    refused_at(&xml, ErrorKind::MixedAccount, "ledgerAccount[6]/accTp");
}

#[test]
fn reads_an_rgs_code_only_from_an_rgs_taxonomy_that_names_one_concept() {
    let other = edit(
        FILE,
        "http://www.nltaxonomie.nl/rgs/10.0/basis/rgs/items/rekeningen",
        "http://www.example.org/taxonomie",
    );
    assert_eq!(read(other.as_bytes()).unwrap().accounts[1].rgs_code, None);

    let two = edit(
        FILE,
        "<conceptRef>BLimKasKas</conceptRef>\n\t\t\t\t\t</entryPoint>",
        "<conceptRef>BLimKasKas</conceptRef>\n\t\t\t\t\t</entryPoint>
					<entryPoint>
						<entryPointRef>rgs</entryPointRef>
						<conceptRef>BLimKasKlk</conceptRef>
					</entryPoint>",
    );
    assert_eq!(read(two.as_bytes()).unwrap().accounts[1].rgs_code, None);
}

#[test]
fn refuses_a_journal_id_twice() {
    let xml = edit(FILE, "<jrnID>MEM</jrnID>", "<jrnID>BNK</jrnID>");

    refused_at(&xml, ErrorKind::Duplicate, "journal[2]/jrnID");
}

#[test]
fn refuses_totals_and_transactions_that_do_not_hold() {
    // NOTE: XAF 3.2 (2017), transactions: totalDebit "Totaal bedrag van de debet bedragen in
    // transactie regels"; BW 2:10 lid 1 and double entry balance each transaction.
    let xml = edit(
        FILE,
        "<totalDebit>181.00</totalDebit>",
        "<totalDebit>181.01</totalDebit>",
    );
    refused_at(&xml, ErrorKind::TotalMismatch, "transactions/totalDebit");

    let xml = edit(FILE, "<amnt>121.00</amnt>", "<amnt>120.00</amnt>");
    let xml = edit(
        &xml,
        "<totalCredit>181.00</totalCredit>",
        "<totalCredit>180.00</totalCredit>",
    );
    refused_at(&xml, ErrorKind::TransactionUnbalanced, "journal[2]/transaction");

    let xml = edit(
        FILE,
        "<totalCredit>250.00</totalCredit>",
        "<totalCredit>250.01</totalCredit>",
    );
    refused_at(&xml, ErrorKind::TotalMismatch, "openingBalance/totalCredit");
}

#[test]
fn refuses_an_account_the_general_ledger_does_not_define() {
    let xml = edit(
        FILE,
        "<accID>1610</accID>\n\t\t\t\t\t\t<docRef>",
        "<accID>1620</accID>\n\t\t\t\t\t\t<docRef>",
    );

    refused_at(&xml, ErrorKind::UnknownAccount, "trLine[2]/accID");
}

#[test]
fn refuses_another_currency() {
    let xml = edit(FILE, "<curCode>EUR</curCode>", "<curCode>USD</curCode>");

    refused_at(&xml, ErrorKind::Currency, "header/curCode");
}

/// [`FILE`] whose relatie D001 has an IBAN and owes the 250.00 of `1100` at the start.
fn with_open_items() -> String {
    let xml = edit(
        FILE,
        "\t\t\t\t<changeInfo>\n\t\t\t\t\t<changeDateTime>2025-09-01T10:00:00</changeDateTime>",
        "\t\t\t\t<bankAccount>\n\t\t\t\t\t<bankAccNr>NL05TEST0417164300</bankAccNr>\n\t\t\t\t</bankAccount>\n\t\t\t\t<changeInfo>\n\t\t\t\t\t<changeDateTime>2025-09-01T10:00:00</changeDateTime>",
    );
    edit(
        &xml,
        "\t\t</openingBalance>",
        "\t\t\t<obSubledgers>
				<obSubledger>
					<sbType>CU</sbType>
					<linesCount>1</linesCount>
					<totalDebit>250.00</totalDebit>
					<totalCredit>0.00</totalCredit>
					<obSbLine>
						<nr>1</nr>
						<obLineNr>1</obLineNr>
						<amnt>250.00</amnt>
						<amntTp>D</amntTp>
						<custSupID>D001</custSupID>
					</obSbLine>
				</obSubledger>
			</obSubledgers>
		</openingBalance>",
    )
}

#[test]
fn reads_the_open_items_of_a_relatie_from_the_subledger() {
    // NOTE: XAF 3.2 (2017) obSbLine: obLineNr names the obLine, and so the account, of the line.
    let imported = read(with_open_items().as_bytes()).unwrap();

    let relatie = &imported.relaties[0];
    assert_eq!(
        (relatie.id.as_str(), relatie.name.as_deref()),
        ("D001", Some("Synthetisch Lid"))
    );
    assert_eq!(relatie.bank_account.as_deref(), Some("NL05TEST0417164300"));
    let opening: Vec<_> = imported
        .relatie_opening
        .iter()
        .map(|line| (line.relatie.as_str(), line.account.as_deref(), line.cents))
        .collect();
    assert_eq!(opening, [("D001", Some("1100"), cents(25_000))]);
    assert_eq!(imported.history[1].relatie.as_deref(), Some("D001"));
    assert_eq!(imported.history[0].relatie, None);
}

#[test]
fn reads_the_relatie_of_an_opening_line_of_period_zero() {
    let xml = edit(
        &opening_in_transactions(),
        "<amnt>250.00</amnt>\n\t\t\t\t\t\t<amntTp>D</amntTp>",
        "<amnt>250.00</amnt>\n\t\t\t\t\t\t<amntTp>D</amntTp>\n\t\t\t\t\t\t<custSupID>D001</custSupID>",
    );

    let imported = read(xml.as_bytes()).unwrap();

    let opening: Vec<_> = imported
        .relatie_opening
        .iter()
        .map(|line| (line.relatie.as_str(), line.account.as_deref(), line.cents))
        .collect();
    assert_eq!(opening, [("D001", Some("1100"), cents(25_000))]);
}

#[test]
fn refuses_a_subledger_line_of_no_opening_line() {
    let xml = edit(&with_open_items(), "<obLineNr>1</obLineNr>", "<obLineNr>9</obLineNr>");

    refused_at(&xml, ErrorKind::UnknownOpeningLine, "obSbLine/obLineNr");
}

#[test]
fn refuses_a_subledger_whose_totals_differ_from_its_lines() {
    // NOTE: XAF 3.2 (2017) obSubledger: linesCount, totalDebit and totalCredit state its lines.
    let xml = edit(
        &with_open_items(),
        "<totalDebit>250.00</totalDebit>\n\t\t\t\t\t<totalCredit>0.00</totalCredit>",
        "<totalDebit>200.00</totalDebit>\n\t\t\t\t\t<totalCredit>0.00</totalCredit>",
    );
    refused_at(&xml, ErrorKind::TotalMismatch, "obSubledger/totalDebit");

    let xml = edit(
        &with_open_items(),
        "<linesCount>1</linesCount>\n\t\t\t\t\t<totalDebit>250.00",
        "<linesCount>2</linesCount>\n\t\t\t\t\t<totalDebit>250.00",
    );
    refused_at(&xml, ErrorKind::TotalMismatch, "obSubledger/linesCount");
}
