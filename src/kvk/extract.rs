// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The check of a KvK extract a bestuurslid uploads after signing up: the qualified seal of the
//! Kamer van Koophandel under a trusted list, its age, its KvK number and the rechtsvorm it
//! names. The PDF is read in memory only; what the check keeps is an [`Extract`].

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use jiff::Timestamp;
use laravel::http::client::{Client, reqwest};
use opencash_pades::{Refusal, Sealed, TrustedList, TrustedListError};
use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::models::Decoding;
use crate::outbound::{self, PublicOnly};

/// The vendored Dutch trusted list (`docs/specs/trusted-lists/`), the default trust anchor.
static DUTCH_TRUSTED_LIST: LazyLock<Result<TrustedList, TrustedListError>> =
    LazyLock::new(|| TrustedList::parse(include_str!("../../docs/specs/trusted-lists/nl-tsl.xml")));

/// The organizationIdentifier the seal of the Kamer van Koophandel carries: NTR, the country and
/// the KvK's own number in the trade register.
const KVK_SEAL_IDENTIFIER: &str = "NTRNL-59581883";
const KVK_SEAL_ORGANIZATION: &str = "Kamer van Koophandel";

/// How old an extract may be, counted from the day it was sealed.
pub const MAX_AGE_DAYS: i32 = 90;
/// How long the check waits for one CRL.
const CRL_TIMEOUT: Duration = Duration::from_secs(5);
/// How many CRL addresses the check fetches for one extract.
const MAX_CRLS: usize = 4;
/// The most one fetched CRL may hold.
const MAX_CRL_BYTES: usize = 4 * 1024 * 1024;

// NOTE: OWASP ASVS 5.0 1.3.6 and the OWASP SSRF Prevention Cheat Sheet, "Case 2": a CRL address
// comes from a certificate in the upload, so only a public address is reached, without a redirect
// or a proxy from the environment.
static CRL_CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new()
        .timeout(CRL_TIMEOUT)
        .connect_timeout(CRL_TIMEOUT)
        .user_agent("OpenCash")
        .configure_transport(|transport| {
            transport
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .dns_resolver(Arc::new(PublicOnly))
        })
});

/// What the check of an extract found. Only [`Outcome::Passed`] moves the application up; every
/// other outcome sends it to the normal review, never to a rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    /// The file is no PDF the check reads, or its text has no KvK number or rechtsvorm.
    Unreadable,
    /// The PDF carries no signature.
    Unsigned,
    /// The signed content changed after it was sealed.
    Altered,
    /// Someone other than the Kamer van Koophandel sealed it, or not with a qualified seal.
    WrongSigner,
    /// The seal or its timestamp does not lead to a service of the trusted list.
    Untrusted,
    Revoked,
    /// No CRL said whether a certificate was revoked, and none could be fetched.
    RevocationUnavailable,
    /// It was sealed more than [`MAX_AGE_DAYS`] days ago.
    TooOld,
    /// It is the extract of another KvK number.
    OtherKvkNumber,
    /// It names a rechtsvorm that is no vereniging.
    OtherLegalForm,
    /// It names a rechtsvorm the check does not know.
    UnknownLegalForm,
}

/// What the check keeps of an extract: no PDF, no bestuurder names and no birth dates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extract {
    pub outcome: Outcome,
    pub kvk_number: Option<String>,
    pub name: Option<String>,
    pub rechtsvorm: Option<String>,
    pub signed_at: Option<Timestamp>,
    pub signer_serial: Option<String>,
    pub signer_issuer: Option<String>,
    /// Whether the uploader's name is the name of a bestuurder on the extract.
    pub uploader_is_bestuurder: Option<bool>,
}

/// Why the trust anchor could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum AnchorError {
    #[error("the trusted list at {0} does not read: {1}")]
    Read(String, std::io::Error),
    #[error(transparent)]
    Parse(#[from] TrustedListError),
    #[error("the vendored trusted list does not parse")]
    Vendored,
}

/// The trusted list the check anchors on: the file at `path`, or the vendored Dutch list.
///
/// # Errors
///
/// Returns an [`AnchorError`] when the list does not read or parse.
pub fn anchor(path: Option<&str>) -> Result<Anchor, AnchorError> {
    match path {
        Some(path) => {
            let xml = std::fs::read_to_string(path).map_err(|error| AnchorError::Read(path.to_owned(), error))?;
            Ok(Anchor::Configured(TrustedList::parse(&xml)?))
        }
        None => match &*DUTCH_TRUSTED_LIST {
            Ok(_) => Ok(Anchor::Vendored),
            Err(_) => Err(AnchorError::Vendored),
        },
    }
}

/// A trusted list to verify against.
pub enum Anchor {
    Vendored,
    Configured(TrustedList),
}

impl Anchor {
    fn list(&self) -> Option<&TrustedList> {
        match self {
            Self::Vendored => DUTCH_TRUSTED_LIST.as_ref().ok(),
            Self::Configured(list) => Some(list),
        }
    }
}

/// Checks `pdf` as the extract of `kvk_number`, fetching the CRLs it lacks; `uploader` is the
/// uploader's name. Each verification holds one of the [`Decoding`] slots.
///
/// # Errors
///
/// Returns a `503` when no decoding slot frees in time, and the error of a blocking task that did
/// not finish.
pub async fn check(
    pdf: Vec<u8>,
    anchor: Anchor,
    kvk_number: &str,
    uploader: &str,
    now: Timestamp,
) -> laravel::Result<Extract> {
    let decoding = laravel::resolve::<Decoding>().await?;
    let slot = decoding.slot().await?;
    let (anchor, pdf, first) = laravel::task::spawn_blocking(move || {
        let first = anchor.list().map(|list| opencash_pades::verify(&pdf, list, &[], now));
        drop(slot);
        (anchor, pdf, first)
    })
    .await?;
    let sealed = match first {
        Some(Err(Refusal::RevocationMissing(urls))) => {
            let fetched = fetch_crls(&urls).await;
            let slot = decoding.slot().await?;
            laravel::task::spawn_blocking(move || {
                let sealed = anchor
                    .list()
                    .map(|list| opencash_pades::verify(&pdf, list, &fetched, now));
                drop(slot);
                sealed
            })
            .await?
        }
        first => first,
    };

    Ok(match sealed {
        None => refused(Outcome::Untrusted),
        Some(Err(refusal)) => refused(match refusal {
            Refusal::Unreadable => Outcome::Unreadable,
            Refusal::Unsigned => Outcome::Unsigned,
            Refusal::Altered => Outcome::Altered,
            Refusal::Untimed | Refusal::Untrusted => Outcome::Untrusted,
            Refusal::Revoked => Outcome::Revoked,
            Refusal::RevocationMissing(_) => Outcome::RevocationUnavailable,
        }),
        Some(Ok(sealed)) => judge(&sealed, kvk_number, uploader, now)?,
    })
}

/// Fetches the CRLs at `urls`, each with a timeout and a size cap; a CRL that does not come, or
/// whose address is not one [`fetchable`] allows, is left out, so its certificate stays without
/// an answer.
async fn fetch_crls(urls: &[String]) -> Vec<Vec<u8>> {
    let mut crls = Vec::new();
    for url in urls.iter().filter(|url| fetchable(url)).take(MAX_CRLS) {
        // NOTE: RFC 5280 4.2.1.13: a CRL is fetched from the distribution point the certificate
        // names; the certificate is already on a trusted path when it is read.
        match outbound::read(CRL_CLIENT.get(url), MAX_CRL_BYTES, CRL_TIMEOUT).await {
            Ok(answer) if answer.successful() => crls.push(answer.body),
            _ => tracing::warn!(target: "kvk", "a CRL of a KvK extract did not come"),
        }
    }

    crls
}

/// Whether a CRL address is http or https on its default port at a host name, without
/// credentials.
// NOTE: RFC 5280 4.2.1.13 allows an HTTP, FTP or LDAP URI; OWASP ASVS 5.0 1.3.6 asks for an
// allowlist of protocols and ports, so only http and https on 80 and 443 are fetched.
fn fetchable(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    matches!(
        (url.scheme(), url.port_or_known_default()),
        ("http", Some(80)) | ("https", Some(443))
    ) && matches!(url.host(), Some(Host::Domain(_)))
        && url.username().is_empty()
        && url.password().is_none()
}

fn refused(outcome: Outcome) -> Extract {
    Extract {
        outcome,
        kvk_number: None,
        name: None,
        rechtsvorm: None,
        signed_at: None,
        signer_serial: None,
        signer_issuer: None,
        uploader_is_bestuurder: None,
    }
}

/// Judges a sealed extract: who sealed it, when, for which number and which rechtsvorm.
///
/// # Errors
///
/// Returns an error when the time zone database lacks Europe/Amsterdam.
pub fn judge(sealed: &Sealed, kvk_number: &str, uploader: &str, now: Timestamp) -> laravel::Result<Extract> {
    let fields = Fields::read(&sealed.text);
    let mut extract = Extract {
        outcome: Outcome::Passed,
        kvk_number: fields.kvk_number.clone(),
        name: fields.name.clone(),
        rechtsvorm: fields.rechtsvorm.clone(),
        signed_at: Some(sealed.signed_at),
        signer_serial: Some(sealed.signer.serial.clone()),
        signer_issuer: Some(sealed.signer.issuer.clone()),
        uploader_is_bestuurder: Some(fields.bestuurders.iter().any(|name| same_person(name, uploader))),
    };
    extract.outcome = if !sealed.signer.qualified_seal
        || sealed.signer.organization_identifier.as_deref() != Some(KVK_SEAL_IDENTIFIER)
        || sealed.signer.organization.as_deref() != Some(KVK_SEAL_ORGANIZATION)
    {
        Outcome::WrongSigner
    } else if too_old(sealed.signed_at, now)? {
        Outcome::TooOld
    } else {
        match (&fields.kvk_number, &fields.rechtsvorm) {
            (None, _) | (_, None) => Outcome::Unreadable,
            (Some(number), _) if number != kvk_number => Outcome::OtherKvkNumber,
            (_, Some(rechtsvorm)) => legal_form(rechtsvorm),
        }
    };

    Ok(extract)
}

/// Whether an extract sealed at `signed_at` is more than [`MAX_AGE_DAYS`] days old on the Dutch
/// calendar date of `now`.
fn too_old(signed_at: Timestamp, now: Timestamp) -> laravel::Result<bool> {
    let sealed = signed_at.in_tz("Europe/Amsterdam")?.date();
    let today = now.in_tz("Europe/Amsterdam")?.date();

    Ok(sealed.until(today)?.get_days() > MAX_AGE_DAYS)
}

/// Sorts a rechtsvorm as the handelsregister prints it.
// NOTE: Handelsregisterbesluit 2008 art. 28 and 30: the vereniging met volledige (and zonder
// volledige) rechtsbevoegdheid stands beside the coöperatie, the OWM and the vereniging van eigenaars.
#[must_use]
pub fn legal_form(rechtsvorm: &str) -> Outcome {
    const VERENIGING: [&str; 3] = [
        "vereniging met volledige rechtsbevoegdheid",
        "vereniging met beperkte rechtsbevoegdheid",
        "vereniging zonder volledige rechtsbevoegdheid",
    ];
    // NOTE: owner, 2026-12-18 (#726): a vereniging van eigenaars is excluded from OpenCash.
    const OTHER: [&str; 13] = [
        "coöperatie",
        "onderlinge waarborgmaatschappij",
        "vereniging van eigenaars",
        "besloten vennootschap",
        "naamloze vennootschap",
        "stichting",
        "eenmanszaak",
        "vennootschap onder firma",
        "commanditaire vennootschap",
        "maatschap",
        "kerkgenootschap",
        "europese coöperatieve vennootschap",
        "europees economisch samenwerkingsverband",
    ];
    let form = rechtsvorm.to_lowercase();
    if VERENIGING.iter().any(|known| form == *known) {
        Outcome::Passed
    } else if OTHER.iter().any(|known| form.starts_with(known)) {
        Outcome::OtherLegalForm
    } else {
        Outcome::UnknownLegalForm
    }
}

/// The fields of an extract's text: each label on a line of its own, its value on the next.
// NOTE: no specification governs the layout of the extract: our own reading of the English
// extract; the Dutch labels are unconfirmed (owner question on #726), and an unknown layout reads as
// unreadable, which sends the application to the normal review.
#[derive(Debug, Default)]
struct Fields {
    kvk_number: Option<String>,
    name: Option<String>,
    rechtsvorm: Option<String>,
    bestuurders: Vec<String>,
}

const NUMBER_LABELS: [&str; 3] = ["cci number", "kvk-nummer", "kvk nummer"];
const LEGAL_FORM_LABELS: [&str; 2] = ["legal form", "rechtsvorm"];
const SEAT_LABELS: [&str; 2] = ["corporate seat", "statutaire zetel"];
const BOARD_LABELS: [&str; 2] = ["board member", "bestuurder"];
const NAME_LABELS: [&str; 2] = ["name", "naam"];

impl Fields {
    fn read(text: &str) -> Self {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
        let is = |index: usize, labels: &[&str]| {
            lines
                .get(index)
                .is_some_and(|line| labels.iter().any(|label| line.eq_ignore_ascii_case(label)))
        };
        let after = |labels: &[&str]| (0..lines.len()).find(|&index| is(index, labels)).map(|index| index + 1);
        let mut fields = Self {
            kvk_number: after(&NUMBER_LABELS)
                .and_then(|index| lines.get(index))
                .filter(|value| value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()))
                .map(|value| (*value).to_owned()),
            ..Self::default()
        };
        if let Some(start) = after(&LEGAL_FORM_LABELS) {
            // The English extract adds "(comparable with ...)", which may wrap onto more lines.
            let mut form = String::new();
            for line in lines.iter().skip(start).take(4) {
                if !form.is_empty() {
                    form.push(' ');
                }
                form.push_str(line);
                if form.matches('(').count() <= form.matches(')').count() {
                    break;
                }
            }
            let form = form.split(" (").next().unwrap_or_default().trim();
            fields.rechtsvorm = (!form.is_empty()).then(|| form.to_owned());
        }
        fields.name = (0..lines.len())
            .find(|&index| is(index, &SEAT_LABELS))
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| lines.get(index))
            .map(|name| (*name).to_owned());
        for index in (0..lines.len()).filter(|&index| is(index, &BOARD_LABELS)) {
            if is(index + 1, &NAME_LABELS)
                && let Some(name) = lines.get(index + 2)
            {
                fields.bestuurders.push((*name).to_owned());
            }
        }

        fields
    }
}

/// Whether `uploader` names the person `bestuurder` names: every word of the uploader's name is
/// a word of the bestuurder's, case and accents aside.
fn same_person(bestuurder: &str, uploader: &str) -> bool {
    let words = |name: &str| -> Vec<String> {
        name.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| word.chars().map(plain).collect::<String>().to_lowercase())
            .collect()
    };
    let (theirs, ours) = (words(bestuurder), words(uploader));
    !ours.is_empty() && ours.iter().all(|word| theirs.contains(word))
}

/// The letter without its accent, for the Latin letters Dutch names use.
fn plain(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ç' => 'c',
        'ñ' => 'n',
        'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        _ => letter,
    }
}

#[cfg(test)]
mod tests;
