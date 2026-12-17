// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! camt.053.001.08 reads to the same records as its camt.053.001.02 twin.

use opencash_bank::{Camt053Version, ErrorKind, Page};

use crate::{edit, read, refused_at};

const TWINS: [(&str, &str); 5] = [
    (
        include_str!("../fixtures/v02/daily.xml"),
        include_str!("../fixtures/v08/daily.xml"),
    ),
    (
        include_str!("../fixtures/v02/multi-account.xml"),
        include_str!("../fixtures/v08/multi-account.xml"),
    ),
    (
        include_str!("../fixtures/v02/empty-day.xml"),
        include_str!("../fixtures/v08/empty-day.xml"),
    ),
    (
        include_str!("../fixtures/v02/page-1.xml"),
        include_str!("../fixtures/v08/page-1.xml"),
    ),
    (
        include_str!("../fixtures/v02/page-2.xml"),
        include_str!("../fixtures/v08/page-2.xml"),
    ),
];
const DAILY_V08: &str = TWINS[0].1;

#[test]
fn every_v08_fixture_reads_to_the_same_result_as_its_v02_twin() {
    for (v02, v08) in TWINS {
        let mut expected = read(v02);
        let actual = read(v08);
        assert_eq!(actual.version, Camt053Version::V08);
        expected.version = Camt053Version::V08;
        assert_eq!(actual, expected);
    }
}

#[test]
fn reads_the_parties_as_a_party_choice() {
    let file = read(DAILY_V08);
    let payment = &file.statements[0].transactions[1].payments[0];
    assert_eq!(
        payment.creditor.as_ref().unwrap().name.as_deref(),
        Some("Synthetische Drukkerij")
    );
    assert_eq!(
        payment.ultimate_creditor.as_ref().unwrap().name.as_deref(),
        Some("Synthetische Uitgeverij")
    );
}

#[test]
fn reads_a_party_given_as_an_agent() {
    let xml = edit(
        DAILY_V08,
        "<Cdtr><Pty>\r\n                <Nm>Synthetische Drukkerij</Nm>\r\n              </Pty></Cdtr>",
        "<Cdtr><Agt><FinInstnId><BICFI>TESTNL2A</BICFI><Nm>Synthetische Bank</Nm></FinInstnId></Agt></Cdtr>",
    );
    let creditor = read(&xml).statements[0].transactions[1].payments[0]
        .creditor
        .clone()
        .unwrap();
    assert_eq!(creditor.name.as_deref(), Some("Synthetische Bank"));
    assert_eq!(creditor.bic.as_deref(), Some("TESTNL2A"));
}

#[test]
fn reads_the_payment_amount_given_directly() {
    let file = read(DAILY_V08);
    assert!(DAILY_V08.contains(r#"</Refs><Amt Ccy="EUR">125.00</Amt><CdtDbtInd>CRDT</CdtDbtInd>"#));
    assert_eq!(
        file.statements[0].transactions[0].payments[0]
            .amount
            .unwrap()
            .cents()
            .get(),
        12_500
    );
}

#[test]
fn takes_the_page_from_the_statement_pagination() {
    let file = read(TWINS[3].1);
    assert!(TWINS[3].1.contains("<StmtPgntn>"));
    assert_eq!(file.statements[0].page, Some(Page { number: 1, last: false }));
}

#[test]
fn refuses_an_entry_status_other_than_booked() {
    let pending = edit(DAILY_V08, "<Sts><Cd>BOOK</Cd></Sts>", "<Sts><Cd>PDNG</Cd></Sts>");
    refused_at(&pending, ErrorKind::NotBooked, "Stmt/Ntry[1]");
    let proprietary = edit(
        DAILY_V08,
        "<Sts><Cd>BOOK</Cd></Sts>",
        "<Sts><Prtry>GEBOEKT</Prtry></Sts>",
    );
    refused_at(&proprietary, ErrorKind::NotBooked, "Stmt/Ntry[1]");
    let both = edit(
        DAILY_V08,
        "<Sts><Cd>BOOK</Cd></Sts>",
        "<Sts><Cd>BOOK</Cd><Prtry>BOOK</Prtry></Sts>",
    );
    refused_at(&both, ErrorKind::UnexpectedElement, "Ntry[1]/Sts/Prtry");
}

#[test]
fn refuses_a_v02_shape_in_a_v08_file() {
    let bare_status = edit(DAILY_V08, "<Sts><Cd>BOOK</Cd></Sts>", "<Sts>BOOK</Sts>");
    refused_at(&bare_status, ErrorKind::Missing("Cd"), "Ntry[1]/Sts");
    let bare_party = edit(
        DAILY_V08,
        "<Pty>\r\n                <Nm>Synthetische Drukkerij</Nm>\r\n              </Pty>",
        "<Nm>Synthetische Drukkerij</Nm>",
    );
    refused_at(&bare_party, ErrorKind::UnexpectedElement, "Cdtr/Nm");
}
