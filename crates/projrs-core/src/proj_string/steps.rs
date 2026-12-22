// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/internal.cpp

//! Tokenization and the upstream PROJ string syntax parser.

use crate::parse_error::{ParseError, ParseErrorKind};

use super::{Parameter, ProjString, Step};

/// A byte together with its offset in the original input.
#[derive(Clone, Copy, Debug)]
struct TrackedByte {
    value: u8,
    origin: usize,
}

impl TrackedByte {
    const fn new(value: u8, origin: usize) -> Self {
        Self { value, origin }
    }
}

/// A token after trimming and unquoting.
struct Token {
    text: String,
    position: usize,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0B' | b'\x0C' | b'\r')
}

fn tracked_bytes(text: &str) -> Vec<TrackedByte> {
    text.bytes()
        .enumerate()
        .map(|(origin, value)| TrackedByte::new(value, origin))
        .collect()
}

/// Upstream's `pj_double_quote_string_param_if_needed`.
pub(crate) fn double_quote_string_param_if_needed(text: &str) -> Option<String> {
    if !text.contains(' ') {
        return None;
    }
    let mut result = String::with_capacity(text.len() + 2);
    result.push('"');
    for character in text.chars() {
        if character == '"' {
            result.push('"');
        }
        result.push(character);
    }
    result.push('"');
    Some(result)
}

/// Upstream's special case for `+title=several words +foo=bar`.
fn prepare_input(text: &str) -> Vec<TrackedByte> {
    let raw = text.as_bytes();
    if text.starts_with("+title=") && raw.len() > 7 && raw.get(7) != Some(&b'"') {
        let plus_position = text
            .get(1..)
            .and_then(|rest| rest.find(" +"))
            .map(|pos| pos + 1);
        let space_position = text.find(' ');
        if let (Some(plus_position), Some(space_position)) = (plus_position, space_position)
            && space_position < plus_position
        {
            return prepare_title_quoted(text, plus_position);
        }
    }
    tracked_bytes(text)
}

/// Rebuilds the input with the title quoted, as upstream does before
/// tokenizing.
fn prepare_title_quoted(text: &str, plus_position: usize) -> Vec<TrackedByte> {
    let raw = text.as_bytes();
    let mut result = Vec::with_capacity(raw.len() + 8);

    // Prefix "+title=".
    for (origin, &value) in raw.iter().enumerate().take(7) {
        result.push(TrackedByte::new(value, origin));
    }

    let Some(title) = text.get(7..plus_position) else {
        return tracked_bytes(text);
    };
    if let Some(quoted) = double_quote_string_param_if_needed(title) {
        for value in quoted.bytes() {
            result.push(TrackedByte::new(value, 7));
        }
    } else {
        for (offset, value) in title.bytes().enumerate() {
            result.push(TrackedByte::new(value, 7 + offset));
        }
    }

    for (offset, &value) in raw
        .get(plus_position..)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        result.push(TrackedByte::new(value, plus_position + offset));
    }
    result
}

/// Upstream's `pj_chomp` followed by the two passes of `pj_shrink`.
fn shrink(mut bytes: Vec<TrackedByte>) -> Vec<TrackedByte> {
    if let Some(end) = bytes
        .iter()
        .position(|byte| byte.value == b'#' || byte.value == 0)
    {
        bytes.truncate(end);
    }
    if bytes.is_empty() {
        return bytes;
    }

    // Trailing whitespace and semicolons, followed by leading ones.
    while bytes.len() > 1
        && bytes
            .last()
            .is_some_and(|byte| is_space(byte.value) || byte.value == b';')
    {
        bytes.pop();
    }
    let leading = bytes
        .iter()
        .take_while(|byte| byte.value == b';' || is_space(byte.value))
        .count();
    if leading > 0 {
        bytes.drain(..leading);
    }
    let length = bytes.len();
    if length == 0 {
        return Vec::new();
    }

    // Collapse whitespace, remove `+` and `;`, and collapse whitespace
    // around them.
    let mut collapsed = Vec::with_capacity(length);
    let mut in_string = false;
    let mut after_space = false;
    let mut index = 0;
    while index < length {
        if in_string {
            let current = bytes[index];
            if current.value == b'"'
                && index + 1 < length
                && bytes.get(index + 1).is_some_and(|next| next.value == b'"')
            {
                collapsed.push(current);
                index += 1;
            } else if current.value == b'"' {
                in_string = false;
            }
            if let Some(&current) = bytes.get(index) {
                collapsed.push(current);
            }
            index += 1;
            continue;
        }

        let Some(&original) = bytes.get(index) else {
            break;
        };
        let mut current = original;
        let out_len = collapsed.len();
        if out_len > 0 && current.value == b'+' && after_space {
            current.value = b' ';
        }
        if out_len == 0 && current.value == b'+' {
            current.value = b' ';
        }

        if current.value == b'"'
            && out_len > 0
            && collapsed.last().is_some_and(|byte| byte.value == b'=')
        {
            in_string = true;
            after_space = false;
            collapsed.push(current);
            index += 1;
            continue;
        }

        if is_space(current.value) || current.value == b';' {
            if !after_space && out_len > 0 {
                collapsed.push(TrackedByte::new(b' ', current.origin));
            }
            after_space = true;
        } else {
            after_space = false;
            collapsed.push(current);
        }
        index += 1;
    }

    // Make `=` and `,` consume surrounding spaces.
    let mut greedy = Vec::with_capacity(collapsed.len());
    for byte in collapsed {
        if greedy.is_empty() {
            greedy.push(byte);
            continue;
        }
        if byte.value == b'=' || byte.value == b',' {
            if greedy.last().is_some_and(|last| last.value == b' ') {
                if let Some(last) = greedy.last_mut() {
                    *last = byte;
                }
            } else {
                greedy.push(byte);
            }
            continue;
        }
        if byte.value == b' '
            && greedy
                .last()
                .is_some_and(|last| last.value == b'=' || last.value == b',')
        {
            continue;
        }
        greedy.push(byte);
    }
    greedy
}

/// Upstream's `unquote_string`, operating on a token in place.
fn unquote_string(token: &mut Vec<TrackedByte>) {
    let length = token.len();
    if length < 2 {
        return;
    }
    let mut equal = None;
    for index in 0..length - 1 {
        if token.get(index).is_some_and(|byte| byte.value == b'=')
            && token.get(index + 1).is_some_and(|byte| byte.value == b'"')
        {
            equal = Some(index);
            break;
        }
    }
    let Some(equal) = equal else {
        return;
    };
    if equal == 0 || token.last().is_none_or(|byte| byte.value != b'"') {
        return;
    }

    let destination = equal + 1;
    let mut result = Vec::with_capacity(length);
    result.extend_from_slice(token.get(..destination).unwrap_or_default());
    let mut source = destination + 1;
    while source < length {
        let Some(&byte) = token.get(source) else {
            break;
        };
        if byte.value == b'"' {
            if token.get(source + 1).is_some_and(|next| next.value == b'"') {
                source += 1;
            } else {
                break;
            }
        }
        if let Some(&byte) = token.get(source) {
            result.push(byte);
        }
        source += 1;
    }
    *token = result;
}

/// The text after upstream's `pj_shrink`.
pub(crate) fn shrink_text(text: &str) -> String {
    token_text(&shrink(tracked_bytes(text)))
}

/// The parameters of a text, each without `+` and quotes, as upstream's
/// `pj_trim_argc` and `pj_trim_argv` split them.
#[must_use]
pub fn definition_words(text: &str) -> Vec<String> {
    trim_tokens(tracked_bytes(text))
        .into_iter()
        .map(|token| token.text)
        .collect()
}

fn token_text(token: &[TrackedByte]) -> String {
    let bytes: Vec<u8> = token.iter().map(|byte| byte.value).collect();
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
    }
}

/// Upstream's `pj_trim_argc` and `pj_trim_argv`.
fn trim_tokens(input: Vec<TrackedByte>) -> Vec<Token> {
    let shrunk = shrink(input);
    let length = shrunk.len();
    if length == 0 {
        return Vec::new();
    }

    let mut raw_tokens: Vec<Vec<TrackedByte>> = Vec::new();
    let mut in_string = false;
    let mut start = 0;
    let mut index = 0;
    while index < length {
        let Some(&byte) = shrunk.get(index) else {
            break;
        };
        if in_string {
            if byte.value == b'"' && shrunk.get(index + 1).is_some_and(|next| next.value == b'"') {
                index += 1;
            } else if byte.value == b'"' {
                in_string = false;
            }
        } else if byte.value == b'=' && shrunk.get(index + 1).is_some_and(|next| next.value == b'"')
        {
            index += 1;
            in_string = true;
        } else if byte.value == b' ' {
            raw_tokens.push(shrunk.get(start..index).unwrap_or_default().to_vec());
            start = index + 1;
        }
        index += 1;
    }
    raw_tokens.push(shrunk.get(start..length).unwrap_or_default().to_vec());

    raw_tokens
        .into_iter()
        .map(|mut raw| {
            let position = raw.first().map_or(0, |byte| byte.origin);
            unquote_string(&mut raw);
            Token {
                text: token_text(&raw),
                position,
            }
        })
        .collect()
}

fn make_parameter(word: &str) -> Parameter {
    if let Some((key, value)) = word.split_once('=') {
        Parameter {
            key: key.to_owned(),
            value: Some(value.to_owned()),
        }
    } else {
        Parameter {
            key: word.to_owned(),
            value: None,
        }
    }
}

/// Reads a PROJ string into steps, parameters, and a title.
///
/// This is a port of upstream's `PROJStringSyntaxParser`.
pub(super) fn parse(text: &str) -> Result<ProjString, ParseError> {
    let tokens = trim_tokens(prepare_input(text));

    let mut has_pipeline = false;
    let mut has_proj = false;
    let mut has_init = false;
    for token in &tokens {
        if !has_pipeline && token.text == "proj=pipeline" {
            has_pipeline = true;
        } else if !has_proj && token.text.starts_with("proj=") {
            has_proj = true;
        } else if !has_init && token.text.starts_with("init=") {
            has_init = true;
        }
    }

    let mut result = ProjString::default();
    if !has_pipeline {
        if has_proj || has_init {
            result.steps.push(Step::default());
        }

        for token in &tokens {
            let word = token.text.as_str();
            if let Some(name) = word.strip_prefix("proj=")
                && !has_init
                && result.steps.last().is_some_and(|step| step.name.is_empty())
            {
                if let Some(step) = result.steps.last_mut() {
                    step.name = name.to_owned();
                }
                continue;
            }
            if let Some(name) = word.strip_prefix("init=") {
                if let Some(step) = result.steps.last_mut() {
                    step.name = name.to_owned();
                    step.is_init = true;
                }
                continue;
            }
            if word == "inv" {
                if let Some(step) = result.steps.last_mut() {
                    step.is_inverted = true;
                }
                continue;
            }
            if let Some(title) = word.strip_prefix("title=") {
                result.title = title.to_owned();
                continue;
            }
            if word != "step" {
                let parameter = make_parameter(word);
                if let Some(step) = result.steps.last_mut() {
                    step.parameters.push(parameter);
                } else {
                    result.global_parameters.push(parameter);
                }
            }
        }
        return Ok(result);
    }

    let mut in_pipeline = false;
    let mut inverted_globally = false;
    for token in &tokens {
        let word = token.text.as_str();
        if word == "proj=pipeline" {
            if in_pipeline {
                return Err(ParseError::proj_string(
                    token.position,
                    ParseErrorKind::NestedPipeline,
                ));
            }
            in_pipeline = true;
        } else if word == "step" {
            if !in_pipeline {
                return Err(ParseError::proj_string(
                    token.position,
                    ParseErrorKind::StepOutsidePipeline,
                ));
            }
            result.steps.push(Step::default());
        } else if word == "inv" {
            if let Some(step) = result.steps.last_mut() {
                step.is_inverted = true;
            } else {
                inverted_globally = true;
            }
        } else if in_pipeline
            && !result.steps.is_empty()
            && word.starts_with("proj=")
            && result.steps.last().is_some_and(|step| step.name.is_empty())
        {
            if let Some(name) = word.strip_prefix("proj=")
                && let Some(step) = result.steps.last_mut()
            {
                step.name = name.to_owned();
            }
        } else if in_pipeline
            && !result.steps.is_empty()
            && word.starts_with("init=")
            && result.steps.last().is_some_and(|step| step.name.is_empty())
        {
            if let Some(name) = word.strip_prefix("init=")
                && let Some(step) = result.steps.last_mut()
            {
                step.name = name.to_owned();
                step.is_init = true;
            }
        } else if !in_pipeline && word.starts_with("title=") {
            if let Some(title) = word.strip_prefix("title=") {
                result.title = title.to_owned();
            }
        } else {
            let parameter = make_parameter(word);
            if let Some(step) = result.steps.last_mut() {
                step.parameters.push(parameter);
            } else {
                result.global_parameters.push(parameter);
            }
        }
    }

    if inverted_globally && !result.steps.is_empty() {
        for step in &mut result.steps {
            step.is_inverted = !step.is_inverted;
        }
        result.steps.reverse();
    }
    Ok(result)
}
