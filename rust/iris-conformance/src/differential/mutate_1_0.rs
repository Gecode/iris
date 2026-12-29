//! The mutator of Iris 1.0: a conformance case with one to three seeded
//! mutations of its spec, input, library declarations, parameters or
//! selector.
//!
//! Most mutations keep the shape of a line, so that many mutants still parse
//! and reach the later stages; the rest break the text to compare how both
//! readers reject it. Specs and libraries stay UTF-8 except after one
//! mutation that inserts an invalid byte.

use super::GeneratedCase;
use super::mutate::{
    Seed, delete_line, duplicate_line, is_float_token, is_integer_token, is_number_token,
    line_spans, replace_token, token_spans,
};
use super::rng::Rng;
use crate::case::Selector;

/// A mutated case of one of `seeds`, never empty.
pub(super) fn mutate(rng: &mut Rng, seeds: &[Seed]) -> GeneratedCase {
    let mut case = rng.pick(seeds).case();
    for _ in 0..rng.between(1, 3) {
        match rng.below(100) {
            0..45 => mutate_spec(rng, &mut case.spec, seeds),
            45..80 => mutate_input(rng, &mut case.input, seeds),
            80..88 => mutate_libraries(rng, &mut case.libraries, seeds),
            88..96 => case.params = mutate_params(rng, case.params.as_deref(), &case.spec),
            _ => case.selector = mutate_selector(rng, &case.input),
        }
    }
    case
}

/// Change a generated case in half of the calls: mostly its input, so that
/// a valid reader spec meets a broken boundary, a repeated key or a malformed
/// number. The case itself donates lines and tokens.
pub(super) fn perturb(rng: &mut Rng, mut case: GeneratedCase) -> GeneratedCase {
    let changes = rng.below(100);
    if changes < 50 {
        return case;
    }
    let own = [Seed {
        spec: case.spec.clone(),
        input: case.input.clone(),
        params: case.params.clone(),
        libraries: case.libraries.clone(),
        selector: case.selector.clone(),
    }];
    match changes {
        50..85 => {
            for _ in 0..rng.between(1, 2) {
                mutate_input(rng, &mut case.input, &own);
            }
        }
        85..93 => mutate_spec(rng, &mut case.spec, &own),
        93..95 => mutate_libraries(rng, &mut case.libraries, &own),
        95..98 => case.params = mutate_params(rng, case.params.as_deref(), &case.spec),
        _ => case.selector = mutate_selector(rng, &case.input),
    }
    case
}

const INTEGERS: [&str; 16] = [
    "0",
    "1",
    "2",
    "9",
    "00",
    "007",
    "2147483647",
    "2147483648",
    "4294967296",
    "9007199254740993",
    "9223372036854775807",
    "9223372036854775808",
    "18446744073709551616",
    "99999999999999999999",
    "1n",
    "18446744073709551616n",
];
const FLOATS: [&str; 14] = [
    "0.0",
    "-0.0",
    "1.5",
    "0.1",
    "1.0e2",
    "1e308",
    "1e309",
    "5e-324",
    "1e-400",
    "0e-9999",
    "2.2250738585072014e-308",
    "123456789012345678.5",
    "0.30000000000000004",
    "1e-9",
];
/// Spellings that are a number in some language but not all in Iris input.
const INPUT_NUMBERS: [&str; 18] = [
    "-1",
    "+1",
    "-0",
    "+007",
    "-9223372036854775808",
    "-9223372036854775809",
    "1.",
    ".5",
    "+.5",
    "1.e2",
    "1E2",
    "1e",
    "0x10",
    "1_000",
    "1n",
    "inf",
    "nan",
    "1.50",
];
const READERS: [&str; 17] = [
    "int",
    "bigint",
    "float",
    "word",
    "rest",
    "raw",
    "chars",
    "0..",
    "decimal places 2",
    "decimal places 1 >= 0",
    "one of \"a\" | \"b\"",
    "matrix [2, 2] int",
    "[2] int",
    "[] int",
    "[until 0] int",
    "int subtract 1",
    "line word",
];
const KEYWORDS: [&str; 58] = [
    "until",
    "eof",
    "blank",
    "or",
    "lines",
    "line",
    "of",
    "one",
    "keyed",
    "by",
    "from",
    "as",
    "indices",
    "matrix",
    "strict",
    "wrapped",
    "layout",
    "layouts",
    "choice",
    "otherwise",
    "if",
    "then",
    "else",
    "skip",
    "expect",
    "check",
    "at",
    "let",
    "type",
    "param",
    "instances",
    "key",
    "sections",
    "optional",
    "many",
    "required",
    "when",
    "after",
    "default",
    "where",
    "in",
    "is",
    "subtract",
    "sum",
    "count",
    "min",
    "max",
    "all",
    "any",
    "distinct",
    "full",
    "lower",
    "upper",
    "diagonal",
    "rows",
    "columns",
    "true",
    "false",
];
const OPERATORS: [&str; 14] = [
    "+", "-", "*", "/", "%", "^", "<", "<=", ">", ">=", "==", "!=", "&&", "||",
];
const RANGES: [&str; 2] = ["..", "..<"];
/// Settings and statements for the start or the end of a spec.
const STATEMENTS: [&str; 23] = [
    "comment \"#\"\n",
    "comment \"c\"\n",
    "stop \"EOF\"\n",
    "ignore blank lines\n",
    "separators \",\"\n",
    "separators \":;\"\n",
    "format \"mutated\"\n",
    "param k: int = 2\n",
    "param k: int\n",
    "let k = 2\n",
    "let k = 1 / 0\n",
    "type T = 0..9\n",
    "expect \"1\"\n",
    "skip blank lines\n",
    "line of \"-\"\n",
    "line { extra: int }\n",
    "extra: rest\n",
    "extra: raw\n",
    "extra: [] int\n",
    "extra: line word\n",
    "instances {\n",
    "instances [2] {\n",
    "}\n",
];
/// Characters whose treatment differs between texts and languages.
const CHARACTERS: [&str; 14] = [
    "\u{e9}",
    "\u{a0}",
    "\u{3000}",
    "\u{1f600}",
    "\u{feff}",
    "\u{200b}",
    "\u{df}",
    "\u{301}",
    "\u{2028}",
    "\u{85}",
    "\0",
    "\u{b}",
    "\u{c}",
    "\u{7f}",
];
const PUNCTUATION: [&str; 20] = [
    "(", ")", "[", "]", "{", "}", ":", ",", ".", "=", "?", "\"", "\\", "#", "=>", "..", "'", "`",
    "$", ";",
];
const BLANKS: [&str; 6] = [" ", "\t", "\n", "\r\n", "\r", "\n\n"];
const INVALID_UTF8: [&[u8]; 5] = [
    b"\xff",
    b"\xc3",
    b"\xed\xa0\x80",
    b"\xf4\x90\x80\x80",
    b"\xe2\x82",
];

fn mutate_spec(rng: &mut Rng, spec: &mut Vec<u8>, seeds: &[Seed]) {
    match rng.below(20) {
        0..=2 => replace_token(rng, spec, is_integer_token, &INTEGERS),
        3 => replace_token(rng, spec, is_float_token, &FLOATS),
        4..=5 => replace_token(rng, spec, |token| READERS.contains(&token), &READERS),
        6 => replace_token(rng, spec, |token| KEYWORDS.contains(&token), &KEYWORDS),
        7..=8 => replace_token(rng, spec, |token| OPERATORS.contains(&token), &OPERATORS),
        9 => replace_token(rng, spec, |token| RANGES.contains(&token), &RANGES),
        10 => swap_names(rng, spec),
        11..=12 => insert_statement(rng, spec),
        13 => {
            let donor = rng.pick(seeds);
            splice_line(rng, spec, &donor.spec);
        }
        14 => {
            let donor = rng.pick(seeds);
            splice_token(rng, spec, &donor.spec);
        }
        15 => insert_near_token(rng, spec, &PUNCTUATION),
        _ => mutate_text(rng, spec),
    }
}

fn mutate_input(rng: &mut Rng, input: &mut Vec<u8>, seeds: &[Seed]) {
    match rng.below(12) {
        0..=1 => replace_token(rng, input, is_integer_token, &INTEGERS),
        2 => replace_token(rng, input, is_number_token, &INPUT_NUMBERS),
        3 => replace_token(rng, input, is_number_token, &FLOATS),
        4 => replace_token(rng, input, |_| true, &["a", "b", "EOF", "true", "p", "-"]),
        5 => {
            let donor = rng.pick(seeds);
            splice_line(rng, input, &donor.input);
        }
        6 => insert_near_token(rng, input, &PUNCTUATION),
        7 => insert_number(rng, input),
        _ => mutate_text(rng, input),
    }
}

/// A mutation that suits any text.
fn mutate_text(rng: &mut Rng, text: &mut Vec<u8>) {
    match rng.below(12) {
        0 => duplicate_line(rng, text),
        1 => delete_line(rng, text),
        2 => swap_lines(rng, text),
        3 => duplicate_token(rng, text),
        4 => delete_token(rng, text),
        5 => swap_tokens(rng, text),
        6 => {
            let character = *rng.pick(&CHARACTERS);
            insert(rng, text, character.as_bytes());
        }
        7..=8 => insert_near_token(rng, text, &BLANKS),
        9 => change_breaks(rng, text),
        10 => {
            let end = character_start(text, rng.below(text.len() + 1));
            text.truncate(end);
        }
        _ => {
            let invalid = *rng.pick(&INVALID_UTF8);
            insert(rng, text, invalid);
        }
    }
}

/// Insert `bytes` between two characters of `text`.
fn insert(rng: &mut Rng, text: &mut Vec<u8>, bytes: &[u8]) {
    let position = character_start(text, rng.below(text.len() + 1));
    text.splice(position..position, bytes.iter().copied());
}

/// The start of the UTF-8 sequence that `position` lies in.
fn character_start(text: &[u8], mut position: usize) -> usize {
    while position > 0 && position < text.len() && text[position] & 0xc0 == 0x80 {
        position -= 1;
    }
    position
}

/// Insert one of `texts` before or after a token.
fn insert_near_token(rng: &mut Rng, text: &mut Vec<u8>, texts: &[&str]) {
    let tokens = token_spans(text);
    let position = if tokens.is_empty() {
        text.len()
    } else {
        let (start, end) = *rng.pick(&tokens);
        if rng.chance(50) { start } else { end }
    };
    let inserted = rng.pick(texts);
    text.splice(position..position, inserted.bytes());
}

fn insert_number(rng: &mut Rng, input: &mut Vec<u8>) {
    let number = if rng.chance(50) {
        *rng.pick(&INTEGERS)
    } else {
        *rng.pick(&INPUT_NUMBERS)
    };
    let tokens = token_spans(input);
    let position = if tokens.is_empty() {
        0
    } else {
        rng.pick(&tokens).0
    };
    let number = format!("{number} ");
    input.splice(position..position, number.into_bytes());
}

fn duplicate_token(rng: &mut Rng, text: &mut Vec<u8>) {
    let tokens = token_spans(text);
    if tokens.is_empty() {
        return;
    }
    let (start, end) = *rng.pick(&tokens);
    let mut copy = vec![b' '];
    copy.extend_from_slice(&text[start..end]);
    text.splice(end..end, copy);
}

fn delete_token(rng: &mut Rng, text: &mut Vec<u8>) {
    let tokens = token_spans(text);
    if !tokens.is_empty() {
        let (start, end) = *rng.pick(&tokens);
        text.drain(start..end);
    }
}

fn swap_tokens(rng: &mut Rng, text: &mut Vec<u8>) {
    let tokens = token_spans(text);
    if tokens.len() >= 2 {
        let first = rng.below(tokens.len());
        // Neighbours keep a line's shape more often than tokens far apart.
        let second = if rng.chance(50) {
            (first + 1) % tokens.len()
        } else {
            rng.below(tokens.len())
        };
        swap(text, tokens[first], tokens[second]);
    }
}

fn swap_lines(rng: &mut Rng, text: &mut Vec<u8>) {
    let lines = line_spans(text);
    if lines.len() >= 2 {
        let first = rng.below(lines.len() - 1);
        swap(text, lines[first], lines[first + 1]);
    }
}

/// Exchange two spans of `text` that do not overlap, or are equal.
fn swap(text: &mut Vec<u8>, left: (usize, usize), right: (usize, usize)) {
    if left == right {
        return;
    }
    let (first, second) = if left < right {
        (left, right)
    } else {
        (right, left)
    };
    let mut swapped = text[..first.0].to_vec();
    swapped.extend_from_slice(&text[second.0..second.1]);
    swapped.extend_from_slice(&text[first.1..second.0]);
    swapped.extend_from_slice(&text[first.0..first.1]);
    swapped.extend_from_slice(&text[second.1..]);
    *text = swapped;
}

/// Give every line break the same other spelling.
fn change_breaks(rng: &mut Rng, text: &mut Vec<u8>) {
    let unix: Vec<u8> = {
        let mut bytes = text.iter().copied().peekable();
        std::iter::from_fn(|| {
            let byte = bytes.next()?;
            if byte == b'\r' {
                bytes.next_if_eq(&b'\n');
                return Some(b'\n');
            }
            Some(byte)
        })
        .collect()
    };
    let spelling = *rng.pick(&["\r\n", "\r", "\n"]);
    *text = unix
        .split(|&byte| byte == b'\n')
        .collect::<Vec<_>>()
        .join(spelling.as_bytes());
}

/// Whether `token` can be a name: no reader and no word of the grammar.
fn is_name(token: &str) -> bool {
    token.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && !KEYWORDS.contains(&token)
        && !READERS.contains(&token)
}

/// The spans in `spec` that hold a name other than a common keyword. Words
/// in strings and comments count too.
fn name_spans(spec: &[u8]) -> Vec<(usize, usize)> {
    token_spans(spec)
        .into_iter()
        .filter(|&(start, end)| std::str::from_utf8(&spec[start..end]).is_ok_and(is_name))
        .collect()
}

/// Put one name of `spec` in the place of another.
fn swap_names(rng: &mut Rng, spec: &mut Vec<u8>) {
    let names = name_spans(spec);
    if !names.is_empty() {
        let (from, until) = *rng.pick(&names);
        let name = spec[from..until].to_vec();
        let (start, end) = *rng.pick(&names);
        spec.splice(start..end, name);
    }
}

/// Insert a statement before a random line, indented as that line is: a
/// fixed one, or a computed field or a check on names of the spec.
fn insert_statement(rng: &mut Rng, spec: &mut Vec<u8>) {
    let lines = line_spans(spec);
    let (position, indent) = if lines.is_empty() || rng.chance(15) {
        (spec.len(), String::new())
    } else {
        let (start, end) = *rng.pick(&lines);
        let blanks = spec[start..end]
            .iter()
            .take_while(|&&byte| byte == b' ')
            .count();
        (start, " ".repeat(blanks))
    };
    let names: Vec<String> = name_spans(spec)
        .into_iter()
        .map(|(start, end)| String::from_utf8_lossy(&spec[start..end]).into_owned())
        .collect();
    let mut statement = if names.is_empty() || rng.chance(35) {
        format!("{indent}{}", rng.pick(&STATEMENTS))
    } else {
        let left = rng.pick(&names);
        let right = rng.pick(&names);
        let operator = rng.pick(&OPERATORS);
        let number = rng.pick(&INTEGERS);
        let statement = match rng.below(12) {
            0 => format!("check {left} {operator} {right} \"mutated\""),
            1 => format!("check {left} < {number} \"mutated\""),
            2 => format!("check {left}.{right} == {number} \"mutated\""),
            3 => format!("check count({left}) == {number} \"mutated\""),
            4 => format!("check distinct({left}) \"mutated\""),
            5 => format!("check all(e in {left}: e {operator} {right}) \"mutated\""),
            6 => format!("check {left}[{number}] == {right} \"mutated\""),
            7 => format!("extra = {left} {operator} {right}"),
            8 => format!("extra = sum({left})"),
            9 => format!("extra = max({left}) {operator} {number}"),
            10 => format!("extra = [e in {left}: e {operator} {number}]"),
            _ => format!("extra: [{left}] {right}"),
        };
        format!("{indent}{statement}\n")
    };
    if position == spec.len() && spec.last().is_some_and(|&byte| byte != b'\n') {
        statement.insert(0, '\n');
    }
    spec.splice(position..position, statement.into_bytes());
}

/// Copy a line of `donor` into `text`, before a line or in place of it.
fn splice_line(rng: &mut Rng, text: &mut Vec<u8>, donor: &[u8]) {
    let donated = line_spans(donor);
    if donated.is_empty() {
        return;
    }
    let (from, until) = *rng.pick(&donated);
    let lines = line_spans(text);
    let (start, end) = if lines.is_empty() {
        (0, 0)
    } else {
        let (start, end) = *rng.pick(&lines);
        (start, if rng.chance(50) { start } else { end })
    };
    text.splice(start..end, donor[from..until].iter().copied());
}

/// Put a token of `donor` in the place of a token of `text`.
fn splice_token(rng: &mut Rng, text: &mut Vec<u8>, donor: &[u8]) {
    let tokens = token_spans(text);
    let donated = token_spans(donor);
    if !tokens.is_empty() && !donated.is_empty() {
        let (start, end) = *rng.pick(&tokens);
        let (from, until) = *rng.pick(&donated);
        text.splice(start..end, donor[from..until].iter().copied());
    }
}

/// Names for a library: usual ones, reserved ones and ones that clash.
const LIBRARY_NAMES: [&str; 9] = [
    "Gecode", "Limits", "iris", "int", "matrix", "true", "_", "n", "of",
];
const LITERALS: [&str; 16] = [
    "0",
    "-1",
    "2",
    "9223372036854775807",
    "-9223372036854775808",
    "9223372036854775808",
    "1n",
    "-18446744073709551616n",
    "1.5",
    "-0.0",
    "1e309",
    "5e-324",
    "\"text\"",
    "\"\\n\"",
    "true",
    "Gecode.max_int",
];

fn mutate_libraries(rng: &mut Rng, libraries: &mut Vec<Vec<u8>>, seeds: &[Seed]) {
    if libraries.is_empty() || rng.chance(10) {
        let donors: Vec<&Vec<u8>> = seeds.iter().flat_map(|seed| &seed.libraries).collect();
        let added = if donors.is_empty() || rng.chance(50) {
            let name = rng.pick(&LIBRARY_NAMES);
            let literal = rng.pick(&LITERALS);
            format!("library {name}\nlet max_int = {literal}\n").into_bytes()
        } else {
            (*rng.pick(&donors)).clone()
        };
        libraries.push(added);
        return;
    }
    let index = rng.below(libraries.len());
    let library = &mut libraries[index];
    match rng.below(10) {
        0..=1 => replace_after(rng, library, "library ", &LIBRARY_NAMES),
        2..=4 => replace_after(rng, library, "= ", &LITERALS),
        5 => replace_after(rng, library, "let ", &["max_int", "int", "_", "total", "n"]),
        6 => {
            let copy = library.clone();
            libraries.push(copy);
        }
        7 => {
            libraries.remove(index);
        }
        _ => mutate_text(rng, library),
    }
}

/// Replace the rest of a line after `prefix` with one of `replacements`.
fn replace_after(rng: &mut Rng, text: &mut Vec<u8>, prefix: &str, replacements: &[&str]) {
    let places: Vec<(usize, usize)> = line_spans(text)
        .into_iter()
        .filter_map(|(start, end)| {
            let line = &text[start..end];
            let found = line
                .windows(prefix.len())
                .position(|window| window == prefix.as_bytes())?;
            let from = start + found + prefix.len();
            let rest = &text[from..end];
            let length = if prefix == "let " {
                rest.iter().take_while(|&&byte| byte != b' ').count()
            } else {
                rest.iter()
                    .take_while(|&&byte| byte != b'\n' && byte != b'\r')
                    .count()
            };
            Some((from, from + length))
        })
        .collect();
    if !places.is_empty() {
        let (start, end) = *rng.pick(&places);
        let replacement = rng.pick(replacements);
        text.splice(start..end, replacement.bytes());
    }
}

const PARAMETER_VALUES: [&str; 20] = [
    "0",
    "1",
    "2",
    "-1",
    "+01",
    "007",
    "1e3",
    "1.5",
    "-0.0",
    "1e309",
    "1n",
    "x",
    "",
    " 2",
    "2 ",
    "true",
    "a b",
    "\u{e9}\n",
    "9223372036854775807",
    "9223372036854775808",
];

/// Change, remove or add a parameter. The names of the spec's `param`
/// declarations are the likeliest ones to add. Seeds whose parameters are not
/// a JSON object of strings keep them: a driver reads that as misuse.
fn mutate_params(rng: &mut Rng, params: Option<&str>, spec: &[u8]) -> Option<String> {
    let mut map: serde_json::Map<String, serde_json::Value> = match params {
        None => serde_json::Map::new(),
        Some(text) => match serde_json::from_str(text) {
            Ok(map) => map,
            Err(_) => return Some(text.into()),
        },
    };
    let keys: Vec<String> = map.keys().cloned().collect();
    let choice = rng.below(10);
    if !keys.is_empty() && choice < 2 {
        map.remove(rng.pick(&keys));
    } else {
        let declared = declared_params(spec);
        let key = if !keys.is_empty() && choice < 7 {
            rng.pick(&keys).clone()
        } else if !declared.is_empty() && rng.chance(80) {
            rng.pick(&declared).clone()
        } else {
            (*rng.pick(&["k", "unknown", "n", ""])).into()
        };
        let value = *rng.pick(&PARAMETER_VALUES);
        map.insert(key, serde_json::Value::String(value.into()));
    }
    Some(serde_json::Value::Object(map).to_string())
}

fn declared_params(spec: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(spec)
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("param "))
        .filter_map(|rest| rest.split([':', ' ', '=']).next())
        .filter(|name| !name.is_empty())
        .map(Into::into)
        .collect()
}

/// A selector with a key that often occurs in the input.
fn mutate_selector(rng: &mut Rng, input: &[u8]) -> Option<Selector> {
    let token = {
        let tokens = token_spans(input);
        (!tokens.is_empty())
            .then(|| *rng.pick(&tokens))
            .and_then(|(start, end)| std::str::from_utf8(&input[start..end]).ok())
            .unwrap_or("")
    };
    match rng.below(5) {
        0 => None,
        1..=2 => Some(Selector::Index(rng.between(0, 3))),
        3 => Some(Selector::KeyInt(
            token.parse().unwrap_or_else(|_| rng.between(-1, 3)),
        )),
        _ => Some(Selector::KeyString(token.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::differential::case_for;
    use std::collections::BTreeSet;

    fn seeds() -> Vec<Seed> {
        vec![
            Seed {
                spec: b"param k: int = 2\nn: int\nxs: [n] 0..<n\n".to_vec(),
                input: b"3\n0 1 2\n".to_vec(),
                params: Some(r#"{"k":"3"}"#.into()),
                libraries: vec![b"library Gecode\nlet max_int = 5\n".to_vec()],
                selector: None,
            },
            Seed {
                spec: "name: word # \u{e9}\nx: float\n".into(),
                input: b"a 1.5\n".to_vec(),
                params: None,
                libraries: Vec::new(),
                selector: Some(Selector::Index(0)),
            },
        ]
    }

    #[test]
    fn a_case_depends_on_the_seed_and_the_index_alone() {
        let seeds = seeds();
        for index in 0..200 {
            assert_eq!(
                case_for("1.0", 7, index, &seeds),
                case_for("1.0", 7, index, &seeds)
            );
        }
        let distinct = (0..200)
            .map(|index| format!("{:?}", case_for("1.0", 7, index, &seeds)))
            .collect::<BTreeSet<_>>();
        assert!(distinct.len() > 150, "{}", distinct.len());
    }

    #[test]
    fn mutations_reach_every_part_of_a_case() {
        let seeds = seeds();
        let originals: Vec<GeneratedCase> = seeds.iter().map(Seed::case).collect();
        let mut changed = [0; 5];
        for index in 0..2000 {
            let case = case_for("1.0", 1, index, &seeds);
            let parts: [fn(&GeneratedCase, &GeneratedCase) -> bool; 5] = [
                |left, right| left.spec == right.spec,
                |left, right| left.input == right.input,
                |left, right| left.libraries == right.libraries,
                |left, right| left.params == right.params,
                |left, right| left.selector == right.selector,
            ];
            for (count, same) in changed.iter_mut().zip(parts) {
                *count += usize::from(!originals.iter().any(|original| same(&case, original)));
            }
            if let Some(params) = &case.params {
                let params: serde_json::Map<String, serde_json::Value> =
                    serde_json::from_str(params).unwrap();
                assert!(params.values().all(serde_json::Value::is_string));
            }
        }
        assert!(changed.iter().all(|&count| count > 40), "{changed:?}");
    }

    #[test]
    fn mutations_accept_empty_texts() {
        let empty = [Seed {
            spec: Vec::new(),
            input: Vec::new(),
            params: None,
            libraries: vec![Vec::new()],
            selector: None,
        }];
        for index in 0..5000 {
            case_for("1.0", 3, index, &empty);
        }
    }

    #[test]
    fn swaps_spans_and_changes_breaks() {
        let mut text = b"ab cde f".to_vec();
        swap(&mut text, (3, 6), (0, 2));
        assert_eq!(text, b"cde ab f");
        let mut rng = Rng::for_case(0, 0);
        for _ in 0..20 {
            let mut text = b"a\r\nb\rc\n".to_vec();
            change_breaks(&mut rng, &mut text);
            assert!(
                [&b"a\nb\nc\n"[..], b"a\r\nb\r\nc\r\n", b"a\rb\rc\r"].contains(&&text[..]),
                "{text:?}"
            );
        }
    }

    #[test]
    fn insertions_keep_characters_whole() {
        let text = "a\u{e9}\u{1f600}";
        assert_eq!(character_start(text.as_bytes(), 2), 1);
        assert_eq!(character_start(text.as_bytes(), 5), 3);
        assert_eq!(character_start(text.as_bytes(), 7), 7);
    }
}
