// Upstream: PROJ/src/apps/optargpm.h

//! The options of `cct` and `gie`: first those with `-`, then the words of an
//! operation with `+`, then files.

/// The options that a program knows.
#[derive(Clone, Copy, Debug)]
pub struct Syntax {
    /// Letters without a value.
    pub flags: &'static str,
    /// Letters with a value.
    pub keys: &'static str,
    /// Long names without a value. `v=verbose` is another name for a letter.
    pub long_flags: &'static [&'static str],
    /// Long names with a value, as in [`Self::long_flags`].
    pub long_keys: &'static [&'static str],
}

/// A known option.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Known {
    /// Its letter, or its long name if it has none.
    name: &'static str,
    has_value: bool,
}

/// The start of `letters` at `letter`, as a text of one letter.
fn letter(letters: &'static str, name: &str) -> Option<&'static str> {
    let start = letters.find(name)?;
    letters.get(start..start + name.len())
}

impl Syntax {
    fn find(&self, name: &str) -> Option<Known> {
        let known = |has_value| move |name| Known { name, has_value };
        if name.chars().count() <= 1 {
            if name.is_empty() {
                return None;
            }
            let flag = letter(self.flags, name).map(known(false));
            return flag.or_else(|| letter(self.keys, name).map(known(true)));
        }
        let find = |names: &'static [&'static str]| {
            names.iter().find_map(|entry| match entry.split_once('=') {
                Some((short, long)) => (long == name).then_some(short),
                None => (*entry == name).then_some(*entry),
            })
        };
        let flag = find(self.long_flags).map(known(false));
        flag.or_else(|| find(self.long_keys).map(known(true)))
    }
}

/// The options that were given.
#[derive(Clone, Debug)]
pub struct Options {
    syntax: Syntax,
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
    /// The words that start with `+`, or everything before `--`.
    pub operation: Vec<String>,
    /// The names of files, or everything after `--`.
    pub files: Vec<String>,
}

impl Options {
    /// Reads the arguments of a program.
    ///
    /// # Errors
    /// Returns the text for the user if an option is wrong.
    pub fn parse(syntax: &Syntax, arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            syntax: *syntax,
            flags: Vec::new(),
            values: Vec::new(),
            operation: Vec::new(),
            files: Vec::new(),
        };
        let mut rest = arguments;
        while let Some((group, after)) = rest.split_first() {
            let Some(group) = group.strip_prefix('-') else {
                break;
            };
            rest = after;
            // The value of an option can be the next argument.
            let next = after
                .first()
                .filter(|next| !next.starts_with(['+', '-']))
                .cloned();
            let uses_next = if let Some(name) = group.strip_prefix('-') {
                options.read_long(name, next)?
            } else {
                options.read_letters(group, next)?
            };
            if uses_next {
                rest = rest.get(1..).unwrap_or_default();
            }
        }
        if let Some(border) = rest.iter().position(|argument| argument == "--") {
            options.operation = rest[..border].to_vec();
            options.files = rest[border + 1..].to_vec();
            return Ok(options);
        }
        let is_word = |argument: &&String| argument.starts_with('+');
        let count = rest.iter().take_while(is_word).count();
        let (words, files) = rest.split_at(count);
        if files.first().is_some_and(|file| file.starts_with('-')) {
            return Err("Minus options must come first, then the plus options".to_owned());
        }
        options.operation = words.to_vec();
        options.files = files.to_vec();
        Ok(options)
    }

    /// Reads `name` or `name=value`. Returns whether the next argument is the value.
    fn read_long(&mut self, text: &str, next: Option<String>) -> Result<bool, String> {
        let (name, value) = match text.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (text, None),
        };
        let known = self.syntax.find(name);
        let known = known.ok_or_else(|| format!("Invalid option \"{name}\""))?;
        match (known.has_value, value) {
            (false, Some(_)) => Err(format!("Option \"{text}\" takes no arguments")),
            (false, None) => {
                self.flags.push(known.name);
                Ok(false)
            }
            (true, Some(value)) => {
                self.values.push((known.name, value));
                Ok(false)
            }
            (true, None) => {
                let value =
                    next.ok_or_else(|| format!("Missing argument for option \"{name}\""))?;
                self.values.push((known.name, value));
                Ok(true)
            }
        }
    }

    /// Reads letters such as `vvo`. The value of the last one can follow at once.
    /// Returns whether the next argument is the value.
    fn read_letters(&mut self, group: &str, next: Option<String>) -> Result<bool, String> {
        for (index, name) in group.char_indices() {
            let after = &group[index + name.len_utf8()..];
            if name == '-' {
                return self.read_long(after, next);
            }
            let known = self.syntax.find(name.encode_utf8(&mut [0; 4]));
            let known = known.ok_or_else(|| format!("Invalid option \"{name}\""))?;
            if !known.has_value {
                self.flags.push(known.name);
                continue;
            }
            if !after.is_empty() {
                self.values.push((known.name, after.to_owned()));
                return Ok(false);
            }
            let missing = || format!("Bad or missing arg for option \"{name}\"");
            self.values.push((known.name, next.ok_or_else(missing)?));
            return Ok(true);
        }
        Ok(false)
    }

    /// How often a flag was given, at most 20 times.
    #[must_use]
    pub fn count(&self, name: &str) -> usize {
        let Some(known) = self.syntax.find(name) else {
            return 0;
        };
        let given = self.flags.iter().filter(|flag| **flag == known.name);
        given.count().min(20)
    }

    /// The last value of an option.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        let known = self.syntax.find(name)?;
        let mut values = self.values.iter().rev();
        let (_, value) = values.find(|(name, _)| *name == known.name)?;
        Some(value)
    }
}
