//! Rust identifiers for the names of a spec.
use std::collections::{HashMap, HashSet};

/// Rust keywords, strict and reserved.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Keep the existing reservation for the spec accessor.
const RESERVED_NAMES: &[&str] = &["spec"];

/// Keywords that cannot be raw identifiers.
const NOT_RAW: &[&str] = &["crate", "self", "super"];

/// The columns of a handle's identifier that a hash of the rest replaces.
const HASHED_TAIL: usize = 9;

/// The identifier of a handle named `name`: `name` in snake case, raw where
/// that is a keyword, and with a trailing `_` where a raw identifier is not
/// allowed. One wider than an accessor keeps its start and ends in `_` and
/// eight hex digits of a hash of the whole, so that it depends on no other
/// handle. Two names can have one identifier.
pub(super) fn handle_identifier(name: &str) -> String {
    let identifier = snake_case(name, "name");
    if identifier.len() > WIDEST_ACCESSOR {
        let hash = hash(&identifier);
        let start = identifier[..WIDEST_ACCESSOR - HASHED_TAIL].trim_end_matches('_');
        format!("{start}_{hash:08x}")
    } else if NOT_RAW.contains(&identifier.as_str()) {
        format!("{identifier}_")
    } else if KEYWORDS.contains(&identifier.as_str()) {
        format!("r#{identifier}")
    } else {
        identifier
    }
}

/// FNV-1a of `text`: stable across platforms and releases.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// The identifier of a record view type or variant named by `words`, the
/// snake case words of `name` joined with `_`, in upper camel case. One
/// wider than `widest` keeps its start and ends in eight hex digits of a
/// hash of the whole, so that it depends on no other name, and `Self`
/// becomes `Self_`. Two names can have one identifier.
pub(super) fn type_identifier(words: &str, widest: usize) -> String {
    let identifier: String = words
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| word[..1].to_ascii_uppercase() + &word[1..])
        .collect();
    if identifier.len() > widest {
        let hash = hash(&identifier);
        format!("{}{hash:08x}", &identifier[..widest - 8])
    } else if identifier == "Self" {
        "Self_".to_owned()
    } else {
        identifier
    }
}

/// `name` in snake case, as `non_snake_case` wants it, with no leading digit.
pub(super) fn snake_case(name: &str, fallback: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let mut text = String::with_capacity(name.len() + 2);
    for (index, &character) in characters.iter().enumerate() {
        if !character.is_ascii_alphanumeric() {
            if !text.is_empty() && !text.ends_with('_') {
                text.push('_');
            }
            continue;
        }
        if character.is_ascii_uppercase() && index > 0 {
            let previous = characters[index - 1];
            let next_is_lower = characters
                .get(index + 1)
                .is_some_and(char::is_ascii_lowercase);
            let boundary = previous.is_ascii_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_ascii_uppercase() && next_is_lower);
            if boundary && !text.ends_with('_') {
                text.push('_');
            }
        }
        text.push(character.to_ascii_lowercase());
    }
    let text = text.trim_end_matches('_');
    match text.chars().next() {
        None => fallback.to_owned(),
        Some(first) if first.is_ascii_digit() => format!("{fallback}_{text}"),
        Some(_) => text.to_owned(),
    }
}

/// Keep accessor names bounded before adding a collision suffix.
const WIDEST_ACCESSOR: usize = 40;

/// Gives every local of a builder program a Rust identifier that nothing
/// else has.
#[derive(Debug, Default)]
pub(super) struct Identifiers {
    taken: HashSet<String>,
    /// The first suffix of each base that `unused` has not tried. Nothing leaves
    /// `taken`, so a suffix it rejected once stays rejected.
    next_suffixes: HashMap<String, usize>,
    /// How many candidates `unused` has rejected.
    #[cfg(test)]
    rejected: usize,
}

impl Identifiers {
    fn reserved(&self, name: &str) -> bool {
        KEYWORDS.contains(&name) || RESERVED_NAMES.contains(&name)
    }
    /// A new identifier for `name`, whatever was given before.
    pub(super) fn fresh(&mut self, name: &str) -> String {
        let mut base = snake_case(name, "name");
        base.truncate(WIDEST_ACCESSOR);
        base.truncate(base.trim_end_matches('_').len());
        self.unused(base)
    }

    /// Keep `name` from every identifier given later.
    pub(super) fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_owned());
    }

    /// `base`, with a numeric suffix if something has it already.
    fn unused(&mut self, base: String) -> String {
        let mut candidate = base.clone();
        let mut number = self.next_suffixes.get(&base).copied().unwrap_or(2);
        while self.reserved(&candidate) || self.taken.contains(&candidate) {
            candidate = format!("{base}_{number}");
            number += 1;
            #[cfg(test)]
            {
                self.rejected += 1;
            }
        }
        self.next_suffixes.insert(base, number);
        self.taken.insert(candidate.clone());
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `base`, searching every suffix from the start.
    fn searched(base: &str, identifiers: &Identifiers, taken: &mut HashSet<String>) -> String {
        let mut candidate = base.to_owned();
        let mut number = 2;
        while identifiers.reserved(&candidate) || taken.contains(&candidate) {
            candidate = format!("{base}_{number}");
            number += 1;
        }
        taken.insert(candidate.clone());
        candidate
    }

    #[test]
    fn suffixes_are_the_first_that_nothing_has() {
        // Each base collides with the others' suffixed forms in some order.
        let bases = [
            "x", "x_2", "x_3", "x_2_2", "x_4", "fn", "fn_2", "e", "e1", "a", "a_2", "main",
        ];
        let mut identifiers = Identifiers::default();
        let mut taken = HashSet::new();
        let mut position = 0;
        for step in 0..2_000 {
            position = (position * 7 + step + 3) % bases.len();
            let base = bases[position];
            let expected = searched(base, &identifiers, &mut taken);
            assert_eq!(identifiers.unused(base.to_owned()), expected);
        }
    }

    #[test]
    fn colliding_names_cost_a_bounded_search_each() {
        const NAMES: usize = 4_000;
        let prefix = "n".repeat(WIDEST_ACCESSOR);
        let mut identifiers = Identifiers::default();
        for index in 0..NAMES {
            identifiers.fresh(&format!("{prefix}{index}"));
        }
        assert_eq!(identifiers.taken.len(), NAMES);
        assert!(
            identifiers.rejected <= 2 * NAMES,
            "{} candidates rejected",
            identifiers.rejected
        );
    }
}
