// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Builds synthetic sealed PDFs for the tests: a trusted CA for seals with a fake "Kamer van
//! Koophandel" qualified seal, a qualified time-stamping unit, their CRLs and the trusted list that
//! names both, plus a CA no list names. Every key is generated for the run; nothing is real.

use std::sync::OnceLock;

use aws_lc_rs::digest;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::content_info::{CmsVersion, ContentInfo};
use cms::signed_data::{
    CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo, SignerInfos,
};
use der::asn1::{Any, GeneralizedTime, Null, ObjectIdentifier, OctetString, SetOfVec};
use der::{Decode, Encode, Sequence};
use jiff::Timestamp;
use rcgen::{
    CertificateParams, CertificateRevocationListParams, CrlDistributionPoint, CustomExtension, DistinguishedName,
    DnType, IsCa, Issuer, KeyIdMethod, KeyPair, KeyUsagePurpose, PKCS_ECDSA_P256_SHA256, PKCS_RSA_SHA256,
    RevokedCertParams, SerialNumber, SigningKey, date_time_ymd,
};
use x509_cert::Certificate;
use x509_cert::attr::Attribute;
use x509_cert::spki::AlgorithmIdentifierOwned;
use x509_tsp::{MessageImprint, TspVersion, TstInfo};

/// The organizationIdentifier of the Kamer van Koophandel, which its seal carries.
pub const KVK_ORGANIZATION_IDENTIFIER: &str = "NTRNL-59581883";
/// Where the synthetic CA for seals publishes its CRL.
pub const CA_CRL_URL: &str = "http://crl.example.test/seals.crl";
/// Where the synthetic time-stamping CA publishes its CRL.
pub const STAMPS_CRL_URL: &str = "http://crl.example.test/stamps.crl";
/// A CRL address at the loopback address, which nothing may fetch.
pub const LOOPBACK_CRL_URL: &str = "http://127.0.0.1/stamps.crl";

const CONTENTS_BYTES: usize = 24 * 1024;

/// A CA of the fixtures with its key.
struct Ca {
    params: CertificateParams,
    key: KeyPair,
    certificate: Vec<u8>,
}

impl Ca {
    fn issuer(&self) -> Issuer<'_, &KeyPair> {
        Issuer::from_params(&self.params, &self.key)
    }
}

/// A leaf certificate of the fixtures with its key.
struct Leaf {
    key: KeyPair,
    certificate: Vec<u8>,
}

/// The synthetic PKI of the tests.
pub struct Pki {
    seals: Ca,
    stamps: Ca,
    stranger: Ca,
    kvk: Leaf,
    other: Leaf,
    revoked: Leaf,
    untrusted: Leaf,
    unit: Leaf,
    /// A time-stamping unit whose certificate names no CRL.
    bare_unit: Leaf,
    /// A time-stamping unit whose certificate names a CRL at the loopback address.
    loopback_unit: Leaf,
}

/// Who seals a fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sealer {
    /// The fake qualified seal of the Kamer van Koophandel.
    Kvk,
    /// A qualified seal of another organisation under the same trusted CA.
    OtherOrganisation,
    /// The fake KvK seal, revoked before the time of signing.
    Revoked,
    /// A KvK-looking seal from a CA no trusted list names.
    Untrusted,
}

/// A sealed PDF to build.
pub struct Seal {
    /// The lines of text of its one page.
    pub lines: Vec<String>,
    /// The time the timestamp states.
    pub at: Timestamp,
    pub sealer: Sealer,
    /// Whether a later revision adds a document security store with the CRLs.
    pub dss: bool,
    /// Whether the signature carries a timestamp.
    pub stamped: bool,
    /// Which CRL address the time-stamping unit's certificate names.
    pub unit: Unit,
}

/// The CRL address of the time-stamping unit of a fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// [`STAMPS_CRL_URL`].
    Listed,
    /// None.
    Bare,
    /// [`LOOPBACK_CRL_URL`].
    Loopback,
}

impl Seal {
    /// A KvK seal of `lines`, stamped now, with its CRLs in a document security store.
    pub fn new(lines: &[&str]) -> Self {
        Self {
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            at: Timestamp::now(),
            sealer: Sealer::Kvk,
            dss: true,
            stamped: true,
            unit: Unit::Listed,
        }
    }

    /// Builds the PDF.
    pub fn pdf(&self) -> Vec<u8> {
        let pki = pki();
        let leaf = match self.sealer {
            Sealer::Kvk => &pki.kvk,
            Sealer::OtherOrganisation => &pki.other,
            Sealer::Revoked => &pki.revoked,
            Sealer::Untrusted => &pki.untrusted,
        };
        let (mut pdf, hole) = unsigned_revision(&self.lines);
        let mut data = pdf[..hole.0].to_vec();
        data.extend_from_slice(&pdf[hole.1..]);
        let unit = match self.unit {
            Unit::Listed => &pki.unit,
            Unit::Bare => &pki.bare_unit,
            Unit::Loopback => &pki.loopback_unit,
        };
        let cms = pki.sign(leaf, &data, self.stamped.then_some((unit, self.at)));
        let hex: String = cms.iter().map(|byte| format!("{byte:02x}")).collect();
        assert!(
            hex.len() <= CONTENTS_BYTES * 2,
            "the signature outgrows its placeholder"
        );
        pdf[hole.0 + 1..hole.0 + 1 + hex.len()].copy_from_slice(hex.as_bytes());
        if self.dss {
            let crls = [pki.crl(&pki.seals), pki.crl(&pki.stamps), pki.crl(&pki.stranger)];
            pdf = with_dss(&pdf, &crls);
        }
        pdf
    }
}

/// Returns the PKI of the run, made once.
pub fn pki() -> &'static Pki {
    static PKI: OnceLock<Pki> = OnceLock::new();
    PKI.get_or_init(Pki::new)
}

impl Pki {
    fn new() -> Self {
        let seals = ca("Synthetic Organisatie Services CA");
        let stamps = ca("Synthetic Time-Stamping CA");
        let stranger = ca("Synthetic Untrusted CA");
        let kvk = seal_leaf(&seals, KVK_ORGANIZATION_IDENTIFIER, "Kamer van Koophandel", 101);
        let other = seal_leaf(&seals, "NTRNL-00000000", "Voorbeeld Organisatie", 102);
        let revoked = seal_leaf(&seals, KVK_ORGANIZATION_IDENTIFIER, "Kamer van Koophandel", 103);
        let untrusted = seal_leaf(&stranger, KVK_ORGANIZATION_IDENTIFIER, "Kamer van Koophandel", 104);
        let unit = unit_leaf(&stamps, 201, Some(STAMPS_CRL_URL));
        let bare_unit = unit_leaf(&stamps, 202, None);
        let loopback_unit = unit_leaf(&stamps, 203, Some(LOOPBACK_CRL_URL));
        Self {
            seals,
            stamps,
            stranger,
            kvk,
            other,
            revoked,
            untrusted,
            unit,
            bare_unit,
            loopback_unit,
        }
    }

    /// Returns the DER CRL of the CA for seals, which lists the revoked seal.
    pub fn seals_crl(&self) -> Vec<u8> {
        self.crl(&self.seals)
    }

    /// Returns the DER CRL of the time-stamping CA.
    pub fn stamps_crl(&self) -> Vec<u8> {
        self.crl(&self.stamps)
    }

    /// Returns a trusted list (ETSI TS 119 612) that names the CA for seals as CA/QC for seals and
    /// the time-stamping CA as QTST, both granted since 2020.
    pub fn trusted_list(&self) -> String {
        let service = |kind: &str, certificate: &[u8], uses: &str| {
            format!(
                "<TSPService><ServiceInformation>\
                 <ServiceTypeIdentifier>http://uri.etsi.org/TrstSvc/Svctype/{kind}</ServiceTypeIdentifier>\
                 <ServiceName><Name xml:lang=\"en\">Synthetic</Name></ServiceName>\
                 <ServiceDigitalIdentity><DigitalId><X509Certificate>{}</X509Certificate></DigitalId></ServiceDigitalIdentity>\
                 <ServiceStatus>http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/granted</ServiceStatus>\
                 <StatusStartingTime>2020-01-01T00:00:00Z</StatusStartingTime>{uses}\
                 </ServiceInformation></TSPService>",
                STANDARD.encode(certificate)
            )
        };
        let seals = "<ServiceInformationExtensions><Extension Critical=\"true\"><AdditionalServiceInformation>\
             <URI xml:lang=\"en\">http://uri.etsi.org/TrstSvc/TrustedList/SvcInfoExt/ForeSeals</URI>\
             </AdditionalServiceInformation></Extension></ServiceInformationExtensions>";
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <TrustServiceStatusList xmlns=\"http://uri.etsi.org/02231/v2#\"><TrustServiceProviderList>\
             <TrustServiceProvider><TSPServices>{}{}</TSPServices></TrustServiceProvider>\
             </TrustServiceProviderList></TrustServiceStatusList>",
            service("CA/QC", &self.seals.certificate, seals),
            service("TSA/QTST", &self.stamps.certificate, ""),
        )
    }

    fn crl(&self, ca: &Ca) -> Vec<u8> {
        let revoked = x509_cert::Certificate::from_der(&self.revoked.certificate).unwrap();
        let revoked_certs = if std::ptr::eq(ca, &self.seals) {
            vec![RevokedCertParams {
                serial_number: SerialNumber::from_slice(revoked.tbs_certificate.serial_number.as_bytes()),
                revocation_time: date_time_ymd(2021, 1, 1),
                reason_code: None,
                invalidity_date: None,
            }]
        } else {
            Vec::new()
        };
        CertificateRevocationListParams {
            this_update: date_time_ymd(2021, 1, 2),
            next_update: date_time_ymd(2090, 1, 1),
            crl_number: SerialNumber::from(1),
            issuing_distribution_point: None,
            revoked_certs,
            key_identifier_method: KeyIdMethod::Sha256,
        }
        .signed_by(&ca.issuer())
        .unwrap()
        .der()
        .to_vec()
    }

    /// Signs `data` as a detached CAdES signature of `leaf`, with a timestamp of `at`.
    fn sign(&self, leaf: &Leaf, data: &[u8], stamp: Option<(&Leaf, Timestamp)>) -> Vec<u8> {
        let certificate = Certificate::from_der(&leaf.certificate).unwrap();
        let digest = digest::digest(&digest::SHA256, data);
        let signed_attrs = attributes(vec![
            attribute("1.2.840.113549.1.9.3", &oid("1.2.840.113549.1.7.1")),
            attribute("1.2.840.113549.1.9.4", &OctetString::new(digest.as_ref()).unwrap()),
            attribute("1.2.840.113549.1.9.16.2.47", &signing_certificate_v2(&leaf.certificate)),
        ]);
        let signature = leaf.key.sign(&signed_attrs.to_der().unwrap()).unwrap();
        let unsigned_attrs = stamp.map(|(unit, at)| {
            attributes(vec![Attribute {
                oid: oid("1.2.840.113549.1.9.16.2.14"),
                values: SetOfVec::try_from(vec![Any::from_der(&self.stamp(unit, &signature, at)).unwrap()]).unwrap(),
            }])
        });
        let info = SignerInfo {
            version: CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: certificate.tbs_certificate.issuer.clone(),
                serial_number: certificate.tbs_certificate.serial_number.clone(),
            }),
            digest_alg: algorithm("2.16.840.1.101.3.4.2.1", false),
            signed_attrs: Some(signed_attrs),
            signature_algorithm: algorithm("1.2.840.113549.1.1.11", true),
            signature: OctetString::new(signature).unwrap(),
            unsigned_attrs,
        };
        content_info(
            EncapsulatedContentInfo {
                econtent_type: oid("1.2.840.113549.1.7.1"),
                econtent: None,
            },
            certificate,
            info,
        )
    }

    /// Returns an RFC 3161 timestamp token over `signature` for `at`.
    fn stamp(&self, leaf: &Leaf, signature: &[u8], at: Timestamp) -> Vec<u8> {
        let unit = Certificate::from_der(&leaf.certificate).unwrap();
        let info = TstInfo {
            version: TspVersion::V1,
            policy: oid("1.2.3.4"),
            message_imprint: MessageImprint {
                hash_algorithm: algorithm("2.16.840.1.101.3.4.2.1", false),
                hashed_message: OctetString::new(digest::digest(&digest::SHA256, signature).as_ref()).unwrap(),
            },
            serial_number: der::asn1::Int::new(&[1]).unwrap(),
            gen_time: GeneralizedTime::from_unix_duration(std::time::Duration::from_secs(
                u64::try_from(at.as_second()).unwrap(),
            ))
            .unwrap(),
            accuracy: None,
            ordering: false,
            nonce: None,
            tsa: None,
            extensions: None,
        }
        .to_der()
        .unwrap();
        let signed_attrs = attributes(vec![
            attribute("1.2.840.113549.1.9.3", &oid("1.2.840.113549.1.9.16.1.4")),
            attribute(
                "1.2.840.113549.1.9.4",
                &OctetString::new(digest::digest(&digest::SHA256, &info).as_ref()).unwrap(),
            ),
            attribute("1.2.840.113549.1.9.16.2.47", &signing_certificate_v2(&leaf.certificate)),
        ]);
        let signature = leaf.key.sign(&signed_attrs.to_der().unwrap()).unwrap();
        let signer = SignerInfo {
            version: CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: unit.tbs_certificate.issuer.clone(),
                serial_number: unit.tbs_certificate.serial_number.clone(),
            }),
            digest_alg: algorithm("2.16.840.1.101.3.4.2.1", false),
            signed_attrs: Some(signed_attrs),
            signature_algorithm: algorithm("1.2.840.10045.4.3.2", false),
            signature: OctetString::new(signature).unwrap(),
            unsigned_attrs: None,
        };
        content_info(
            EncapsulatedContentInfo {
                econtent_type: oid("1.2.840.113549.1.9.16.1.4"),
                econtent: Some(Any::encode_from(&OctetString::new(info).unwrap()).unwrap()),
            },
            unit,
            signer,
        )
    }
}

fn ca(name: &str) -> Ca {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CountryName, "NL");
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(2090, 1, 1);
    let certificate = params.self_signed(&key).unwrap().der().to_vec();
    Ca {
        params,
        key,
        certificate,
    }
}

fn leaf_params(name: &str, serial: u64) -> CertificateParams {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CountryName, "NL");
    params.distinguished_name.push(DnType::CommonName, name);
    params.serial_number = Some(SerialNumber::from(serial));
    params.not_before = date_time_ymd(2020, 6, 1);
    params.not_after = date_time_ymd(2089, 1, 1);
    params
}

/// A time-stamping unit of the time-stamping CA, with id-kp-timeStamping as its one, critical
/// extended key usage (RFC 3161 2.3) and the CRL address `crl`, if any.
fn unit_leaf(stamps: &Ca, serial: u64, crl: Option<&str>) -> Leaf {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut params = leaf_params("Synthetic Time-Stamping Unit", serial);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let mut usage = CustomExtension::from_oid_content(
        &[2, 5, 29, 37],
        vec![0x30, 0x0a, 0x06, 0x08, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x08],
    );
    usage.set_criticality(true);
    params.custom_extensions.push(usage);
    params.crl_distribution_points = crl
        .map(|uri| CrlDistributionPoint {
            uris: vec![uri.to_owned()],
        })
        .into_iter()
        .collect();
    let certificate = params.signed_by(&key, &stamps.issuer()).unwrap().der().to_vec();
    Leaf { key, certificate }
}

/// A qualified seal: QcCompliance and QcType eseal (ETSI EN 319 412-5), an organizationIdentifier
/// and a CRL distribution point.
fn seal_leaf(ca: &Ca, organization_identifier: &str, organization: &str, serial: u64) -> Leaf {
    let key = KeyPair::generate_for(&PKCS_RSA_SHA256).unwrap();
    let mut params = leaf_params(organization, serial);
    params
        .distinguished_name
        .push(DnType::CustomDnType(vec![2, 5, 4, 97]), organization_identifier);
    params.distinguished_name.push(DnType::OrganizationName, organization);
    params.key_usages = vec![KeyUsagePurpose::ContentCommitment];
    params.crl_distribution_points = vec![CrlDistributionPoint {
        uris: vec![CA_CRL_URL.to_owned()],
    }];
    // QCStatements: QcCompliance, and QcType with id-etsi-qct-eseal.
    params.custom_extensions.push(CustomExtension::from_oid_content(
        &[1, 3, 6, 1, 5, 5, 7, 1, 3],
        vec![
            0x30, 0x1f, 0x30, 0x08, 0x06, 0x06, 0x04, 0x00, 0x8e, 0x46, 0x01, 0x01, 0x30, 0x13, 0x06, 0x06, 0x04, 0x00,
            0x8e, 0x46, 0x01, 0x06, 0x30, 0x09, 0x06, 0x07, 0x04, 0x00, 0x8e, 0x46, 0x01, 0x06, 0x02,
        ],
    ));
    let certificate = params.signed_by(&key, &ca.issuer()).unwrap().der().to_vec();
    Leaf { key, certificate }
}

#[derive(Sequence)]
struct EssCertIdV2 {
    cert_hash: OctetString,
}

#[derive(Sequence)]
struct SigningCertificateV2 {
    certs: Vec<EssCertIdV2>,
}

fn signing_certificate_v2(certificate: &[u8]) -> SigningCertificateV2 {
    SigningCertificateV2 {
        certs: vec![EssCertIdV2 {
            cert_hash: OctetString::new(digest::digest(&digest::SHA256, certificate).as_ref()).unwrap(),
        }],
    }
}

fn oid(text: &str) -> ObjectIdentifier {
    ObjectIdentifier::new(text).unwrap()
}

fn algorithm(text: &str, null: bool) -> AlgorithmIdentifierOwned {
    AlgorithmIdentifierOwned {
        oid: oid(text),
        parameters: null.then(|| Any::encode_from(&Null).unwrap()),
    }
}

fn attribute(text: &str, value: &impl Encode) -> Attribute {
    Attribute {
        oid: oid(text),
        values: SetOfVec::try_from(vec![Any::from_der(&value.to_der().unwrap()).unwrap()]).unwrap(),
    }
}

fn attributes(list: Vec<Attribute>) -> SetOfVec<Attribute> {
    SetOfVec::try_from(list).unwrap()
}

fn content_info(content: EncapsulatedContentInfo, certificate: Certificate, signer: SignerInfo) -> Vec<u8> {
    let data = SignedData {
        version: CmsVersion::V3,
        digest_algorithms: SetOfVec::try_from(vec![algorithm("2.16.840.1.101.3.4.2.1", false)]).unwrap(),
        encap_content_info: content,
        certificates: Some(CertificateSet(
            SetOfVec::try_from(vec![CertificateChoices::Certificate(certificate)]).unwrap(),
        )),
        crls: None,
        signer_infos: SignerInfos(SetOfVec::try_from(vec![signer]).unwrap()),
    };
    ContentInfo {
        content_type: oid("1.2.840.113549.1.7.2"),
        content: Any::encode_from(&data).unwrap(),
    }
    .to_der()
    .unwrap()
}

/// Writes a one-page PDF with an empty signature placeholder and returns it with the offsets of
/// the `<` and after the `>` of `/Contents`.
fn unsigned_revision(lines: &[String]) -> (Vec<u8>, (usize, usize)) {
    let mut stream = String::from("BT /F1 10 Tf 14 TL 50 800 Td\n");
    for line in lines {
        let escaped = line.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
        stream.push_str(&format!("({escaped}) Tj T*\n"));
    }
    stream.push_str("ET");
    let placeholder = "0".repeat(CONTENTS_BYTES * 2);
    let objects = [
        catalog(None),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R/Annots[7 0 R]>>"
            .to_owned(),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_owned(),
        format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()),
        "<</Fields[7 0 R]/SigFlags 3>>".to_owned(),
        "<</FT/Sig/Subtype/Widget/Rect[0 0 0 0]/F 132/P 3 0 R/T(Signature1)/V 8 0 R>>".to_owned(),
        format!(
            "<</Type/Sig/Filter/Adobe.PPKLite/SubFilter/ETSI.CAdES.detached/ByteRange[0 AAAAAAAAAA BBBBBBBBBB CCCCCCCCCC]/Contents<{placeholder}>>>"
        ),
        "<</Producer(OpenCash fixtures)>>".to_owned(),
    ];
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<</Size {}/Root 1 0 R/Info 9 0 R>>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    let open = find(&pdf, b"/Contents<");
    let start = open + "/Contents".len();
    let end = start + 2 + placeholder.len();
    let range = format!("{start:10} {end:10} {:10}", pdf.len() - end);
    let at = find(&pdf, b"AAAAAAAAAA");
    pdf[at..at + range.len()].copy_from_slice(range.as_bytes());
    (pdf, (start, end))
}

/// The catalog of a fixture, with its document security store when given.
pub fn catalog(dss: Option<u32>) -> String {
    let dss = dss.map(|id| format!("/DSS {id} 0 R")).unwrap_or_default();
    format!("<</Type/Catalog/Pages 2 0 R/AcroForm 6 0 R{dss}>>")
}

/// Appends a revision with a document security store of `crls` and the certificates of the PKI.
fn with_dss(pdf: &[u8], crls: &[Vec<u8>]) -> Vec<u8> {
    let pki = pki();
    let certificates = [&pki.kvk.certificate, &pki.unit.certificate, &pki.seals.certificate];
    let mut objects: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut next = 10;
    let mut stream_ids = |items: &[&Vec<u8>], objects: &mut Vec<(u32, Vec<u8>)>| -> Vec<u32> {
        items
            .iter()
            .map(|item| {
                let id = next;
                next += 1;
                let mut object = format!("<</Length {}>>stream\n", item.len()).into_bytes();
                object.extend_from_slice(item);
                object.extend_from_slice(b"\nendstream");
                objects.push((id, object));
                id
            })
            .collect()
    };
    let crl_ids = stream_ids(&crls.iter().collect::<Vec<_>>(), &mut objects);
    let certificate_ids = stream_ids(&certificates, &mut objects);
    let list = |ids: &[u32]| ids.iter().map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ");
    let dss = 9 + u32::try_from(objects.len()).unwrap() + 2;
    objects.push((
        dss,
        format!("<</CRLs[{}]/Certs[{}]>>", list(&crl_ids), list(&certificate_ids)).into_bytes(),
    ));
    objects.push((1, catalog(Some(dss)).into_bytes()));
    append(pdf, &objects)
}

/// Appends an incremental update with `objects` (ISO 32000-1 7.5.6).
pub fn append(pdf: &[u8], objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let previous = {
        let at = pdf.windows(9).rposition(|window| window == b"startxref").unwrap() + 9;
        let text = std::str::from_utf8(&pdf[at..]).unwrap();
        text.split_whitespace().next().unwrap().to_owned()
    };
    let mut out = pdf.to_vec();
    let mut entries = Vec::new();
    for (id, object) in objects {
        entries.push((*id, out.len()));
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (id, offset) in &entries {
        out.extend_from_slice(format!("{id} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.iter().map(|(id, _)| id + 1).max().unwrap().max(10);
    out.extend_from_slice(
        format!("trailer\n<</Size {size}/Root 1 0 R/Info 9 0 R/Prev {previous}>>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

fn find(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap()
}
