// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use jiff::civil::date;
use opencash_bank::{
    AccountNumber, BalanceKind, BankAccountKind, Camt053Version, CreditDebit, CreditorReference, Iban, Page,
};

use crate::{DAILY, EMPTY_DAY, MULTI_ACCOUNT, PAGE_1, PAGE_2, read};

fn iban(text: &str) -> AccountNumber {
    AccountNumber::Iban(Iban::parse(text).unwrap())
}

#[test]
fn reads_the_message_and_its_statement() {
    let file = read(DAILY);
    assert_eq!(file.version, Camt053Version::V02);
    assert_eq!(file.message_id, "MSG-SYNTH-0001");
    let statement = &file.statements[0];
    assert_eq!(statement.message_id, "MSG-SYNTH-0001");
    assert_eq!(statement.id, "STMT-SYNTH-0001");
    assert_eq!(statement.page, Some(Page { number: 1, last: true }));
    assert_eq!(statement.electronic_sequence, Some(42));
    assert_eq!(statement.account.number, iban("NL69TEST0000000001"));
    assert_eq!(statement.account.kind, Some(BankAccountKind::Current));
    assert_eq!(statement.transactions.len(), 7);
}

#[test]
fn accepts_comments_before_the_root_and_crlf_line_ends() {
    // NOTE: the ABN AMRO sample file (2013-10-30) opens with a comment and
    // uses CRLF; XML 1.0 section 2.11 normalises line ends.
    assert!(DAILY.contains("\r\n<!--"));
    let file = read(DAILY);
    assert_eq!(
        file.statements[0].transactions[0].payments[0].remittance.unstructured,
        ["Contributie 2026 & lustrum"]
    );
}

#[test]
fn reads_every_balance_and_sums_none_but_the_booked_ones() {
    let statement = &read(DAILY).statements[0];
    let kinds = statement.balances.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            BalanceKind::PreviouslyClosedBooked,
            BalanceKind::ClosingBooked,
            BalanceKind::ClosingAvailable,
            BalanceKind::ForwardAvailable,
            BalanceKind::ForwardAvailable,
        ]
    );
    assert_eq!(statement.balances[0].amount.cents().get(), 100_000);
    assert_eq!(statement.balances[1].amount.cents().get(), 77_475);
    assert_eq!(statement.balances[4].date, date(2026, 3, 4));
    assert!(statement.balances.iter().all(|b| !b.is_interim()));
}

#[test]
fn reads_a_single_incoming_payment() {
    let line = &read(DAILY).statements[0].transactions[0];
    assert_eq!(line.amount.amount.get(), 12_500);
    assert_eq!(line.amount.direction, CreditDebit::Credit);
    assert_eq!(line.booking_date, date(2026, 3, 2));
    assert_eq!(line.value_date, Some(date(2026, 3, 2)));
    assert!(!line.reversal);
    let domain = line.code.domain.as_ref().unwrap();
    assert_eq!(
        (
            domain.domain.as_str(),
            domain.family.as_str(),
            domain.sub_family.as_str()
        ),
        ("PMNT", "RCDT", "ESCT")
    );
    assert_eq!(
        line.code.proprietary.as_ref().unwrap().issuer.as_deref(),
        Some("ABNAMRO")
    );
    let payment = &line.payments[0];
    assert_eq!(payment.references.end_to_end_id.as_deref(), Some("E2E-SYNTH-0001"));
    assert_eq!(payment.amount.unwrap().amount.get(), 12_500);
    let counterparty = payment.counterparty(line.amount.direction, line.reversal).unwrap();
    assert_eq!(counterparty.name.as_deref(), Some("Synthetisch Lid"));
    assert_eq!(counterparty.account, Some(iban("NL42TEST0000000002")));
    assert_eq!(counterparty.bic.as_deref(), Some("TESTNL2A"));
}

#[test]
fn reads_a_booking_date_given_as_a_date_and_time() {
    let line = &read(DAILY).statements[0].transactions[1];
    assert_eq!(line.booking_date, date(2026, 3, 2));
    let payment = &line.payments[0];
    assert_eq!(
        payment
            .counterparty(line.amount.direction, line.reversal)
            .unwrap()
            .name
            .as_deref(),
        Some("Synthetische Drukkerij")
    );
}

#[test]
fn splits_a_batch_with_details_into_its_payments() {
    // NOTE: ABN AMRO addendum v1.5 item 2.136: one EntryDetails with one Batch
    // and N TransactionDetails.
    let line = &read(DAILY).statements[0].transactions[2];
    assert_eq!(line.batches[0].count, Some(2));
    assert_eq!(line.batches[0].total.unwrap().amount.get(), 30_000);
    let amounts = line
        .payments
        .iter()
        .map(|p| p.amount.unwrap().cents().get())
        .collect::<Vec<_>>();
    assert_eq!(amounts, [-10_000, -20_000]);
}

#[test]
fn reads_a_batch_without_details() {
    // NOTE: ABN AMRO addendum v1.5 item 2.142: details of SCT batches are not
    // reported by default.
    let line = &read(DAILY).statements[0].transactions[3];
    assert_eq!(line.batches[0].count, Some(5));
    assert_eq!(
        line.batches[0].payment_information_id.as_deref(),
        Some("BATCH-SYNTH-0004")
    );
    assert!(line.payments.is_empty());
}

#[test]
fn reads_a_direct_debit_reject_with_its_reason_and_original_debtor() {
    let line = &read(DAILY).statements[0].transactions[4];
    assert!(line.reversal);
    assert_eq!(line.amount.direction, CreditDebit::Debit);
    let payment = &line.payments[0];
    assert_eq!(payment.return_reason.as_deref(), Some("AC04"));
    assert_eq!(payment.references.mandate_id.as_deref(), Some("MANDATE-SYNTH-0005"));
    let counterparty = payment.counterparty(line.amount.direction, line.reversal).unwrap();
    assert_eq!(counterparty.account, Some(iban("NL31TEST0000000006")));
}

#[test]
fn reads_a_structured_payment_reference() {
    let line = &read(DAILY).statements[0].transactions[6];
    assert_eq!(
        line.payments[0].remittance.structured,
        [CreditorReference {
            reference: "1234567890123456".into(),
            kind: Some("SCOR".into()),
            issuer: Some("CUR".into())
        }]
    );
}

#[test]
fn reads_several_statements_and_accounts_in_one_file() {
    // NOTE: ABN AMRO addendum v1.5 section 1.4 and BVN IG v2.0 section 7: one
    // message may hold statements of several accounts and days.
    let file = read(MULTI_ACCOUNT);
    let accounts = file
        .statements
        .iter()
        .map(|s| s.account.number.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        accounts,
        [
            iban("NL69TEST0000000001"),
            iban("NL69TEST0000000001"),
            iban("NL15TEST0000000003")
        ]
    );
    assert_eq!(file.statements[0].transactions.len(), 3);
    assert_eq!(file.statements[0].balances[0].kind, BalanceKind::OpeningBooked);
    assert_eq!(file.statements[2].balances[0].amount.cents().get(), -1_234);
    assert_eq!(
        file.statements[0].transactions[0].additional_info.as_deref(),
        Some("Kosten betalingsverkeer")
    );
}

#[test]
fn reads_an_empty_daily_statement() {
    // NOTE: ABN AMRO addendum v1.5 section 1.4: a message every working day,
    // also without transactions.
    let statement = &read(EMPTY_DAY).statements[0];
    assert!(statement.transactions.is_empty());
    assert_eq!(statement.balances.len(), 2);
}

#[test]
fn chains_a_statement_split_over_pages_with_interim_balances() {
    let first = &read(PAGE_1).statements[0];
    let second = &read(PAGE_2).statements[0];
    assert_eq!(first.page, Some(Page { number: 1, last: false }));
    assert_eq!(second.page, Some(Page { number: 2, last: true }));
    assert!(first.balances[1].is_interim() && second.balances[0].is_interim());
    assert_eq!(first.balances[1].amount, second.balances[0].amount);
}

#[test]
fn reads_a_batch_with_one_detail_about_the_batch() {
    // NOTE: Rabobank CAMT.053 v1.5.4 item 2.142: a batch booking carries one
    // TxDtls without an amount, whatever NbOfTxs says.
    let xml = crate::edit(DAILY, "<NbOfTxs>5</NbOfTxs>", "<NbOfTxs>6</NbOfTxs>");
    let xml = crate::edit(
        &xml,
        "</Btch>\r\n        </NtryDtls>",
        "</Btch><TxDtls><Refs><PmtInfId>BATCH-SYNTH-0004</PmtInfId></Refs></TxDtls></NtryDtls>",
    );
    let line = &read(&xml).statements[0].transactions[3];
    assert_eq!(line.batches[0].count, Some(6));
    assert_eq!(line.payments.len(), 1);
    assert_eq!(line.payments[0].amount, None);
}

#[test]
fn reads_an_opening_balance_given_as_both_prcd_and_opbd() {
    // NOTE: Rabobank CAMT.053 v1.5.4 item 2.26: the balance of PRCD is the
    // balance of OPBD.
    let xml = crate::edit(DAILY, "<Cd>FWAV</Cd>", "<Cd>OPBD</Cd>");
    let xml = crate::edit(
        &xml,
        r#"<Amt Ccy="EUR">774.75</Amt>
        <CdtDbtInd>CRDT</CdtDbtInd>
        <Dt>
          <Dt>2026-03-03</Dt>"#
            .replace('\n', "\r\n")
            .as_str(),
        &r#"<Amt Ccy="EUR">1000.00</Amt>
        <CdtDbtInd>CRDT</CdtDbtInd>
        <Dt>
          <Dt>2026-03-03</Dt>"#
            .replace('\n', "\r\n"),
    );
    assert_eq!(read(&xml).statements[0].balances[3].kind, BalanceKind::OpeningBooked);
}
