// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bank profiles: synthetic files built to each bank's format
//! description read correctly.

use opencash_bank::{AccountNumber, BalanceKind, Camt053Version, ErrorKind, LineKey, Page};

use crate::{edit, read, refused_at};

const ABN_DAILY: &str = include_str!("../fixtures/profiles/abn-amro/daily.xml");
const ABN_EMPTY: &str = include_str!("../fixtures/profiles/abn-amro/empty-day.xml");
const ABN_PAGES: [&str; 3] = [
    include_str!("../fixtures/profiles/abn-amro/page-1.xml"),
    include_str!("../fixtures/profiles/abn-amro/page-2.xml"),
    include_str!("../fixtures/profiles/abn-amro/page-3.xml"),
];
const RABOBANK: &str = include_str!("../fixtures/profiles/rabobank/daily.xml");
const ING_V02: &str = include_str!("../fixtures/profiles/ing/v02-daily.xml");
const ING_V08: &str = include_str!("../fixtures/profiles/ing/v08-daily.xml");
const ASN: &str = include_str!("../fixtures/profiles/volksbank/asn-daily.xml");
const SNS: &str = include_str!("../fixtures/profiles/volksbank/sns-multi-account.xml");
const REGIOBANK: &str = include_str!("../fixtures/profiles/volksbank/regiobank-daily.xml");
const TRIODOS: &str = include_str!("../fixtures/profiles/triodos/daily.xml");

fn proprietary_codes(xml: &str) -> Vec<String> {
    read(xml).statements[0]
        .transactions
        .iter()
        .map(|t| t.code.proprietary.as_ref().map_or_else(String::new, |p| p.code.clone()))
        .collect()
}

#[test]
fn abn_amro_reads_every_case_of_its_sample_list() {
    // NOTE: the cases of the ABN AMRO sample file (2013-10-30) with the mutation
    // codes of addendum v1.5 Annex A.
    assert_eq!(
        proprietary_codes(ABN_DAILY),
        [
            "N196", "N654", "N946", "N946", "N944", "N658", "N655", "N652", "N248", "N247", "N247", "N246", "N245", ""
        ]
    );
    let lines = &read(ABN_DAILY).statements[0].transactions;
    let acceptgiro = &lines[3];
    assert_eq!((acceptgiro.batches[0].count, acceptgiro.payments.len()), (Some(2), 2));
    assert_eq!(
        lines[2].payments[0].remittance.structured[0].reference,
        "1234567890123456"
    );
    let salary = &lines[7];
    assert_eq!((salary.batches[0].count, salary.payments.len()), (Some(2), 0));
    let collection = &lines[9];
    assert_eq!(collection.payments.len(), 3);
    assert!(lines[10].payments.is_empty(), "a direct debit batch without details");
    let (reject, refund) = (&lines[11], &lines[12]);
    assert!(reject.reversal && refund.reversal);
    assert_eq!(reject.payments[0].return_reason.as_deref(), Some("MS03"));
    assert_eq!(refund.payments[0].return_reason.as_deref(), Some("MD06"));
}

#[test]
fn abn_amro_reads_a_message_that_is_one_line() {
    // NOTE: ABN AMRO addendum v1.5 section 1.4: no carriage returns or line feeds.
    let message = &ABN_DAILY[ABN_DAILY.find("<Document").unwrap()..];
    assert!(!message.contains('\n') && !message.contains('\r'));
    assert_eq!(read(ABN_DAILY).statements[0].transactions.len(), 14);
}

#[test]
fn abn_amro_keys_a_line_on_its_bronnavraag_number_and_falls_back_to_a_derived_key() {
    // NOTE: ABN AMRO addendum v1.5 item 2.84: AcctSvcrRef holds the
    // Bronnavraag number where it is available.
    let lines = &read(ABN_DAILY).statements[0].transactions;
    assert_eq!(
        lines[0].key,
        LineKey::AccountServicer {
            reference: "1000000000000001".into(),
            ordinal: 1
        }
    );
    assert_eq!(lines[2].key.to_stored(), "svcr:1:1000000000000003");
    assert_eq!(lines[3].key.to_stored(), "svcr:2:1000000000000003");
    assert!(
        matches!(lines[13].key, LineKey::Derived { ordinal: 1, .. }),
        "{:?}",
        lines[13].key
    );
}

#[test]
fn abn_amro_chains_a_statement_over_three_pages() {
    // NOTE: ABN AMRO addendum v1.5 item 2.23: CLBD INTM closes a page and PRCD
    // INTM opens the next.
    let pages = ABN_PAGES.map(|xml| read(xml).statements.remove(0));
    for (number, page) in (1..).zip(&pages) {
        assert_eq!(
            page.page,
            Some(Page {
                number,
                last: number == 3
            })
        );
    }
    for pair in pages.windows(2) {
        let closing = pair[0]
            .balances
            .iter()
            .find(|b| b.kind == BalanceKind::ClosingBooked)
            .unwrap();
        let opening = &pair[1].balances[0];
        assert!(closing.is_interim() && opening.is_interim());
        assert_eq!(closing.amount, opening.amount);
    }
    let lines = pages.iter().map(|page| page.transactions.len()).sum::<usize>();
    let whole = read(ABN_DAILY).statements.remove(0);
    assert_eq!(lines, whole.transactions.len());
    assert_eq!(pages[2].balances[1].amount, whole.balances[1].amount);
}

#[test]
fn abn_amro_reads_an_empty_daily_statement() {
    let statement = read(ABN_EMPTY).statements.remove(0);
    assert!(statement.transactions.is_empty());
    assert_eq!(statement.balances.len(), 3);
}

#[test]
fn rabobank_reads_its_format() {
    // NOTE: Rabobank CAMT.053 v1.5.4: PRCD next to OPBD (2.26), FWAV for four
    // days (2.26), a batch with one detail without an amount (2.142).
    let statement = read(RABOBANK).statements.remove(0);
    let kinds = statement
        .balances
        .iter()
        .filter(|b| b.kind == BalanceKind::ForwardAvailable)
        .count();
    assert_eq!(kinds, 4);
    assert_eq!(statement.balances[0].amount, statement.balances[1].amount);
    let batch = &statement.transactions[2];
    assert_eq!((batch.batches[0].count, batch.payments.len()), (Some(6), 1));
    assert_eq!(batch.payments[0].amount, None);
    assert_eq!(statement.transactions[0].entry_reference.as_deref(), Some("40001"));
}

#[test]
fn rabobank_keys_lines_on_its_reference_with_an_ordinal() {
    // NOTE: Rabobank CAMT.053 v1.5.4 item 2.84; its sample file repeats one
    // AcctSvcrRef on two direct debit refunds.
    let lines = read(RABOBANK).statements.remove(0).transactions;
    let keys = lines.iter().map(|t| t.key.to_stored()).collect::<Vec<_>>();
    assert_eq!(keys[3], "svcr:1:15200000001:CI06DT");
    assert_eq!(keys[4], "svcr:2:15200000001:CI06DT");
    for line in &lines {
        assert_eq!(LineKey::from_stored(&line.key.to_stored()).as_ref(), Ok(&line.key));
    }
}

#[test]
fn ing_reads_v2_and_v8_to_the_same_records() {
    let mut v02 = read(ING_V02);
    let v08 = read(ING_V08);
    assert_eq!(v08.version, Camt053Version::V08);
    v02.version = Camt053Version::V08;
    assert_eq!(v02, v08);
    let lines = &v08.statements[0].transactions;
    assert_eq!(lines[0].key.to_stored(), "svcr:1:ING-SVCR-0001");
    assert_eq!(lines[0].entry_reference.as_deref(), Some("ING-NTRY-0001"));
    assert_eq!(lines[3].payments[0].return_reason.as_deref(), Some("AM04"));
}

#[test]
fn de_volksbank_reads_its_three_brands() {
    // NOTE: the ASN Bank, SNS and RegioBank camt.053 descriptions: OPBD and CLBD
    // only (2.26), a proprietary code with or without the ISO domain (2.92 to
    // 2.98), NtryRef as a sort number (2.77) and no AcctSvcrRef.
    let asn = read(ASN).statements.remove(0);
    assert_eq!(asn.balances.len(), 2);
    assert_eq!(asn.electronic_sequence, Some(26274));
    let codes = asn
        .transactions
        .iter()
        .map(|t| {
            (
                t.code.domain.is_some(),
                t.code.proprietary.as_ref().map(|p| p.code.as_str()),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        codes,
        [
            (false, Some("1001")),
            (false, Some("1002")),
            (false, Some("Terugboeking Europese incasso"))
        ]
    );
    assert_eq!(
        asn.transactions[1].payments[0].remittance.structured[0].reference,
        "1000000000000017"
    );
    let refund = &asn.transactions[2];
    assert!(refund.reversal);
    assert_eq!(refund.payments[0].return_reason.as_deref(), Some("MD06"));
    let regiobank = read(REGIOBANK).statements.remove(0);
    assert_eq!(
        regiobank.transactions[0].payments[0].return_reason.as_deref(),
        Some("MS02")
    );
    for line in asn.transactions.iter().chain(&regiobank.transactions) {
        assert!(
            matches!(line.key, LineKey::Derived { ordinal: 1, .. }),
            "{:?}",
            line.key
        );
    }
}

#[test]
fn sns_reads_one_statement_per_account() {
    // NOTE: SNS camt.053 description 8.4735.00, item 2.1: one statement per
    // account, numbered in the alphabetical order of the IBANs.
    let file = read(SNS);
    let accounts = file
        .statements
        .iter()
        .map(|statement| match &statement.account.number {
            AccountNumber::Iban(iban) => iban.as_str().to_owned(),
            AccountNumber::Other { id, .. } => id.clone(),
        })
        .collect::<Vec<_>>();
    assert_eq!(accounts, ["NL68SNSB0000000001", "NL41SNSB0000000002"]);
    let batch = &file.statements[0].transactions[0];
    assert_eq!((batch.batches[0].count, batch.payments.len()), (Some(2), 2));
    let interest = &file.statements[1].transactions[0];
    assert!(interest.payments.is_empty());
    assert_eq!(
        interest.additional_info.as_deref(),
        Some("Rentekosten derde kwartaal 2026")
    );
    let (first, second) = (&file.statements[0].transactions[0].key, &interest.key);
    assert!(matches!(first, LineKey::Derived { ordinal: 1, .. }), "{first:?}");
    assert!(matches!(second, LineKey::Derived { ordinal: 1, .. }), "{second:?}");
}

#[test]
fn de_volksbank_keys_a_line_alike_in_every_download() {
    // NOTE: the de Volksbank descriptions, items 1.1, 2.1 and 2.77: the message
    // id, the statement id and NtryRef are counters of the download, so a second
    // download of the same day carries other numbers for the same lines (#21).
    let again = edit(ASN, "CAMT053ASN000000000001", "CAMT053ASN000000000002");
    let again = edit(&again, "CAMT05300000000000100001", "CAMT05300000000000200001");
    let again = again
        .replace("<NtryRef>1</NtryRef>", "<NtryRef>7</NtryRef>")
        .replace("<NtryRef>2</NtryRef>", "<NtryRef>8</NtryRef>")
        .replace("<NtryRef>3</NtryRef>", "<NtryRef>9</NtryRef>");
    let keys = |xml: &str| {
        read(xml).statements[0]
            .transactions
            .iter()
            .map(|t| t.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(ASN), keys(&again));
}

#[test]
fn de_volksbank_marks_a_reversal_with_yes() {
    // NOTE: the de Volksbank descriptions, item 2.80, write <RvslInd>YES</RvslInd>
    // where the camt.053.001.02 XSD allows only xs:boolean; OpenCash reads YES as
    // true on an account of de Volksbank only (docs/ARCHITECTURE.md 5, #38).
    for xml in [ASN, REGIOBANK] {
        let yes = edit(xml, "<RvslInd>true</RvslInd>", "<RvslInd>YES</RvslInd>");
        let (as_true, as_yes) = (read(xml).statements.remove(0), read(&yes).statements.remove(0));
        let refund = as_yes.transactions.last().unwrap();
        assert!(refund.reversal);
        assert_eq!(refund.key, as_true.transactions.last().unwrap().key);
    }
    for other in ["yes", "NO", "Y", " YES"] {
        let xml = edit(ASN, "<RvslInd>true</RvslInd>", &format!("<RvslInd>{other}</RvslInd>"));
        refused_at(&xml, ErrorKind::InvalidValue, "/RvslInd");
    }
    let rabobank = edit(RABOBANK, "<RvslInd>true</RvslInd>", "<RvslInd>YES</RvslInd>");
    refused_at(&rabobank, ErrorKind::InvalidValue, "/RvslInd");
}

#[test]
fn triodos_reads_its_format() {
    // NOTE: Triodos camt.053 description: several booking days in one file, each
    // its own statement with LglSeqNb; the statement text in AddtlTxInf; an empty
    // Btch for a pain.001 batch; the proprietary codes ET and EI.
    let file = read(TRIODOS);
    let days = file
        .statements
        .iter()
        .map(|statement| (statement.legal_sequence, statement.transactions.len()))
        .collect::<Vec<_>>();
    assert_eq!(days, [(Some(7), 1), (Some(8), 2)]);
    let sponsor = &file.statements[0].transactions[0];
    assert_eq!(
        sponsor.payments[0].additional_info.as_deref(),
        Some("SPONSORING SYNTH-2026/0001")
    );
    assert!(sponsor.payments[0].remittance.unstructured.is_empty());
    let batch = &file.statements[1].transactions[0];
    assert_eq!((batch.batches[0].count, batch.payments.len()), (None, 1));
    let codes = file
        .statements
        .iter()
        .flat_map(|statement| &statement.transactions)
        .map(|t| t.code.proprietary.as_ref().map(|p| p.code.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(codes, [Some("ET"), Some("ET"), Some("EI")]);
}

#[test]
fn triodos_keys_every_line_on_a_derived_key_alike_in_every_download() {
    // NOTE: the Triodos description gives neither NtryRef nor AcctSvcrRef, and
    // its message and statement ids are of the download.
    let again = edit(TRIODOS, "TRIODOS/NL/0000000000001", "TRIODOS/NL/0000000000002")
        .replace("<Id>0000000000001/", "<Id>0000000000002/")
        .replace("18:03:03.690Z", "19:12:44.120Z");
    let keys = |xml: &str| {
        read(xml)
            .statements
            .iter()
            .flat_map(|statement| &statement.transactions)
            .map(|t| t.key.clone())
            .collect::<Vec<_>>()
    };
    let first = keys(TRIODOS);
    assert!(
        first
            .iter()
            .all(|key| matches!(key, LineKey::Derived { ordinal: 1, .. })),
        "{first:?}"
    );
    assert_eq!(first, keys(&again));
}

/// The first booking day of the Triodos file with its sponsoring entry twice,
/// once with each statement text, in the order given.
fn triodos_day_with(texts: [&str; 2]) -> String {
    let start = TRIODOS.find("      <Ntry>").expect("an entry");
    let end = TRIODOS.find("    </Stmt>").expect("the end of the first day");
    let entry = &TRIODOS[start..end];
    let second_day = TRIODOS
        .find("    <Stmt>\n      <Id>0000000000001/2")
        .expect("the second day");
    let file_end = TRIODOS.find("  </BkToCstmrStmt>").expect("the file end");
    let entries = texts.map(|text| entry.replace("SPONSORING SYNTH-2026/0001", text));
    format!(
        "{}{}{}{}{}",
        &TRIODOS[..start],
        entries[0],
        entries[1],
        &TRIODOS[end..second_day],
        &TRIODOS[file_end..]
    )
    .replace("1956.37", "3551.37")
}

#[test]
fn triodos_keys_two_lines_apart_by_their_statement_text_in_either_order() {
    // NOTE: #564: AddtlTxInf counts in the derived key, so two lines that differ
    // only there keep their keys when a download lists them in another order.
    let keys = |texts: [&str; 2]| {
        read(&triodos_day_with(texts)).statements[0]
            .transactions
            .iter()
            .map(|t| {
                let text = t.payments[0].additional_info.clone().expect("a statement text");
                (text, t.key.clone(), t.first_version_key.clone())
            })
            .collect::<Vec<_>>()
    };
    let mut forward = keys(["SPONSORING SYNTH-A", "SPONSORING SYNTH-B"]);
    let mut reversed = keys(["SPONSORING SYNTH-B", "SPONSORING SYNTH-A"]);
    assert!(
        forward
            .iter()
            .all(|(_, key, _)| matches!(key, LineKey::Derived { ordinal: 1, .. }))
    );
    assert_ne!(forward[0].1, forward[1].1);
    // Version 1 numbered the two lines by their order, so its keys swap.
    assert_eq!(forward[0].2, reversed[0].2);
    reversed.sort_by(|a, b| a.0.cmp(&b.0));
    forward.sort_by(|a, b| a.0.cmp(&b.0));
    let current = |lines: &[(String, LineKey, Option<LineKey>)]| {
        lines
            .iter()
            .map(|(text, key, _)| (text.clone(), key.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(current(&forward), current(&reversed));
}

#[test]
fn only_a_derived_key_has_a_first_version_key() {
    let lines = &read(RABOBANK).statements[0].transactions;
    assert!(lines.iter().all(|t| t.first_version_key.is_none()));
    let triodos = read(TRIODOS);
    let derived = triodos.statements.iter().flat_map(|statement| &statement.transactions);
    for line in derived {
        let first = line.first_version_key.as_ref().expect("a derived line");
        assert!(matches!(first, LineKey::Derived { ordinal: 1, .. }));
        assert_ne!(first, &line.key);
    }
}

#[test]
fn triodos_takes_its_period_in_utc_without_moving_a_day() {
    // NOTE: Triodos camt.053 description: FrToDt runs from 00:00:00.000Z to
    // 23:59:59.999Z of the booking day, which is 02:00 to 01:59 the next day in
    // Amsterdam summer time; the balances and booking dates keep the day.
    let file = read(TRIODOS);
    let first = &file.statements[0];
    let day = jiff::civil::date(2026, 10, 1);
    assert!(first.balances.iter().all(|balance| balance.date == day));
    assert_eq!(first.transactions[0].booking_date, day);
    let offset = TRIODOS.replace("T23:59:59.999Z", "T23:59:59.999+02:00");
    read(&offset);
    for (from, to) in [
        (
            "<FrDtTm>2026-10-01T00:00:00.000Z</FrDtTm>",
            "<FrDtTm>2026-10-01</FrDtTm>",
        ),
        (
            "<ToDtTm>2026-10-01T23:59:59.999Z</ToDtTm>",
            "<ToDtTm>2026-10-01T23:59Z</ToDtTm>",
        ),
        (
            "<ToDtTm>2026-10-01T23:59:59.999Z</ToDtTm>",
            "<ToDtTm>2026-10-01T23:59:59.999UTC</ToDtTm>",
        ),
    ] {
        let element = if from.starts_with("<Fr") { "/FrDtTm" } else { "/ToDtTm" };
        refused_at(&edit(TRIODOS, from, to), ErrorKind::InvalidValue, element);
    }
    let missing = edit(TRIODOS, "<ToDtTm>2026-10-01T23:59:59.999Z</ToDtTm>", "");
    refused_at(&missing, ErrorKind::Missing("ToDtTm"), "/FrToDt");
}
