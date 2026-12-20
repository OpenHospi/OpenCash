// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The XSD of XAF 4.0, read from the vendored file, the structure of XAF 3.2, and the validation
//! of a document against either.
//!
//! The reader takes the constructs that XSD uses and refuses any other, so a schema it cannot
//! enforce never loads: global and local elements with `minOccurs` and `maxOccurs`, a
//! `complexType` holding one `sequence`, and named `simpleType` restrictions of `xsd:string`,
//! `xsd:decimal` and `xsd:nonNegativeInteger` with the facets `length`, `maxLength`, `pattern`,
//! `enumeration`, `totalDigits`, `fractionDigits` and a `minInclusive` of zero; the built-in
//! types are `xsd:date` and `xsd:token`.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;
use thiserror::Error;

use crate::error::{ErrorKind, XafError};
use crate::tree::{self, El, Tree, XafElement};

mod v3_2;

pub use v3_2::NAMESPACE_3_2;

/// The XSD of the ODB package XML Auditfile Financieel 4.0.3, vendored under `docs/specs/`.
pub const XSD: &str = include_str!(
    "../../../docs/specs/belastingdienst/odb/XMLAuditfile-Financieel-XAF-v-4.0.3/XmlAuditfileFinancieel4.0.xsd"
);
/// The target namespace of the XSD, which every element of an audit file is in.
pub const NAMESPACE: &str = "http://www.odb.belastingdienst.nl/Belastingdienst/BCPP/1.1/structures/XmlauditfileXAF_4.0";
const XS: &str = "http://www.w3.org/2001/XMLSchema";

/// A construct in the XSD this reader does not enforce.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the XSD holds {0}, which the reader does not enforce")]
pub struct SchemaError(String);

/// The structure of one XAF version, built once.
pub struct Schema {
    namespace: &'static str,
    root: Element,
}

struct Element {
    name: String,
    min: u32,
    max: u32,
    content: Content,
}

enum Content {
    Sequence(Vec<Element>),
    Simple(SimpleType),
}

#[derive(Clone)]
struct SimpleType {
    name: String,
    base: Base,
    length: Option<usize>,
    max_length: Option<usize>,
    patterns: Vec<Regex>,
    enumeration: Vec<String>,
    total_digits: Option<usize>,
    fraction_digits: Option<usize>,
    non_negative: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Base {
    String,
    Token,
    Decimal,
    NonNegativeInteger,
    Date,
}

impl Schema {
    /// Returns the XSD of XAF 4.0.
    ///
    /// # Errors
    ///
    /// Returns a [`SchemaError`] when the vendored XSD holds a construct this reader does not
    /// enforce.
    pub fn xaf() -> Result<&'static Self, SchemaError> {
        static SCHEMA: OnceLock<Result<Schema, SchemaError>> = OnceLock::new();
        SCHEMA.get_or_init(|| Self::read(XSD)).as_ref().map_err(Clone::clone)
    }

    /// Returns the structure of XAF 3.2, which its functional specification states.
    ///
    /// # Errors
    ///
    /// Returns a [`SchemaError`] when a pattern of the structure does not compile.
    pub fn xaf_3_2() -> Result<&'static Self, SchemaError> {
        static SCHEMA: OnceLock<Result<Schema, SchemaError>> = OnceLock::new();
        SCHEMA
            .get_or_init(|| {
                Ok(Self {
                    namespace: NAMESPACE_3_2,
                    root: v3_2::auditfile()?,
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Returns the structure the root of `tree` names by its namespace: XAF 3.2, or else XAF 4.0,
    /// which refuses any other root.
    ///
    /// # Errors
    ///
    /// Returns a [`SchemaError`] when that structure does not build.
    pub fn of(tree: &Tree) -> Result<&'static Self, SchemaError> {
        if tree.root().and_then(|root| root.namespace()) == Some(NAMESPACE_3_2) {
            Self::xaf_3_2()
        } else {
            Self::xaf()
        }
    }

    fn read(xsd: &str) -> Result<Self, SchemaError> {
        let unsupported = |what: &str| SchemaError(what.to_owned());
        let tree = tree::parse(xsd.as_bytes()).map_err(|error| SchemaError(error.to_string()))?;
        let schema = tree.root().ok_or_else(|| unsupported("no root"))?;
        if !is_xs(schema, "schema") {
            return Err(unsupported("a root other than xsd:schema"));
        }
        for (name, value) in schema.attributes() {
            match (name, value) {
                ("targetNamespace", NAMESPACE) | ("elementFormDefault", "qualified") => {}
                ("attributeFormDefault", "unqualified") | ("version", _) => {}
                _ => return Err(unsupported(&format!("the schema attribute {name}"))),
            }
        }
        let mut types = HashMap::new();
        for child in schema.children().filter(|child| is_xs(*child, "simpleType")) {
            let simple = simple_type(child)?;
            types.insert(simple.name.clone(), simple);
        }
        let mut elements = schema.children().filter(|child| !is_xs(*child, "simpleType"));
        let root = elements.next().ok_or_else(|| unsupported("no global element"))?;
        if elements.next().is_some() {
            return Err(unsupported("more than one global element"));
        }

        Ok(Self {
            namespace: NAMESPACE,
            root: element(root, &types)?,
        })
    }

    /// Validates `tree` against the XSD.
    ///
    /// # Errors
    ///
    /// Returns the first violation in document order, at the element that holds it.
    pub fn validate(&self, tree: &Tree) -> Result<(), XafError> {
        let root = tree.root().ok_or_else(|| XafError {
            location: crate::Location::default(),
            kind: ErrorKind::NotXaf,
        })?;
        if root.name() != self.root.name || root.namespace() != Some(self.namespace) {
            let older = root
                .namespace()
                .filter(|_| root.name() == self.root.name && self.namespace == NAMESPACE)
                .and_then(older_version);
            return Err(root.error(older.map_or(ErrorKind::NotXaf, ErrorKind::OlderVersion)));
        }

        self.root.validate(root, self.namespace)
    }
}

/// Returns the version a namespace ends in, such as `3.2`, when it is older than 4.0.
// NOTE: XMLAuditfileFinancieelVersie_4.0_Toelichting, 3.7 "Namespace": the namespace ends in the
// version of the message ("Hierbij verwijst 4.0 naar de huidige versie van het bericht").
fn older_version(namespace: &str) -> Option<String> {
    let version = namespace.rsplit(['/', '_']).next()?;
    let (major, minor) = version.split_once('.')?;
    let major: u8 = major.parse().ok()?;
    minor.parse::<u8>().ok()?;

    (major < 4).then(|| version.to_owned())
}

impl Element {
    fn validate(&self, el: El<'_>, namespace: &str) -> Result<(), XafError> {
        if el.namespace() != Some(namespace) {
            return Err(el.error(ErrorKind::Namespace));
        }
        if let Some((name, _)) = el.attributes().next() {
            return Err(el.error(ErrorKind::UnexpectedAttribute(name.to_owned())));
        }
        match &self.content {
            Content::Simple(simple) => {
                if let Some(child) = el.children().next() {
                    return Err(child.error(ErrorKind::UnexpectedElement(child.name().to_owned())));
                }
                if simple.accepts(el.text()) {
                    Ok(())
                } else {
                    Err(el.error(ErrorKind::InvalidValue(simple.name.clone())))
                }
            }
            Content::Sequence(sequence) => {
                if !el.text().chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n')) {
                    return Err(el.error(ErrorKind::UnexpectedText));
                }
                let mut children = el.children().peekable();
                for particle in sequence {
                    let mut count = 0_u32;
                    while count < particle.max
                        && let Some(child) = children.next_if(|child| child.name() == particle.name)
                    {
                        particle.validate(child, namespace)?;
                        count = count.saturating_add(1);
                    }
                    if count < particle.min {
                        return Err(el.error(ErrorKind::MissingElement(particle.name.clone())));
                    }
                }
                match children.next() {
                    Some(child) => Err(child.error(ErrorKind::UnexpectedElement(child.name().to_owned()))),
                    None => Ok(()),
                }
            }
        }
    }
}

fn is_xs(el: El<'_>, name: &str) -> bool {
    el.namespace() == Some(XS) && el.name() == name
}

fn element(el: El<'_>, types: &HashMap<String, SimpleType>) -> Result<Element, SchemaError> {
    let unsupported = |what: String| SchemaError(what);
    if !is_xs(el, "element") {
        return Err(unsupported(format!("xsd:{} in a sequence", el.name())));
    }
    let (mut name, mut min, mut max, mut kind) = (None, 1, 1, None);
    for (attribute, value) in el.attributes() {
        match attribute {
            "name" => name = Some(value.to_owned()),
            "minOccurs" => min = value.parse().map_err(|_| unsupported(format!("minOccurs {value}")))?,
            "maxOccurs" if value == "unbounded" => max = u32::MAX,
            "maxOccurs" => max = value.parse().map_err(|_| unsupported(format!("maxOccurs {value}")))?,
            "type" => kind = Some(value),
            _ => return Err(unsupported(format!("the element attribute {attribute}"))),
        }
    }
    let name = name.ok_or_else(|| unsupported("an element without a name".to_owned()))?;
    let content = match kind {
        Some("xsd:date") => Content::Simple(SimpleType::builtin("xsd:date", Base::Date)),
        Some("xsd:token") => Content::Simple(SimpleType::builtin("xsd:token", Base::Token)),
        Some(reference) => {
            let named = reference
                .strip_prefix("str:")
                .and_then(|named| types.get(named))
                .ok_or_else(|| unsupported(format!("the type {reference}")))?;
            Content::Simple(named.clone())
        }
        None => {
            let mut inner = el.children();
            let complex = inner
                .next()
                .filter(|complex| is_xs(*complex, "complexType") && complex.attributes().next().is_none());
            let sequence = complex
                .and_then(|complex| {
                    let mut parts = complex.children();
                    parts.next().filter(|_| parts.next().is_none())
                })
                .filter(|sequence| is_xs(*sequence, "sequence") && sequence.attributes().next().is_none())
                .filter(|_| inner.next().is_none())
                .ok_or_else(|| unsupported(format!("the content of {name}")))?;
            let particles = sequence
                .children()
                .map(|particle| element(particle, types))
                .collect::<Result<Vec<_>, _>>()?;
            for (index, particle) in particles.iter().enumerate() {
                if particles
                    .iter()
                    .skip(index.saturating_add(1))
                    .any(|other| other.name == particle.name)
                {
                    return Err(unsupported(format!("{} twice in one sequence", particle.name)));
                }
            }
            Content::Sequence(particles)
        }
    };

    Ok(Element {
        name,
        min,
        max,
        content,
    })
}

fn simple_type(el: El<'_>) -> Result<SimpleType, SchemaError> {
    let unsupported = |what: String| SchemaError(what);
    let name = match el.attributes().collect::<Vec<_>>().as_slice() {
        [("name", name)] => (*name).to_owned(),
        _ => return Err(unsupported("a simpleType without exactly a name".to_owned())),
    };
    let mut inner = el.children();
    let restriction = inner
        .next()
        .filter(|restriction| is_xs(*restriction, "restriction") && inner.next().is_none())
        .ok_or_else(|| unsupported(format!("the content of {name}")))?;
    let base = match restriction.attributes().collect::<Vec<_>>().as_slice() {
        [("base", "xsd:string")] => Base::String,
        [("base", "xsd:decimal")] => Base::Decimal,
        [("base", "xsd:nonNegativeInteger")] => Base::NonNegativeInteger,
        _ => return Err(unsupported(format!("the base of {name}"))),
    };
    let mut simple = SimpleType::builtin(&name, base);
    for facet in restriction.children() {
        let value = match facet.attributes().collect::<Vec<_>>().as_slice() {
            [("value", value)] if facet.namespace() == Some(XS) && facet.children().next().is_none() => *value,
            _ => return Err(unsupported(format!("a facet of {name}"))),
        };
        let number = || {
            value
                .parse::<usize>()
                .map_err(|_| unsupported(format!("{} {value}", facet.name())))
        };
        let textual = matches!(base, Base::String);
        match facet.name() {
            "length" if textual => simple.length = Some(number()?),
            "maxLength" if textual => simple.max_length = Some(number()?),
            "pattern" if textual => simple.patterns.push(pattern(value)?),
            "enumeration" if textual => simple.enumeration.push(value.to_owned()),
            "totalDigits" if !textual => simple.total_digits = Some(number()?),
            "fractionDigits" if base == Base::Decimal => simple.fraction_digits = Some(number()?),
            "minInclusive" if base == Base::Decimal && value == "0" => simple.non_negative = true,
            other => return Err(unsupported(format!("the facet {other} {value} of {name}"))),
        }
    }

    Ok(simple)
}

/// Returns the XSD pattern `xsd` as an anchored regular expression.
// NOTE: XML Schema Part 2 (Second Edition) appendix F: a pattern matches the whole value, and its
// \d and \D are the Unicode category Nd, as in the regex crate with its Unicode classes; the
// patterns of XAF 4.0 use no construct whose meaning differs between the two.
fn pattern(xsd: &str) -> Result<Regex, SchemaError> {
    // An XSD pattern has no anchors and its class subtraction has no counterpart, so a pattern
    // with ^, $ or -[ is refused rather than read with another meaning.
    if xsd.contains(['^', '$']) || xsd.contains("-[") {
        return Err(SchemaError(format!("the pattern {xsd}")));
    }
    Regex::new(&format!("^(?:{xsd})$")).map_err(|_| SchemaError(format!("the pattern {xsd}")))
}

impl SimpleType {
    fn builtin(name: &str, base: Base) -> Self {
        Self {
            name: name.to_owned(),
            base,
            length: None,
            max_length: None,
            patterns: Vec::new(),
            enumeration: Vec::new(),
            total_digits: None,
            fraction_digits: None,
            non_negative: false,
        }
    }

    /// Returns whether `text` is a valid lexical value of the type.
    // NOTE: XML Schema Part 2 (Second Edition) sections 3.2.3 decimal, 3.2.9 date, 3.3.20
    // nonNegativeInteger and 4.3.6 whiteSpace: string keeps its whitespace, every other type here
    // collapses it, so a date or an amount may stand between spaces.
    fn accepts(&self, text: &str) -> bool {
        match self.base {
            Base::String => {
                let length = text.chars().count();
                self.length.is_none_or(|exact| length == exact)
                    && self.max_length.is_none_or(|max| length <= max)
                    && self.patterns.iter().all(|pattern| pattern.is_match(text))
                    && (self.enumeration.is_empty() || self.enumeration.iter().any(|value| value == text))
            }
            Base::Token => true,
            Base::Date => is_date(text.trim_matches(is_xml_space)),
            Base::Decimal | Base::NonNegativeInteger => {
                let Some(number) = Number::parse(text.trim_matches(is_xml_space)) else {
                    return false;
                };
                let integer = self.base == Base::NonNegativeInteger;
                let digits = number.digits();
                !(integer && (number.has_point || (number.negative && !number.is_zero())))
                    && !(self.non_negative && number.negative && !number.is_zero())
                    && self.total_digits.is_none_or(|max| digits.max(1) <= max)
                    && self.fraction_digits.is_none_or(|max| number.fraction.len() <= max)
            }
        }
    }
}

fn is_xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// A lexical `xsd:decimal`, without its leading integer zeros and trailing fraction zeros.
pub(crate) struct Number<'t> {
    pub negative: bool,
    pub has_point: bool,
    pub integer: &'t str,
    pub fraction: &'t str,
}

impl<'t> Number<'t> {
    // NOTE: XML Schema Part 2 (Second Edition) section 3.2.3.1: an optional sign, then digits with
    // at most one period, and at least one digit.
    pub(crate) fn parse(text: &'t str) -> Option<Self> {
        let (negative, unsigned) = match text.as_bytes().first() {
            Some(b'-') => (true, text.get(1..)?),
            Some(b'+') => (false, text.get(1..)?),
            _ => (false, text),
        };
        let (integer, fraction, has_point) = match unsigned.split_once('.') {
            Some((integer, fraction)) => (integer, fraction, true),
            None => (unsigned, "", false),
        };
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if (integer.is_empty() && fraction.is_empty()) || !digits(integer) || !digits(fraction) {
            return None;
        }

        Some(Self {
            negative,
            has_point,
            integer: integer.trim_start_matches('0'),
            fraction: fraction.trim_end_matches('0'),
        })
    }

    /// Returns the number of significant digits, the integer of the value times ten to the
    /// number of its fraction digits.
    pub(crate) fn digits(&self) -> usize {
        if self.integer.is_empty() {
            self.fraction.trim_start_matches('0').len()
        } else {
            self.integer.len().saturating_add(self.fraction.len())
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.integer.is_empty() && self.fraction.is_empty()
    }
}

/// Returns whether `text` is a lexical `xsd:date`.
// NOTE: XML Schema Part 2 (Second Edition) section 3.2.9.1 and appendix D.3.2: a year of four or
// more digits without a leading zero beyond four, never 0000, a month, a day that exists in that
// month, and an optional time zone of at most 14:00.
fn is_date(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let Some((year, rest)) = unsigned.split_once('-') else {
        return false;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(year)
        || year.len() < 4
        || (year.len() > 4 && year.starts_with('0'))
        || year.trim_start_matches('0').is_empty()
    {
        return false;
    }
    let (month, day, zone) = match (rest.get(..2), rest.get(2..3), rest.get(3..5), rest.get(5..)) {
        (Some(month), Some("-"), Some(day), Some(zone)) if digits(month) && digits(day) => (month, day, zone),
        _ => return false,
    };
    let (Ok(month), Ok(day)) = (month.parse::<u8>(), day.parse::<u8>()) else {
        return false;
    };
    // Ten thousand is a multiple of 400, so the last four digits decide a leap year.
    let leap = year
        .get(year.len().saturating_sub(4)..)
        .and_then(|tail| tail.parse::<u16>().ok())
        .is_some_and(|tail| tail % 4 == 0 && (tail % 100 != 0 || tail % 400 == 0));
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=last).contains(&day) && is_zone(zone)
}

fn is_zone(zone: &str) -> bool {
    if zone.is_empty() || zone == "Z" {
        return true;
    }
    let (Some(sign), Some(hours), Some(":"), Some(minutes), None) = (
        zone.get(..1),
        zone.get(1..3),
        zone.get(3..4),
        zone.get(4..6),
        zone.get(6..).filter(|rest| !rest.is_empty()),
    ) else {
        return false;
    };
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let (Ok(hours), Ok(minutes)) = (hours.parse::<u8>(), minutes.parse::<u8>()) else {
        return false;
    };
    matches!(sign, "+" | "-")
        && digits(zone.get(1..3).unwrap_or_default())
        && digits(zone.get(4..6).unwrap_or_default())
        && minutes < 60
        && (hours < 14 || (hours == 14 && minutes == 0))
}
