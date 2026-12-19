// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Verifies a PDF sealed under PAdES baseline (ETSI EN 319 142-1) against a trusted list (ETSI TS
//! 119 612): the signed revision and what later revisions add, the CAdES signature (RFC 5652), its
//! RFC 3161 timestamp, the certificate path at the time of that timestamp (RFC 5280) and the
//! revocation of each certificate from the CRLs the file or the caller holds. The file is read in
//! memory only, and the verifier never fetches anything itself.

mod path;
mod pdf;
mod signature;
mod structure;
mod trusted_list;

use jiff::Timestamp;

pub use trusted_list::{TrustedList, TrustedListError};

/// The most pages the verifier reads the text of.
const MAX_PAGES: usize = 50;

/// The most bytes the content of all pages may decompress to together, and the most one stream
/// of the file may decompress to while it loads.
// NOTE: OWASP ASVS 5.0 5.2.3: an upload is checked against a maximum uncompressed size before it
// is expanded; a sealed extract of a few pages decodes to well under a megabyte.
const MAX_DECOMPRESSED: usize = 16 * 1024 * 1024;

/// The most bytes the certificates and CRLs of the document security store may decompress to
/// together.
const MAX_VALIDATION_BYTES: usize = 16 * 1024 * 1024;

/// A PDF whose seal verified: the text of its signed revision, when it was sealed, and by whom.
#[derive(Debug, Clone)]
pub struct Sealed {
    /// The text of the signed revision, page after page, one text run a line.
    pub text: String,
    /// The time of the qualified timestamp on the signature.
    pub signed_at: Timestamp,
    /// The certificate that sealed it.
    pub signer: Signer,
}

/// What the sealing certificate says of its holder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signer {
    /// The serial number, in hexadecimal.
    pub serial: String,
    /// The issuer, as RFC 4514 writes a name.
    pub issuer: String,
    /// The `O` of the subject.
    pub organization: Option<String>,
    /// The `organizationIdentifier` of the subject (ETSI EN 319 412-1 5.1.4), such as
    /// `NTRNL-59581883`.
    pub organization_identifier: Option<String>,
    /// Whether the certificate states it is an EU qualified certificate for an electronic seal:
    /// `QcCompliance` and `QcType` `eseal` (ETSI EN 319 412-5 4.2.1 and 4.2.3).
    pub qualified_seal: bool,
}

/// Why a PDF is no sealed document the trusted list vouches for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The file is no PDF the verifier reads, or its signature is not PAdES.
    #[error("the file is no sealed PDF the verifier reads")]
    Unreadable,
    /// The PDF has no signature.
    #[error("the PDF has no signature")]
    Unsigned,
    /// The signed bytes, the signature or what a later revision changed do not hold.
    #[error("the PDF was changed after it was sealed")]
    Altered,
    /// The signature has no timestamp of a qualified time-stamping service.
    #[error("the signature has no qualified timestamp")]
    Untimed,
    /// The signing certificate leads to no qualified service for seals at the time of signing.
    #[error("the seal does not lead to a qualified service of the trusted list")]
    Untrusted,
    /// A certificate was revoked at the time of signing.
    #[error("a certificate of the seal was revoked")]
    Revoked,
    /// No CRL that covers the time of signing was found for a certificate; the addresses its
    /// certificate names to fetch one from.
    #[error("no revocation information for a certificate of the seal")]
    RevocationMissing(Vec<String>),
}

/// Verifies the one signature of `pdf` against `trusted` at `now`, with the CRLs `pdf` holds and
/// the DER CRLs in `fetched`.
///
/// # Errors
///
/// Returns the [`Refusal`] of the first check that fails.
// NOTE: ETSI EN 319 142-1 V1.3.1 6.3 n): the time of signing comes from the
// signature-time-stamp, as the seal carries no /M and no signing-time.
pub fn verify(pdf: &[u8], trusted: &TrustedList, fetched: &[Vec<u8>], now: Timestamp) -> Result<Sealed, Refusal> {
    let located = pdf::locate(pdf)?;
    let signed = signature::check(&located, trusted, now)?;
    let signed_at = signed.timestamp.at;
    let mut pool = signed.certificates.clone();
    pool.extend(located.certificates.iter().cloned());
    let chain = path::build(&signed.signer, &pool, signed_at, trusted).ok_or(Refusal::Untrusted)?;
    let mut crls = signed.crls.clone();
    crls.extend(located.crls.iter().cloned());
    crls.extend(fetched.iter().cloned());
    // A certificate without an answer and without an address to fetch one stays unknown too.
    let (mut unknown, mut missing) = (false, Vec::new());
    for link in chain.iter().chain(signed.timestamp.link.iter()) {
        match path::revocation(link, &crls, signed_at) {
            path::Revocation::Good => {}
            path::Revocation::Revoked => return Err(Refusal::Revoked),
            path::Revocation::Unknown(addresses) => {
                unknown = true;
                missing.extend(addresses);
            }
        }
    }
    if unknown {
        missing.sort();
        missing.dedup();
        return Err(Refusal::RevocationMissing(missing));
    }
    let text = pdf::text(&located.revision)?;

    Ok(Sealed {
        text,
        signed_at,
        signer: path::signer(&signed.signer),
    })
}
