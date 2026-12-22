// Upstream: PROJ/src/iso19111/metadata.cpp

/// Letters with accents that occur in names of the database.
const WITHOUT_ACCENT: [(&[u8], u8); 10] = [
    ("á".as_bytes(), b'a'),
    ("ä".as_bytes(), b'a'),
    ("ě".as_bytes(), b'e'),
    ("è".as_bytes(), b'e'),
    ("é".as_bytes(), b'e'),
    ("ë".as_bytes(), b'e'),
    ("í".as_bytes(), b'i'),
    ("ô".as_bytes(), b'o'),
    ("ö".as_bytes(), b'o'),
    ("ç".as_bytes(), b'c'),
];

const INTERNATIONAL_FEET: &[u8] = b"_IntlFeet";
const FEET: &[u8] = b"_Feet";

/// A position in a name. Reading after the end gives 0, as in upstream.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    text: &'a [u8],
    position: usize,
}

impl Cursor<'_> {
    fn at(&self, offset: usize) -> u8 {
        self.text.get(self.position + offset).copied().unwrap_or(0)
    }

    fn lower(&self) -> u8 {
        self.at(0).to_ascii_lowercase()
    }

    fn previous(&self) -> Option<u8> {
        let index = self.position.checked_sub(1)?;
        self.text.get(index).copied()
    }

    fn starts_with(&self, word: &[u8]) -> bool {
        self.text
            .get(self.position..self.position + word.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(word))
    }

    fn rest_is(&self, word: &[u8]) -> bool {
        self.starts_with(word) && self.at(word.len()) == 0
    }

    /// At a word that follows a separator, such as `zone` in `UTM zone 31N`.
    fn is_separate_word(&self, word: &[u8]) -> bool {
        self.previous().is_some_and(is_separator) && self.starts_with(word)
    }

    /// At `north` or `south` after a separator or digit. Returns the length.
    fn hemisphere(&self) -> Option<usize> {
        let is_start = self
            .previous()
            .is_some_and(|byte| is_separator(byte) || byte.is_ascii_digit());
        let is_word = self.starts_with(b"north") || self.starts_with(b"south");
        (is_start && is_word).then_some(5)
    }

    /// At the year of a name such as `1984`, which is equivalent to `84`.
    fn is_century(&self, previous: u8) -> bool {
        self.at(0) == b'1'
            && !previous.is_ascii_digit()
            && self.at(1) == b'9'
            && self.at(2).is_ascii_digit()
            && self.at(3).is_ascii_digit()
    }

    /// The plain letter for an accented one, and the length of the latter.
    fn without_accent(&self) -> Option<(u8, usize)> {
        let rest = self.text.get(self.position..)?;
        WITHOUT_ACCENT
            .iter()
            .find(|(accented, _)| rest.starts_with(accented))
            .map(|(accented, plain)| (*plain, accented.len()))
    }
}

fn is_separator(byte: u8) -> bool {
    b" _-/().&,".contains(&byte)
}

/// Brings a name into a form in which equivalent names are usually equal.
///
/// Case, separators, and the words `zone` and `height` are dropped, `north` and
/// `south` are shortened to one letter, and `1984` to `84`.
#[must_use]
pub fn canonicalize_name(name: &str) -> String {
    let mut result: Vec<u8> = Vec::with_capacity(name.len());
    let mut cursor = Cursor {
        text: name.as_bytes(),
        position: 0,
    };
    while cursor.at(0) != 0 {
        let byte = cursor.lower();
        let length = if byte == b' ' && cursor.at(1) == b'+' && cursor.at(2) == b' ' {
            3
        } else if result
            .last()
            .is_some_and(|&previous| cursor.is_century(previous))
        {
            2
        } else if cursor.is_separate_word(b"zone") {
            4
        } else if cursor.is_separate_word(b"height") {
            6
        } else if let Some(length) = cursor.hemisphere() {
            result.push(byte);
            length
        } else if let Some((plain, length)) = cursor.without_accent() {
            result.push(plain);
            length
        } else if cursor.rest_is(INTERNATIONAL_FEET) {
            result.extend_from_slice(b"feet");
            break;
        } else {
            if !is_separator(byte) {
                result.push(byte);
            }
            1
        };
        cursor.position += length;
    }
    // Characters of several bytes are kept or replaced as a whole.
    String::from_utf8_lossy(&result).into_owned()
}

/// Returns whether two names most likely mean the same object.
///
/// This ignores the same differences as [`canonicalize_name`].
#[must_use]
pub fn is_equivalent_name(a: &str, b: &str) -> bool {
    are_equivalent(a, b, true)
}

/// Like [`is_equivalent_name`], but `zone`, `height`, `north`, and `south` must
/// be the same in both names.
#[must_use]
pub fn is_closely_equivalent_name(a: &str, b: &str) -> bool {
    are_equivalent(a, b, false)
}

fn are_equivalent(a: &str, b: &str, with_words: bool) -> bool {
    let mut a = Cursor {
        text: a.as_bytes(),
        position: 0,
    };
    let mut b = Cursor {
        text: b.as_bytes(),
        position: 0,
    };
    let mut previous_a = 0;
    let mut previous_b = 0;
    while a.at(0) != 0 || b.at(0) != 0 {
        if skip_plus(&mut a) || skip_plus(&mut b) {
            continue;
        }
        if a.rest_is(INTERNATIONAL_FEET) && b.rest_is(FEET)
            || a.rest_is(FEET) && b.rest_is(INTERNATIONAL_FEET)
        {
            return true;
        }
        if is_separator(a.at(0)) {
            a.position += 1;
            continue;
        }
        if is_separator(b.at(0)) {
            b.position += 1;
            continue;
        }
        // Upstream skips both digits here, not only the first one, and compares
        // the next ones.
        if a.is_century(previous_a) {
            a.position += 2;
            previous_a = b'9';
            continue;
        }
        if b.is_century(previous_b) {
            b.position += 2;
            previous_b = b'9';
            continue;
        }
        if with_words
            && (skip_word(&mut a, &mut b, b"zone") || skip_word(&mut a, &mut b, b"height"))
        {
            continue;
        }
        let (byte_a, length_a) = next_letter(&a, with_words);
        let (byte_b, length_b) = next_letter(&b, with_words);
        if byte_a != byte_b {
            return false;
        }
        previous_a = byte_a;
        previous_b = byte_b;
        a.position += length_a;
        b.position += length_b;
    }
    true
}

/// Skips ` + ` in the middle of a name.
fn skip_plus(cursor: &mut Cursor<'_>) -> bool {
    let is_plus = cursor.at(0) == b' ' && cursor.at(1) == b'+' && cursor.at(2) == b' ';
    if is_plus && cursor.at(3) != 0 {
        cursor.position += 3;
        return true;
    }
    false
}

/// Skips a word in both names.
fn skip_word<'a>(a: &mut Cursor<'a>, b: &mut Cursor<'a>, word: &[u8]) -> bool {
    let mut is_skipped = false;
    for cursor in [a, b] {
        if cursor.is_separate_word(word) {
            cursor.position += word.len();
            is_skipped = true;
        }
    }
    is_skipped
}

/// The next letter for a comparison, and its length in the name.
fn next_letter(cursor: &Cursor<'_>, with_words: bool) -> (u8, usize) {
    if with_words && let Some(length) = cursor.hemisphere() {
        return (cursor.lower(), length);
    }
    cursor
        .without_accent()
        .unwrap_or((cursor.lower(), usize::from(cursor.at(0) != 0)))
}
