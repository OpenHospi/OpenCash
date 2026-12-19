// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signed revision of a PDF and what its later revisions add (ISO 32000-1 7.5.6 and 12.8.1,
//! ETSI EN 319 142-1 5.4).

use std::collections::HashSet;

use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId};

use crate::{MAX_DECOMPRESSED, MAX_PAGES, MAX_VALIDATION_BYTES, Refusal, structure};

/// The most DSS certificates or CRLs the verifier reads.
const MAX_VALIDATION_DATA: usize = 64;

/// The one signature of a PDF and what it covers.
pub(crate) struct Located<'a> {
    /// The DER of the CMS signature.
    pub(crate) contents: Vec<u8>,
    /// The two byte ranges the signature covers.
    pub(crate) covered: [&'a [u8]; 2],
    /// The document as it was signed.
    pub(crate) revision: Document,
    /// The DER certificates of the document security store.
    pub(crate) certificates: Vec<Vec<u8>>,
    /// The DER CRLs of the document security store.
    pub(crate) crls: Vec<Vec<u8>>,
}

/// Finds the one signature of `pdf` and checks that later revisions add validation data only.
pub(crate) fn locate(pdf: &[u8]) -> Result<Located<'_>, Refusal> {
    let full = load(pdf).ok_or(Refusal::Unreadable)?;
    if full.trailer.has(b"Encrypt") {
        return Err(Refusal::Unreadable);
    }
    let signatures: Vec<(ObjectId, &Dictionary)> = full
        .objects
        .iter()
        .filter_map(|(id, object)| object.as_dict().ok().map(|dict| (*id, dict)))
        .filter(|(_, dict)| {
            name(dict, b"SubFilter").is_some_and(|sub| sub == b"ETSI.CAdES.detached" || sub == b"adbe.pkcs7.detached")
        })
        .collect();
    let [(id, signature)] = signatures.as_slice() else {
        return Err(if signatures.is_empty() {
            Refusal::Unsigned
        } else {
            Refusal::Altered
        });
    };
    let range = byte_range(signature).ok_or(Refusal::Unreadable)?;
    let [start, first, second, last] = range;
    let end = second.checked_add(last).ok_or(Refusal::Altered)?;
    if start != 0 || first >= second || end > pdf.len() {
        return Err(Refusal::Altered);
    }
    let contents = signature
        .get(b"Contents")
        .and_then(Object::as_str)
        .map_err(|_| Refusal::Unreadable)?
        .to_vec();
    // The hole between the two ranges holds the signature as hexadecimal and nothing else.
    let hole = pdf.get(first..second).ok_or(Refusal::Altered)?;
    if from_hex(hole.strip_prefix(b"<").and_then(|hole| hole.strip_suffix(b">"))) != Some(contents.clone()) {
        return Err(Refusal::Altered);
    }
    let signed = pdf.get(..end).ok_or(Refusal::Altered)?;
    if !signed.trim_ascii_end().ends_with(b"%%EOF") {
        return Err(Refusal::Altered);
    }
    let covered = [
        pdf.get(..first).ok_or(Refusal::Altered)?,
        pdf.get(second..end).ok_or(Refusal::Altered)?,
    ];
    let revision = load(signed).ok_or(Refusal::Altered)?;
    if !revision.objects.contains_key(id) || !only_validation_data(&revision, &full) {
        return Err(Refusal::Altered);
    }
    let dss = full
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"DSS").ok())
        .and_then(|dss| resolve(&full, dss))
        .and_then(|dss| dss.as_dict().ok());

    let mut budget = MAX_VALIDATION_BYTES;
    let (certificates, crls) = match dss {
        Some(dss) => (
            streams(&full, dss, b"Certs", &mut budget)?,
            streams(&full, dss, b"CRLs", &mut budget)?,
        ),
        None => (Vec::new(), Vec::new()),
    };

    Ok(Located {
        contents,
        covered,
        certificates,
        crls,
        revision,
    })
}

/// Loads a PDF of classic cross-reference tables, so loading decodes no stream; the limit of
/// [`MAX_DECOMPRESSED`] guards a stream the structure check would miss.
fn load(pdf: &[u8]) -> Option<Document> {
    if structure::uses_stream_structure(pdf) {
        return None;
    }
    Document::load_mem_with_options(pdf, LoadOptions::with_max_decompressed_size(MAX_DECOMPRESSED)).ok()
}

/// Returns the text of the pages of a signed revision. lopdf decodes the content of each page and
/// the encoding of each font a page names within one limit, so [`MAX_DECOMPRESSED`] is shared
/// evenly over the pages and their fonts to keep them together within it.
pub(crate) fn text(revision: &Document) -> Result<String, Refusal> {
    let pages = revision.get_pages();
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(Refusal::Unreadable);
    }
    let decoded = pages.values().try_fold(pages.len(), |sum, page| {
        let fonts = revision.get_page_fonts(*page).map_or(0, |fonts| fonts.len());
        sum.checked_add(fonts)
    });
    let limit = decoded
        .and_then(|decoded| MAX_DECOMPRESSED.checked_div(decoded))
        .ok_or(Refusal::Unreadable)?;
    let numbers: Vec<u32> = pages.into_keys().collect();
    revision
        .extract_text_with_limit(&numbers, limit)
        .map_err(|_| Refusal::Unreadable)
}

/// Tells whether the revisions after `signed` change nothing but the document security store,
/// the extensions, the document information, the metadata stream and invisible document
/// timestamps (ETSI EN 319 142-1 V1.3.1 5.4.2 and 5.5).
fn only_validation_data(signed: &Document, full: &Document) -> bool {
    let reference = |dict: &Dictionary, key: &[u8]| dict.get(key).and_then(Object::as_reference).ok();
    let root = reference(&signed.trailer, b"Root");
    if root.is_none() || root != reference(&full.trailer, b"Root") {
        return false;
    }
    let info = reference(&signed.trailer, b"Info");
    let catalog = signed.catalog().ok();
    let metadata = catalog.and_then(|catalog| reference(catalog, b"Metadata"));
    let acroform = catalog.and_then(|catalog| reference(catalog, b"AcroForm"));
    let pages: HashSet<ObjectId> = signed.get_pages().into_values().collect();

    signed.objects.iter().all(|(id, old)| {
        let Some(new) = full.objects.get(id) else {
            return false;
        };
        let id = Some(*id);
        old == new
            || (id == info && new.as_dict().is_ok())
            || (id == metadata && new.as_stream().is_ok())
            || (id == root && same_but(old, new, &[b"DSS", b"Extensions"]))
            || (id == acroform
                && same_but(old, new, &[b"Fields", b"SigFlags"])
                && adds_timestamps(full, old, new, b"Fields"))
            || (id.is_some_and(|id| pages.contains(&id))
                && same_but(old, new, &[b"Annots"])
                && adds_timestamps(full, old, new, b"Annots"))
    })
}

/// Tells whether two dictionaries hold the same keys and values but `changed`.
fn same_but(old: &Object, new: &Object, changed: &[&[u8]]) -> bool {
    let (Ok(old), Ok(new)) = (old.as_dict(), new.as_dict()) else {
        return false;
    };
    let kept = |key: &Vec<u8>| !changed.contains(&key.as_slice());
    old.iter()
        .filter(|(key, _)| kept(key))
        .all(|(key, value)| new.get(key).ok() == Some(value))
        && new.iter().filter(|(key, _)| kept(key)).all(|(key, _)| old.has(key))
}

/// Tells whether the array `key` of `new` is the one of `old` with only invisible document
/// timestamp fields added at its end.
fn adds_timestamps(full: &Document, old: &Object, new: &Object, key: &[u8]) -> bool {
    let array = |object: &Object| -> Option<Vec<Object>> {
        match object.as_dict().ok()?.get(key) {
            Ok(Object::Array(items)) => Some(items.clone()),
            Ok(_) => None,
            Err(_) => Some(Vec::new()),
        }
    };
    let (Some(old), Some(new)) = (array(old), array(new)) else {
        return false;
    };
    let Some(added) = new.strip_prefix(old.as_slice()) else {
        return false;
    };
    added.iter().all(|item| {
        let Some(field) = resolve(full, item).and_then(|field| field.as_dict().ok()) else {
            return false;
        };
        let timestamp = field
            .get(b"V")
            .ok()
            .and_then(|value| resolve(full, value))
            .and_then(|value| value.as_dict().ok())
            .is_some_and(|value| {
                name(value, b"Type").is_some_and(|kind| kind == b"DocTimeStamp")
                    && name(value, b"SubFilter").is_some_and(|sub| sub == b"ETSI.RFC3161")
            });
        name(field, b"FT").is_some_and(|kind| kind == b"Sig") && timestamp && invisible(field)
    })
}

/// Tells whether a widget's rectangle has no area.
fn invisible(field: &Dictionary) -> bool {
    let Ok(Object::Array(rect)) = field.get(b"Rect") else {
        return false;
    };
    let numbers: Vec<f32> = rect.iter().filter_map(|n| n.as_float().ok()).collect();
    match numbers.as_slice() {
        [x1, y1, x2, y2] => x1.total_cmp(x2).is_eq() || y1.total_cmp(y2).is_eq(),
        _ => false,
    }
}

fn name<'d>(dict: &'d Dictionary, key: &[u8]) -> Option<&'d [u8]> {
    dict.get(key).and_then(Object::as_name).ok()
}

fn resolve<'d>(document: &'d Document, object: &'d Object) -> Option<&'d Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other),
    }
}

/// Returns the decoded streams the array `key` of the document security store lists, taking
/// their size off `budget`.
fn streams(full: &Document, dss: &Dictionary, key: &[u8], budget: &mut usize) -> Result<Vec<Vec<u8>>, Refusal> {
    let Some(items) = dss.get(key).ok().and_then(|items| resolve(full, items)) else {
        return Ok(Vec::new());
    };
    let items = items.as_array().map_err(|_| Refusal::Unreadable)?;
    if items.len() > MAX_VALIDATION_DATA {
        return Err(Refusal::Unreadable);
    }
    items
        .iter()
        .map(|item| {
            let stream = resolve(full, item)
                .and_then(|stream| stream.as_stream().ok())
                .ok_or(Refusal::Unreadable)?;
            let decoded = stream
                .decompressed_content_with_limit(*budget)
                .map_err(|_| Refusal::Unreadable)?;
            *budget = budget.checked_sub(decoded.len()).ok_or(Refusal::Unreadable)?;
            Ok(decoded)
        })
        .collect()
}

/// Reads the four numbers of `/ByteRange`.
fn byte_range(signature: &Dictionary) -> Option<[usize; 4]> {
    let numbers = signature.get(b"ByteRange").ok()?.as_array().ok()?;
    let numbers: Vec<usize> = numbers
        .iter()
        .map(|n| n.as_i64().ok().and_then(|n| usize::try_from(n).ok()))
        .collect::<Option<_>>()?;
    numbers.try_into().ok()
}

/// Decodes hexadecimal text, as a PDF writes a hexadecimal string (ISO 32000-1 7.3.4.3).
fn from_hex(text: Option<&[u8]>) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text?
        .iter()
        .filter(|byte| !byte.is_ascii_whitespace())
        .map(|byte| {
            char::from(*byte)
                .to_digit(16)
                .and_then(|digit| u8::try_from(digit).ok())
        })
        .collect::<Option<_>>()?;
    let mut pairs = digits.chunks(2);
    let bytes = pairs
        .by_ref()
        .map(|pair| match pair {
            [high, low] => high.checked_mul(16).and_then(|high| high.checked_add(*low)),
            [high] => high.checked_mul(16),
            _ => None,
        })
        .collect::<Option<Vec<u8>>>()?;

    Some(bytes)
}
