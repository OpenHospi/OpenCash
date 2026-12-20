// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bounded element tree read with a streaming XML reader, for files from outside.
//!
//! The tree refuses a document type declaration and every entity but the five XML predefines, a
//! character XML 1.0 does not allow, and nesting, elements or text over the limits its [`Options`] set. A
//! refusal is an [`Error`] with its [`Location`]; each reader turns it into its own error.

use std::fmt;

use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use thiserror::Error;

const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// What a reader accepts beyond well-formed XML 1.0.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// The deepest nesting.
    pub max_depth: usize,
    /// The most elements, each of which becomes a node in memory.
    pub max_elements: usize,
    /// The longest text of one element, in characters.
    pub max_text_chars: usize,
    /// The encodings the XML declaration may name; the text is already decoded.
    pub encodings: &'static [&'static str],
    /// Whether every element must be in the namespace of the root.
    pub one_namespace: bool,
    /// Whether text may stand next to child elements.
    pub mixed_content: bool,
}

/// A refused document: what is wrong and where. The message names elements and lines only,
/// never a value from the file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{kind} ({location})")]
pub struct Error {
    /// Where in the file.
    pub location: Location,
    /// What is wrong.
    pub kind: ErrorKind,
}

/// A place in the file: the line, and the element path where one is known, such as
/// `Document/BkToCstmrStmt/Stmt[2]/Ntry[5]/Amt`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Location {
    /// The line, from 1.
    pub line: u32,
    /// The element path, empty outside the root element.
    pub path: String,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(f, "line {}", self.line)
        } else {
            write!(f, "line {}, {}", self.line, self.path)
        }
    }
}

/// What makes a document unreadable as XML.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorKind {
    /// The declaration names an encoding the reader does not take.
    #[error("an encoding the reader does not take")]
    Encoding,
    /// The declaration names an XML version other than 1.0.
    #[error("the file is not XML 1.0")]
    XmlVersion,
    /// A character XML 1.0 section 2.2 does not allow.
    #[error("a character XML 1.0 does not allow")]
    IllegalCharacter,
    /// A document type declaration, which also carries entity definitions.
    #[error("a document type declaration")]
    DocumentType,
    /// A reference to an entity other than the five XML predefines.
    #[error("a reference to an undeclared entity")]
    UndeclaredEntity,
    /// The XML is not well-formed.
    #[error("malformed XML: {0}")]
    Malformed(String),
    /// Elements nest deeper than the reader takes.
    #[error("elements nest deeper than {0}")]
    TooDeep(usize),
    /// More elements than the reader takes.
    #[error("more than {0} elements")]
    TooManyElements(usize),
    /// A text longer than the reader takes.
    #[error("a text longer than {0} characters")]
    TooLong(usize),
    /// An element without a namespace, or outside the namespace of the root.
    #[error("an element outside the namespace of the root")]
    Namespace,
    /// Text next to child elements.
    #[error("text next to child elements")]
    MixedContent,
    /// An attribute in a namespace other than the XML Schema instance one.
    #[error("an unexpected attribute {0}")]
    UnexpectedAttribute(String),
}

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
    /// The characters of `text`, counted as it grows.
    chars: usize,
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
    /// Reads the decoded `text` of a document into a tree.
    ///
    /// # Errors
    ///
    /// Refuses a character XML 1.0 does not allow, a declared encoding `options` does not name, a
    /// document type declaration, an undeclared entity, malformed XML, and what `options` forbid.
    pub fn parse(text: &str, options: &Options) -> Result<Self, Error> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // NOTE: XML 1.0 Fifth Edition section 2.2, production [2] Char.
        if let Some(position) = text.find(|c| !is_xml_char(c)) {
            return Err(Error {
                location: Location {
                    line: line_of(text.as_bytes().get(..position).unwrap_or_default()),
                    path: String::new(),
                },
                kind: ErrorKind::IllegalCharacter,
            });
        }
        Builder::new(text, options).run()
    }

    /// Returns the root element.
    pub fn root(&self) -> Option<El<'_>> {
        self.el(0)
    }

    fn el(&self, id: usize) -> Option<El<'_>> {
        self.nodes.get(id).map(|node| El { tree: self, id, node })
    }
}

struct Builder<'i> {
    source: &'i str,
    options: &'i Options,
    reader: NsReader<&'i [u8]>,
    nodes: Vec<Node>,
    open: Vec<usize>,
    root_closed: bool,
    line: u32,
    line_scanned: usize,
}

impl<'i> Builder<'i> {
    fn new(source: &'i str, options: &'i Options) -> Self {
        let mut reader = NsReader::from_reader(source.as_bytes());
        let config = reader.config_mut();
        config.check_comments = true;
        config.check_end_names = true;
        Self {
            source,
            options,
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

    fn fail(&mut self, kind: ErrorKind) -> Error {
        let line = self.current_line(self.reader.buffer_position());
        let path = self.open.last().map(|&id| path_of(&self.nodes, id)).unwrap_or_default();
        Error {
            location: Location { line, path },
            kind,
        }
    }

    fn run(mut self) -> Result<Tree, Error> {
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
                    if let Some(encoding) = declaration.encoding() {
                        let encoding = encoding.map_err(|_| self.fail(ErrorKind::Encoding))?;
                        let known = self
                            .options
                            .encodings
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&encoding));
                        if !known {
                            return Err(self.fail(ErrorKind::Encoding));
                        }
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

    fn open_element(&mut self, element: &BytesStart<'_>, namespace: Option<String>, start: u64) -> Result<(), Error> {
        if self.root_closed {
            return Err(self.fail(ErrorKind::Malformed("content after the root element".into())));
        }
        if self.open.len() >= self.options.max_depth {
            return Err(self.fail(ErrorKind::TooDeep(self.options.max_depth)));
        }
        if self.nodes.len() >= self.options.max_elements {
            return Err(self.fail(ErrorKind::TooManyElements(self.options.max_elements)));
        }
        if self.options.one_namespace {
            let root = self.nodes.first().map(|root| root.namespace.as_deref());
            match (&namespace, root) {
                (None, _) => return Err(self.fail(ErrorKind::Namespace)),
                (Some(namespace), Some(root)) if root != Some(namespace.as_str()) => {
                    return Err(self.fail(ErrorKind::Namespace));
                }
                _ => {}
            }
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
            // NOTE: XML 1.0 Fifth Edition section 4.1, WFC Legal Character: a character reference in
            // an attribute value names a Char too.
            if !value.chars().all(is_xml_char) {
                return Err(self.fail(ErrorKind::IllegalCharacter));
            }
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
            chars: 0,
            attributes,
            children: Vec::new(),
        });
        self.open.push(id);
        Ok(())
    }

    fn close_element(&mut self) -> Result<(), Error> {
        let id = self
            .open
            .last()
            .copied()
            .ok_or_else(|| self.fail(ErrorKind::Malformed("an end tag without a start".into())))?;
        let mixed = !self.options.mixed_content
            && self
                .nodes
                .get(id)
                .is_some_and(|node| !node.children.is_empty() && !is_blank(&node.text));
        if mixed {
            return Err(self.fail(ErrorKind::MixedContent));
        }
        self.open.pop();
        self.root_closed = self.open.is_empty();
        Ok(())
    }

    fn push_text(&mut self, text: &str) -> Result<(), Error> {
        let Some(&id) = self.open.last() else {
            if is_blank(text) {
                return Ok(());
            }
            return Err(self.fail(ErrorKind::Malformed("text outside the root element".into())));
        };
        let max = self.options.max_text_chars;
        // Counted per piece, so a text of many entity references is not counted again for each.
        let too_long = self.nodes.get_mut(id).is_some_and(|node| {
            node.text.push_str(text);
            node.chars = node.chars.saturating_add(text.chars().count());
            node.chars > max
        });
        if too_long {
            return Err(self.fail(ErrorKind::TooLong(max)));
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

    /// Returns the value of an attribute without a namespace.
    pub fn attribute(&self, name: &str) -> Option<&'t str> {
        self.attributes().find(|(key, _)| *key == name).map(|(_, value)| value)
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
        ResolveResult::Unbound | ResolveResult::Unknown(_) => None,
    }
}

/// Returns the line `prefix` ends on, from 1.
pub fn line_of(prefix: &[u8]) -> u32 {
    let breaks = prefix.iter().filter(|&&byte| byte == b'\n').count();
    u32::try_from(breaks).unwrap_or(u32::MAX).saturating_add(1)
}

/// Returns whether `text` is only XML white space (XML 1.0 production [3] S).
pub fn is_blank(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

/// XML 1.0 Fifth Edition section 2.2, production [2] Char.
fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}
