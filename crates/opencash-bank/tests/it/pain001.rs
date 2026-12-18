// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The pain.001 writer. Each written file equals a fixture, and
//! scripts/checks/iso20022-fixtures.sh validates every fixture against the
//! vendored XSD of its version, so each file the writer makes here validates
//! as well.

use jiff::civil::{date, datetime};
use opencash_bank::{CreditTransfer, CreditTransfers, Iban, Pain001Error, Pain001Version, write_pain001};
use opencash_money::Amount;

const TWO_DECLARATIES: &str = include_str!("../fixtures/pain001/two-declaraties.xml");
const AT_THE_LIMITS: &str = include_str!("../fixtures/pain001/at-the-limits.xml");
const TWO_DECLARATIES_V03: &str = include_str!("../fixtures/pain001/two-declaraties-v03.xml");

// Synthetic IBANs: the bank code TEST exists at no bank.
fn iban(text: &str) -> Iban {
    Iban::parse(text).unwrap()
}

fn amount(cents: i64) -> Amount {
    Amount::new(cents).unwrap()
}

fn file<'a>(message_id: &'a str, debtor: &'a Iban, transfers: &'a [CreditTransfer<'a>]) -> CreditTransfers<'a> {
    CreditTransfers {
        version: Pain001Version::V09,
        message_id,
        created_at: datetime(2026, 10, 12, 9, 30, 5, 0),
        execution_date: date(2026, 10, 12),
        debtor_name: "Synthetische Studievereniging",
        debtor_iban: debtor,
        transfers,
    }
}

// NOTE: EPC132-08 2025 v1.0, 1.4, 1.5, 2.3, 2.5 and 2.95: the Latin character set, the control
// sums with two decimals, booking per transaction and EUR amounts.
#[test]
fn two_declaraties_make_one_file_with_their_control_sum() {
    let (debtor, first, second) = (
        iban("NL69TEST0000000001"),
        iban("NL42TEST0000000002"),
        iban("NL15TEST0000000003"),
    );
    let transfers = [
        CreditTransfer {
            end_to_end_id: "OPENCASH-D17",
            amount: amount(3_495),
            creditor_name: "Zoë Brontë-Jansen",
            creditor_iban: &first,
            remittance: "Declaratie 17: Boodschappen borrel & chips",
        },
        CreditTransfer {
            end_to_end_id: "OPENCASH-D23",
            amount: amount(1_205),
            creditor_name: "Synthetisch Lid",
            creditor_iban: &second,
            remittance: "Declaratie 23: Treinkaartje “Utrecht”",
        },
    ];
    let written = write_pain001(&file("OPENCASH-1-4", &debtor, &transfers)).unwrap();
    assert_eq!(written, TWO_DECLARATIES);
    assert!(written.contains("<NbOfTxs>2</NbOfTxs><CtrlSum>47.00</CtrlSum>"));
    assert!(written.contains("<Nm>Zoe Bronte-Jansen</Nm>"));
    assert!(written.contains("<BtchBookg>false</BtchBookg>"));
}

// NOTE: Rabobank Generic Payment File 1.9.3: pain.001.001.03, where RequestedExecutionDate is an
// ISODate without the Date choice of pain.001.001.09.
#[test]
fn a_bank_that_takes_version_03_gets_the_same_payments_in_its_schema() {
    let (debtor, first, second) = (
        iban("NL69TEST0000000001"),
        iban("NL42TEST0000000002"),
        iban("NL15TEST0000000003"),
    );
    let transfers = [
        CreditTransfer {
            end_to_end_id: "OPENCASH-D17",
            amount: amount(3_495),
            creditor_name: "Synthetisch Lid",
            creditor_iban: &first,
            remittance: "Declaratie 17: Boodschappen borrel",
        },
        CreditTransfer {
            end_to_end_id: "OPENCASH-D23",
            amount: amount(1_205),
            creditor_name: "Synthetisch Ander Lid",
            creditor_iban: &second,
            remittance: "Declaratie 23: Treinkaartje",
        },
    ];
    let written = write_pain001(&CreditTransfers {
        version: Pain001Version::V03,
        ..file("OPENCASH-1-11", &debtor, &transfers)
    })
    .unwrap();
    assert_eq!(written, TWO_DECLARATIES_V03);
    assert!(written.contains("xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.001.001.03\""));
    assert!(written.contains("<ReqdExctnDt>2026-10-12</ReqdExctnDt>"));
}

// NOTE: docs/specs/payment-formats/PROVENANCE.md: ABN AMRO, ING and de Volksbank describe
// pain.001.001.09, Rabobank pain.001.001.03 for its internet banking; the other banks publish no
// description. The IBANs are synthetic, with each bank's code.
#[test]
fn each_bank_gets_the_version_it_describes_and_others_none() {
    for (account, bank, version) in [
        ("NL02ABNA0123456789", "ABNA", Some(Pain001Version::V09)),
        ("NL20INGB0001234567", "INGB", Some(Pain001Version::V09)),
        ("NL57ASNB0123456789", "ASNB", Some(Pain001Version::V09)),
        ("NL12SNSB0123456789", "SNSB", Some(Pain001Version::V09)),
        ("NL32RBRB0123456789", "RBRB", Some(Pain001Version::V09)),
        ("NL18RABO0123459876", "RABO", Some(Pain001Version::V03)),
        ("NL70TRIO0123456789", "TRIO", None),
        ("NL23BUNQ0123456789", "BUNQ", None),
        ("NL68KNAB0123456789", "KNAB", None),
        ("NL69TEST0000000001", "TEST", None),
        ("DE89370400440532013000", "DE", None),
    ] {
        assert_eq!(Pain001Version::of_bank(&iban(account)), version, "{bank}");
    }
}

#[test]
fn names_and_remittance_are_cut_to_their_sepa_length() {
    let (debtor, creditor) = (iban("NL69TEST0000000001"), iban("NL58TEST0000000005"));
    let long = "Synthetisch Lid met een naam die veel langer is dan zeventig tekens samen";
    let transfers = [CreditTransfer {
        end_to_end_id: "OPENCASH-D99999999",
        amount: amount(99_999_999_999),
        creditor_name: long,
        creditor_iban: &creditor,
        remittance: "",
    }];
    let written = write_pain001(&file("OPENCASH-1-5", &debtor, &transfers)).unwrap();
    assert_eq!(written, AT_THE_LIMITS);
    assert!(written.contains("<InstdAmt Ccy=\"EUR\">999999999.99</InstdAmt>"));
    assert!(written.contains(&format!("<Nm>{}</Nm>", long[..70].trim_end())));
    assert!(!written.contains("<RmtInf>"), "an empty remittance sends none");

    let remittance = "x".repeat(200);
    let transfers = [CreditTransfer {
        remittance: &remittance,
        ..transfers.into_iter().next().unwrap()
    }];
    let written = write_pain001(&file("OPENCASH-1-5", &debtor, &transfers)).unwrap();
    assert!(written.contains(&format!("<Ustrd>{}</Ustrd>", "x".repeat(140))));
}

#[test]
fn text_outside_the_latin_set_never_reaches_the_file() {
    let (debtor, creditor) = (iban("NL69TEST0000000001"), iban("NL58TEST0000000005"));
    let transfers = [CreditTransfer {
        end_to_end_id: "OPENCASH-D1",
        amount: amount(100),
        creditor_name: "Ærøskøbing <Lid> \"Ĳsbrand\" Groß",
        creditor_iban: &creditor,
        remittance: "a\u{0}b\tc <script>&amp;",
    }];
    let written = write_pain001(&file("OPENCASH-1-6", &debtor, &transfers)).unwrap();
    assert!(written.contains("<Nm>AEroskobing Lid IJsbrand Gross</Nm>"));
    assert!(written.contains("<Ustrd>a b c script +amp</Ustrd>"));
}

#[test]
fn a_file_without_transfers_is_refused() {
    let debtor = iban("NL69TEST0000000001");
    assert_eq!(
        write_pain001(&file("OPENCASH-1-7", &debtor, &[])),
        Err(Pain001Error::NoTransfers)
    );
}

// NOTE: EPC132-08 2025 v1.0, 2.95: "Amount must be 0.01 or more and 999999999.99 or less".
#[test]
fn an_amount_outside_the_sepa_range_is_refused() {
    let (debtor, creditor) = (iban("NL69TEST0000000001"), iban("NL58TEST0000000005"));
    for cents in [0, 100_000_000_000] {
        let transfers = [CreditTransfer {
            end_to_end_id: "OPENCASH-D1",
            amount: amount(cents),
            creditor_name: "Synthetisch Lid",
            creditor_iban: &creditor,
            remittance: "",
        }];
        assert_eq!(
            write_pain001(&file("OPENCASH-1-8", &debtor, &transfers)),
            Err(Pain001Error::Amount),
            "{cents}"
        );
    }
}

// NOTE: EPC132-08 2025 v1.0, 1.4: a reference keeps to the Latin set, never starts or ends with
// '/' and never holds '//'.
#[test]
fn an_identification_that_is_no_sepa_reference_is_refused() {
    let (debtor, creditor) = (iban("NL69TEST0000000001"), iban("NL58TEST0000000005"));
    let too_long = "A".repeat(36);
    for id in [
        "",
        "/OPENCASH",
        "OPENCASH/",
        "OPEN//CASH",
        "OPEN_CASH",
        "OPENCASH-É",
        too_long.as_str(),
    ] {
        let transfers = [CreditTransfer {
            end_to_end_id: "OPENCASH-D1",
            amount: amount(100),
            creditor_name: "Synthetisch Lid",
            creditor_iban: &creditor,
            remittance: "",
        }];
        assert_eq!(
            write_pain001(&file(id, &debtor, &transfers)),
            Err(Pain001Error::Identifier),
            "{id:?}"
        );
        let transfers = [CreditTransfer {
            end_to_end_id: id,
            ..transfers.into_iter().next().unwrap()
        }];
        assert_eq!(
            write_pain001(&file("OPENCASH-1-9", &debtor, &transfers)),
            Err(Pain001Error::Identifier),
            "{id:?}"
        );
    }
}

#[test]
fn a_name_without_latin_letters_is_refused() {
    let (debtor, creditor) = (iban("NL69TEST0000000001"), iban("NL58TEST0000000005"));
    let transfers = [CreditTransfer {
        end_to_end_id: "OPENCASH-D1",
        amount: amount(100),
        creditor_name: "株式会社",
        creditor_iban: &creditor,
        remittance: "",
    }];
    assert_eq!(
        write_pain001(&file("OPENCASH-1-10", &debtor, &transfers)),
        Err(Pain001Error::Name)
    );
}
