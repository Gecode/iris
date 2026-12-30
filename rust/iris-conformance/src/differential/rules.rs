//! The differences between readers of Iris 1.0 that the open questions leave
//! to them. A rule excuses one narrow kind of difference and cites the entry
//! of `docs/1.0-open-questions.md` that leaves it open; every other
//! difference fails the run. When a question is settled its rule goes away
//! with its entry, so that a reader which does not follow the answer fails.
//! A difference that the Specification decides has no rule: it is a bug in a
//! reader.

use serde_json::Value;

use super::{GeneratedCase, Reply, library_name, same_origins};
use crate::canonical::{Outcome, OutcomeKind, draft::decode_stop};

/// A difference that an open question allows.
#[derive(Debug)]
pub(super) struct Rule {
    pub(super) name: &'static str,
    /// The heading in `docs/1.0-open-questions.md` that leaves it open
    pub(super) question: &'static str,
    allows: fn(&GeneratedCase, &Reply, &Reply) -> bool,
}

/// Every rule, in the order in which they are tried.
pub(super) const RULES: [Rule; 7] = [
    Rule {
        name: "record-start",
        question: "### 3. Where does a record start?",
        allows: |_, left, right| {
            same_check_but(left, right, |_, left, right| {
                same_or_zero_width(left, right)
            })
        },
    },
    Rule {
        name: "library-name",
        question: "### 4. Which names may a library have?",
        allows: |case, left, right| {
            left.outcome.is_ok()
                && right.outcome.is_ok()
                && (rejected_library_name(case, left) != rejected_library_name(case, right)
                    || nameless_constant_rejected(case, left)
                        != nameless_constant_rejected(case, right))
        },
    },
    Rule {
        name: "library-order",
        question: "### 5. Which comes first, an invalid library or an error in the reader spec?",
        allows: library_order,
    },
    Rule {
        name: "layouts-capture",
        question: "### 10. May a type declared with `layouts` be a capture?",
        allows: |case, left, right| layouts_capture(case, left) != layouts_capture(case, right),
    },
    Rule {
        name: "colon-blanks",
        question: "### 13. May blanks stand beside a literal colon that has none in the pattern?",
        allows: |case, _, _| blanks_beside_colon(case),
    },
    Rule {
        name: "row-start",
        question: "### 15. Where does a row start whose first cell is an omitted diagonal?",
        allows: |case, left, right| {
            case.spec.windows(7).any(|word| word == b"layouts")
                && same_check_but(left, right, same_or_first_row)
        },
    },
    Rule {
        name: "exponent-digits",
        question: "## Differences that need no rule",
        allows: exponent_digits,
    },
];

/// The rule that allows the difference between `left` and `right`.
pub(super) fn excuse(case: &GeneratedCase, left: &Reply, right: &Reply) -> Option<&'static Rule> {
    static ALL: &[Rule] = &RULES;
    ALL.iter().find(|rule| (rule.allows)(case, left, right))
}

/// Whether two input spans of the value with a path are equal, or differ in
/// the way that a rule allows.
type SameSpan = fn(path: &Value, left: &Value, right: &Value) -> bool;

/// Failed checks, reported or in a catalog, that are equal except for input
/// spans that `same_span` allows to differ.
fn same_check_but(left: &Reply, right: &Reply, same_span: SameSpan) -> bool {
    let (Ok(left_outcome), Ok(right_outcome)) = (&left.outcome, &right.outcome) else {
        return false;
    };
    let pairs = match (left_outcome, right_outcome) {
        (Outcome::DraftError(left), Outcome::DraftError(right)) => vec![(left, right)],
        (Outcome::DraftData(left), Outcome::DraftData(right)) => {
            let (Some(left), Some(right)) = (
                left.get("catalog").and_then(Value::as_array),
                right.get("catalog").and_then(Value::as_array),
            ) else {
                return false;
            };
            if left.len() != right.len() {
                return false;
            }
            let mut rejections = Vec::new();
            for (left, right) in left.iter().zip(right) {
                if left == right {
                    continue;
                }
                if left["index"] != right["index"] || left.get("key") != right.get("key") {
                    return false;
                }
                rejections.push((&left["rejection"], &right["rejection"]));
            }
            rejections
        }
        _ => return false,
    };
    same_origins(left, right)
        && pairs
            .into_iter()
            .all(|(left, right)| same_failure_but(left, right, same_span))
}

fn same_failure_but(left: &Value, right: &Value, same_span: SameSpan) -> bool {
    let (Some(left), Some(right)) = (left.as_object(), right.as_object()) else {
        return false;
    };
    let path = left.get("path").unwrap_or(&Value::Null);
    left.get("code").and_then(Value::as_str) == Some("E-CHECK-FAILED")
        && left.len() == right.len()
        && left.iter().all(|(name, left)| {
            let Some(right) = right.get(name) else {
                return false;
            };
            match name.as_str() {
                "input_span" => same_span(path, left, right),
                "context" => same_context(left, right, same_span),
                _ => left == right,
            }
        })
}

fn same_context(left: &Value, right: &Value, same_span: SameSpan) -> bool {
    let (Some(left), Some(right)) = (left.as_array(), right.as_array()) else {
        return false;
    };
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left["path"] == right["path"]
                && same_span(&left["path"], &left["input_span"], &right["input_span"])
        })
}

/// Witnesses without a token start at different places: both readers give a
/// zero-width span.
fn same_or_zero_width(left: &Value, right: &Value) -> bool {
    left == right || (zero_width(left) && zero_width(right))
}

fn zero_width(span: &Value) -> bool {
    span["start"].is_u64() && span["start"] == span["end"]
}

/// The first row of a matrix has a zero-width span in one reader and none in
/// the other.
fn same_or_first_row(path: &Value, left: &Value, right: &Value) -> bool {
    let first = path.as_array().and_then(|path| path.last()) == Some(&Value::from(0));
    left == right
        || first && (left.is_null() && zero_width(right) || zero_width(left) && right.is_null())
}

/// Whether `reply` rejects a capture of `case` because its reader has a table
/// of layouts.
fn layouts_capture(case: &GeneratedCase, reply: &Reply) -> bool {
    let Ok(Outcome::DraftError(error)) = &reply.outcome else {
        return false;
    };
    let offset = |name: &str| usize::try_from(error["spec_span"][name].as_u64()?).ok();
    let (Some(start), Some(end), Ok(spec)) = (
        offset("start"),
        offset("end"),
        std::str::from_utf8(&case.spec),
    ) else {
        return false;
    };
    // A capture `{name:T}` whose reader the error selects
    let captured = |name: &&str| {
        spec[..start].ends_with(':') && spec[end..].starts_with('}') && !name.is_empty()
    };
    error["code"] == "E-SOURCE-TYPE"
        && spec
            .get(start..end)
            .filter(captured)
            .is_some_and(|name| names_layouts(spec, name))
}

/// Whether a `type` of `spec` gives `name` to a table of layouts, or to
/// another name of one.
fn names_layouts(spec: &str, name: &str) -> bool {
    // A valid reader spec names a type only after its definition.
    spec.match_indices("type").any(|(at, word)| {
        let definition = spec[at + word.len()..]
            .trim_start()
            .strip_prefix(name)
            .and_then(|rest| rest.trim_start().strip_prefix('='))
            .map_or("", str::trim_start);
        let end = definition
            .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .unwrap_or(definition.len());
        let reader = &definition[..end];
        reader == "layouts" || !reader.is_empty() && names_layouts(&spec[..at], reader)
    })
}

/// Whether a line of the input of `case` has a blank beside a colon where the
/// literal text of a pattern has a colon and no blank.
fn blanks_beside_colon(case: &GeneratedCase) -> bool {
    let Ok(spec) = std::str::from_utf8(&case.spec) else {
        return false;
    };
    // The readers stop at the line with the colon, so an invalid byte on a
    // later line changes nothing.
    let input = String::from_utf8_lossy(&case.input);
    let blank = [' ', '\t'];
    tight_colons(spec).into_iter().any(|(word, before, after)| {
        input.lines().any(|line| {
            line.match_indices(':').any(|(at, _)| {
                let (left, right) = (&line[..at], &line[at + 1..]);
                left.trim_end_matches(blank).ends_with(word)
                    && (before && left.ends_with(blank) || after && right.starts_with(blank))
            })
        })
    })
}

/// The literal colons in the patterns of `spec` that lack a blank on a side:
/// the literal word before each, and whether the blank is missing before and
/// after it. A pattern stands after `line` or `until` or before `=>`, which no
/// section label does.
fn tight_colons(spec: &str) -> Vec<(&str, bool, bool)> {
    let mut colons = Vec::new();
    // A string cannot span lines, and an escaped quote or a comment at worst
    // adds or hides a colon.
    for line in spec.lines() {
        let parts: Vec<&str> = line.split('"').collect();
        for (index, text) in parts.iter().enumerate().skip(1).step_by(2) {
            let before = parts[index - 1].trim_end();
            let after = parts.get(index + 1).map_or("", |after| after.trim_start());
            if !(before.ends_with("line") || before.ends_with("until") || after.starts_with("=>")) {
                continue;
            }
            let mut depth = 0;
            for (at, character) in text.char_indices() {
                match character {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    ':' if depth == 0 => {
                        let (left, right) = (&text[..at], &text[at + 1..]);
                        let trimmed = left.trim_end();
                        let word = trimmed.rsplit([' ', '\t', '{', '}', ':']).next();
                        let before = left.len() == trimmed.len();
                        let after = !right.starts_with([' ', '\t']);
                        if before || after {
                            colons.push((word.unwrap_or_default(), before, after));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    colons
}

/// The words that Source reserves, and `_`, which is no name either.
const RESERVED: [&str; 32] = [
    "_",
    "true",
    "false",
    "until",
    "line",
    "int",
    "float",
    "word",
    "rest",
    "format",
    "comment",
    "stop",
    "ignore",
    "separators",
    "param",
    "instances",
    "let",
    "type",
    "check",
    "expect",
    "skip",
    "sections",
    "if",
    "raw",
    "chars",
    "keyed",
    "matrix",
    "choice",
    "bigint",
    "decimal",
    "one",
    "layouts",
];

/// The index of the library of `case` that `reply` rejects for its name, a
/// reserved word or `_`. A reader that accepts such a name can still reject a
/// later library, which declares the same name again, and one that accepts `_`
/// a later one with a reserved word.
fn rejected_library_name(case: &GeneratedCase, reply: &Reply) -> Option<usize> {
    let index = rejected_library(case, reply)?;
    let name = |library| declared_name(library).map(|(_, name)| name);
    let (earlier, rest) = case.libraries.split_at(index);
    let rejected = name(&rest[0])?;
    let again = earlier
        .iter()
        .any(|library| name(library) == Some(rejected));
    (RESERVED.contains(&rejected) && !again).then_some(index)
}

/// Whether `reply` rejects the first constant of a library of `case` that is
/// called `_`. A reader that accepts that name still rejects a second one.
fn nameless_constant_rejected(case: &GeneratedCase, reply: &Reply) -> bool {
    let Ok(Outcome::DraftError(error)) = &reply.outcome else {
        return false;
    };
    let span = &error["spec_span"];
    let (Some(start), Some(end)) = (span["start"].as_u64(), span["end"].as_u64()) else {
        return false;
    };
    let origin = reply.origins.iter().flatten().next().map(String::as_str);
    error["code"] == "E-LIBRARY-CONSTANT"
        && case.libraries.iter().enumerate().any(|(index, library)| {
            origin.is_none_or(|origin| origin == library_name(index))
                && nameless_constant(library)
                    .is_some_and(|at| (start, end) == (at as u64, at as u64 + 1))
        })
}

/// The offset of the first name `_` of a constant in a library declaration.
fn nameless_constant(library: &[u8]) -> Option<usize> {
    let mut offset = 0;
    for line in std::str::from_utf8(library).ok()?.split_inclusive('\n') {
        let blank = [' ', '\t'];
        if let Some(rest) = line.trim_start_matches(blank).strip_prefix("let")
            && let name = rest.trim_start_matches(blank)
            && name.len() < rest.len()
            && let Some(after) = name.strip_prefix('_')
            && !after.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_')
        {
            return Some(offset + line.len() - name.len());
        }
        offset += line.len();
    }
    None
}

/// The index of the library of `case` at whose name `reply` reports
/// `E-SOURCE-LIBRARY`.
fn rejected_library(case: &GeneratedCase, reply: &Reply) -> Option<usize> {
    let Ok(Outcome::DraftError(error)) = &reply.outcome else {
        return None;
    };
    if error["code"] != "E-SOURCE-LIBRARY" {
        return None;
    }
    let span = &error["spec_span"];
    let span = (span["start"].as_u64()?, span["end"].as_u64()?);
    let origin = reply.origins.iter().flatten().next().map(String::as_str);
    case.libraries
        .iter()
        .enumerate()
        .filter(|&(index, _)| origin.is_none_or(|origin| origin == library_name(index)))
        .filter_map(|(index, library)| Some((index, declared_name(library)?)))
        .find(|&(_, (start, name))| span == (start as u64, (start + name.len()) as u64))
        .map(|(index, _)| index)
}

/// One reader reports an invalid library and the other an error of the
/// reader spec that is not one of its syntax. A reader that rejects the name
/// of a library (question 4) and still reports the reader spec's error first
/// also stops at another one than a reader that accepts the name. Two
/// readers that reject the library can also both stop before it: one at a
/// number or pattern, the only errors that it puts before a library, and the
/// other at an error that starts earlier.
fn library_order(case: &GeneratedCase, left: &Reply, right: &Reply) -> bool {
    let (left_library, right_library) = (library_error(case, left), library_error(case, right));
    match (left_library, right_library) {
        (true, true) => false,
        (true, false) => later_spec_error(right),
        (false, true) => later_spec_error(left),
        (false, false) => {
            case.libraries.iter().any(|library| {
                declared_name(library).is_some_and(|(_, name)| RESERVED.contains(&name))
            }) && later_spec_error(left)
                && later_spec_error(right)
                || invalid_namespace(case)
                    && (stops_at_literal(left, right) || stops_at_literal(right, left))
        }
    }
}

/// Whether a library of `case` is called `iris` or repeats an earlier name.
fn invalid_namespace(case: &GeneratedCase) -> bool {
    let names: Vec<_> = case
        .libraries
        .iter()
        .filter_map(|library| declared_name(library).map(|(_, name)| name))
        .collect();
    names
        .iter()
        .enumerate()
        .any(|(index, name)| *name == "iris" || names[..index].contains(name))
}

/// Whether `reply` is the error of a number or pattern of the reader spec and
/// `other` another later error of it that starts before.
fn stops_at_literal(reply: &Reply, other: &Reply) -> bool {
    let error = |reply: &Reply| match &reply.outcome {
        Ok(Outcome::DraftError(error)) if later_spec_error(reply) => Some((
            error["code"].as_str().map(str::to_owned),
            error["spec_span"]["start"].as_u64()?,
        )),
        _ => None,
    };
    let (Some((code, start)), Some((_, before))) = (error(reply), error(other)) else {
        return false;
    };
    matches!(
        code.as_deref(),
        Some("E-SOURCE-NUMBER" | "E-SOURCE-PATTERN")
    ) && before < start
}

/// Whether `reply` rejects a library declaration of `case`: a constant or the
/// syntax of one, or its name.
fn library_error(case: &GeneratedCase, reply: &Reply) -> bool {
    let code = reply.outcome.as_ref().ok().and_then(Outcome::error_code);
    matches!(code, Some("E-LIBRARY-SYNTAX" | "E-LIBRARY-CONSTANT"))
        || rejected_library(case, reply).is_some()
}

/// Whether `reply` is an error of the reader spec that a reader finds only
/// after the encoding and the syntax of the whole reader spec.
fn later_spec_error(reply: &Reply) -> bool {
    matches!(&reply.outcome, Ok(Outcome::DraftError(error))
        if error["class"] == "source"
            && !["E-SPEC-UTF8", "E-SOURCE-CHARACTER", "E-SOURCE-STRING", "E-SOURCE-SYNTAX"]
                .contains(&error["code"].as_str().unwrap_or_default()))
}

/// The name that a library declaration gives its library, and its offset.
fn declared_name(library: &[u8]) -> Option<(usize, &str)> {
    let text = std::str::from_utf8(library).ok()?;
    let mut offset = text.len() - text.trim_start_matches('\u{feff}').len();
    loop {
        let rest = text[offset..].trim_start();
        offset = text.len() - rest.len();
        match rest.strip_prefix('#') {
            Some(comment) => offset += 1 + comment.find(['\n', '\r'])?,
            None => break,
        }
    }
    let rest = text[offset..].strip_prefix("library")?;
    let after = rest.trim_start_matches([' ', '\t']);
    if after.len() == rest.len() {
        return None;
    }
    let length = after
        .bytes()
        .take_while(|&byte| byte.is_ascii_alphanumeric() || byte == b'_')
        .count();
    Some((text.len() - after.len(), &after[..length]))
}

/// dzn texts that are equal once `1e-09` is written `1e-9`.
fn exponent_digits(_: &GeneratedCase, left: &Reply, right: &Reply) -> bool {
    let dzn = |reply: &Reply| {
        reply
            .outcome
            .as_ref()
            .is_ok_and(|outcome| outcome.kind() == OutcomeKind::Dzn)
    };
    dzn(left)
        && dzn(right)
        && without_exponent_zeros(&left.stdout) == without_exponent_zeros(&right.stdout)
}

/// `dzn` without the leading zeros of its exponents, outside strings.
fn without_exponent_zeros(dzn: &[u8]) -> Vec<u8> {
    let mut normal = Vec::with_capacity(dzn.len());
    let mut quoted = false;
    let mut position = 0;
    while position < dzn.len() {
        let byte = dzn[position];
        normal.push(byte);
        position += 1;
        if quoted {
            if byte == b'\\' && position < dzn.len() {
                normal.push(dzn[position]);
                position += 1;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }
        quoted = byte == b'"';
        let exponent = byte == b'e'
            && position >= 2
            && in_number(&dzn[..position - 1])
            && position < dzn.len();
        if !exponent {
            continue;
        }
        if matches!(dzn[position], b'+' | b'-') {
            normal.push(dzn[position]);
            position += 1;
        }
        while dzn.get(position) == Some(&b'0')
            && dzn.get(position + 1).is_some_and(u8::is_ascii_digit)
        {
            position += 1;
        }
    }
    normal
}

/// Whether `text` ends in a number rather than in a name with digits.
fn in_number(text: &[u8]) -> bool {
    let word: Vec<u8> = text
        .iter()
        .rev()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
        .copied()
        .collect();
    !word.is_empty()
        && word
            .iter()
            .all(|byte| byte.is_ascii_digit() || *byte == b'.')
}

/// A stop at a maximum of a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// The maximum of nesting, which the readers share.
    Nesting,
    /// A maximum of work or of expansion, which is a reader's own.
    Own,
}

/// What the readers say when a maximum stops them. A host failure with any
/// other message is a failure of the run.
const RESOURCE_STOPS: [(&str, Stop); 10] = [
    // Rust
    ("host resource limit exhausted", Stop::Own),
    ("nested too deeply", Stop::Nesting),
    // C++
    ("maximum of work", Stop::Own),
    ("the reader spec nests too deeply", Stop::Nesting),
    ("the reader spec expands to too many fields", Stop::Own),
    ("a matrix dimension exceeds the address space", Stop::Own),
    // Java, whose reader spec that nests too deeply says the same as in C++
    ("the read exceeded its maximum of work", Stop::Own),
    ("the JVM stack is too small", Stop::Own),
    ("a column of the result is full", Stop::Own),
    ("java.lang.OutOfMemoryError", Stop::Own),
];

/// The stop at a maximum of the reader that `reply` is, which is not a
/// language error and has at most the document of a resource stop.
pub(super) fn stop(reply: &Reply) -> Option<Stop> {
    let stderr = String::from_utf8_lossy(&reply.stderr);
    let stopped = reply.host_failure
        && (reply.stdout.is_empty()
            || decode_stop(&reply.stdout).is_ok_and(|(kind, _)| kind == "resource"))
        && stderr.starts_with("iris-driver: ");
    RESOURCE_STOPS
        .iter()
        .find(|(message, _)| stopped && stderr.contains(message))
        .map(|(_, stop)| *stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::differential::{Strategy, Verdict, judge, origins};
    use serde_json::json;
    use std::path::Path;

    const PARSED: &str = r#"{"iris":"1.0","parsed":true}"#;

    fn case(libraries: &[&str]) -> GeneratedCase {
        GeneratedCase {
            strategy: Strategy::Mutate,
            spec: Vec::new(),
            input: Vec::new(),
            params: None,
            libraries: libraries
                .iter()
                .map(|library| library.as_bytes().to_vec())
                .collect(),
            selector: None,
        }
    }

    fn reply(kind: OutcomeKind, stdout: &str) -> Reply {
        Reply {
            status: "exit status: 0".into(),
            stdout: stdout.into(),
            stderr: Vec::new(),
            outcome: Outcome::decode(kind, stdout.as_bytes(), "1.0"),
            origins: Vec::new(),
            host_failure: false,
            timed_out: false,
        }
    }

    fn check_failed(start: u64, end: u64, path: &str, witness: u64) -> Value {
        let span = |start: u64, end: u64| json!({"origin": null, "start": start, "end": end, "line": 1, "column": start + 1});
        json!({
            "iris": "1.0", "code": "E-CHECK-FAILED", "class": "check", "message": "m",
            "spec_span": span(0, 1), "input_span": span(start, end), "path": [path],
            "instance": null,
            "context": [{"path": [path], "input_span": span(witness, witness)}],
        })
    }

    fn error(document: &Value) -> Reply {
        let reply = reply(OutcomeKind::Error, &document.to_string());
        assert!(reply.outcome.is_ok(), "{:?}", reply.outcome);
        reply
    }

    fn excused(case: &GeneratedCase, left: &Reply, right: &Reply) -> Option<&'static str> {
        let rule = excuse(case, left, right).map(|rule| rule.name);
        assert_eq!(rule, excuse(case, right, left).map(|rule| rule.name));
        rule
    }

    #[test]
    fn every_rule_cites_a_heading_of_the_open_questions() {
        let questions = include_str!("../../../../docs/1.0-open-questions.md");
        for rule in &RULES {
            assert!(
                questions.lines().any(|line| line == rule.question),
                "{} cites {:?}, which is not open",
                rule.name,
                rule.question
            );
        }
    }

    #[test]
    fn colon_blanks_needs_a_tight_colon_and_a_blank_beside_it() {
        let excused = |spec: &str, input: &[u8]| {
            let mut case = case(&[]);
            case.spec = spec.into();
            case.input = input.into();
            excused(
                &case,
                &reply(OutcomeKind::Parse, PARSED),
                &error(&check_failed(0, 0, "a", 0)),
            )
        };
        let allowed = Some("colon-blanks");
        assert_eq!(excused("line \"w3: {x:int}\"", b"w3 : 5"), allowed);
        assert_eq!(excused("line \"w3 :{x:int}\"", b"w3: 5"), allowed);
        assert_eq!(excused("line \"{k:word}:{x:int}\"", b"a: 5"), allowed);
        assert_eq!(excused("line \"w3: {x:int}\"", b"w3: 5"), None);
        assert_eq!(excused("line \"w3 : {x:int}\"", b"w3 : 5"), None);
        assert_eq!(excused("line \"w3 {x:int}\"", b"w3 : 5"), None);
        assert_eq!(excused("line \"w3: {x:int}\"", b"w4 : 5"), None);
        assert_eq!(excused("line \"w3: {x:int}\"", b"w3 : 5\n\xc3\n"), allowed);
        let branch = "x: choice { \"w3:{x:int}\" => a {} }";
        assert_eq!(excused(branch, b"w3 :5"), allowed);
        let label = "sections until eof { x: \"w3:\" int }";
        assert_eq!(excused(label, b"w3 : 5"), None);
    }

    #[test]
    fn layouts_capture_needs_the_name_of_a_table() {
        let excused = |spec: &str, name: &str| {
            let mut case = case(&[]);
            case.spec = spec.into();
            let start = spec.rfind(name).unwrap();
            let mut document = check_failed(0, 0, "a", 0);
            document["code"] = json!("E-SOURCE-TYPE");
            document["class"] = json!("source");
            document["spec_span"]["start"] = json!(start);
            document["spec_span"]["end"] = json!(start + name.len());
            document["input_span"] = Value::Null;
            document["path"] = Value::Null;
            document["context"] = json!([]);
            excused(&case, &reply(OutcomeKind::Parse, PARSED), &error(&document))
        };
        let table = "type T = layouts { \"A\" => full }\n";
        assert_eq!(
            excused(&format!("{table}line \"{{f:T}}\""), "T"),
            Some("layouts-capture")
        );
        assert_eq!(excused(&format!("{table}f: T"), "T"), None);
        assert_eq!(
            excused(&format!("{table}type U = T\nline \"{{f:U}}\""), "U"),
            Some("layouts-capture")
        );
        assert_eq!(
            excused(&format!("{table}type U = int\nline \"{{f:U}}\""), "U"),
            None
        );
        assert_eq!(excused("type T = [2] int\nline \"{f:T}\"", "T"), None);
    }

    #[test]
    fn record_start_allows_only_zero_width_places_to_differ() {
        let case = case(&[]);
        let at = |start, end, path, witness| error(&check_failed(start, end, path, witness));
        let first = at(2, 2, "a", 2);
        assert_eq!(
            excused(&case, &first, &at(5, 5, "a", 2)),
            Some("record-start")
        );
        assert_eq!(
            excused(&case, &first, &at(2, 2, "a", 7)),
            Some("record-start")
        );
        assert_eq!(excused(&case, &first, &at(5, 6, "a", 2)), None);
        assert_eq!(excused(&case, &at(2, 3, "a", 2), &at(2, 4, "a", 2)), None);
        assert_eq!(excused(&case, &first, &at(5, 5, "b", 2)), None);
        let mut range = check_failed(2, 2, "a", 2);
        range["code"] = json!("E-INPUT-LITERAL");
        range["class"] = json!("input");
        let mut moved = range.clone();
        moved["input_span"]["start"] = json!(5);
        moved["input_span"]["end"] = json!(5);
        assert_eq!(excused(&case, &error(&range), &error(&moved)), None);
    }

    #[test]
    fn row_start_allows_only_the_first_row_of_a_layout_to_lack_a_span() {
        let mut case = case(&[]);
        case.spec = b"m: matrix[2, 2] int layout f".into();
        let at = |path: Value, span: Option<(u64, u64)>| {
            let (start, end) = span.unwrap_or_default();
            let mut document = check_failed(start, end, "m", 4);
            document["path"] = path;
            if span.is_none() {
                document["input_span"] = Value::Null;
            }
            error(&document)
        };
        let none = at(json!(["m", 0]), None);
        let some = at(json!(["m", 0]), Some((4, 4)));
        assert_eq!(excused(&case, &none, &some), None);
        case.spec = b"f: layouts { \"U\" => upper by rows }".into();
        assert_eq!(excused(&case, &none, &some), Some("row-start"));
        // The span of the check itself still pairs with its counterpart.
        let named = |mut reply: Reply, input: &str| {
            let span = |file: &str| {
                format!(r#"{{"origin":"/r/{file}","start":0,"end":0,"line":1,"column":1}}"#)
            };
            let input = if input.is_empty() {
                "null".into()
            } else {
                span(input)
            };
            let document = format!(
                r#"{{"spec_span":{},"input_span":{input}}}"#,
                span("spec.bin")
            );
            reply.origins = origins(document.as_bytes(), Path::new("/r"));
            reply
        };
        let none = named(at(json!(["m", 0]), None), "");
        let some = named(at(json!(["m", 0]), Some((4, 4))), "input.bin");
        assert_eq!(excused(&case, &none, &some), Some("row-start"));
        assert_eq!(
            excused(&case, &none, &at(json!(["m", 0]), Some((4, 5)))),
            None
        );
        let row = json!(["m", 1]);
        assert_eq!(
            excused(&case, &at(row.clone(), None), &at(row, Some((4, 4)))),
            None
        );
    }

    #[test]
    fn record_start_covers_the_rejections_of_a_catalog() {
        let catalog = |start, key: i64| {
            let mut rejection = check_failed(start, start, "a", start);
            rejection["instance"] = json!(0);
            let document = json!({"iris": "1.0", "catalog": [
                {"index": 0, "key": {"type": "int", "value": key}, "rejection": rejection},
            ]});
            let reply = reply(OutcomeKind::Data, &document.to_string());
            assert!(reply.outcome.is_ok(), "{:?}", reply.outcome);
            reply
        };
        let case = case(&[]);
        assert_eq!(
            excused(&case, &catalog(2, 1), &catalog(4, 1)),
            Some("record-start")
        );
        assert_eq!(excused(&case, &catalog(2, 1), &catalog(4, 2)), None);
    }

    #[test]
    fn library_name_needs_a_reserved_name_at_the_error() {
        let rejected = |start: u64, end: u64, origin: Option<&str>| {
            let mut reply = error(&json!({
                "iris": "1.0", "code": "E-SOURCE-LIBRARY", "class": "source", "message": "",
                "spec_span": {"origin": null, "start": start, "end": end, "line": 1, "column": 1},
                "input_span": null, "path": null, "instance": null, "context": [],
            }));
            reply.origins = vec![origin.map(Into::into)];
            reply
        };
        let accepted = reply(OutcomeKind::Parse, PARSED);
        let reserved = case(&[
            "library Good\nlet a = 1\n",
            "# int\nlibrary int\nlet a = 1\n",
        ]);
        let at_name = rejected(14, 17, Some("library-1.iris-library"));
        assert_eq!(
            excused(&reserved, &at_name, &accepted),
            Some("library-name")
        );
        assert_eq!(
            excused(&reserved, &at_name, &rejected(8, 12, None)),
            Some("library-name")
        );
        // Both reject the name, in different words of the same file.
        let elsewhere = rejected(14, 17, Some("library-0.iris-library"));
        assert_eq!(excused(&reserved, &elsewhere, &accepted), None);
        assert_eq!(excused(&reserved, &rejected(8, 12, None), &accepted), None);
        // A reader that accepts the name rejects its second declaration.
        let twice = case(&["library int\n", "library int\n"]);
        let first = rejected(8, 11, Some("library-0.iris-library"));
        let second = rejected(8, 11, Some("library-1.iris-library"));
        assert_eq!(excused(&twice, &first, &second), Some("library-name"));
        let twice = case(&["library Good\n", "library Good\n"]);
        let first = rejected(8, 12, Some("library-0.iris-library"));
        let second = rejected(8, 12, Some("library-1.iris-library"));
        assert_eq!(excused(&twice, &first, &second), None);
        let ordinary = case(&["library Good\nlet a = 1\n"]);
        assert_eq!(excused(&ordinary, &rejected(8, 12, None), &accepted), None);
        // A reader can accept `_` and reject the reserved word after it.
        let both = case(&["library _\n", "library true\n"]);
        let word = rejected(8, 12, Some("library-1.iris-library"));
        assert_eq!(excused(&both, &word, &accepted), Some("library-name"));
        let blank = case(&["library _\n"]);
        assert_eq!(
            excused(&blank, &rejected(8, 9, None), &accepted),
            Some("library-name")
        );
    }

    #[test]
    fn library_name_covers_the_first_constant_without_a_name() {
        let case = case(&["library L\nlet a = 1\n  let _ = 1\nlet _ = 2\n"]);
        let rejected = |start: u64| {
            let mut reply = error(&json!({
                "iris": "1.0", "code": "E-LIBRARY-CONSTANT", "class": "source", "message": "",
                "spec_span": {"origin": null, "start": start, "end": start + 1, "line": 1, "column": 1},
                "input_span": null, "path": null, "instance": null, "context": [],
            }));
            reply.origins = vec![Some("library-0.iris-library".into())];
            reply
        };
        let accepted = reply(OutcomeKind::Parse, PARSED);
        let first = rejected(26);
        assert_eq!(excused(&case, &first, &accepted), Some("library-name"));
        assert_eq!(excused(&case, &first, &rejected(36)), Some("library-name"));
        assert_eq!(excused(&case, &rejected(36), &accepted), None);
        assert_eq!(excused(&case, &rejected(14), &accepted), None);
    }

    #[test]
    fn library_order_excuses_one_library_error_against_a_later_spec_error() {
        let source = |code: &str, start: u64, end: u64| {
            error(&json!({
                "iris": "1.0", "code": code, "class": "source", "message": "",
                "spec_span": {"origin": null, "start": start, "end": end, "line": 1, "column": 1},
                "input_span": null, "path": null, "instance": null, "context": [],
            }))
        };
        let iris = case(&["library iris\n"]);
        let library = source("E-SOURCE-LIBRARY", 8, 12);
        let repeated = source("E-SOURCE-DUPLICATE", 2, 3);
        assert_eq!(excused(&iris, &library, &repeated), Some("library-order"));
        // Syntax errors come first in every reading of the Specification.
        let syntax = source("E-SOURCE-SYNTAX", 2, 3);
        assert_eq!(excused(&iris, &library, &syntax), None);
        assert_eq!(
            excused(&iris, &library, &reply(OutcomeKind::Parse, PARSED)),
            None
        );
        // Two readers that both reach the reader spec's errors must agree,
        // unless one of them rejected the name of a library first.
        let unknown = source("E-SOURCE-NAME", 5, 6);
        assert_eq!(excused(&iris, &unknown, &repeated), None);
        // Both can also stop before the library, one of them only at a number.
        let number = source("E-SOURCE-NUMBER", 7, 9);
        assert_eq!(excused(&iris, &number, &repeated), Some("library-order"));
        let valid = case(&["library limits\n"]);
        assert_eq!(excused(&valid, &number, &repeated), None);
        let later = source("E-SOURCE-CONTEXT", 10, 11);
        assert_eq!(excused(&iris, &number, &later), None);
        let reserved = case(&["library int\n"]);
        assert_eq!(
            excused(&reserved, &unknown, &repeated),
            Some("library-order")
        );
        // A missing namespace in the reader spec is no invalid library.
        let missing = source("E-SOURCE-LIBRARY", 20, 24);
        assert_eq!(excused(&iris, &missing, &repeated), None);
        let constants = source("E-LIBRARY-CONSTANT", 30, 31);
        assert_eq!(excused(&iris, &constants, &library), None);
    }

    #[test]
    fn exponent_digits_ignores_only_leading_zeros() {
        let case = case(&[]);
        let dzn = |text: &str| reply(OutcomeKind::Dzn, text);
        let short = dzn("x = 1e-9;\ns = \"1e-9\";\n");
        assert_eq!(
            excused(&case, &short, &dzn("x = 1e-09;\ns = \"1e-9\";\n")),
            Some("exponent-digits")
        );
        for other in [
            "x = 1e-90;\ns = \"1e-9\";\n",
            "x = 1e9;\ns = \"1e-9\";\n",
            "x = 1e-9;\ns = \"1e-09\";\n",
            "x = 1.0e-9;\ns = \"1e-9\";\n",
        ] {
            assert_eq!(excused(&case, &short, &dzn(other)), None, "{other}");
        }
        assert_eq!(without_exponent_zeros(b"a1e09 = 1e+00;"), b"a1e09 = 1e+0;");
        assert_eq!(without_exponent_zeros(br#""\"1e09""#), br#""\"1e09""#);
    }

    #[test]
    fn resource_stop_needs_the_message_of_a_known_stop() {
        const MESSAGE: &str = "iris-driver: host resource limit exhausted\n";
        let case = case(&[]);
        let stop = |stderr: &str, stdout: &str| Reply {
            stderr: stderr.into(),
            stdout: stdout.into(),
            outcome: Err("host failure".into()),
            host_failure: true,
            ..reply(OutcomeKind::Parse, PARSED)
        };
        let documented = |kind: &str| {
            let document = json!({"iris": "1.0", "stop": {"kind": kind, "message": "m"}});
            stop(MESSAGE, &document.to_string())
        };
        let known = || stop(MESSAGE, "");
        let accepted = || reply(OutcomeKind::Parse, PARSED);
        let stopped = |replies: &[Reply]| match judge("1.0", &case, replies) {
            Verdict::Stopped => true,
            Verdict::Differ => false,
            verdict => panic!("{verdict:?}"),
        };
        assert!(stopped(&[known(), accepted()]));
        assert!(stopped(&[accepted(), known()]));
        assert!(stopped(&[documented("resource"), known()]));
        // A stop excuses no difference between the other readers.
        let failed = || error(&check_failed(0, 1, "x", 0));
        assert!(stopped(&[known(), failed(), failed()]));
        assert!(!stopped(&[known(), failed(), accepted()]));
        for other in [
            || {
                let document = r#"{"iris":"1.0","stop":{"kind":"io","message":"m"}}"#;
                (MESSAGE, document, true)
            },
            || ("iris-driver: vector\n", "", true),
            || (MESSAGE, "{", true),
            || (MESSAGE, "", false),
        ] {
            let other = || {
                let (stderr, stdout, host_failure) = other();
                Reply {
                    host_failure,
                    ..stop(stderr, stdout)
                }
            };
            assert!(!stopped(&[other(), accepted()]));
            // A stop of one reader does not excuse a crash of the other.
            assert!(!stopped(&[other(), known()]));
        }
    }

    #[test]
    fn a_nesting_stop_needs_a_stop_of_the_other_reader() {
        let case = case(&[]);
        let stop = |message: &str| Reply {
            stderr: format!("iris-driver: {message}\n").into(),
            stdout: Vec::new(),
            outcome: Err("host failure".into()),
            host_failure: true,
            ..reply(OutcomeKind::Parse, PARSED)
        };
        let accepted = || reply(OutcomeKind::Parse, PARSED);
        let rust = || stop("r.iris:1:9: readers and expressions are nested too deeply");
        let cpp = || stop("the reader spec nests too deeply");
        let expansion = || stop("the reader spec expands to too many fields");
        let stopped = |replies: &[Reply]| matches!(judge("1.0", &case, replies), Verdict::Stopped);
        for nesting in [&rust as &dyn Fn() -> Reply, &cpp] {
            assert!(!stopped(&[nesting(), accepted()]));
            assert!(!stopped(&[accepted(), nesting()]));
            assert!(stopped(&[nesting(), expansion()]));
        }
        assert!(stopped(&[rust(), cpp()]));
    }
}
