// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use jiff::Timestamp;
use opencash_pades::{Refusal, TrustedList, verify};

use crate::seal::{self, CA_CRL_URL, KVK_ORGANIZATION_IDENTIFIER, STAMPS_CRL_URL, Seal, Sealer, pki};

const LINES: &[&str] = &[
    "Chamber of Commerce",
    "Legal form",
    "Vereniging met volledige rechtsbevoegdheid",
];

fn trusted() -> TrustedList {
    TrustedList::parse(&pki().trusted_list()).unwrap()
}

fn check(pdf: &[u8]) -> Result<opencash_pades::Sealed, Refusal> {
    verify(pdf, &trusted(), &[], Timestamp::now())
}

#[test]
fn accepts_a_qualified_kvk_seal_and_reads_its_text() {
    let at: Timestamp = "2026-09-01T10:00:00Z".parse().unwrap();
    let sealed = check(&Seal { at, ..Seal::new(LINES) }.pdf()).unwrap();

    assert_eq!(sealed.signed_at, at);
    assert_eq!(sealed.signer.organization.as_deref(), Some("Kamer van Koophandel"));
    assert_eq!(
        sealed.signer.organization_identifier.as_deref(),
        Some(KVK_ORGANIZATION_IDENTIFIER)
    );
    assert!(sealed.signer.qualified_seal);
    assert!(sealed.text.contains("Vereniging met volledige rechtsbevoegdheid"));
}

#[test]
fn names_the_holder_of_another_seal() {
    let sealed = check(
        &Seal {
            sealer: Sealer::OtherOrganisation,
            ..Seal::new(LINES)
        }
        .pdf(),
    )
    .unwrap();

    assert_eq!(sealed.signer.organization.as_deref(), Some("Voorbeeld Organisatie"));
}

#[test]
fn refuses_a_changed_byte_in_the_signed_revision() {
    let mut pdf = Seal::new(LINES).pdf();
    let at = pdf.windows(10).position(|window| window == b"Legal form").unwrap();
    pdf[at] = b'l';

    assert_eq!(check(&pdf).err(), Some(Refusal::Altered));
}

#[test]
fn refuses_a_later_revision_that_changes_the_page() {
    let pdf = Seal::new(LINES).pdf();
    let stream = "BT /F1 10 Tf 50 800 Td (Vereniging) Tj ET";
    let changed = seal::append(
        &pdf,
        &[(
            5,
            format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()).into_bytes(),
        )],
    );

    assert_eq!(check(&changed).err(), Some(Refusal::Altered));
}

#[test]
fn refuses_a_seal_from_a_ca_the_trusted_list_does_not_name() {
    let pdf = Seal {
        sealer: Sealer::Untrusted,
        ..Seal::new(LINES)
    }
    .pdf();

    assert_eq!(check(&pdf).err(), Some(Refusal::Untrusted));
}

#[test]
fn refuses_every_seal_against_an_empty_trusted_list() {
    let pdf = Seal::new(LINES).pdf();

    assert!(verify(&pdf, &TrustedList::default(), &[], Timestamp::now()).is_err());
}

#[test]
fn refuses_a_revoked_seal() {
    let pdf = Seal {
        sealer: Sealer::Revoked,
        ..Seal::new(LINES)
    }
    .pdf();

    assert_eq!(check(&pdf).err(), Some(Refusal::Revoked));
}

#[test]
fn asks_for_the_crl_a_document_without_one_names() {
    let pdf = Seal {
        dss: false,
        ..Seal::new(LINES)
    }
    .pdf();

    assert!(matches!(
        check(&pdf).err(),
        Some(Refusal::RevocationMissing(urls)) if urls == [CA_CRL_URL, STAMPS_CRL_URL]
    ));
}

#[test]
fn accepts_a_document_without_crls_once_they_are_fetched() {
    let pdf = Seal {
        dss: false,
        ..Seal::new(LINES)
    }
    .pdf();
    let crls = vec![pki().seals_crl(), pki().stamps_crl()];

    assert!(verify(&pdf, &trusted(), &crls, Timestamp::now()).is_ok());
}

#[test]
fn refuses_a_seal_without_a_timestamp() {
    let pdf = Seal {
        stamped: false,
        ..Seal::new(LINES)
    }
    .pdf();

    assert_eq!(check(&pdf).err(), Some(Refusal::Untimed));
}

#[test]
fn refuses_a_timestamp_outside_the_validity_of_its_unit() {
    let at: Timestamp = "2020-03-01T00:00:00Z".parse().unwrap();
    let pdf = Seal { at, ..Seal::new(LINES) }.pdf();

    assert_eq!(check(&pdf).err(), Some(Refusal::Untimed));
}

#[test]
fn refuses_a_pdf_without_a_signature() {
    let pdf = b"%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n2 0 obj\n<</Type/Pages/Kids[]/Count 0>>\nendobj\nxref\n0 3\n0000000000 65535 f \n0000000009 00000 n \n0000000054 00000 n \ntrailer\n<</Size 3/Root 1 0 R>>\nstartxref\n101\n%%EOF\n";

    assert_eq!(check(pdf).err(), Some(Refusal::Unsigned));
}

#[test]
fn refuses_bytes_that_are_no_pdf() {
    assert_eq!(check(b"no pdf").err(), Some(Refusal::Unreadable));
}

#[test]
fn refuses_a_trusted_list_that_is_no_xml() {
    assert!(TrustedList::parse("<a></b>").is_err());
}

#[test]
fn refuses_a_timestamp_whose_unit_has_no_crl_and_no_address() {
    let pdf = Seal {
        dss: false,
        bare_unit: true,
        ..Seal::new(LINES)
    }
    .pdf();

    assert!(matches!(
        verify(&pdf, &trusted(), &[pki().seals_crl()], Timestamp::now()).err(),
        Some(Refusal::RevocationMissing(urls)) if urls.is_empty()
    ));
}
