// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use opencash_bank::{LineKey, MalformedLineKey};

use crate::{DAILY, MULTI_ACCOUNT, edit, read};

#[test]
fn the_bank_reference_is_the_key_where_present() {
    let file = read(DAILY);
    let first = &file.statements[0].transactions[0];
    assert_eq!(
        first.key,
        LineKey::AccountServicer {
            reference: "0000000000000001".into(),
            ordinal: 1
        }
    );
}

#[test]
fn the_bank_reference_wins_over_the_entry_reference() {
    let xml = edit(
        DAILY,
        r#"<Amt Ccy="EUR">125.00</Amt>"#,
        r#"<NtryRef>N-1</NtryRef><Amt Ccy="EUR">125.00</Amt>"#,
    );
    assert_eq!(
        read(&xml).statements[0].transactions[0].key,
        LineKey::AccountServicer {
            reference: "0000000000000001".into(),
            ordinal: 1
        }
    );
}

#[test]
fn the_entry_reference_is_the_key_without_a_bank_reference() {
    let xml = edit(DAILY, "<AcctSvcrRef>0000000000000001</AcctSvcrRef>", "");
    let xml = edit(
        &xml,
        r#"<Amt Ccy="EUR">125.00</Amt>"#,
        r#"<NtryRef>N-1</NtryRef><Amt Ccy="EUR">125.00</Amt>"#,
    );
    assert_eq!(
        read(&xml).statements[0].transactions[0].key,
        LineKey::Entry {
            reference: "N-1".into(),
            ordinal: 1
        }
    );
}

#[test]
fn a_de_volksbank_line_ignores_its_entry_reference() {
    // NOTE: ASN Bank and SNS camt.053 descriptions, item 2.77: NtryRef is a sort
    // number; the owner settled on the derived key for de Volksbank (#21).
    // NL43ASNB0000000000 is a synthetic IBAN with a valid check, made for this test.
    for iban in ["NL43ASNB0000000000", "NL95SNSB0000000000"] {
        let xml = edit(
            DAILY,
            "<IBAN>NL69TEST0000000001</IBAN>",
            &format!("<IBAN>{iban}</IBAN>"),
        );
        let xml = edit(&xml, "<AcctSvcrRef>0000000000000001</AcctSvcrRef>", "");
        let xml = edit(
            &xml,
            r#"<Amt Ccy="EUR">125.00</Amt>"#,
            r#"<NtryRef>1</NtryRef><Amt Ccy="EUR">125.00</Amt>"#,
        );
        let line = &read(&xml).statements[0].transactions[0];
        assert_eq!(line.entry_reference.as_deref(), Some("1"));
        assert!(
            matches!(line.key, LineKey::Derived { ordinal: 1, .. }),
            "{:?}",
            line.key
        );
    }
}

#[test]
fn a_line_without_any_reference_gets_a_derived_key() {
    // NOTE: the Triodos camt.053 description gives neither NtryRef nor
    // AcctSvcrRef; the BVN IG v2.0 makes both [0..1].
    let file = read(MULTI_ACCOUNT);
    let line = &file.statements[0].transactions[2];
    assert!(
        matches!(line.key, LineKey::Derived { ordinal: 1, .. }),
        "{:?}",
        line.key
    );
}

#[test]
fn two_identical_lines_in_one_statement_get_two_keys() {
    let file = read(MULTI_ACCOUNT);
    let (first, second) = (
        &file.statements[0].transactions[0].key,
        &file.statements[0].transactions[1].key,
    );
    let (LineKey::Derived { digest: a, ordinal: 1 }, LineKey::Derived { digest: b, ordinal: 2 }) = (first, second)
    else {
        panic!("{first:?} {second:?}");
    };
    assert_eq!(a, b);
}

#[test]
fn the_same_line_on_another_day_gets_another_digest() {
    let file = read(MULTI_ACCOUNT);
    let (
        LineKey::Derived { digest: monday, .. },
        LineKey::Derived {
            digest: tuesday,
            ordinal: 1,
        },
    ) = (
        &file.statements[0].transactions[0].key,
        &file.statements[1].transactions[0].key,
    )
    else {
        panic!("not derived");
    };
    assert_ne!(monday, tuesday);
}

#[test]
fn the_same_statement_read_again_gives_the_same_keys() {
    let keys = |xml: &str| {
        read(xml)
            .statements
            .iter()
            .flat_map(|s| s.transactions.iter().map(|t| t.key.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(MULTI_ACCOUNT), keys(MULTI_ACCOUNT));
}

#[test]
fn a_redownload_with_new_message_and_statement_ids_gives_the_same_keys() {
    // de Volksbank numbers MsgId and Stmt/Id per download (ASN camt.053
    // description, items 1.1 and 2.1).
    let again = edit(MULTI_ACCOUNT, "MSG-SYNTH-0101", "MSG-SYNTH-9999");
    let again = edit(&again, "STMT-SYNTH-0101", "STMT-SYNTH-9998");
    let keys = |xml: &str| {
        read(xml).statements[0]
            .transactions
            .iter()
            .map(|t| t.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(MULTI_ACCOUNT), keys(&again));
}

#[test]
fn every_key_survives_a_round_trip_through_its_stored_form() {
    let mut keys = read(MULTI_ACCOUNT)
        .statements
        .into_iter()
        .flat_map(|s| s.transactions)
        .map(|t| t.key)
        .collect::<Vec<_>>();
    keys.extend(
        read(DAILY)
            .statements
            .into_iter()
            .flat_map(|s| s.transactions)
            .map(|t| t.key),
    );
    keys.push(LineKey::Entry {
        reference: "N-1".into(),
        ordinal: 1,
    });
    keys.extend(LineKey::ponto("6A8E0B80-3CE2-42D7-83AB-312D7FE54708"));
    for key in keys {
        assert_eq!(
            LineKey::from_stored(&key.to_stored()),
            Ok(key.clone()),
            "{}",
            key.to_stored()
        );
    }
}

#[test]
fn two_lines_with_one_bank_reference_on_one_day_get_two_keys() {
    // NOTE: the ABN AMRO sample file (2013-10-30) gives AcctSvcrRef
    // 3095D4322561460S0PS to a single acceptgiro and to an acceptgiro batch.
    let xml = edit(
        DAILY,
        "<AcctSvcrRef>0000000000000002</AcctSvcrRef>",
        "<AcctSvcrRef>0000000000000001</AcctSvcrRef>",
    );
    let file = read(&xml);
    let keys = file.statements[0]
        .transactions
        .iter()
        .take(2)
        .map(|t| t.key.to_stored())
        .collect::<Vec<_>>();
    assert_eq!(keys, ["svcr:1:0000000000000001", "svcr:2:0000000000000001"]);
}

#[test]
fn refuses_a_malformed_stored_key() {
    let digest = "ab".repeat(32);
    for stored in [
        String::new(),
        "svcr:1:".into(),
        "svcr:0000000000000001".into(),
        format!("svcr:1:{}", "x".repeat(36)),
        "svcr:0:REF".into(),
        "other:1:REF".into(),
        format!("drv:{digest}"),
        format!("drv:0:{digest}"),
        format!("drv:01:{digest}"),
        format!("drv:1:{}", "AB".repeat(32)),
        format!("drv:1:{}", "ab".repeat(31)),
        "ponto:2:6a8e0b80-3ce2-42d7-83ab-312d7fe54708".into(),
        "ponto:1:6A8E0B80-3CE2-42D7-83AB-312D7FE54708".into(),
        "ponto:1:6a8e0b80-3ce2-42d7-83ab-312d7fe5470".into(),
        "ponto:1:6a8e0b80x3ce2-42d7-83ab-312d7fe54708".into(),
    ] {
        assert_eq!(LineKey::from_stored(&stored), Err(MalformedLineKey), "{stored}");
    }
}

#[test]
fn a_ponto_transaction_id_is_kept_lowercase_and_anything_else_is_no_key() {
    // NOTE: Ponto Connect v2 API reference, "Transaction": `id` is the transaction's UUID.
    assert_eq!(
        LineKey::ponto("6A8E0B80-3CE2-42D7-83AB-312D7FE54708").map(|key| key.to_stored()),
        Some("ponto:1:6a8e0b80-3ce2-42d7-83ab-312d7fe54708".to_owned())
    );
    for id in [
        "",
        "6a8e0b80",
        "6a8e0b80-3ce2-42d7-83ab-312d7fe54708-0",
        "6a8e0b80_3ce2_42d7_83ab_312d7fe54708",
    ] {
        assert_eq!(LineKey::ponto(id), None, "{id}");
    }
}
