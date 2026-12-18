// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bounded element tree read with a streaming XML reader.

use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;

use crate::error::{ErrorKind, Location, XafError};

/// The largest file the reader takes; a year of a vereniging is a few megabytes.
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
/// The deepest nesting; an audit file nests eight levels and its XSD 25.
const MAX_DEPTH: usize = 32;
/// The longest text of one element; `TypeString9999` has no limit of its own.
const MAX_TEXT_CHARS: usize = 65_536;
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The elements of a document, in document order, the root first.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
}

#[derive(Debug)]
struct Node {
    namespace: Option<Box<str>>,
    name: Box<str>,
    parent: Option<usize>,
    line: u32,
    text: String,
    /// The attributes outside the XML Schema instance namespace, by local name.
    attributes: Vec<(Box<str>, String)>,
    children: Vec<usize>,
}

/// An element of a [`Tree`].
#[derive(Debug, Clone, Copy)]
pub struct El<'t> {
    tree: &'t Tree,
    id: usize,
    node: &'t Node,
}

impl Tree {
    /// Reads `input`, in UTF-8 or the ISO-8859-1 its declaration names, into a tree.
    ///
    /// # Errors
    ///
    /// Refuses a file over [`MAX_FILE_BYTES`], another character set, a character XML 1.0 does
    /// not allow, a document type declaration, an undeclared entity, malformed XML, nesting
    /// over the depth limit and a text over the length limit.
    pub fn parse(input: &[u8]) -> Result<Self, XafError> {
        if input.len() > MAX_FILE_BYTES {
            return Err(at_line(1, ErrorKind::TooLarge(MAX_FILE_BYTES)));
        }
        let text = decode(input)?;
        // NOTE: XML 1.0 Fifth Edition section 2.2, production [2] Char.
        if let Some(position) = text.find(|c| !is_xml_char(c)) {
            return Err(at_line(
                line_of(text.as_bytes().get(..position).unwrap_or_default()),
                ErrorKind::IllegalCharacter,
            ));
        }
        Builder::new(&text).run()
    }

    /// Returns the root element.
    pub fn root(&self) -> Option<El<'_>> {
        self.el(0)
    }

    fn el(&self, id: usize) -> Option<El<'_>> {
        self.nodes.get(id).map(|node| El { tree: self, id, node })
    }
}

fn at_line(line: u32, kind: ErrorKind) -> XafError {
    XafError {
        location: Location {
            line,
            path: String::new(),
        },
        kind,
    }
}

/// Returns the text of `input`, which is UTF-8 unless its declaration names ISO-8859-1.
// NOTE: XMLAuditfileFinancieelVersie_4.0_Toelichting section 3.3 allows UTF-8 and ISO-8859-1, in
// which every byte is the code point of the same number.
fn decode(input: &[u8]) -> Result<String, XafError> {
    let declared = declared_encoding(input);
    if declared.is_some_and(|name| name.eq_ignore_ascii_case(b"ISO-8859-1")) {
        return Ok(input.iter().copied().map(char::from).collect());
    }
    if declared.is_some_and(|name| !name.eq_ignore_ascii_case(b"UTF-8")) {
        return Err(at_line(1, ErrorKind::Encoding));
    }
    let text = std::str::from_utf8(input).map_err(|error| {
        at_line(
            line_of(input.get(..error.valid_up_to()).unwrap_or_default()),
            ErrorKind::Encoding,
        )
    })?;

    Ok(text.strip_prefix('\u{feff}').unwrap_or(text).to_owned())
}

/// Returns the encoding name of the XML declaration at the start of `input`.
fn declared_encoding(input: &[u8]) -> Option<&[u8]> {
    let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
    let declaration = input.strip_prefix(b"<?xml")?;
    let end = declaration.windows(2).position(|pair| pair == b"?>")?;
    let declaration = declaration.get(..end)?;
    let at = declaration.windows(8).position(|word| word == b"encoding")?;
    let rest = declaration.get(at.checked_add(8)?..)?.trim_ascii_start();
    let rest = rest.strip_prefix(b"=")?.trim_ascii_start();
    let (&quote, rest) = rest.split_first()?;
    let close = rest.iter().position(|&byte| byte == quote)?;

    rest.get(..close)
}

struct Builder<'i> {
    source: &'i str,
    reader: NsReader<&'i [u8]>,
    nodes: Vec<Node>,
    open: Vec<usize>,
    root_closed: bool,
    line: u32,
    line_scanned: usize,
}

impl<'i> Builder<'i> {
    fn new(source: &'i str) -> Self {
        let mut reader = NsReader::from_reader(source.as_bytes());
        let config = reader.config_mut();
        config.check_comments = true;
        config.check_end_names = true;
        Self {
            source,
            reader,
            nodes: Vec::new(),
            open: Vec::new(),
            root_closed: false,
            line: 1,
            line_scanned: 0,
        }
    }

    /// Returns the line of the reader's position, counting forward only.
    fn current_line(&mut self, position: u64) -> u32 {
        let position = usize::try_from(position).unwrap_or(usize::MAX).min(self.source.len());
        if position > self.line_scanned {
            let added = line_of(
                self.source
                    .as_bytes()
                    .get(self.line_scanned..position)
                    .unwrap_or_default(),
            );
            self.line = self.line.saturating_add(added.saturating_sub(1));
            self.line_scanned = position;
        }
        self.line
    }

    fn fail(&mut self, kind: ErrorKind) -> XafError {
        let line = self.current_line(self.reader.buffer_position());
        let path = self.open.last().map(|&id| path_of(&self.nodes, id)).unwrap_or_default();
        XafError {
            location: Location { line, path },
            kind,
        }
    }

    fn run(mut self) -> Result<Tree, XafError> {
        loop {
            let start = self.reader.buffer_position();
            let (resolved, event) = match self.reader.read_resolved_event() {
                Ok((resolved, event)) => (owned_namespace(&resolved), event),
                Err(error) => return Err(self.fail(ErrorKind::Malformed(error.to_string()))),
            };
            match event {
                Event::Decl(declaration) => {
                    let version = declaration.version().map_err(|_| self.fail(ErrorKind::XmlVersion))?;
                    if version.as_ref() != "1.0" {
                        return Err(self.fail(ErrorKind::XmlVersion));
                    }
                }
                Event::DocType(_) => return Err(self.fail(ErrorKind::DocumentType)),
                Event::Comment(_) | Event::PI(_) => {}
                Event::Start(element) => self.open_element(&element, resolved, start)?,
                Event::Empty(element) => {
                    self.open_element(&element, resolved, start)?;
                    self.close_element()?;
                }
                Event::End(_) => self.close_element()?,
                Event::Text(text) => self.push_text(&text.xml10_content())?,
                Event::CData(data) => self.push_text(&data.xml10_content())?,
                Event::GeneralRef(reference) => {
                    let resolved = match reference.resolve_char_ref() {
                        Ok(Some(c)) if is_xml_char(c) => c,
                        Ok(Some(_)) | Err(_) => return Err(self.fail(ErrorKind::IllegalCharacter)),
                        Ok(None) => match reference.as_ref() {
                            "lt" => '<',
                            "gt" => '>',
                            "amp" => '&',
                            "apos" => '\'',
                            "quot" => '"',
                            _ => return Err(self.fail(ErrorKind::UndeclaredEntity)),
                        },
                    };
                    self.push_text(resolved.encode_utf8(&mut [0; 4]))?;
                }
                Event::Eof => break,
            }
        }
        if !self.root_closed {
            return Err(self.fail(ErrorKind::Malformed("the document has no complete root element".into())));
        }
        Ok(Tree { nodes: self.nodes })
    }

    fn open_element(
        &mut self,
        element: &BytesStart<'_>,
        namespace: Option<String>,
        start: u64,
    ) -> Result<(), XafError> {
        if self.root_closed {
            return Err(self.fail(ErrorKind::Malformed("content after the root element".into())));
        }
        if self.open.len() >= MAX_DEPTH {
            return Err(self.fail(ErrorKind::TooDeep(MAX_DEPTH)));
        }
        let name = element.local_name().into_inner().into();
        let mut attributes = Vec::new();
        for attribute in element.attributes().with_checks(true) {
            let attribute = attribute.map_err(|error| self.fail(ErrorKind::Malformed(error.to_string())))?;
            if attribute.key.as_namespace_binding().is_some() {
                continue;
            }
            let (bound, local) = self.reader.resolver().resolve_attribute(attribute.key);
            let local = local.into_inner().to_owned();
            match bound {
                ResolveResult::Bound(bound) if bound.into_inner() == XSI => continue,
                ResolveResult::Unbound => {}
                _ => return Err(self.fail(ErrorKind::UnexpectedAttribute(local))),
            }
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|_| self.fail(ErrorKind::UndeclaredEntity))?;
            attributes.push((local.into_boxed_str(), value.into_owned()));
        }
        let line = self.current_line(start);
        let id = self.nodes.len();
        let parent = self.open.last().copied();
        if let Some(parent) = parent.and_then(|parent| self.nodes.get_mut(parent)) {
            parent.children.push(id);
        }
        self.nodes.push(Node {
            namespace: namespace.map(String::into_boxed_str),
            name,
            parent,
            line,
            text: String::new(),
            attributes,
            children: Vec::new(),
        });
        self.open.push(id);
        Ok(())
    }

    fn close_element(&mut self) -> Result<(), XafError> {
        if self.open.pop().is_none() {
            return Err(self.fail(ErrorKind::Malformed("an end tag without a start".into())));
        }
        self.root_closed = self.open.is_empty();
        Ok(())
    }

    fn push_text(&mut self, text: &str) -> Result<(), XafError> {
        let Some(&id) = self.open.last() else {
            if is_blank(text) {
                return Ok(());
            }
            return Err(self.fail(ErrorKind::Malformed("text outside the root element".into())));
        };
        let too_long = self.nodes.get_mut(id).is_some_and(|node| {
            node.text.push_str(text);
            node.text.len() > MAX_TEXT_CHARS.saturating_mul(4) || node.text.chars().count() > MAX_TEXT_CHARS
        });
        if too_long {
            return Err(self.fail(ErrorKind::TooLong(MAX_TEXT_CHARS)));
        }
        Ok(())
    }
}

impl<'t> El<'t> {
    /// Returns the namespace, if the element has one.
    pub fn namespace(&self) -> Option<&'t str> {
        self.node.namespace.as_deref()
    }

    /// Returns the local name.
    pub fn name(&self) -> &'t str {
        &self.node.name
    }

    /// Returns the text directly inside the element.
    pub fn text(&self) -> &'t str {
        &self.node.text
    }

    /// Returns the attributes outside the XML Schema instance namespace.
    pub fn attributes(&self) -> impl Iterator<Item = (&'t str, &'t str)> {
        self.node
            .attributes
            .iter()
            .map(|(name, value)| (&**name, value.as_str()))
    }

    /// Returns the child elements, in document order.
    pub fn children(&self) -> impl Iterator<Item = El<'t>> {
        let tree = self.tree;
        self.node.children.iter().filter_map(move |&id| tree.el(id))
    }

    /// Returns the first child named `name`.
    pub fn child(&self, name: &str) -> Option<El<'t>> {
        self.children().find(|child| child.name() == name)
    }

    /// Returns the children named `name`.
    pub fn all(&self, name: &'t str) -> impl Iterator<Item = El<'t>> {
        self.children().filter(move |child| child.name() == name)
    }

    /// Returns where the element starts.
    pub fn location(&self) -> Location {
        Location {
            line: self.node.line,
            path: path_of(&self.tree.nodes, self.id),
        }
    }

    /// Returns `kind` as an error at this element.
    pub fn error(&self, kind: ErrorKind) -> XafError {
        XafError {
            location: self.location(),
            kind,
        }
    }
}

/// Returns the path of element `id`, with a position where a name repeats among its siblings.
fn path_of(nodes: &[Node], id: usize) -> String {
    let mut parts = Vec::new();
    let mut current = Some(id);
    while let Some(id) = current {
        let Some(node) = nodes.get(id) else { break };
        let part = match node.parent.and_then(|parent| nodes.get(parent)) {
            Some(parent) => {
                let same: Vec<usize> = parent
                    .children
                    .iter()
                    .copied()
                    .filter(|&sibling| nodes.get(sibling).is_some_and(|sibling| sibling.name == node.name))
                    .collect();
                match same.iter().position(|&sibling| sibling == id) {
                    Some(index) if same.len() > 1 => format!("{}[{}]", node.name, index.saturating_add(1)),
                    _ => node.name.to_string(),
                }
            }
            None => node.name.to_string(),
        };
        parts.push(part);
        current = node.parent;
    }
    parts.reverse();
    parts.join("/")
}

fn owned_namespace(resolved: &ResolveResult<'_>) -> Option<String> {
    match resolved {
        ResolveResult::Bound(namespace) => Some(namespace.into_inner().to_owned()),
        _ => None,
    }
}

/// Returns the line of the end of `bytes`, from 1.
fn line_of(bytes: &[u8]) -> u32 {
    let newlines = bytes.iter().filter(|&&byte| byte == b'\n').count();
    u32::try_from(newlines).unwrap_or(u32::MAX).saturating_add(1)
}

fn is_blank(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
}

/// XML 1.0 Fifth Edition section 2.2, production [2] Char.
fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}
