// Upstream: PROJ/src/wkt1_parser.cpp
// Upstream: PROJ/src/wkt2_parser.cpp

//! The second check of a WKT text: the order and number of all nodes.
//!
//! The rules are those of upstream's Bison grammars, copied to text files. An
//! Earley recognizer reads them. It accepts the same texts as Bison, because
//! the grammars have no conflicts.
//!
//! The lists of the grammars are right recursive. A plain Earley recognizer
//! takes quadratic time or worse for a long one, so completions jump to the top
//! of such a list, as Joop Leo described.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

static WKT1: LazyLock<Grammar> = LazyLock::new(|| Grammar::new(include_str!("grammar/wkt1.txt")));
static WKT2: LazyLock<Grammar> = LazyLock::new(|| Grammar::new(include_str!("grammar/wkt2.txt")));

/// The two grammars.
#[derive(Clone, Copy)]
pub(super) enum Version {
    One,
    Two,
}

/// Checks a text. The error is the byte where the text stops to fit.
pub(super) fn check(text: &str, version: Version) -> Result<(), usize> {
    run(text, version).map_err(|mismatch| mismatch.position)
}

/// The message that upstream's parser gives for a text that does not fit, or
/// `None` if it fits.
pub(super) fn message(text: &str, version: Version) -> Option<String> {
    let mismatch = run(text, version).err()?;
    let grammar = grammar_of(version);
    let found = match mismatch.found {
        None => "end of string".to_owned(),
        Some(token) => grammar.found_name(token.symbol()),
    };
    let mut expected = mismatch.expected;
    expected.sort_by_key(|symbol| grammar.token_order(*symbol));
    let expected: Vec<String> = expected
        .into_iter()
        .map(|symbol| grammar.token_name(symbol))
        .collect();
    let mut message = format!("Parsing error : syntax error, unexpected {found}");
    // Bison's tables end a whole object before they look at what follows.
    let expected = if mismatch.is_complete {
        vec!["end of string".to_owned()]
    } else {
        expected
    };
    // Bison names the expected tokens only if there are at most 4.
    if !expected.is_empty() && expected.len() <= 4 {
        message.push_str(", expecting ");
        message.push_str(&expected.join(" or "));
    }
    message.push_str(". Error occurred around:\n");
    message.push_str(&around(text.as_bytes(), mismatch.position));
    Some(message)
}

/// Upstream's `pj_wkt_error`: up to 40 bytes before and after a place, on the
/// line of that place, with a mark below it.
fn around(text: &[u8], position: usize) -> String {
    let first = position.saturating_sub(40);
    let rest = text.get(first..).unwrap_or_default();
    let rest = rest.iter().take_while(|&&byte| byte != 0);
    let mut start = first;
    let mut line = Vec::new();
    for (index, &byte) in (first..position + 40).zip(rest) {
        if matches!(byte, b'\r' | b'\n') {
            if index > position {
                break;
            }
            line.clear();
            start = index + 1;
        } else {
            line.push(byte);
        }
    }
    let spaces = " ".repeat(position.saturating_sub(start));
    format!("{}\n{spaces}^", String::from_utf8_lossy(&line))
}

fn grammar_of(version: Version) -> &'static Grammar {
    match version {
        Version::One => &WKT1,
        Version::Two => &WKT2,
    }
}

fn run(text: &str, version: Version) -> Result<(), Mismatch> {
    let grammar = grammar_of(version);
    grammar.check(Lexer {
        text: text.as_bytes(),
        next: 0,
        version,
        keywords: &grammar.keywords,
    })
}

/// Where a text stops to fit a grammar.
struct Mismatch {
    position: usize,
    /// The token there, or `None` at the end of the text.
    found: Option<Token>,
    /// The tokens that would fit.
    expected: Vec<Symbol>,
    /// Whether the text before is a whole object.
    is_complete: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Symbol {
    Rule(usize),
    Keyword(&'static str),
    Literal(u8),
    Text,
    Number,
    Identifier,
    /// An unsigned integer other than 1, 2, and 3.
    Integer,
}

struct Production {
    rule: usize,
    symbols: Vec<Symbol>,
}

struct Grammar {
    productions: Vec<Production>,
    /// The productions of each rule. Rule 0 is the start.
    alternatives: Vec<Vec<usize>>,
    /// Whether a rule may be empty.
    is_nullable: Vec<bool>,
    keywords: Vec<&'static str>,
    /// The declared tokens with the name that messages use.
    tokens: Vec<(&'static str, &'static str)>,
}

/// For a rule that starts at some token, the last of the completions that
/// follow from it without another choice.
type Tops = HashMap<(usize, usize), Option<Item>>;

/// A production that is read up to `dot`, from the token `origin` on.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Item {
    production: usize,
    dot: usize,
    origin: usize,
}

/// The items after some number of tokens.
#[derive(Default)]
struct Items {
    list: Vec<Item>,
    known: HashSet<Item>,
}

impl Items {
    fn add(&mut self, item: Item) {
        if self.known.insert(item) {
            self.list.push(item);
        }
    }
}

impl Grammar {
    fn new(source: &'static str) -> Self {
        let rules: Vec<(&str, &str)> = source
            .lines()
            .filter(|line| !line.starts_with(['#', '%']))
            .filter_map(|line| line.split_once(':'))
            .collect();
        let tokens = source
            .lines()
            .filter_map(|line| line.strip_prefix("%token "))
            .flat_map(str::split_ascii_whitespace)
            .map(|word| word.split_once('=').unwrap_or((word, word)))
            .collect();
        let mut keywords = Vec::new();
        let mut productions = Vec::new();
        let mut alternatives = vec![Vec::new(); rules.len()];
        for (rule, ((_, body), indexes)) in rules.iter().zip(&mut alternatives).enumerate() {
            // No literal is `|`.
            for alternative in body.split('|') {
                let mut symbols = Vec::new();
                for word in alternative.split_ascii_whitespace() {
                    let symbol = match word.as_bytes() {
                        [b'\'', literal, b'\''] => Symbol::Literal(*literal),
                        _ => match word.strip_prefix("T_") {
                            Some("STRING") => Symbol::Text,
                            Some("NUMBER") => Symbol::Number,
                            Some("IDENTIFIER") => Symbol::Identifier,
                            Some("UNSIGNED_INTEGER_DIFFERENT_ONE_TWO_THREE") => Symbol::Integer,
                            Some(keyword) => {
                                if !keywords.contains(&keyword) {
                                    keywords.push(keyword);
                                }
                                Symbol::Keyword(keyword)
                            }
                            None => {
                                // A name without a rule would be a damaged file.
                                // Then nothing is accepted.
                                let found = rules.iter().position(|(name, _)| *name == word);
                                Symbol::Rule(found.unwrap_or(0))
                            }
                        },
                    };
                    symbols.push(symbol);
                }
                indexes.push(productions.len());
                productions.push(Production { rule, symbols });
            }
        }
        let mut is_nullable = vec![false; rules.len()];
        let mut has_changed = true;
        while has_changed {
            has_changed = false;
            for production in &productions {
                let is_empty = production.symbols.iter().all(|symbol| {
                    matches!(symbol, Symbol::Rule(rule) if is_nullable.get(*rule) == Some(&true))
                });
                if is_empty
                    && let Some(known) = is_nullable.get_mut(production.rule)
                    && !*known
                {
                    *known = true;
                    has_changed = true;
                }
            }
        }
        Self {
            productions,
            alternatives,
            is_nullable,
            keywords,
            tokens,
        }
    }

    /// The name of a token in a message of Bison.
    fn token_name(&self, symbol: Symbol) -> String {
        let declared = |name: &str| {
            let token = self.tokens.iter().find(|(token, _)| *token == name);
            token.map_or_else(|| name.to_owned(), |(_, alias)| alias.replace('_', " "))
        };
        match symbol {
            Symbol::Keyword(name) => declared(name),
            Symbol::Literal(byte) => format!("'{}'", char::from(byte)),
            Symbol::Text => declared("STRING"),
            Symbol::Number => declared("NUMBER"),
            Symbol::Identifier => declared("IDENTIFIER"),
            Symbol::Integer => declared("UNSIGNED_INTEGER_DIFFERENT_ONE_TWO_THREE"),
            Symbol::Rule(_) => String::new(),
        }
    }

    /// The name of a token that does not fit. Bison has no name for a
    /// character that the grammar does not use.
    fn found_name(&self, symbol: Symbol) -> String {
        let is_known = !matches!(symbol, Symbol::Literal(_))
            || self
                .productions
                .iter()
                .any(|production| production.symbols.contains(&symbol));
        if is_known {
            self.token_name(symbol)
        } else {
            "$undefined".to_owned()
        }
    }

    /// Where Bison has a token in its list: declared ones first, then single
    /// characters.
    fn token_order(&self, symbol: Symbol) -> usize {
        let name = match symbol {
            Symbol::Keyword(name) => name,
            Symbol::Literal(byte) => return self.tokens.len() + usize::from(byte),
            Symbol::Text => "STRING",
            Symbol::Number => "NUMBER",
            Symbol::Identifier => "IDENTIFIER",
            Symbol::Integer => "UNSIGNED_INTEGER_DIFFERENT_ONE_TWO_THREE",
            Symbol::Rule(_) => "",
        };
        let found = self.tokens.iter().position(|(token, _)| *token == name);
        found.unwrap_or(self.tokens.len())
    }

    fn next_symbol(&self, item: Item) -> Option<Symbol> {
        let production = self.productions.get(item.production)?;
        production.symbols.get(item.dot).copied()
    }

    /// Adds all items that follow from `current` without another token.
    fn close(&self, sets: &[Items], current: &mut Items, tops: &mut Tops) {
        let position = sets.len();
        let mut index = 0;
        while let Some(&item) = current.list.get(index) {
            index += 1;
            match self.next_symbol(item) {
                Some(Symbol::Rule(rule)) => {
                    for &production in self.alternatives.get(rule).into_iter().flatten() {
                        current.add(Item {
                            production,
                            dot: 0,
                            origin: position,
                        });
                    }
                    if self.is_nullable.get(rule) == Some(&true) {
                        current.add(Item {
                            dot: item.dot + 1,
                            ..item
                        });
                    }
                }
                Some(_) => {}
                // Empty rules are passed over above.
                None if item.origin < position => {
                    let Some(production) = self.productions.get(item.production) else {
                        continue;
                    };
                    if let Some(top) = self.top(sets, tops, item.origin, production.rule) {
                        current.add(top);
                        continue;
                    }
                    let waiting = sets.get(item.origin).map(|set| set.list.as_slice());
                    for &parent in waiting.unwrap_or_default() {
                        if self.next_symbol(parent) == Some(Symbol::Rule(production.rule)) {
                            current.add(Item {
                                dot: parent.dot + 1,
                                ..parent
                            });
                        }
                    }
                }
                None => {}
            }
        }
    }

    /// The completed item of the only item that waits for `rule` in the set
    /// `origin`, if `rule` is the last symbol of its production.
    fn only_parent(&self, sets: &[Items], origin: usize, rule: usize) -> Option<Item> {
        let mut waiting = sets
            .get(origin)?
            .list
            .iter()
            .filter(|&&item| self.next_symbol(item) == Some(Symbol::Rule(rule)));
        let (&parent, None) = (waiting.next()?, waiting.next()) else {
            return None;
        };
        let parent = Item {
            dot: parent.dot + 1,
            ..parent
        };
        self.next_symbol(parent).is_none().then_some(parent)
    }

    fn top(&self, sets: &[Items], tops: &mut Tops, origin: usize, rule: usize) -> Option<Item> {
        let mut path = Vec::new();
        let mut key = (origin, rule);
        let mut top = None;
        loop {
            if let Some(&known) = tops.get(&key) {
                top = known.or(top);
                break;
            }
            let Some(parent) = self.only_parent(sets, key.0, key.1) else {
                break;
            };
            path.push(key);
            top = Some(parent);
            let Some(production) = self.productions.get(parent.production) else {
                break;
            };
            key = (parent.origin, production.rule);
        }
        for key in path {
            tops.insert(key, top);
        }
        top
    }

    /// The tokens that the items wait for.
    fn expected(&self, items: &Items) -> Vec<Symbol> {
        let mut expected: Vec<Symbol> = Vec::new();
        for &item in &items.list {
            if let Some(symbol) = self.next_symbol(item)
                && !matches!(symbol, Symbol::Rule(_))
                && !expected.contains(&symbol)
            {
                expected.push(symbol);
            }
        }
        expected
    }

    /// Whether the items have read a whole object.
    fn is_complete(&self, items: &Items) -> bool {
        items.list.iter().any(|&item| {
            item.origin == 0
                && self.next_symbol(item).is_none()
                && self
                    .productions
                    .get(item.production)
                    .is_some_and(|production| production.rule == 0)
        })
    }

    fn check(&self, mut lexer: Lexer<'_>) -> Result<(), Mismatch> {
        let mut sets: Vec<Items> = Vec::new();
        let mut current = Items::default();
        for &production in self.alternatives.first().into_iter().flatten() {
            current.add(Item {
                production,
                dot: 0,
                origin: 0,
            });
        }
        let mut tops = Tops::new();
        loop {
            self.close(&sets, &mut current, &mut tops);
            let Some((token, position)) = lexer.token() else {
                break;
            };
            let mut following = Items::default();
            for &item in &current.list {
                if self
                    .next_symbol(item)
                    .is_some_and(|symbol| token.fits(symbol))
                {
                    following.add(Item {
                        dot: item.dot + 1,
                        ..item
                    });
                }
            }
            if following.list.is_empty() {
                return Err(Mismatch {
                    position,
                    is_complete: self.is_complete(&current),
                    found: Some(token),
                    expected: self.expected(&current),
                });
            }
            sets.push(current);
            current = following;
        }
        if self.is_complete(&current) {
            Ok(())
        } else {
            Err(Mismatch {
                position: lexer.next,
                is_complete: false,
                found: None,
                expected: self.expected(&current),
            })
        }
    }
}

#[derive(Clone, Copy)]
enum Token {
    Keyword(&'static str),
    Literal(u8),
    Text,
    Number,
    Identifier,
    Integer,
}

impl Token {
    /// The symbol that stands for this token in the grammar.
    const fn symbol(self) -> Symbol {
        match self {
            Self::Keyword(keyword) => Symbol::Keyword(keyword),
            Self::Literal(literal) => Symbol::Literal(literal),
            Self::Text => Symbol::Text,
            Self::Number => Symbol::Number,
            Self::Identifier => Symbol::Identifier,
            Self::Integer => Symbol::Integer,
        }
    }

    fn fits(self, symbol: Symbol) -> bool {
        match (self, symbol) {
            (Self::Keyword(a), Symbol::Keyword(b)) => a == b,
            (Self::Literal(a), Symbol::Literal(b)) => a == b,
            (Self::Text, Symbol::Text)
            | (Self::Number, Symbol::Number)
            | (Self::Identifier, Symbol::Identifier)
            | (Self::Integer, Symbol::Integer) => true,
            _ => false,
        }
    }
}

/// Upstream's `pj_wkt1_lex` and `pj_wkt2_lex`.
struct Lexer<'a> {
    text: &'a [u8],
    next: usize,
    version: Version,
    keywords: &'a [&'static str],
}

impl Lexer<'_> {
    fn byte(&self, index: usize) -> u8 {
        self.text.get(index).copied().unwrap_or(0)
    }

    /// The end of the run of bytes from `from` on that satisfy `test`.
    fn skip(&self, mut from: usize, test: fn(&u8) -> bool) -> usize {
        while test(&self.byte(from)) {
            from += 1;
        }
        from
    }

    /// The next token and where it starts. `None` at the end, and at a quoted
    /// text that does not end.
    fn token(&mut self) -> Option<(Token, usize)> {
        let start = self.skip(self.next, |b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'));
        self.next = start;
        let first = self.byte(start);
        if first == 0 {
            return None;
        }
        let (token, end) = self.read(start, first)?;
        self.next = end;
        Some((token, start))
    }

    fn read(&self, start: usize, first: u8) -> Option<(Token, usize)> {
        if first.is_ascii_alphabetic() {
            let rest = self.text.get(start..).unwrap_or_default();
            let keyword = self.keywords.iter().find(|keyword| {
                rest.get(..keyword.len())
                    .is_some_and(|word| word.eq_ignore_ascii_case(keyword.as_bytes()))
                    && !self.byte(start + keyword.len()).is_ascii_alphabetic()
            });
            if let Some(&keyword) = keyword {
                return Some((Token::Keyword(keyword), start + keyword.len()));
            }
        }
        match self.version {
            Version::One => Some(self.read_wkt1(start, first)?),
            Version::Two => Some(self.read_wkt2(start, first)?),
        }
    }

    fn read_wkt1(&self, start: usize, first: u8) -> Option<(Token, usize)> {
        if first == b'"' {
            let end = self.skip(start + 1, |b| !matches!(b, b'"' | 0));
            return (self.byte(end) == b'"').then_some((Token::Text, end + 1));
        }
        let is_sign = matches!(first, b'-' | b'+');
        if first.is_ascii_digit() || (is_sign && self.byte(start + 1).is_ascii_digit()) {
            let mut end = self.skip(start + usize::from(is_sign), u8::is_ascii_digit);
            if self.byte(end) == b'.' {
                end = self.skip(end + 1, u8::is_ascii_digit);
            }
            if matches!(self.byte(end), b'e' | b'E') {
                end += 1;
                if matches!(self.byte(end), b'-' | b'+') {
                    end += 1;
                }
                end = self.skip(end, u8::is_ascii_digit);
            }
            return Some((Token::Number, end));
        }
        if first.is_ascii_alphabetic() {
            let end = self.skip(start, u8::is_ascii_alphabetic);
            return Some((Token::Identifier, end));
        }
        Some((Token::Literal(first), start + 1))
    }

    fn read_wkt2(&self, start: usize, first: u8) -> Option<(Token, usize)> {
        if first.is_ascii_digit() {
            if matches!(first, b'1'..=b'3') && !self.byte(start + 1).is_ascii_digit() {
                return Some((Token::Literal(first), start + 1));
            }
            return Some((Token::Integer, self.skip(start, u8::is_ascii_digit)));
        }
        if first == b'"' {
            let mut end = start + 1;
            loop {
                match self.byte(end) {
                    0 => return None,
                    b'"' if self.byte(end + 1) == b'"' => end += 2,
                    b'"' => return Some((Token::Text, end + 1)),
                    _ => end += 1,
                }
            }
        }
        // Printed quotation marks, as in examples of OGC 12-063r5.
        let rest = self.text.get(start..).unwrap_or_default();
        if rest.starts_with("\u{201C}".as_bytes()) {
            let quote = "\u{201D}".as_bytes();
            let length = rest.windows(quote.len()).position(|part| part == quote)?;
            return Some((Token::Text, start + length + quote.len()));
        }
        Some((Token::Literal(first), start + 1))
    }
}
