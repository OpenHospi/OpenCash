// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A bounded element tree read with a streaming XML reader, and the checks
//! of an element's children against a schema sequence.

use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;

use crate::error::{ErrorKind, Location, ReadError};

/// The largest file the reader takes; a daily statement is a few kilobytes.
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
/// The deepest nesting; camt.053 nests about fifteen levels.
const MAX_DEPTH: usize = 40;
/// The longest text of an element the reader does not read; the longest
/// text type of camt.053 is `Max2048Text`.
const MAX_TEXT_CHARS: usize = 2048;
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The elements of a document, in document order, the root first.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
    /// The namespace of the root element.
    pub namespace: String,
}

#[derive(Debug)]
struct Node {
    name: Box<str>,
    parent: Option<usize>,
    line: u32,
    text: String,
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

/// A child element the schema sequence allows: its name, and how often it
/// may occur.
pub type Field = (&'static str, u32, u32);

/// An optional element that occurs at most once.
pub const fn opt(name: &'static str) -> Field {
    (name, 0, 1)
}

/// A required element that occurs once.
pub const fn one(name: &'static str) -> Field {
    (name, 1, 1)
}

/// An optional element that may repeat.
pub const fn many(name: &'static str) -> Field {
    (name, 0, u32::MAX)
}

/// The children of an element, sorted onto the fields of its sequence.
pub struct Fields<'t> {
    parent: El<'t>,
    slots: Vec<(&'static str, Vec<El<'t>>)>,
}

impl Tree {
    /// Reads `input` into a tree.
    ///
    /// # Errors
    ///
    /// Refuses a file over [`MAX_FILE_BYTES`], bytes that are not UTF-8, a
    /// character XML 1.0 does not allow, a document type declaration, an
    /// undeclared entity, malformed XML, nesting over the depth limit, long
    /// text, text next to elements, and an element outside the root's
    /// namespace.
    pub fn parse(input: &[u8]) -> Result<Self, ReadError> {
        let at_line = |line: u32, kind| ReadError {
            location: Location {
                line,
                path: String::new(),
            },
            kind,
        };
        if input.len() > MAX_FILE_BYTES {
            return Err(at_line(1, ErrorKind::TooLarge(MAX_FILE_BYTES)));
        }
        let text = std::str::from_utf8(input).map_err(|error| {
            let line = line_of(input.get(..error.valid_up_to()).unwrap_or_default());
            at_line(line, ErrorKind::NotUtf8)
        })?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // NOTE: XML 1.0 Fifth Edition section 2.2, production [2] Char.
        if let Some(position) = text.find(|c| !is_xml_char(c)) {
            return Err(at_line(
                line_of(text.as_bytes().get(..position).unwrap_or_default()),
                ErrorKind::IllegalCharacter,
            ));
        }
        Builder::new(text).run()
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
    reader: NsReader<&'i [u8]>,
    nodes: Vec<Node>,
    open: Vec<usize>,
    namespace: Option<String>,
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
            namespace: None,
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

    fn fail(&mut self, kind: ErrorKind) -> ReadError {
        let line = self.current_line(self.reader.buffer_position());
        let path = self.open.last().map(|&id| path_of(&self.nodes, id)).unwrap_or_default();
        ReadError {
            location: Location { line, path },
            kind,
        }
    }

    fn run(mut self) -> Result<Tree, ReadError> {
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
                        let encoding = encoding.map_err(|_| self.fail(ErrorKind::NotUtf8))?;
                        if !encoding.eq_ignore_ascii_case("UTF-8") {
                            return Err(self.fail(ErrorKind::NotUtf8));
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
        Ok(Tree {
            nodes: self.nodes,
            namespace: self.namespace.unwrap_or_default(),
        })
    }

    fn open_element(
        &mut self,
        element: &BytesStart<'_>,
        namespace: Option<String>,
        start: u64,
    ) -> Result<(), ReadError> {
        if self.root_closed {
            return Err(self.fail(ErrorKind::Malformed("content after the root element".into())));
        }
        if self.open.len() >= MAX_DEPTH {
            return Err(self.fail(ErrorKind::TooDeep(MAX_DEPTH)));
        }
        let namespace = namespace.ok_or_else(|| self.fail(ErrorKind::Namespace))?;
        match &self.namespace {
            None => self.namespace = Some(namespace),
            Some(root) if *root == namespace => {}
            Some(_) => return Err(self.fail(ErrorKind::Namespace)),
        }
        let name = element.local_name().into_inner().into();
        let mut attributes = Vec::new();
        for attribute in element.attributes().with_checks(true) {
            let attribute = attribute.map_err(|error| self.fail(ErrorKind::Malformed(error.to_string())))?;
            if attribute.key.as_namespace_binding().is_some() {
                continue;
            }
            let (namespace, local) = self.reader.resolver().resolve_attribute(attribute.key);
            let local = local.into_inner().to_owned();
            match namespace {
                ResolveResult::Unbound => {}
                ResolveResult::Bound(bound) if bound.into_inner() == XSI => continue,
                _ => return Err(self.fail(ErrorKind::UnexpectedAttribute(local))),
            }
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|_| self.fail(ErrorKind::UndeclaredEntity))?;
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

    fn close_element(&mut self) -> Result<(), ReadError> {
        let id = self
            .open
            .last()
            .copied()
            .ok_or_else(|| self.fail(ErrorKind::Malformed("an end tag without a start".into())))?;
        let mixed = self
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

    fn push_text(&mut self, text: &str) -> Result<(), ReadError> {
        let Some(&id) = self.open.last() else {
            if is_blank(text) {
                return Ok(());
            }
            return Err(self.fail(ErrorKind::Malformed("text outside the root element".into())));
        };
        let too_long = self.nodes.get_mut(id).is_some_and(|node| {
            node.text.push_str(text);
            node.text.chars().count() > MAX_TEXT_CHARS
        });
        if too_long {
            return Err(self.fail(ErrorKind::TooLong(MAX_TEXT_CHARS)));
        }
        Ok(())
    }
}

impl<'t> El<'t> {
    fn node(&self) -> &'t Node {
        self.node
    }

    fn children(&self) -> impl Iterator<Item = El<'t>> {
        self.node.children.iter().filter_map(|&id| self.tree.el(id))
    }

    /// Returns the local name.
    pub fn name(&self) -> &'t str {
        &self.node().name
    }

    /// Returns where the element starts.
    pub fn location(&self) -> Location {
        Location {
            line: self.node().line,
            path: path_of(&self.tree.nodes, self.id),
        }
    }

    /// Returns `kind` as an error at this element.
    pub fn error(&self, kind: ErrorKind) -> ReadError {
        ReadError {
            location: self.location(),
            kind,
        }
    }

    /// Returns the value of an attribute without a namespace.
    pub fn attribute(&self, name: &str) -> Option<&'t str> {
        self.node()
            .attributes
            .iter()
            .find(|(key, _)| &**key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Returns the text of an element of a simple type.
    ///
    /// # Errors
    ///
    /// Refuses a child element, and any attribute but the ones `allowed`.
    pub fn text_with(&self, allowed: &[&str]) -> Result<&'t str, ReadError> {
        let node = self.node();
        if let Some(child) = self.children().next() {
            return Err(child.error(ErrorKind::UnexpectedElement));
        }
        self.only_attributes(allowed)?;
        Ok(&node.text)
    }

    /// Returns the text of an element of a simple type without attributes.
    ///
    /// # Errors
    ///
    /// Refuses a child element or an attribute.
    pub fn text(&self) -> Result<&'t str, ReadError> {
        self.text_with(&[])
    }

    fn only_attributes(&self, allowed: &[&str]) -> Result<(), ReadError> {
        match self
            .node()
            .attributes
            .iter()
            .find(|(key, _)| !allowed.contains(&&**key))
        {
            Some((key, _)) => Err(self.error(ErrorKind::UnexpectedAttribute(key.to_string()))),
            None => Ok(()),
        }
    }

    /// Sorts the children onto the fields of `sequence`.
    ///
    /// # Errors
    ///
    /// Refuses an attribute, an element the sequence does not name, one out
    /// of order, one repeated more often than allowed, and a missing
    /// required one.
    pub fn fields(&self, sequence: &[Field]) -> Result<Fields<'t>, ReadError> {
        self.only_attributes(&[])?;
        let mut slots = vec![Vec::new(); sequence.len()];
        let mut at = 0;
        for child in self.children() {
            let index = sequence
                .iter()
                .position(|(name, _, _)| *name == child.name())
                .ok_or_else(|| child.error(ErrorKind::UnexpectedElement))?;
            if index < at {
                return Err(child.error(ErrorKind::OutOfOrder));
            }
            at = index;
            let (slot, (_, _, max)) = slots
                .get_mut(index)
                .zip(sequence.get(index))
                .ok_or_else(|| child.error(ErrorKind::UnexpectedElement))?;
            if u32::try_from(slot.len()).unwrap_or(u32::MAX) >= *max {
                return Err(child.error(ErrorKind::Repeated));
            }
            slot.push(child);
        }
        for ((name, min, _), slot) in sequence.iter().zip(&slots) {
            if u32::try_from(slot.len()).unwrap_or(u32::MAX) < *min {
                return Err(self.error(ErrorKind::Missing(name)));
            }
        }
        Ok(Fields {
            parent: *self,
            slots: sequence.iter().map(|(name, _, _)| *name).zip(slots).collect(),
        })
    }

    /// Returns the one child of an XSD choice between `names`.
    ///
    /// # Errors
    ///
    /// Refuses an attribute, no child, a second child, or a child `names`
    /// does not hold.
    pub fn choice(&self, names: &[Field]) -> Result<El<'t>, ReadError> {
        let fields = self.fields(names)?;
        let mut present = fields.slots.iter().flat_map(|(_, slot)| slot);
        let first = present.next().copied().ok_or_else(|| {
            self.error(ErrorKind::Missing(
                names.first().map_or("a choice", |(name, _, _)| name),
            ))
        })?;
        if let Some(second) = present.next() {
            return Err(second.error(ErrorKind::UnexpectedElement));
        }
        Ok(first)
    }
}

impl<'t> Fields<'t> {
    fn slot(&self, name: &str) -> &[El<'t>] {
        self.slots
            .iter()
            .find(|(field, _)| *field == name)
            .map_or(&[], |(_, slot)| slot.as_slice())
    }

    /// Returns the element `name`, which the sequence requires.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::Missing`] when it is absent.
    pub fn one(&self, name: &'static str) -> Result<El<'t>, ReadError> {
        self.opt(name)
            .ok_or_else(|| self.parent.error(ErrorKind::Missing(name)))
    }

    /// Returns the element `name` if present.
    pub fn opt(&self, name: &str) -> Option<El<'t>> {
        self.slot(name).first().copied()
    }

    /// Returns every element `name`.
    pub fn all(&self, name: &str) -> &[El<'t>] {
        self.slot(name)
    }
}

fn path_of(nodes: &[Node], id: usize) -> String {
    let mut steps = Vec::new();
    let mut current = Some(id);
    while let Some(node) = current.and_then(|id| nodes.get(id).map(|node| (id, node))) {
        let (id, node) = node;
        let mut step = node.name.to_string();
        if let Some(siblings) = node
            .parent
            .and_then(|parent| nodes.get(parent))
            .map(|parent| &parent.children)
        {
            let same = siblings
                .iter()
                .filter(|&&sibling| nodes.get(sibling).is_some_and(|other| other.name == node.name));
            let position = same.clone().position(|&sibling| sibling == id);
            if same.count() > 1
                && let Some(position) = position
            {
                step = format!("{step}[{}]", position.saturating_add(1));
            }
        }
        steps.push(step);
        current = node.parent;
    }
    steps.reverse();
    steps.join("/")
}

fn owned_namespace(resolved: &ResolveResult<'_>) -> Option<String> {
    match resolved {
        ResolveResult::Bound(namespace) => Some(namespace.into_inner().to_owned()),
        ResolveResult::Unbound | ResolveResult::Unknown(_) => None,
    }
}

/// Returns the line `prefix` ends on, from 1.
fn line_of(prefix: &[u8]) -> u32 {
    let breaks = prefix.iter().filter(|&&byte| byte == b'\n').count();
    u32::try_from(breaks).unwrap_or(u32::MAX).saturating_add(1)
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\u{9}' | '\u{a}' | '\u{d}' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

/// Returns whether `text` is only XML white space (XML 1.0 production [3] S).
pub fn is_blank(text: &str) -> bool {
    text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}
