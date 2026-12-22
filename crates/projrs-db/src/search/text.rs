// Upstream: PROJ/src/iso19111/internal.cpp

//! Text comparison as in SQL. Only ASCII letters ignore case.

pub(super) fn contains_ignoring_case(text: &str, part: &str) -> bool {
    part.is_empty()
        || text
            .as_bytes()
            .windows(part.len())
            .any(|window| window.eq_ignore_ascii_case(part.as_bytes()))
}

/// The SQL operator `LIKE`: `%` stands for any text, and `_` for one character.
pub(super) fn is_like(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    let (mut at, mut wanted) = (0, 0);
    // Where to go on after the last `%`, and the text that it stands for so far.
    let mut last_any = None;
    while at < text.len() {
        match pattern.get(wanted) {
            Some('%') => {
                wanted += 1;
                last_any = Some((wanted, at));
            }
            Some(&expected) if expected == '_' || expected.eq_ignore_ascii_case(&text[at]) => {
                at += 1;
                wanted += 1;
            }
            _ => {
                let Some((after, start)) = last_any else {
                    return false;
                };
                wanted = after;
                at = start + 1;
                last_any = Some((after, at));
            }
        }
    }
    pattern[wanted..].iter().all(|&rest| rest == '%')
}
