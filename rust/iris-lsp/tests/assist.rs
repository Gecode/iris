//! Hover, completion and inlay hints on Iris 1.0 reader specs.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionTextEdit, Hover, HoverContents, InlayHint,
    InlayHintLabel, InsertTextFormat, MarkupKind, Position, Range, Uri,
};
use serde_json::{Value, json};
use support::{Client, file_uri, position, word};

const JOBS: &str = "param m: 1.. = 2
type Step = { machine: 0..<m, duration: 0.. }
n: 1..
jobs: [n] line {
  steps: [m] Step
}
let total = sum(flatten(jobs.steps.duration))
check all(j in jobs: j.steps[0].machine >= 0) \"first machine\"
type Kind = choice { \"a\" => a { x: int }, \"b\" => b {} }
kind: Kind
check kind is a \"kind\"
";

fn params(uri: &Uri, at: Position) -> Value {
    json!({"textDocument": {"uri": uri}, "position": at})
}

fn hover(client: &mut Client, uri: &Uri, at: Position) -> Option<Hover> {
    serde_json::from_value(
        client
            .request("textDocument/hover", params(uri, at))
            .response_result
            .unwrap(),
    )
    .unwrap()
}

fn hover_text(hover: Hover, kind: MarkupKind) -> String {
    let HoverContents::Markup(markup) = hover.contents else {
        panic!("expected markup")
    };
    assert_eq!(markup.kind, kind);
    markup.value
}

fn completion(client: &mut Client, uri: &Uri, at: Position) -> Vec<CompletionItem> {
    serde_json::from_value(
        client
            .request("textDocument/completion", params(uri, at))
            .response_result
            .unwrap(),
    )
    .unwrap()
}

fn labels(items: &[CompletionItem]) -> Vec<&str> {
    items.iter().map(|item| item.label.as_str()).collect()
}

fn hints(client: &mut Client, uri: &Uri, range: Range) -> Vec<InlayHint> {
    serde_json::from_value(
        client
            .request(
                "textDocument/inlayHint",
                json!({"textDocument": {"uri": uri}, "range": range}),
            )
            .response_result
            .unwrap(),
    )
    .unwrap()
}

fn label(hint: &InlayHint) -> &str {
    let InlayHintLabel::String(label) = &hint.label else {
        panic!("expected a string label")
    };
    label
}

fn open(client: &mut Client, uri: &Uri, source: &str) {
    client.open(uri, 1, source);
    let diagnostics = client.diagnostics(uri, Some(1)).diagnostics;
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

/// The position just after the first occurrence of `text` in `source`.
fn after(source: &str, text: &str) -> Position {
    position(source, source.find(text).unwrap() + text.len(), false)
}

#[test]
fn hover_describes_names_with_their_shapes_and_documents_builtins() {
    for markdown in [false, true] {
        let mut client = Client::new(if markdown {
            json!({"textDocument": {"hover": {"contentFormat": ["markdown"]}}})
        } else {
            json!({})
        });
        let kind = if markdown {
            MarkupKind::Markdown
        } else {
            MarkupKind::PlainText
        };
        let uri: Uri = "untitled:hover".parse().unwrap();
        open(&mut client, &uri, JOBS);
        let code = |text: &str| {
            if markdown {
                format!("`{text}`")
            } else {
                text.into()
            }
        };
        for (name, nth, expected) in [
            (
                "Step",
                1,
                format!(
                    "named reader {}",
                    code("Step: { machine: int, duration: int }")
                ),
            ),
            ("duration", 1, format!("field {}", code("duration: int"))),
            ("total", 0, format!("local value {}", code("total: int"))),
            ("m", 2, format!("parameter {}", code("m: int"))),
            (
                "j",
                1,
                format!(
                    "binder {}",
                    code("j: { steps: [{ machine: int, duration: int }] }")
                ),
            ),
            ("a", 2, format!("choice tag {}", code("a: { x: int }"))),
        ] {
            let range = word(JOBS, name, nth, false);
            let hover = hover(&mut client, &uri, range.start).unwrap();
            assert_eq!(hover.range, Some(range));
            assert_eq!(hover_text(hover, kind.clone()), expected);
        }
        // Built-in readers, functions and keywords link to the Specification.
        for (word_text, nth) in [("sum", 0), ("flatten", 0), ("check", 0), ("line", 0)] {
            let range = word(JOBS, word_text, nth, false);
            let hover = hover(&mut client, &uri, range.start).unwrap();
            assert_eq!(hover.range, Some(range));
            let text = hover_text(hover, kind.clone());
            assert!(
                text.contains("https://iris.gecode.dev/specification/1.0/"),
                "{text}"
            );
        }
        // Strings, numbers and whitespace have no hover.
        for at in [
            after(JOBS, "\"first "),
            after(JOBS, "1."),
            after(JOBS, "n:"),
        ] {
            assert!(hover(&mut client, &uri, at).is_none(), "{at:?}");
        }
        client.shutdown();
    }
}

#[test]
fn completion_offers_what_the_cursor_position_accepts() {
    let mut client = Client::new(json!({}));
    let capabilities = serde_json::to_value(&client.initialization.capabilities).unwrap();
    assert_eq!(
        capabilities["completionProvider"]["triggerCharacters"],
        json!(["."])
    );
    let uri: Uri = "untitled:complete".parse().unwrap();
    let source = format!("{JOBS}\nrows: [n] line {{\n  v: int\n}}\n");
    open(&mut client, &uri, &source);
    // A new statement at the top level, and inside a block.
    let top = labels(&completion(
        &mut client,
        &uri,
        position(&source, source.len(), false),
    ))
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    for expected in ["check", "let", "param", "type", "instances", "comment"] {
        assert!(
            top.iter().any(|label| label == expected),
            "{expected} {top:?}"
        );
    }
    let inside = completion(&mut client, &uri, after(&source, "line {\n  "));
    let inside = labels(&inside);
    assert!(
        inside.contains(&"check") && !inside.contains(&"comment"),
        "{inside:?}"
    );
    // A reader after a field's colon: built-in and named readers.
    let readers = completion(&mut client, &uri, after(&source, "  steps: [m] "));
    let readers = labels(&readers);
    for expected in ["Step", "int", "line", "word", "choice"] {
        assert!(readers.contains(&expected), "{expected} {readers:?}");
    }
    // A named reader is visible after its definition, and values are not readers.
    assert!(
        !readers.contains(&"Kind") && !readers.contains(&"total"),
        "{readers:?}"
    );
    // An expression: visible names, functions and literals.
    let values = completion(&mut client, &uri, after(&source, "check all("));
    let values = labels(&values);
    for expected in ["m", "n", "jobs", "total", "sum", "size", "true"] {
        assert!(values.contains(&expected), "{expected} {values:?}");
    }
    assert!(!values.contains(&"Step") && !values.contains(&"check"));
    // Fields after a dot, through the array of a binder and an index.
    let fields = completion(&mut client, &uri, after(&source, "j."));
    assert_eq!(labels(&fields), ["steps"]);
    assert_eq!(fields[0].kind, Some(CompletionItemKind::FIELD));
    let fields = completion(&mut client, &uri, after(&source, "steps[0]."));
    assert_eq!(labels(&fields), ["machine", "duration"]);
    // Tags after `is`.
    let tags = completion(&mut client, &uri, after(&source, "kind is "));
    assert_eq!(labels(&tags), ["a", "b"]);
    // The typed prefix filters, and the edit replaces the word so far.
    let at = after(&source, "steps[0].mach");
    let items = completion(&mut client, &uri, at);
    assert_eq!(labels(&items), ["machine"]);
    let Some(CompletionTextEdit::Edit(edit)) = &items[0].text_edit else {
        panic!("expected a text edit")
    };
    assert_eq!(
        edit.range,
        Range::new(Position::new(at.line, at.character - 4), at)
    );
    // Strings and comments complete nothing.
    assert!(completion(&mut client, &uri, after(&source, "\"first ")).is_empty());
    client.shutdown();
}

#[test]
fn function_snippets_need_snippet_support() {
    for snippets in [false, true] {
        let mut client = Client::new(json!({"textDocument": {"completion": {
            "completionItem": {"snippetSupport": snippets}
        }}}));
        let uri: Uri = "untitled:snippets".parse().unwrap();
        let source = "values: [0..] int\nlet count = s";
        client.open(&uri, 1, source);
        // The unfinished name is the buffer's one error.
        assert_eq!(client.diagnostics(&uri, Some(1)).diagnostics.len(), 1);
        let items = completion(&mut client, &uri, position(source, source.len(), false));
        let size = items.iter().find(|item| item.label == "size").unwrap();
        let Some(CompletionTextEdit::Edit(edit)) = &size.text_edit else {
            panic!("expected a text edit")
        };
        if snippets {
            assert_eq!(size.insert_text_format, Some(InsertTextFormat::SNIPPET));
            assert_eq!(edit.new_text, "size(${1})$0");
        } else {
            assert_eq!(size.insert_text_format, Some(InsertTextFormat::PLAIN_TEXT));
            assert_eq!(edit.new_text, "size");
        }
        client.shutdown();
    }
}

#[test]
fn inlay_hints_show_unspelled_shapes_merged_with_sample_hints() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("input"), "3 1 2\n").unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    let source = "# iris: sample input\nvalues: line [] int\nlet count = size(values)\ntotal = sum(values)\ncheck all(v in values: v >= 0) \"negative\"\n";
    client.open(&uri, 1, source);
    assert!(client.diagnostics(&uri, Some(1)).diagnostics.is_empty());
    let whole = Range::new(Position::new(0, 0), position(source, source.len(), false));
    let found = hints(&mut client, &uri, whole);
    let found: Vec<_> = found
        .iter()
        .map(|hint| (hint.position, label(hint).to_owned()))
        .collect();
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!(found[0].0, Position::new(0, 20));
    assert!(found[0].1.contains("2 fields"), "{found:?}");
    assert_eq!(
        found[1..],
        [
            (word(source, "count", 0, false).end, ": int".to_owned()),
            (word(source, "total", 0, false).end, ": int".to_owned()),
            (word(source, "v", 0, false).end, ": int".to_owned()),
        ]
    );
    // A range selects the hints whose names end inside it.
    let line = Range::new(Position::new(2, 0), Position::new(2, 30));
    assert_eq!(hints(&mut client, &uri, line).len(), 1);
    client.shutdown();
}
