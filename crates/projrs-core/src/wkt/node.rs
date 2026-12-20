// Upstream: PROJ/src/iso19111/io.cpp

//! Nodes of a WKT tree and the reader that builds them from text.

use std::fmt;

use crate::parse_error::{ParseError, ParseErrorKind};

/// Printed quotation marks used by some WKT examples.
const START_PRINTED_QUOTE: &[u8] = "\u{201C}".as_bytes();
const END_PRINTED_QUOTE: &[u8] = "\u{201D}".as_bytes();

/// Upstream rejects a node at recursion level 16, so 16 nested brackets fail.
const MAX_DEPTH: usize = 16;

/// One node of a WKT tree.
///
/// `value` keeps the quotes around a quoted string, as upstream does. The
/// quotes inside the value have already been unescaped by the parser.
#[derive(Clone, Debug)]
pub struct WktNode {
    value: String,
    children: Vec<WktNode>,
    /// The byte where the node starts in the text it was read from, or 0.
    position: usize,
}

/// Nodes are equal if they have the same contents. Their position in the text
/// does not matter.
impl PartialEq for WktNode {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.children == other.children
    }
}

impl Eq for WktNode {}

impl WktNode {
    /// Creates a node from its stored value.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            children: Vec::new(),
            position: 0,
        }
    }

    /// Creates a quoted leaf node for `text`.
    ///
    /// Internal quotes are stored unescaped and doubled again by [`Display`].
    #[must_use]
    pub fn quoted(text: &str) -> Self {
        let mut value = String::with_capacity(text.len() + 2);
        value.push('"');
        value.push_str(text);
        value.push('"');
        Self {
            value,
            children: Vec::new(),
            position: 0,
        }
    }

    /// Adds a child node.
    pub fn add_child(&mut self, child: Self) {
        self.children.push(child);
    }

    /// The node value, including quotes when the value is quoted.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The children in their stored order.
    #[must_use]
    pub fn children(&self) -> &[WktNode] {
        &self.children
    }

    /// The text between the opening and closing quotes, if the value is quoted.
    #[must_use]
    pub fn quoted_text(&self) -> Option<&str> {
        let bytes = self.value.as_bytes();
        if bytes.len() >= 2 && bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"') {
            self.value.get(1..self.value.len() - 1)
        } else {
            None
        }
    }

    /// The first child named `name`, ignoring ASCII case.
    #[must_use]
    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children
            .iter()
            .find(|child| child.value.eq_ignore_ascii_case(name))
    }

    /// All children named `name`, ignoring ASCII case, in stored order.
    pub fn children_named<'a, 'b>(
        &'a self,
        name: &'b str,
    ) -> impl Iterator<Item = &'a WktNode> + use<'a, 'b> {
        self.children
            .iter()
            .filter(move |child| child.value.eq_ignore_ascii_case(name))
    }

    /// Counts the children named `name`, ignoring ASCII case.
    #[must_use]
    pub fn count_children_named(&self, name: &str) -> usize {
        self.children
            .iter()
            .filter(|child| child.value.eq_ignore_ascii_case(name))
            .count()
    }

    /// Reads the first WKT node in `text`.
    ///
    /// As upstream's public `WKTNode::createFrom`, text after the closing
    /// bracket is ignored.
    ///
    /// # Errors
    /// Returns an error with the byte position where reading stopped.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        Self::parse_with_end(text).map(|(node, _)| node)
    }

    /// Reads the first WKT node in `text` and returns the byte after its
    /// closing bracket.
    ///
    /// # Errors
    /// Returns an error with the byte position where reading stopped.
    pub fn parse_with_end(text: &str) -> Result<(Self, usize), ParseError> {
        Self::parse_at(text, 0)
    }

    /// As [`Self::parse_with_end`], but starts after some bytes.
    pub(super) fn parse_at(text: &str, start: usize) -> Result<(Self, usize), ParseError> {
        parse_node(text.as_bytes(), start, 0)
    }

    pub(super) const fn position(&self) -> usize {
        self.position
    }

    /// The first child with one of some names, ignoring ASCII case.
    pub(super) fn child_of(&self, names: &[&str]) -> Option<&Self> {
        self.children.iter().find(|child| child.is_one_of(names))
    }

    /// Whether the value is one of some names, ignoring ASCII case.
    pub(super) fn is_one_of(&self, names: &[&str]) -> bool {
        names
            .iter()
            .any(|name| self.value.eq_ignore_ascii_case(name))
    }

    /// The value without its quotes, if it has any.
    pub(super) fn text(&self) -> &str {
        self.quoted_text().unwrap_or(&self.value)
    }
}

impl fmt::Display for WktNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&escape_if_quoted(&self.value))?;
        if !self.children.is_empty() {
            f.write_str("[")?;
            for (index, child) in self.children.iter().enumerate() {
                if index > 0 {
                    f.write_str(",")?;
                }
                child.fmt(f)?;
            }
            f.write_str("]")?;
        }
        Ok(())
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r')
}

fn skip_space(text: &[u8], start: usize) -> usize {
    let mut index = start;
    while let Some(&byte) = text.get(index) {
        if !is_space(byte) {
            break;
        }
        index += 1;
    }
    index
}

fn is_delimiter(byte: u8) -> bool {
    matches!(byte, b'[' | b'(' | b',' | b']' | b')') || is_space(byte)
}

fn bytes_to_string(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
    }
}

/// Escapes internal quotes of a value with surrounding ASCII quotes, as
/// upstream's `escapeIfQuotedString` does.
fn escape_if_quoted(text: &str) -> String {
    let bytes = text.as_bytes();
    if bytes.len() > 2 && bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"') {
        let inner = text.get(1..text.len() - 1).unwrap_or("");
        let escaped = inner.replace('"', "\"\"");
        let mut result = String::with_capacity(escaped.len() + 2);
        result.push('"');
        result.push_str(&escaped);
        result.push('"');
        result
    } else {
        text.to_owned()
    }
}

fn parse_node(
    text: &[u8],
    index_start: usize,
    rec_level: usize,
) -> Result<(WktNode, usize), ParseError> {
    if rec_level == MAX_DEPTH {
        return Err(ParseError::wkt(
            index_start,
            ParseErrorKind::TooManyNestingLevels,
        ));
    }

    let mut index = skip_space(text, index_start);
    if index == text.len() {
        return Err(ParseError::wkt(index, ParseErrorKind::WhitespaceOnly));
    }

    let position = index;
    let mut in_string = false;
    let mut printed_closing = false;
    let mut value = Vec::new();

    while let Some(&current) = text.get(index) {
        if !in_string && is_delimiter(current) {
            break;
        }
        if current == b'"' {
            if !in_string {
                in_string = true;
                printed_closing = false;
            } else if !printed_closing {
                if text.get(index + 1) == Some(&b'"') {
                    value.push(b'"');
                    index += 2;
                    continue;
                }
                in_string = false;
                printed_closing = false;
            }
            value.push(b'"');
            index += 1;
            continue;
        }
        if index + 3 <= text.len() && text.get(index..index + 3) == Some(START_PRINTED_QUOTE) {
            if !in_string {
                in_string = true;
                printed_closing = true;
                value.push(b'"');
                index += 3;
                continue;
            }
            value.push(current);
            index += 1;
            continue;
        }
        if index + 3 <= text.len()
            && printed_closing
            && text.get(index..index + 3) == Some(END_PRINTED_QUOTE)
        {
            in_string = false;
            printed_closing = false;
            value.push(b'"');
            index += 3;
            continue;
        }
        value.push(current);
        index += 1;
    }

    index = skip_space(text, index);
    if index == text.len() {
        let kind = if index_start == 0 {
            ParseErrorKind::MissingOpenBracket
        } else {
            ParseErrorKind::MissingCommaOrClose
        };
        return Err(ParseError::wkt(index, kind));
    }

    let mut node = WktNode {
        value: bytes_to_string(value),
        children: Vec::new(),
        position,
    };

    if index_start > 0 {
        match text.get(index).copied() {
            Some(b',') => return Ok((node, index + 1)),
            Some(b']' | b')') => return Ok((node, index)),
            _ => {}
        }
    }

    if !matches!(text.get(index).copied(), Some(b'[' | b'(')) {
        return Err(ParseError::wkt(index, ParseErrorKind::MissingOpenBracket));
    }
    index += 1;
    index = skip_space(text, index);

    while index < text.len() && !matches!(text.get(index).copied(), Some(b']' | b')')) {
        let (child, child_end) = parse_node(text, index, rec_level + 1)?;
        if child_end <= index {
            return Err(ParseError::wkt(index, ParseErrorKind::MissingCloseBracket));
        }
        node.children.push(child);
        index = child_end;
        index = skip_space(text, index);
        if text.get(index) == Some(&b',') {
            index += 1;
            index = skip_space(text, index);
        }
    }

    if index == text.len() || !matches!(text.get(index).copied(), Some(b']' | b')')) {
        return Err(ParseError::wkt(index, ParseErrorKind::MissingCloseBracket));
    }
    Ok((node, index + 1))
}
