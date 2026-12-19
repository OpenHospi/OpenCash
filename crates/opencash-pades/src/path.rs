// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The certificate path from a signer to a service of the trusted list, and the revocation of each
//! certificate on it (RFC 5280 6 and 5.3, ETSI EN 319 102-1 5.6.2).

use aws_lc_rs::signature::{self, UnparsedPublicKey, VerificationAlgorithm};
use der::asn1::{Any, ObjectIdentifier};
use der::{Decode, Encode, Sequence};
use jiff::Timestamp;
use x509_cert::Certificate;
use x509_cert::crl::CertificateList;
use x509_cert::ext::pkix::name::{DirectoryString, DistributionPointName, GeneralName};
use x509_cert::ext::pkix::{BasicConstraints, CrlDistributionPoints, KeyUsage, KeyUsages, SubjectKeyIdentifier};
use x509_cert::spki::SubjectPublicKeyInfoOwned;
use x509_cert::time::Time;

use crate::{Signer, TrustedList};

/// The most certificates between a signer and a service of the trusted list.
const MAX_DEPTH: usize = 5;

const RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const SHA256_WITH_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.11");
const SHA384_WITH_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.12");
const SHA512_WITH_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.13");
const EC: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
const P256: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");
const P384: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.132.0.34");
const ECDSA_SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.2");
const ECDSA_SHA384: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.3");
const SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");
const SHA384: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.2");
const SHA512: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.3");
const ORGANIZATION: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.10");
const ORGANIZATION_IDENTIFIER: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.4.97");
const QC_STATEMENTS: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.1.3");
const QC_COMPLIANCE: ObjectIdentifier = ObjectIdentifier::new_unwrap("0.4.0.1862.1.1");
const QC_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("0.4.0.1862.1.6");
const QC_TYPE_ESEAL: ObjectIdentifier = ObjectIdentifier::new_unwrap("0.4.0.1862.1.6.2");

/// A certificate on a path and the certificate that issued it.
pub(crate) struct Link {
    pub(crate) certificate: Certificate,
    pub(crate) issuer: Certificate,
}

/// What the CRLs say of a certificate at the time of signing.
pub(crate) enum Revocation {
    Good,
    Revoked,
    /// No CRL covers it; the addresses its certificate names for one.
    Unknown(Vec<String>),
}

/// `QCStatement` of RFC 3739 3.2.6.
#[derive(Sequence)]
struct QcStatement {
    statement_id: ObjectIdentifier,
    #[asn1(optional = "true")]
    statement_info: Option<Any>,
}

/// Builds the path from `leaf` through the certificates of `pool` to a CA/QC service for seals of
/// the trusted list, each certificate valid at `at`.
pub(crate) fn build(leaf: &Certificate, pool: &[Vec<u8>], at: Timestamp, trusted: &TrustedList) -> Option<Vec<Link>> {
    if !signs(leaf) {
        return None;
    }
    let pool: Vec<Certificate> = pool.iter().filter_map(|der| Certificate::from_der(der).ok()).collect();
    let mut path = Vec::new();
    let mut current = leaf.clone();
    for _ in 0..MAX_DEPTH {
        if !valid_at(&current, at) {
            return None;
        }
        if let Some(anchor) = trusted.seal_issuer(&current, at) {
            path.push(Link {
                certificate: current,
                issuer: anchor,
            });
            return Some(path);
        }
        let issuer = pool
            .iter()
            .find(|candidate| is_ca(candidate) && issued(&current, candidate))?
            .clone();
        path.push(Link {
            certificate: current,
            issuer: issuer.clone(),
        });
        current = issuer;
    }
    None
}

/// Tells what the CRLs among `crls` say of the certificate of `link` at `at`: a CRL of its issuer,
/// signed by it, that was current at `at` or issued after it.
pub(crate) fn revocation(link: &Link, crls: &[Vec<u8>], at: Timestamp) -> Revocation {
    let certificate = &link.certificate.tbs_certificate;
    let covering = crls
        .iter()
        .filter_map(|der| CertificateList::from_der(der).ok())
        .find(|crl| {
            let tbs = &crl.tbs_cert_list;
            tbs.issuer == certificate.issuer
                && tbs
                    .next_update
                    .is_none_or(|next| instant(next).is_some_and(|next| next >= at))
                && tbs.to_der().is_ok_and(|der| {
                    verifies(
                        &link.issuer.tbs_certificate.subject_public_key_info,
                        &crl.signature_algorithm.oid,
                        None,
                        &der,
                        crl.signature.raw_bytes(),
                    )
                })
        });
    let Some(crl) = covering else {
        return Revocation::Unknown(distribution_points(&link.certificate));
    };
    let revoked = crl.tbs_cert_list.revoked_certificates.iter().flatten().any(|entry| {
        entry.serial_number == certificate.serial_number
            && instant(entry.revocation_date).is_none_or(|revoked| revoked <= at)
    });
    if revoked { Revocation::Revoked } else { Revocation::Good }
}

/// Tells whether `issuer` signed `certificate`.
pub(crate) fn issued(certificate: &Certificate, issuer: &Certificate) -> bool {
    certificate.tbs_certificate.issuer == issuer.tbs_certificate.subject
        && certificate.tbs_certificate.to_der().is_ok_and(|tbs| {
            verifies(
                &issuer.tbs_certificate.subject_public_key_info,
                &certificate.signature_algorithm.oid,
                None,
                &tbs,
                certificate.signature.raw_bytes(),
            )
        })
}

/// Tells whether `certificate` is valid at `at`.
pub(crate) fn valid_at(certificate: &Certificate, at: Timestamp) -> bool {
    let validity = &certificate.tbs_certificate.validity;
    match (instant(validity.not_before), instant(validity.not_after)) {
        (Some(from), Some(to)) => from <= at && at <= to,
        _ => false,
    }
}

/// Verifies `signature` over `message` with the key `spki`, by the signature algorithm `algorithm`,
/// or for a bare `rsaEncryption` of RFC 5754 by the digest `digest`.
pub(crate) fn verifies(
    spki: &SubjectPublicKeyInfoOwned,
    algorithm: &ObjectIdentifier,
    digest: Option<&ObjectIdentifier>,
    message: &[u8],
    signature: &[u8],
) -> bool {
    let curve = spki
        .algorithm
        .parameters
        .as_ref()
        .and_then(|parameters| parameters.decode_as::<ObjectIdentifier>().ok());
    let verification: &'static dyn VerificationAlgorithm = match (spki.algorithm.oid, *algorithm, digest.copied()) {
        (RSA, SHA256_WITH_RSA, _) | (RSA, RSA, Some(SHA256)) => &signature::RSA_PKCS1_2048_8192_SHA256,
        (RSA, SHA384_WITH_RSA, _) | (RSA, RSA, Some(SHA384)) => &signature::RSA_PKCS1_2048_8192_SHA384,
        (RSA, SHA512_WITH_RSA, _) | (RSA, RSA, Some(SHA512)) => &signature::RSA_PKCS1_2048_8192_SHA512,
        (EC, ECDSA_SHA256, _) if curve == Some(P256) => &signature::ECDSA_P256_SHA256_ASN1,
        (EC, ECDSA_SHA384, _) if curve == Some(P256) => &signature::ECDSA_P256_SHA384_ASN1,
        (EC, ECDSA_SHA256, _) if curve == Some(P384) => &signature::ECDSA_P384_SHA256_ASN1,
        (EC, ECDSA_SHA384, _) if curve == Some(P384) => &signature::ECDSA_P384_SHA384_ASN1,
        _ => return false,
    };
    let Some(key) = spki.subject_public_key.as_bytes() else {
        return false;
    };
    UnparsedPublicKey::new(verification, key)
        .verify(message, signature)
        .is_ok()
}

/// Returns the subject key identifier of `certificate`.
pub(crate) fn key_identifier(certificate: &Certificate) -> Option<SubjectKeyIdentifier> {
    certificate
        .tbs_certificate
        .get::<SubjectKeyIdentifier>()
        .ok()
        .flatten()
        .map(|(_, id)| id)
}

/// Reads what the sealing certificate says of its holder.
pub(crate) fn signer(certificate: &Certificate) -> Signer {
    let tbs = &certificate.tbs_certificate;
    let attribute = |oid: ObjectIdentifier| {
        tbs.subject
            .0
            .iter()
            .flat_map(|rdn| rdn.0.iter())
            .find(|attribute| attribute.oid == oid)
            .and_then(|attribute| attribute.value.to_der().ok())
            .and_then(|der| DirectoryString::from_der(&der).ok())
            .map(|value| match value {
                DirectoryString::PrintableString(text) => text.to_string(),
                DirectoryString::TeletexString(text) => text.to_string(),
                DirectoryString::Utf8String(text) => text,
            })
    };
    let serial: String = tbs
        .serial_number
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();

    Signer {
        serial,
        issuer: tbs.issuer.to_string(),
        organization: attribute(ORGANIZATION),
        organization_identifier: attribute(ORGANIZATION_IDENTIFIER),
        qualified_seal: qualified_seal(certificate),
    }
}

/// Tells whether the QC statements of `certificate` hold `QcCompliance` and `QcType` `eseal`.
// NOTE: ETSI EN 319 412-5 V2.4.1 4.2.1 and 4.2.3.
fn qualified_seal(certificate: &Certificate) -> bool {
    let statements: Vec<QcStatement> = certificate
        .tbs_certificate
        .extensions
        .iter()
        .flatten()
        .find(|extension| extension.extn_id == QC_STATEMENTS)
        .and_then(|extension| Vec::<QcStatement>::from_der(extension.extn_value.as_bytes()).ok())
        .unwrap_or_default();
    let compliant = statements
        .iter()
        .any(|statement| statement.statement_id == QC_COMPLIANCE);
    let seal = statements
        .iter()
        .filter(|statement| statement.statement_id == QC_TYPE)
        .filter_map(|statement| statement.statement_info.as_ref())
        .filter_map(|info| info.decode_as::<Vec<ObjectIdentifier>>().ok())
        .any(|types| types.contains(&QC_TYPE_ESEAL));
    compliant && seal
}

/// Tells whether a signer's key may sign: without a key usage, or with `digitalSignature` or
/// `nonRepudiation` (RFC 5280 4.2.1.3).
fn signs(certificate: &Certificate) -> bool {
    match certificate.tbs_certificate.get::<KeyUsage>() {
        Ok(None) => true,
        Ok(Some((_, usage))) => {
            usage.0.contains(KeyUsages::DigitalSignature) || usage.0.contains(KeyUsages::NonRepudiation)
        }
        Err(_) => false,
    }
}

fn is_ca(certificate: &Certificate) -> bool {
    matches!(
        certificate.tbs_certificate.get::<BasicConstraints>(),
        Ok(Some((_, constraints))) if constraints.ca
    )
}

/// Returns the http and https addresses of the CRL distribution points of `certificate`.
fn distribution_points(certificate: &Certificate) -> Vec<String> {
    let Ok(Some((_, points))) = certificate.tbs_certificate.get::<CrlDistributionPoints>() else {
        return Vec::new();
    };
    points
        .0
        .iter()
        .filter_map(|point| match &point.distribution_point {
            Some(DistributionPointName::FullName(names)) => Some(names),
            _ => None,
        })
        .flatten()
        .filter_map(|name| match name {
            GeneralName::UniformResourceIdentifier(uri) => Some(uri.to_string()),
            _ => None,
        })
        .filter(|uri| uri.starts_with("http://") || uri.starts_with("https://"))
        .collect()
}

/// Returns a certificate time as an instant.
pub(crate) fn instant(time: Time) -> Option<Timestamp> {
    let seconds = i64::try_from(time.to_unix_duration().as_secs()).ok()?;
    Timestamp::from_second(seconds).ok()
}
