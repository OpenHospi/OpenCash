// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use jiff::Timestamp;
use opencash_pades::{Refusal, TrustedList, verify};

use crate::seal::{self, CA_CRL_URL, KVK_ORGANIZATION_IDENTIFIER, STAMPS_CRL_URL, Seal, Sealer, Unit, pki};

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
        unit: Unit::Bare,
        ..Seal::new(LINES)
    }
    .pdf();

    assert!(matches!(
        verify(&pdf, &trusted(), &[pki().seals_crl()], Timestamp::now()).err(),
        Some(Refusal::RevocationMissing(urls)) if urls.is_empty()
    ));
}

/// A zlib stream (RFC 1950, RFC 1951 fixed Huffman codes) that inflates to `1 + 258 * matches`
/// zero bytes: one literal zero, then matches of length 258 at distance 1.
fn zeros_deflated(matches: usize) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let (mut byte, mut filled) = (0_u8, 0);
    let mut put = |value: u32, bits: u32, msb_first: bool, out: &mut Vec<u8>| {
        for index in 0..bits {
            let bit = if msb_first {
                (value >> (bits - 1 - index)) & 1
            } else {
                (value >> index) & 1
            };
            byte |= u8::try_from(bit).unwrap() << filled;
            filled += 1;
            if filled == 8 {
                out.push(byte);
                (byte, filled) = (0, 0);
            }
        }
    };
    // BFINAL 1, BTYPE 01 (fixed Huffman codes), then literal 0 (00110000).
    put(1, 1, false, &mut out);
    put(1, 2, false, &mut out);
    put(0b0011_0000, 8, true, &mut out);
    for _ in 0..matches {
        // Length code 285 (258, no extra bits), then distance code 0 (distance 1).
        put(0b1100_0101, 8, true, &mut out);
        put(0, 5, true, &mut out);
    }
    // End of block, padded to the byte.
    put(0, 7, true, &mut out);
    put(0, 7, true, &mut out);
    let length = u32::try_from(1 + 258 * matches).unwrap();
    let adler = ((length % 65521) << 16) | 1;
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

/// Appends a revision whose document security store lists `crls` as flate streams.
fn with_flate_crls(pdf: &[u8], crls: &[Vec<u8>]) -> Vec<u8> {
    let mut objects: Vec<(u32, Vec<u8>)> = Vec::new();
    for (id, crl) in (10..).zip(crls) {
        let mut object = format!("<</Length {}/Filter/FlateDecode>>stream\n", crl.len()).into_bytes();
        object.extend_from_slice(crl);
        object.extend_from_slice(b"\nendstream");
        objects.push((id, object));
    }
    let dss = 10 + u32::try_from(crls.len()).unwrap();
    let list: Vec<String> = (10..dss).map(|id| format!("{id} 0 R")).collect();
    objects.push((dss, format!("<</CRLs[{}]>>", list.join(" ")).into_bytes()));
    objects.push((1, seal::catalog(Some(dss)).into_bytes()));
    seal::append(pdf, &objects)
}

// NOTE: OWASP ASVS 5.0 5.2.3: a stream of the document security store that inflates past the
// budget is refused while it inflates; this one is 1.6 MB and would be 1 GiB.
#[test]
fn refuses_a_flate_bomb_in_the_document_security_store() {
    let unsigned = Seal {
        dss: false,
        ..Seal::new(LINES)
    }
    .pdf();
    let bomb = zeros_deflated(1024 * 1024 * 1024 / 258);
    let pdf = with_flate_crls(&unsigned, &[bomb]);

    assert_eq!(check(&pdf).err(), Some(Refusal::Unreadable));
}

// NOTE: OWASP ASVS 5.0 5.2.3: the budget covers the streams of the store together, so streams
// that each fit cannot add up past it.
#[test]
fn refuses_streams_of_the_document_security_store_that_add_up_past_the_budget() {
    let unsigned = Seal {
        dss: false,
        ..Seal::new(LINES)
    }
    .pdf();
    let six_megabytes = zeros_deflated(6 * 1024 * 1024 / 258);
    let fits = with_flate_crls(&unsigned, &[six_megabytes.clone(), six_megabytes.clone()]);
    let past = with_flate_crls(
        &unsigned,
        &[six_megabytes.clone(), six_megabytes.clone(), six_megabytes],
    );

    assert_ne!(check(&fits).err(), Some(Refusal::Unreadable));
    assert_eq!(check(&past).err(), Some(Refusal::Unreadable));
}

// NOTE: RFC 5280 4.2.1.13: the verifier fetches nothing; it names every address a certificate
// gives, a loopback one too, and the caller decides which it fetches.
#[test]
fn names_a_loopback_crl_address_without_fetching_it() {
    let pdf = Seal {
        dss: false,
        unit: Unit::Loopback,
        ..Seal::new(LINES)
    }
    .pdf();

    assert!(matches!(
        verify(&pdf, &trusted(), &[pki().seals_crl()], Timestamp::now()).err(),
        Some(Refusal::RevocationMissing(urls)) if urls == [seal::LOOPBACK_CRL_URL]
    ));
}

// NOTE: OWASP ASVS 5.0 5.2.3: lopdf decodes every object stream while it loads a file, each
// within its own limit, so many that each fit are refused before loading; these 200 are 10 MB and
// would be 1.6 GiB.
#[test]
fn refuses_many_object_streams_that_each_fit_but_together_pass_the_budget() {
    let unsigned = Seal {
        dss: false,
        ..Seal::new(LINES)
    }
    .pdf();
    let eight_megabytes = zeros_deflated(8 * 1024 * 1024 / 258);
    let objects: Vec<(u32, Vec<u8>)> = (10..210)
        .map(|id| {
            let mut object = format!(
                "<</Type/ObjStm/N 1/First 4/Length {}/Filter/FlateDecode>>stream\n",
                eight_megabytes.len()
            )
            .into_bytes();
            object.extend_from_slice(&eight_megabytes);
            object.extend_from_slice(b"\nendstream");
            (id, object)
        })
        .collect();
    let pdf = seal::append(&unsigned, &objects);

    assert_eq!(check(&pdf).err(), Some(Refusal::Unreadable));
}
