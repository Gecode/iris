//! The differences between readers of Iris 1.0 that the open questions leave
//! to them. A rule excuses one narrow kind of difference and cites the entry
//! of `docs/1.0-open-questions.md` that leaves it open; every other
//! difference fails the run. When a question is settled its rule goes away
//! with its entry, so that a reader which does not follow the answer fails.
//! A difference that the Specification decides has no rule: it is a bug in a
//! reader.

use super::{GeneratedCase, Reply};
use crate::canonical::{OutcomeKind, draft::decode_stop};

/// A difference that an open question allows.
#[derive(Debug)]
pub(super) struct Rule {
    pub(super) name: &'static str,
    /// The heading in `docs/1.0-open-questions.md` that leaves it open
    pub(super) question: &'static str,
    allows: fn(&GeneratedCase, &Reply, &Reply) -> bool,
}

/// Every rule, in the order in which they are tried.
pub(super) const RULES: [Rule; 1] = [Rule {
    name: "exponent-digits",
    question: "## Differences that need no rule",
    allows: exponent_digits,
}];

/// The rule that allows the difference between `left` and `right`.
pub(super) fn excuse(case: &GeneratedCase, left: &Reply, right: &Reply) -> Option<&'static Rule> {
    static ALL: &[Rule] = &RULES;
    ALL.iter().find(|rule| (rule.allows)(case, left, right))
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
    use crate::canonical::Outcome;
    use crate::differential::{Strategy, Verdict, judge};
    use serde_json::{Value, json};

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

    fn check_failed() -> Value {
        json!({
            "iris": "1.0", "code": "E-CHECK-FAILED", "class": "check", "message": "m",
            "spec_span": {"origin": null, "start": 0, "end": 1, "line": 1, "column": 1},
            "input_span": null, "path": ["x"], "instance": null, "context": [],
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
        let failed = || error(&check_failed());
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
