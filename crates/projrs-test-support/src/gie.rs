// Upstream: PROJ/src/apps/gie.cpp
// Upstream: PROJ/src/apps/proj_strtod.cpp
// Upstream: PROJ/src/dmstor.cpp

//! Reading upstream `.gie` test files.
//!
//! The parser follows the `ffio` reader of `gie.cpp`: `#` starts a comment,
//! a line of at least five equal characters ends a command, a command may
//! span lines, and `<gie-strict>` sections end continuations with ` \`.

/// One command of a `.gie` file, with its line number.
#[derive(Clone, Debug)]
pub struct GieCommand {
    /// The command word, such as `operation` or `expect`.
    pub tag: String,
    /// The cleaned arguments of the command.
    pub args: String,
    /// Line number of the command, counted from 1.
    pub lineno: usize,
}

/// One `<gie>` section of a `.gie` file.
#[derive(Clone, Debug)]
pub struct GieSection {
    /// True between `<gie-strict>` and `</gie-strict>`.
    pub strict: bool,
    /// The commands of the section.
    pub commands: Vec<GieCommand>,
    /// A line that is not a command in a strict section, with its line number.
    pub broken: Option<(usize, String)>,
}

/// The command words that `gie.cpp` knows.
const TAGS: &[&str] = &[
    "<gie>",
    "operation",
    "crs_src",
    "crs_dst",
    "use_proj4_init_rules",
    "accept",
    "expect",
    "roundtrip",
    "banner",
    "verbose",
    "direction",
    "tolerance",
    "ignore",
    "require_grid",
    "echo",
    "skip",
    "</gie>",
    "<gie-strict>",
    "</gie-strict>",
];

/// Splits the text of a `.gie` file into sections.
#[must_use]
pub fn parse_document(text: &str) -> Vec<GieSection> {
    let lines: Vec<&str> = text.lines().collect();
    let mut sections = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let first = chomp(lines[index]);
        if first.starts_with("<gie-strict>") {
            index += 1;
            sections.push(parse_strict(&lines, &mut index));
        } else if first.starts_with("<gie>") {
            index += 1;
            sections.push(parse_loose(&lines, &mut index));
        } else {
            index += 1;
        }
    }
    sections
}

/// Reads one `<gie-strict>` section. Stops after `</gie-strict>`, a bad line,
/// or the end of the file.
fn parse_strict(lines: &[&str], index: &mut usize) -> GieSection {
    let mut section = GieSection {
        strict: true,
        commands: Vec::new(),
        broken: None,
    };
    while *index < lines.len() {
        let lineno = *index + 1;
        let line = chomp(lines[*index]);
        *index += 1;
        if line.is_empty() || is_decorative(line) {
            continue;
        }
        let Some(tag) = at_tag(line) else {
            section.broken = Some((lineno, line.to_owned()));
            return section;
        };
        if tag == "</gie-strict>" {
            return section;
        }
        if tag == "<gie>" || tag == "<gie-strict>" || tag == "</gie>" {
            continue;
        }
        let mut args = line[tag.len()..].to_owned();
        shrink(&mut args);
        while args.ends_with('\\') {
            args.pop();
            if *index >= lines.len() {
                break;
            }
            args.push(' ');
            args.push_str(chomp(lines[*index]));
            *index += 1;
            shrink(&mut args);
        }
        section.commands.push(GieCommand {
            tag: tag.to_owned(),
            args,
            lineno,
        });
    }
    section
}

/// Reads one `<gie>` section. Stops after `</gie>`, another `<gie>`, or the
/// end of the file.
fn parse_loose(lines: &[&str], index: &mut usize) -> GieSection {
    let mut section = GieSection {
        strict: false,
        commands: Vec::new(),
        broken: None,
    };
    while *index < lines.len() {
        let lineno = *index + 1;
        let line = chomp(lines[*index]);
        let Some(tag) = at_tag(line) else {
            *index += 1;
            continue;
        };
        if tag == "</gie>" || tag == "</gie-strict>" || tag == "<gie>" || tag == "<gie-strict>" {
            return section;
        }
        *index += 1;
        let mut joined = line[tag.len()..].to_owned();
        while *index < lines.len() {
            let next = chomp(lines[*index]);
            if next.is_empty() {
                *index += 1;
                continue;
            }
            if is_decorative(next) || at_tag(next).is_some() {
                break;
            }
            joined.push(' ');
            joined.push_str(next);
            *index += 1;
        }
        shrink(&mut joined);
        section.commands.push(GieCommand {
            tag: tag.to_owned(),
            args: joined,
            lineno,
        });
    }
    section
}

/// The tag at the start of a line, if any.
fn at_tag(line: &str) -> Option<&'static str> {
    TAGS.iter().find(|tag| line.starts_with(*tag)).copied()
}

/// A line of at least five equal characters, as `at_decorative_element`.
fn is_decorative(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() >= 5 && bytes[..5].iter().all(|byte| *byte == bytes[0])
}

/// Removes comments and redundant spaces, as `pj_chomp`.
fn chomp(line: &str) -> &str {
    let line = line.split('#').next().unwrap_or_default();
    let line = line.trim_end_matches(|c: char| c.is_ascii_whitespace() || c == ';');
    line.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ';')
}

/// Collapses spaces, removes `+`, and joins `,` and `=`, as `pj_shrink`.
fn shrink(text: &mut String) {
    let bytes: Vec<char> = text.chars().collect();
    let mut collapsed = String::with_capacity(text.len());
    let mut spaced = false;
    let mut index = 0;
    while index < bytes.len() {
        let current = bytes[index];
        if current == '"' && collapsed.ends_with('=') {
            spaced = false;
            collapsed.push(current);
            index += 1;
            while index < bytes.len() {
                let next = bytes[index];
                collapsed.push(next);
                index += 1;
                if next == '"' {
                    if bytes.get(index) == Some(&'"') {
                        collapsed.push('"');
                        index += 1;
                    } else {
                        break;
                    }
                }
            }
            continue;
        }
        if (index == 0 || spaced) && current == '+' {
            index += 1;
            spaced = true;
            continue;
        }
        if current.is_ascii_whitespace() || current == ';' {
            spaced = true;
            index += 1;
            continue;
        }
        if spaced {
            if !collapsed.is_empty() {
                collapsed.push(' ');
            }
            spaced = false;
        }
        collapsed.push(current);
        index += 1;
    }
    let chars: Vec<char> = collapsed.chars().collect();
    let mut joined = String::with_capacity(collapsed.len());
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if current == '"' {
            joined.push(current);
            index += 1;
            while index < chars.len() {
                let next = chars[index];
                joined.push(next);
                index += 1;
                if next == '"' && chars.get(index) != Some(&'"') {
                    break;
                }
            }
            continue;
        }
        if (current == '=' || current == ',') && joined.ends_with(' ') {
            joined.pop();
            joined.push(current);
            index += 1;
            while chars.get(index) == Some(&' ') {
                index += 1;
            }
            continue;
        }
        joined.push(current);
        index += 1;
    }
    *text = joined;
}

/// The `n`th whitespace column of cleaned arguments, as `column` in `gie.cpp`
/// counts them: column 1 is the first word.
#[must_use]
pub fn column(args: &str, n: usize) -> &str {
    args.split_whitespace()
        .nth(n.saturating_sub(1))
        .unwrap_or_default()
}

/// Error codes by the names that `gie.cpp` accepts in `expect` and `ignore`.
const ERROR_NAMES: &[(&str, i32)] = &[
    ("invalid_op", 1024),
    ("invalid_op_wrong_syntax", 1025),
    ("invalid_op_missing_arg", 1026),
    ("invalid_op_illegal_arg_value", 1027),
    ("invalid_op_mutually_exclusive_args", 1028),
    ("invalid_op_file_not_found_or_invalid", 1029),
    ("coord_transfm", 2048),
    ("coord_transfm_invalid_coord", 2049),
    ("coord_transfm_outside_projection_domain", 2050),
    ("coord_transfm_no_operation", 2051),
    ("coord_transfm_outside_grid", 2052),
    ("coord_transfm_grid_at_nodata", 2053),
    ("coord_transfm_no_convergence", 2054),
    ("coord_transfm_missing_time", 2055),
    ("other", 4096),
    ("api_misuse", 4097),
    ("no_inverse_op", 4098),
    ("network_error", 4099),
];

/// The number of an error name, as `errno_from_err_const` reads it: a number
/// stays a number, otherwise the first name with the text as prefix wins.
#[must_use]
pub fn errno_from_name(name: &str) -> i32 {
    let lower = name
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if let Ok(number) = lower.parse::<f64>()
        && number != 0.0
    {
        return number as i32;
    }
    ERROR_NAMES
        .iter()
        .find(|(known, _)| known.starts_with(&lower))
        .map_or(9999, |(_, code)| *code)
}

/// Reads a number that may hold `_` separators, as `proj_strtod` of `gie.cpp`
/// and `cct` does. Returns the value and the rest of the text.
#[must_use]
pub fn read_number(text: &str) -> (f64, &str) {
    let start = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut rest = start;
    if let Some(after) = rest.strip_prefix("NaN") {
        return (f64::NAN, after);
    }
    if !rest.starts_with(|c: char| matches!(c, '0'..='9' | '+' | '-' | '.' | '_')) {
        return (0.0, text);
    }
    let bytes = rest.as_bytes();
    let mut index = 0;
    if bytes[index] == b'+' || bytes[index] == b'-' {
        index += 1
    }
    while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
        index += 1;
    }
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
            index += 1;
        }
    }
    if bytes.get(index) == Some(&b'e') || bytes.get(index) == Some(&b'E') {
        let mut end = index + 1;
        if bytes.get(end) == Some(&b'+')
            || bytes.get(end) == Some(&b'-')
            || bytes.get(end) == Some(&b'_')
        {
            end += 1;
        }
        if end < bytes.len() && bytes[end].is_ascii_digit() {
            while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'_') {
                end += 1;
            }
            index = end;
        }
    }
    let digits: String = rest[..index].chars().filter(|c| *c != '_').collect();
    rest = &rest[index..];
    if digits.is_empty() || digits == "+" || digits == "-" || digits == "." {
        return (0.0, text);
    }
    (digits.parse().unwrap_or(f64::NAN), rest)
}

/// Reads up to four numbers of an `accept` or `expect` line, as `parse_coord`
/// in `gie.cpp` does: each number may use degrees, minutes, and seconds, and
/// `_` separators are ignored. Returns the values and how many were read.
pub fn read_coord(args: &str) -> ([f64; 4], usize) {
    let mut values = [0.0; 4];
    let mut rest = args;
    let mut count = 0;
    while count < 4 {
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        rest = trimmed;
        let (mut value, mut end) = if let Some(after) = rest.strip_prefix("HUGE_VAL") {
            (f64::INFINITY, after)
        } else {
            read_number(rest)
        };
        let followed_by_text =
            !end.is_empty() && !end.starts_with(|c: char| c.is_ascii_whitespace());
        if !value.is_nan()
            && followed_by_text
            && let Some((angle, length)) = parse_dms(rest)
        {
            let angle = angle.to_degrees();
            if value != angle && value.abs() < angle.abs() && angle.abs() < value.abs() + 1.0 {
                value = angle;
                end = &rest[length..];
            }
            if value == angle && end.as_ptr() != rest[length..].as_ptr() {
                end = &rest[length..];
            }
        }
        if end.as_ptr() == rest.as_ptr() {
            break;
        }
        values[count] = value;
        count += 1;
        rest = end;
    }
    (values, count)
}

/// Reads an angle with units in degrees, minutes, and seconds, in radians.
fn parse_dms(text: &str) -> Option<(f64, usize)> {
    projrs_core::sexagesimal::parse_angle(text)
}
