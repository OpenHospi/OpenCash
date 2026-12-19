// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The CAdES signature of a PAdES baseline signature (RFC 5652 5, ETSI EN 319 122-1) and its
//! signature-time-stamp (RFC 3161 2.4.2, RFC 5816).

use aws_lc_rs::digest;
use cms::cert::CertificateChoices;
use cms::content_info::ContentInfo;
use cms::revocation::RevocationInfoChoice;
use cms::signed_data::{SignedData, SignerIdentifier, SignerInfo};
use der::asn1::{Any, ObjectIdentifier, OctetString};
use der::{Decode, Encode, Reader, Sequence, SliceReader};
use jiff::Timestamp;
use x509_cert::Certificate;
use x509_cert::crl::CertificateList;
use x509_cert::ext::pkix::ExtendedKeyUsage;
use x509_cert::spki::AlgorithmIdentifierOwned;
use x509_tsp::TstInfo;

use crate::path::{self, Link};
use crate::pdf::Located;
use crate::{Refusal, TrustedList};

const SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");
const DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.1");
const CONTENT_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");
const SIGNING_CERTIFICATE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.12");
const SIGNING_CERTIFICATE_V2: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.47");
const SIGNATURE_TIME_STAMP: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.14");
const TST_INFO: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.1.4");
const TIME_STAMPING: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");
const SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");
const SHA384: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.2");
const SHA512: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.3");

/// A signature whose bytes, signer and timestamp hold.
pub(crate) struct Signed {
    pub(crate) signer: Certificate,
    /// The certificates the signature carries.
    pub(crate) certificates: Vec<Vec<u8>>,
    /// The CRLs the signature carries.
    pub(crate) crls: Vec<Vec<u8>>,
    pub(crate) timestamp: Stamp,
}

/// The time a qualified time-stamping service vouches for, and its certificate.
pub(crate) struct Stamp {
    pub(crate) at: Timestamp,
    /// The certificate of the time-stamping unit with its issuer, when a trusted service issued it.
    pub(crate) link: Option<Link>,
}

/// `ESSCertIDv2` of RFC 5035 4.
#[derive(Sequence)]
struct EssCertIdV2 {
    #[asn1(optional = "true")]
    hash_algorithm: Option<AlgorithmIdentifierOwned>,
    cert_hash: OctetString,
    #[asn1(optional = "true")]
    issuer_serial: Option<Any>,
}

/// `SigningCertificateV2` of RFC 5035 3.
#[derive(Sequence)]
struct SigningCertificateV2 {
    certs: Vec<EssCertIdV2>,
    #[asn1(optional = "true")]
    policies: Option<Any>,
}

/// `ESSCertID` of RFC 2634 5.4.1, which RFC 3161 2.4.2 names for the timestamp.
#[derive(Sequence)]
struct EssCertId {
    cert_hash: OctetString,
    #[asn1(optional = "true")]
    issuer_serial: Option<Any>,
}

/// `SigningCertificate` of RFC 2634 5.4.
#[derive(Sequence)]
struct SigningCertificate {
    certs: Vec<EssCertId>,
    #[asn1(optional = "true")]
    policies: Option<Any>,
}

/// Checks the CMS signature of `located` and its timestamp.
// NOTE: RFC 5652 5.4 and 5.6: the message digest covers the signed byte ranges, and the signature
// covers the DER of the signed attributes.
pub(crate) fn check(located: &Located<'_>, trusted: &TrustedList, now: Timestamp) -> Result<Signed, Refusal> {
    let data = signed_data(&located.contents)?;
    if data.encap_content_info.econtent_type != DATA || data.encap_content_info.econtent.is_some() {
        return Err(Refusal::Unreadable);
    }
    let info = only_signer(&data)?;
    let certificates = certificates(&data);
    let signer = find(&certificates, &info.sid).ok_or(Refusal::Unreadable)?;
    let algorithm = digest_algorithm(&info.digest_alg.oid).ok_or(Refusal::Unreadable)?;
    let mut context = digest::Context::new(algorithm);
    for range in located.covered {
        context.update(range);
    }
    if attribute(info, &CONTENT_TYPE)?.decode_as::<ObjectIdentifier>().ok() != Some(DATA) {
        return Err(Refusal::Unreadable);
    }
    signed_attributes_hold(info, &signer, context.finish().as_ref())?;
    let essential = attribute(info, &SIGNING_CERTIFICATE_V2)?
        .decode_as::<SigningCertificateV2>()
        .map_err(|_| Refusal::Unreadable)?;
    if !essential.certs.first().is_some_and(|id| names(id, &signer)) {
        return Err(Refusal::Altered);
    }
    let timestamp = timestamp(info, trusted, now)?;

    Ok(Signed {
        signer,
        certificates: certificates
            .iter()
            .filter_map(|certificate| certificate.to_der().ok())
            .collect(),
        crls: crls(&data),
        timestamp,
    })
}

/// Checks the signature-time-stamp of `signer` against the qualified time-stamping services.
// NOTE: RFC 3161 2.4.2 and Appendix A: the message imprint is the hash of the signature value; the
// token names its signing certificate with ESS signingCertificate or signingCertificateV2.
fn timestamp(signer: &SignerInfo, trusted: &TrustedList, now: Timestamp) -> Result<Stamp, Refusal> {
    let values: Vec<&Any> = signer
        .unsigned_attrs
        .iter()
        .flat_map(|attrs| attrs.iter())
        .filter(|attr| attr.oid == SIGNATURE_TIME_STAMP)
        .flat_map(|attr| attr.values.iter())
        .collect();
    let [token] = values.as_slice() else {
        return Err(Refusal::Untimed);
    };
    let token = token.to_der().map_err(|_| Refusal::Untimed)?;
    let data = signed_data(&token).map_err(|_| Refusal::Untimed)?;
    let content = &data.encap_content_info;
    if content.econtent_type != TST_INFO {
        return Err(Refusal::Untimed);
    }
    let econtent = content
        .econtent
        .as_ref()
        .and_then(|content| content.decode_as::<OctetString>().ok())
        .ok_or(Refusal::Untimed)?;
    let info = TstInfo::from_der(econtent.as_bytes()).map_err(|_| Refusal::Untimed)?;
    let imprint = digest_algorithm(&info.message_imprint.hash_algorithm.oid).ok_or(Refusal::Untimed)?;
    if digest::digest(imprint, signer.signature.as_bytes()).as_ref() != info.message_imprint.hashed_message.as_bytes() {
        return Err(Refusal::Altered);
    }
    let at = Timestamp::from_second(
        i64::try_from(info.gen_time.to_unix_duration().as_secs()).map_err(|_| Refusal::Untimed)?,
    )
    .map_err(|_| Refusal::Untimed)?;
    let token_signer = only_signer(&data).map_err(|_| Refusal::Untimed)?;
    let unit = find(&certificates(&data), &token_signer.sid).ok_or(Refusal::Untimed)?;
    if attribute(token_signer, &CONTENT_TYPE)
        .ok()
        .and_then(|value| value.decode_as::<ObjectIdentifier>().ok())
        != Some(TST_INFO)
    {
        return Err(Refusal::Untimed);
    }
    let algorithm = digest_algorithm(&token_signer.digest_alg.oid).ok_or(Refusal::Untimed)?;
    signed_attributes_hold(
        token_signer,
        &unit,
        digest::digest(algorithm, econtent.as_bytes()).as_ref(),
    )
    .map_err(|_| Refusal::Untimed)?;
    if !names_unit(token_signer, &unit) || !time_stamps(&unit) || !path::valid_at(&unit, at) {
        return Err(Refusal::Untimed);
    }
    let issuer = trusted.timestamp_issuer(&unit, at, now).ok_or(Refusal::Untimed)?;

    Ok(Stamp {
        at,
        link: issuer.map(|issuer| Link {
            certificate: unit,
            issuer,
        }),
    })
}

/// Checks the message digest attribute against `digest` and the signature over the signed
/// attributes with the key of `certificate`.
fn signed_attributes_hold(info: &SignerInfo, certificate: &Certificate, expected: &[u8]) -> Result<(), Refusal> {
    let digest = attribute(info, &MESSAGE_DIGEST)?
        .decode_as::<OctetString>()
        .map_err(|_| Refusal::Unreadable)?;
    if digest.as_bytes() != expected {
        return Err(Refusal::Altered);
    }
    let attrs = info
        .signed_attrs
        .as_ref()
        .and_then(|attrs| attrs.to_der().ok())
        .ok_or(Refusal::Unreadable)?;
    let spki = &certificate.tbs_certificate.subject_public_key_info;
    if path::verifies(
        spki,
        &info.signature_algorithm.oid,
        Some(&info.digest_alg.oid),
        &attrs,
        info.signature.as_bytes(),
    ) {
        Ok(())
    } else {
        Err(Refusal::Altered)
    }
}

/// Tells whether the timestamp token names `unit` as its signing certificate.
fn names_unit(info: &SignerInfo, unit: &Certificate) -> bool {
    if let Ok(v2) = attribute(info, &SIGNING_CERTIFICATE_V2) {
        return v2
            .decode_as::<SigningCertificateV2>()
            .is_ok_and(|essential| essential.certs.first().is_some_and(|id| names(id, unit)));
    }
    let Ok(v1) = attribute(info, &SIGNING_CERTIFICATE) else {
        return false;
    };
    v1.decode_as::<SigningCertificate>().is_ok_and(|essential| {
        essential.certs.first().is_some_and(|id| {
            unit.to_der().is_ok_and(|der| {
                digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, &der).as_ref() == id.cert_hash.as_bytes()
            })
        })
    })
}

/// Tells whether an `ESSCertIDv2` holds the hash of `certificate`.
fn names(id: &EssCertIdV2, certificate: &Certificate) -> bool {
    let oid = id.hash_algorithm.as_ref().map_or(SHA256, |algorithm| algorithm.oid);
    let (Some(algorithm), Ok(der)) = (digest_algorithm(&oid), certificate.to_der()) else {
        return false;
    };
    digest::digest(algorithm, &der).as_ref() == id.cert_hash.as_bytes()
}

/// Tells whether `unit` may sign timestamps: RFC 3161 2.3 asks the one extended key usage
/// `id-kp-timeStamping`.
fn time_stamps(unit: &Certificate) -> bool {
    matches!(
        unit.tbs_certificate.get::<ExtendedKeyUsage>(),
        Ok(Some((true, usage))) if usage.0 == [TIME_STAMPING]
    )
}

/// Decodes a `ContentInfo` of signed data, with the zero bytes a PDF pads it with after it.
fn signed_data(der: &[u8]) -> Result<SignedData, Refusal> {
    let mut reader = SliceReader::new(der).map_err(|_| Refusal::Unreadable)?;
    let info = ContentInfo::decode(&mut reader).map_err(|_| Refusal::Unreadable)?;
    let rest = reader
        .read_slice(reader.remaining_len())
        .map_err(|_| Refusal::Unreadable)?;
    if info.content_type != SIGNED_DATA || rest.iter().any(|byte| *byte != 0) {
        return Err(Refusal::Unreadable);
    }
    info.content.decode_as::<SignedData>().map_err(|_| Refusal::Unreadable)
}

fn only_signer(data: &SignedData) -> Result<&SignerInfo, Refusal> {
    let mut signers = data.signer_infos.0.iter();
    match (signers.next(), signers.next()) {
        (Some(signer), None) => Ok(signer),
        _ => Err(Refusal::Unreadable),
    }
}

/// Returns the one value of the signed attribute `oid`.
fn attribute<'i>(info: &'i SignerInfo, oid: &ObjectIdentifier) -> Result<&'i Any, Refusal> {
    let mut values = info
        .signed_attrs
        .iter()
        .flat_map(|attrs| attrs.iter())
        .filter(|attr| attr.oid == *oid)
        .flat_map(|attr| attr.values.iter());
    match (values.next(), values.next()) {
        (Some(value), None) => Ok(value),
        _ => Err(Refusal::Unreadable),
    }
}

fn certificates(data: &SignedData) -> Vec<Certificate> {
    data.certificates
        .iter()
        .flat_map(|set| set.0.iter())
        .filter_map(|choice| match choice {
            CertificateChoices::Certificate(certificate) => Some(certificate.clone()),
            CertificateChoices::Other(_) => None,
        })
        .collect()
}

fn crls(data: &SignedData) -> Vec<Vec<u8>> {
    data.crls
        .iter()
        .flat_map(|set| set.0.iter())
        .filter_map(|choice| match choice {
            RevocationInfoChoice::Crl(crl) => CertificateList::to_der(crl).ok(),
            RevocationInfoChoice::Other(_) => None,
        })
        .collect()
}

/// Finds the certificate a signer identifier names.
fn find(certificates: &[Certificate], sid: &SignerIdentifier) -> Option<Certificate> {
    certificates
        .iter()
        .find(|certificate| match sid {
            SignerIdentifier::IssuerAndSerialNumber(id) => {
                certificate.tbs_certificate.issuer == id.issuer
                    && certificate.tbs_certificate.serial_number == id.serial_number
            }
            SignerIdentifier::SubjectKeyIdentifier(id) => path::key_identifier(certificate).as_ref() == Some(id),
        })
        .cloned()
}

/// The digest of a hash algorithm identifier of the SHA-2 family.
pub(crate) fn digest_algorithm(oid: &ObjectIdentifier) -> Option<&'static digest::Algorithm> {
    match *oid {
        SHA256 => Some(&digest::SHA256),
        SHA384 => Some(&digest::SHA384),
        SHA512 => Some(&digest::SHA512),
        _ => None,
    }
}
