//! Incomplete edits keep the original diagnostic and exact positions for
//! navigation, and a bad sample points at both the spec and its input,
//! until a correction clears them.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{
    CompletionItem, Diagnostic, Hover, HoverContents, InlayHint, InlayHintLabel, Location,
    NumberOrString, Position, Range, TextDocumentContentChangeEvent, Uri,
};
use serde_json::{Value, json};
use support::{Client, file_uri, position, word};

/// Non-ASCII strings precede the names on their lines, so UTF-8 and
/// UTF-16 columns of those names differ.
const JOBS: &str = "# é😀 shop
param m: 1.. = 2
type Step = { expect \"é😀\", machine: 0..<m, duration: 0.. }
n: 1..
jobs: [n] line { expect \"é😀\", steps: [m] Step }
check \"é😀\" != \"\" && all(j in jobs: j.steps[0].machine >= 0) \"machine\"
";

/// Non-ASCII text that precedes the inserted names on their lines.
const MARK: &str = "\"é😀\" != \"\" && ";

fn client(utf8: bool) -> Client {
    Client::new(json!({"general": {"positionEncodings": [
        if utf8 { "utf-8" } else { "utf-16" }
    ]}}))
}

fn params(uri: &Uri, at: Position) -> Value {
    json!({"textDocument": {"uri": uri}, "position": at})
}

/// An edit that inserts `text` at byte `offset` of `before`.
fn insert(before: &str, offset: usize, text: &str, utf8: bool) -> TextDocumentContentChangeEvent {
    let at = position(before, offset, utf8);
    TextDocumentContentChangeEvent {
        range: Some(Range::new(at, at)),
        range_length: None,
        text: text.into(),
    }
}

/// An edit that replaces the whole of `before` with `after`, as ranges.
fn restore(before: &str, after: &str, utf8: bool) -> TextDocumentContentChangeEvent {
    TextDocumentContentChangeEvent {
        range: Some(Range::new(
            Position::new(0, 0),
            position(before, before.len(), utf8),
        )),
        range_length: None,
        text: after.into(),
    }
}

fn definition(client: &mut Client, uri: &Uri, at: Position) -> Vec<Location> {
    serde_json::from_value(
        client
            .request("textDocument/definition", params(uri, at))
            .response_result
            .unwrap(),
    )
    .unwrap()
}

fn completion(client: &mut Client, uri: &Uri, at: Position) -> Vec<String> {
    let items: Vec<CompletionItem> = serde_json::from_value(
        client
            .request("textDocument/completion", params(uri, at))
            .response_result
            .unwrap(),
    )
    .unwrap();
    items.into_iter().map(|item| item.label).collect()
}

fn hover(client: &mut Client, uri: &Uri, at: Position) -> String {
    let hover: Hover = serde_json::from_value(
        client
            .request("textDocument/hover", params(uri, at))
            .response_result
            .unwrap(),
    )
    .unwrap();
    let HoverContents::Markup(markup) = hover.contents else {
        panic!("expected markup")
    };
    markup.value
}

fn only(diagnostics: Vec<Diagnostic>, code: &str) -> Diagnostic {
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = diagnostics.into_iter().next().unwrap();
    assert_eq!(diagnostic.code, Some(NumberOrString::String(code.into())));
    diagnostic
}

/// Definitions of names on both sides of an edit still land on their
/// declarations in the buffer.
fn assert_names_resolve(client: &mut Client, uri: &Uri, text: &str, utf8: bool) {
    let at = |name: &str, nth: usize| word(text, name, nth, utf8);
    for (name, nth) in [("m", 1), ("Step", 1), ("j", 1), ("machine", 1), ("jobs", 1)] {
        // The name's columns differ between the encodings.
        assert_ne!(
            word(text, name, nth, true).start,
            word(text, name, nth, false).start,
            "{name}"
        );
        let found = definition(client, uri, at(name, nth).start);
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(found[0].range, at(name, 0), "{name}");
        assert_eq!(found[0].uri, *uri);
    }
}

#[test]
fn incomplete_edits_keep_the_original_diagnostic_and_positions() {
    for utf8 in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let uri = file_uri(&dir.path().join("jobs.iris"));
        let mut client = client(utf8);
        client.open(&uri, 1, JOBS);
        assert!(client.diagnostics(&uri, Some(1)).diagnostics.is_empty());

        // An unfinished field access at the end of the buffer.
        let access = format!("{JOBS}check {MARK}jobs.");
        let tail = &access[JOBS.len()..];
        client.change(&uri, 2, vec![insert(JOBS, JOBS.len(), tail, utf8)]);
        assert_names_resolve(&mut client, &uri, &access, utf8);
        let end = position(&access, access.len(), utf8);
        assert_eq!(completion(&mut client, &uri, end), ["steps"]);
        let jobs = word(&access, "jobs", 2, utf8);
        assert_ne!(jobs, word(&access, "jobs", 2, !utf8));
        assert_eq!(
            definition(&mut client, &uri, jobs.start)[0].range,
            word(&access, "jobs", 0, utf8)
        );
        let error = only(
            client.diagnostics(&uri, Some(2)).diagnostics,
            "E-SOURCE-SYNTAX",
        );
        assert_eq!(error.range, Range::new(end, end));
        assert!(error.message.contains("field name"), "{}", error.message);

        // An unclosed block: its names resolve, and the error is the
        // missing brace at the end.
        let block = format!("{JOBS}rows: [n] line {{\n  expect \"é😀\", v: 0..<m");
        client.change(
            &uri,
            3,
            vec![
                restore(&access, JOBS, utf8),
                insert(JOBS, JOBS.len(), &block[JOBS.len()..], utf8),
            ],
        );
        assert_names_resolve(&mut client, &uri, &block, utf8);
        let inner = word(&block, "m", 3, utf8);
        assert_ne!(inner, word(&block, "m", 3, !utf8));
        assert_eq!(
            definition(&mut client, &uri, inner.start)[0].range,
            word(&block, "m", 0, utf8)
        );
        assert!(hover(&mut client, &uri, inner.start).contains("parameter"));
        let values = completion(&mut client, &uri, inner.end);
        assert!(values.contains(&"m".to_owned()), "{values:?}");
        let end = position(&block, block.len(), utf8);
        let error = only(
            client.diagnostics(&uri, Some(3)).diagnostics,
            "E-SOURCE-SYNTAX",
        );
        assert_eq!(error.range, Range::new(end, end));

        // An unterminated string before the names it must not move.
        let before = JOBS.find("jobs:").unwrap();
        let line = format!("check {MARK}n > 0 \"é😀 open\n");
        let string = format!("{}{line}{}", &JOBS[..before], &JOBS[before..]);
        client.change(
            &uri,
            4,
            vec![
                restore(&block, JOBS, utf8),
                insert(JOBS, before, &line, utf8),
            ],
        );
        assert_names_resolve(&mut client, &uri, &string, utf8);
        let error = only(
            client.diagnostics(&uri, Some(4)).diagnostics,
            "E-SOURCE-STRING",
        );
        let open = string.find("\"é😀 open").unwrap();
        assert_ne!(
            position(&string, open, true),
            position(&string, open, false)
        );
        assert_eq!(error.range.start, position(&string, open, utf8));

        // The correction clears the diagnostic.
        client.change(&uri, 5, vec![restore(&string, JOBS, utf8)]);
        assert!(client.diagnostics(&uri, Some(5)).diagnostics.is_empty());
        assert_names_resolve(&mut client, &uri, JOBS, utf8);
        client.shutdown();
    }
}

fn hints(client: &mut Client, uri: &Uri, text: &str, utf8: bool) -> Vec<InlayHint> {
    let whole = Range::new(Position::new(0, 0), position(text, text.len(), utf8));
    serde_json::from_value(
        client
            .request(
                "textDocument/inlayHint",
                json!({"textDocument": {"uri": uri}, "range": whole}),
            )
            .response_result
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn a_bad_sample_points_at_its_spec_span_and_input_until_corrected() {
    for utf8 in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        // The bad machine number follows non-ASCII tokens on its line.
        std::fs::write(dir.path().join("input"), "1\né😀 2 é😀 0 5 é😀 7 6\n").unwrap();
        std::fs::write(dir.path().join("good"), "1\né😀 2 é😀 0 5 é😀 1 6\n").unwrap();
        let uri = file_uri(&dir.path().join("jobs.iris"));
        let input = file_uri(&dir.path().join("input"));
        let mut client = client(utf8);
        // The bound follows a non-ASCII string on its line.
        let spec = "# iris: sample input
n: 1..
jobs: [n] line {
  expect \"é😀\", m: 0..
  steps: [m] { expect \"é😀\", machine: 0..<m, duration: 0.. }
}
";
        client.open(&uri, 1, spec);
        let error = only(
            client.diagnostics(&uri, Some(1)).diagnostics,
            "E-INPUT-BOUNDS",
        );
        // The spec span is the bound the value broke.
        let bound = spec.find("0..<m").unwrap();
        let (start, end) = if utf8 { (41, 46) } else { (38, 43) };
        assert_eq!(
            (position(spec, bound, utf8), position(spec, bound + 5, utf8)),
            (Position::new(4, start), Position::new(4, end))
        );
        assert_eq!(
            error.range,
            Range::new(Position::new(4, start), Position::new(4, end))
        );
        // The message counts bytes, as the command line does.
        assert!(
            error.message.contains("input line 2, column 28"),
            "{}",
            error.message
        );
        // The related location is the token in the sample file, in the
        // client's encoding.
        let related = error.related_information.unwrap();
        assert_eq!(related[0].location.uri, input);
        let (start, end) = if utf8 { (27, 28) } else { (18, 19) };
        assert_eq!(
            related[0].location.range,
            Range::new(Position::new(1, start), Position::new(1, end))
        );
        // A partial edit of the directive is a directive error, not a read.
        let directive = "# iris: sample input".len();
        client.change(
            &uri,
            2,
            vec![TextDocumentContentChangeEvent {
                range: Some(Range::new(
                    Position::new(0, 15),
                    Position::new(0, directive as u32),
                )),
                range_length: None,
                text: String::new(),
            }],
        );
        let partial = client.diagnostics(&uri, Some(2)).diagnostics;
        assert_eq!(partial.len(), 1, "{partial:?}");
        assert_eq!(partial[0].range.start.line, 0);
        // The correction names the good sample: no diagnostics, and a hint
        // with the sample's field count.
        let corrected = spec.replacen("sample input", "sample good", 1);
        client.change(
            &uri,
            3,
            vec![TextDocumentContentChangeEvent {
                range: Some(Range::new(Position::new(0, 0), Position::new(0, 15))),
                range_length: None,
                text: "# iris: sample good".into(),
            }],
        );
        // The directive error clears at once, and the sample read
        // publishes again with its outcome.
        assert!(client.diagnostics(&uri, Some(3)).diagnostics.is_empty());
        assert!(client.diagnostics(&uri, Some(3)).diagnostics.is_empty());
        let found = hints(&mut client, &uri, &corrected, utf8);
        let sample = found
            .iter()
            .find(|hint| hint.position.line == 0)
            .expect("a sample hint");
        let InlayHintLabel::String(label) = &sample.label else {
            panic!("expected a string label")
        };
        assert!(label.contains("2 fields"), "{label}");
        client.shutdown();
    }
}
