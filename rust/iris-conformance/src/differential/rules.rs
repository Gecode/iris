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
pub(super) const RULES: [Rule; 5] = [
    Rule {
        name: "record-start",
        question: "### 3. Where does a record start?",
        allows: record_start,
    },
    Rule {
        name: "library-name",
        question: "### 4. Which names may a library have?",
        allows: |case, left, right| {
            left.outcome.is_ok()
                && right.outcome.is_ok()
                && library_name_rejected(case, left) != library_name_rejected(case, right)
        },
    },
    Rule {
        name: "library-order",
        question: "### 5. Which comes first, an invalid library or an error in the reader spec?",
        allows: library_order,
    },
    Rule {
        name: "exponent-digits",
        question: "## Differences that need no rule",
        allows: exponent_digits,
    },
    Rule {
        name: "resource-stop",
        question: "## Differences that need no rule",
        allows: |_, left, right| {
            // The readers have one maximum of nesting, so that a stop at it
            // needs a stop of the other reader too.
            let nested = |reply: &Reply| stop(reply) == Some(Stop::Nesting);
            match (stop(left), stop(right)) {
                (Some(_), Some(_)) => true,
                (Some(_), None) => !nested(left) && right.outcome.is_ok(),
                (None, Some(_)) => !nested(right) && left.outcome.is_ok(),
                (None, None) => false,
            }
        },
    },
];

/// The rule that allows the difference between `left` and `right`.
pub(super) fn excuse(case: &GeneratedCase, left: &Reply, right: &Reply) -> Option<&'static Rule> {
    static ALL: &[Rule] = &RULES;
    ALL.iter().find(|rule| (rule.allows)(case, left, right))
}

/// Failed checks, reported or in a catalog, that are equal except for where
/// witnesses without a token start: both readers give a zero-width span, at
/// different places.
fn record_start(_: &GeneratedCase, left: &Reply, right: &Reply) -> bool {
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
            .all(|(left, right)| same_check_but_record_start(left, right))
}

fn same_check_but_record_start(left: &Value, right: &Value) -> bool {
    let (Some(left), Some(right)) = (left.as_object(), right.as_object()) else {
        return false;
    };
    left.get("code").and_then(Value::as_str) == Some("E-CHECK-FAILED")
        && left.len() == right.len()
        && left.iter().all(|(name, left)| {
            let Some(right) = right.get(name) else {
                return false;
            };
            match name.as_str() {
                "input_span" => same_or_zero_width(left, right),
                "context" => same_context(left, right),
                _ => left == right,
            }
        })
}

fn same_context(left: &Value, right: &Value) -> bool {
    let (Some(left), Some(right)) = (left.as_array(), right.as_array()) else {
        return false;
    };
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left["path"] == right["path"]
                && same_or_zero_width(&left["input_span"], &right["input_span"])
        })
}

fn same_or_zero_width(left: &Value, right: &Value) -> bool {
    let zero_width = |span: &Value| span["start"].is_u64() && span["start"] == span["end"];
    left == right || (zero_width(left) && zero_width(right))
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

/// Whether `reply` rejects the first library of `case` whose name is a
/// reserved word or `_`. A reader that accepts such names can still reject a
/// later library, which declares the same name again.
fn library_name_rejected(case: &GeneratedCase, reply: &Reply) -> bool {
    let first = case.libraries.iter().position(|library| {
        declared_name(library).is_some_and(|(_, name)| RESERVED.contains(&name))
    });
    first.is_some() && first == rejected_library(case, reply)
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
    let origin = reply.origins.first().and_then(Option::as_deref);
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
enum Stop {
    /// The maximum of nesting, which the readers share.
    Nesting,
    /// A maximum of work or of expansion, which is a reader's own.
    Own,
}

/// What the readers say when a maximum stops them. A host failure with any
/// other message is a failure of the run.
const RESOURCE_STOPS: [(&str, Stop); 6] = [
    // Rust
    ("host resource limit exhausted", Stop::Own),
    ("nested too deeply", Stop::Nesting),
    // C++
    ("maximum of work", Stop::Own),
    ("the reader spec nests too deeply", Stop::Nesting),
    ("the reader spec expands to too many fields", Stop::Own),
    ("a matrix dimension exceeds the address space", Stop::Own),
];

/// The stop at a maximum of the reader that `reply` is, which is not a
/// language error and has at most the document of a resource stop.
fn stop(reply: &Reply) -> Option<Stop> {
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
    use crate::differential::Strategy;
    use serde_json::json;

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
        let blank = case(&["library _\n"]);
        assert_eq!(
            excused(&blank, &rejected(8, 9, None), &accepted),
            Some("library-name")
        );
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
        let case = case(&[]);
        let stop = |stderr: &str, stdout: &str| Reply {
            stderr: stderr.into(),
            stdout: stdout.into(),
            outcome: Err("host failure".into()),
            host_failure: true,
            ..reply(OutcomeKind::Parse, PARSED)
        };
        let accepted = reply(OutcomeKind::Parse, PARSED);
        let known = stop("iris-driver: host resource limit exhausted\n", "");
        assert_eq!(excused(&case, &known, &accepted), Some("resource-stop"));
        let documented = |kind: &str| {
            let document = json!({"iris": "1.0", "stop": {"kind": kind, "message": "m"}});
            stop(
                "iris-driver: host resource limit exhausted\n",
                &document.to_string(),
            )
        };
        assert_eq!(
            excused(&case, &documented("resource"), &known),
            Some("resource-stop")
        );
        for other in [
            documented("io"),
            stop("iris-driver: vector\n", ""),
            stop("iris-driver: host resource limit exhausted\n", "{"),
            Reply {
                host_failure: false,
                ..stop("iris-driver: host resource limit exhausted\n", "")
            },
        ] {
            assert_eq!(excused(&case, &other, &accepted), None);
            // A stop of one reader does not excuse a crash of the other.
            assert_eq!(excused(&case, &other, &known), None);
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
        let accepted = reply(OutcomeKind::Parse, PARSED);
        let rust = stop("r.iris:1:9: readers and expressions are nested too deeply");
        let cpp = stop("the reader spec nests too deeply");
        let expansion = stop("the reader spec expands to too many fields");
        for nesting in [&rust, &cpp] {
            assert_eq!(excused(&case, nesting, &accepted), None);
            assert_eq!(excused(&case, &accepted, nesting), None);
            assert_eq!(excused(&case, nesting, &expansion), Some("resource-stop"));
        }
        assert_eq!(excused(&case, &rust, &cpp), Some("resource-stop"));
    }
}
