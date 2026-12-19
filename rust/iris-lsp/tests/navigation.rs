//! Definitions, references and rename across reused readers, locals,
//! parameters, binders, tags and projected fields.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{
    Location, OneOf, Position, Range, TextDocumentContentChangeEvent, TextEdit, Uri, WorkspaceEdit,
};
use serde_json::{Value, json};
use support::{Client, word, words};

/// A job shop whose steps reuse one named reader, with a parameter, a
/// local, a binder and a choice.
const JOBS: &str = "param m: 1.. = 2
type Step = { machine: 0..<m, duration: 0.. }
n: 1..
jobs: [n] line {
  steps: [m] Step
}
let total = sum(flatten(jobs.steps.duration))
check total >= 0 \"total\"
check all(j in jobs: j.steps[0].machine >= 0) \"first machine\"
type Kind = choice { \"a\" => a { x: int }, \"b\" => b {} }
kind: Kind
check kind is a \"kind\"
";

/// The job shop with non-ASCII strings before the uses of its names on the
/// same lines, so UTF-8 and UTF-16 columns of those uses differ.
const SHOP: &str = "param m: 1.. = 2
type Step = { expect \"é😀\", machine: 0..<m, duration: 0.. }
n: 1..
jobs: [n] line { expect \"é😀\", steps: [m] Step }
check \"é😀\" != \"\" && sum(flatten(jobs.steps.duration)) >= 0 \"total\"
check \"é😀\" != \"\" && all(j in jobs: j.steps[0].machine >= 0) \"first machine\"
";

fn params(uri: &Uri, position: Position) -> Value {
    json!({"textDocument": {"uri": uri}, "position": position})
}

fn definitions(client: &mut Client, uri: &Uri, position: Position) -> Vec<Range> {
    let response = client.request("textDocument/definition", params(uri, position));
    let locations: Vec<Location> =
        serde_json::from_value(response.response_result.unwrap()).unwrap();
    locations
        .into_iter()
        .map(|location| {
            assert_eq!(location.uri, *uri);
            location.range
        })
        .collect()
}

fn references(
    client: &mut Client,
    uri: &Uri,
    position: Position,
    include_declaration: bool,
) -> Vec<Range> {
    let mut params = params(uri, position);
    params["context"] = json!({"includeDeclaration": include_declaration});
    let locations: Vec<Location> = serde_json::from_value(
        client
            .request("textDocument/references", params)
            .response_result
            .unwrap(),
    )
    .unwrap();
    locations
        .into_iter()
        .map(|location| location.range)
        .collect()
}

fn rename_params(uri: &Uri, position: Position, new_name: &str) -> Value {
    let mut params = params(uri, position);
    params["newName"] = json!(new_name);
    params
}

fn rename(client: &mut Client, uri: &Uri, position: Position, new_name: &str) -> Vec<TextEdit> {
    let edit: WorkspaceEdit = serde_json::from_value(
        client
            .request(
                "textDocument/rename",
                rename_params(uri, position, new_name),
            )
            .response_result
            .unwrap(),
    )
    .unwrap();
    assert_eq!(edit.changes.as_ref().unwrap().len(), 1);
    let mut edits = edit.changes.unwrap().remove(uri).unwrap();
    edits.sort_by_key(|edit| (edit.range.start.line, edit.range.start.character));
    edits
}

fn rename_error(client: &mut Client, uri: &Uri, position: Position, new_name: &str) -> i32 {
    client
        .request(
            "textDocument/rename",
            rename_params(uri, position, new_name),
        )
        .response_result
        .unwrap_err()
        .code
}

fn assert_edits(edits: &[TextEdit], expected: &[Range], new_name: &str) {
    assert_eq!(
        edits.iter().map(|edit| edit.range).collect::<Vec<_>>(),
        expected
    );
    assert!(edits.iter().all(|edit| edit.new_text == new_name));
}

fn open(client: &mut Client, uri: &Uri, source: &str) {
    client.open(uri, 1, source);
    let diagnostics = client.diagnostics(uri, Some(1)).diagnostics;
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

fn replace(text: &str) -> TextDocumentContentChangeEvent {
    TextDocumentContentChangeEvent {
        range: None,
        range_length: None,
        text: text.into(),
    }
}

#[test]
fn navigation_follows_reused_readers_locals_binders_and_projections() {
    let mut client = Client::new(json!({}));
    let capabilities = &client.initialization.capabilities;
    assert_eq!(capabilities.definition_provider, Some(OneOf::Left(true)));
    assert_eq!(capabilities.references_provider, Some(OneOf::Left(true)));
    let rename = serde_json::to_value(capabilities.rename_provider.as_ref().unwrap()).unwrap();
    assert_eq!(rename["prepareProvider"], true);
    let uri: Uri = "untitled:jobs".parse().unwrap();
    open(&mut client, &uri, JOBS);
    let at = |name: &str, nth: usize| word(JOBS, name, nth, false);
    for (name, uses) in [
        // The parameter, in the named reader and in a count.
        ("m", vec![1, 2]),
        // The named reader at its one use.
        ("Step", vec![1]),
        // Fields of the reused reader, through a projection and a binder.
        ("duration", vec![1]),
        ("machine", vec![1]),
        ("steps", vec![1, 2]),
        ("jobs", vec![1, 2]),
        ("total", vec![1]),
        ("j", vec![1]),
        ("kind", vec![1]),
        ("Kind", vec![1]),
    ] {
        let declaration = at(name, 0);
        for nth in &uses {
            assert_eq!(
                definitions(&mut client, &uri, at(name, *nth).start),
                vec![declaration],
                "{name} {nth}"
            );
        }
        let mut with_declaration = vec![declaration];
        with_declaration.extend(uses.iter().map(|nth| at(name, *nth)));
        assert_eq!(
            references(&mut client, &uri, declaration.start, true),
            with_declaration,
            "{name}"
        );
        assert_eq!(
            references(&mut client, &uri, at(name, uses[0]).start, false),
            with_declaration[1..],
            "{name}"
        );
    }
    // The tag after `is` stands for the choice's arm.
    assert_eq!(
        definitions(&mut client, &uri, at("a", 2).start),
        vec![at("a", 1)]
    );
    client.shutdown();
}

#[test]
fn rename_edits_every_use_of_a_reused_field_and_reader() {
    for utf8 in [false, true] {
        let mut client = Client::new(json!({"general": {"positionEncodings": [
            if utf8 { "utf-8" } else { "utf-16" }
        ]}}));
        let uri: Uri = "untitled:rename".parse().unwrap();
        let source = SHOP;
        open(&mut client, &uri, source);
        let duration = word(source, "duration", 1, utf8);
        assert_ne!(duration, word(source, "duration", 1, !utf8));
        let prepared: Range = serde_json::from_value(
            client
                .request("textDocument/prepareRename", params(&uri, duration.start))
                .response_result
                .unwrap(),
        )
        .unwrap();
        assert_eq!(prepared, duration);
        for (name, nth, new_name) in [
            ("duration", 1, "time"),
            ("Step", 0, "Task"),
            ("j", 1, "job"),
            ("m", 0, "machines"),
        ] {
            let edits = rename(
                &mut client,
                &uri,
                word(source, name, nth, utf8).start,
                new_name,
            );
            assert_ne!(words(source, name, utf8), words(source, name, !utf8));
            assert_edits(&edits, &words(source, name, utf8), new_name);
        }
        client.shutdown();
    }
}

#[test]
fn rename_is_refused_for_clashes_invalid_names_and_broken_buffers() {
    let mut client = Client::new(json!({}));
    let uri: Uri = "untitled:refusals".parse().unwrap();
    open(&mut client, &uri, JOBS);
    let total = word(JOBS, "total", 0, false).start;
    // Invalid identifiers are parameter errors.
    for name in ["", "1x", "a-b", "é"] {
        assert_eq!(
            rename_error(&mut client, &uri, total, name),
            -32602,
            "{name}"
        );
    }
    // A clash with another name, or a keyword, changes what the spec means.
    for name in ["n", "jobs", "m", "check"] {
        assert_eq!(
            rename_error(&mut client, &uri, total, name),
            -32803,
            "{name}"
        );
    }
    // Off a name there is nothing to rename or navigate.
    let keyword = Position::new(0, 1);
    assert_eq!(
        client
            .request("textDocument/prepareRename", params(&uri, keyword))
            .response_result
            .unwrap(),
        Value::Null
    );
    assert!(definitions(&mut client, &uri, keyword).is_empty());
    assert!(references(&mut client, &uri, keyword, true).is_empty());
    // A broken buffer navigates through its repaired index, which cannot
    // vouch for a rename.
    let broken = JOBS.replace("check total >= 0", "check total >= missing");
    client.change(&uri, 2, vec![replace(&broken)]);
    let j = word(&broken, "j", 1, false);
    assert_eq!(
        definitions(&mut client, &uri, j.start),
        vec![word(&broken, "j", 0, false)]
    );
    assert_eq!(rename_error(&mut client, &uri, j.start, "job"), -32803);
    client.shutdown();
}

#[test]
fn shadowing_fields_and_binders_rename_separately() {
    let mut client = Client::new(json!({}));
    let uri: Uri = "untitled:scopes".parse().unwrap();
    let source = "x: int
rows: [2] line { x: int, y: 0..x }
let z = x + 1
check all(x in rows: x.y >= 0) \"rows\"
";
    open(&mut client, &uri, source);
    let x = words(source, "x", false);
    assert_eq!(x.len(), 6);
    // The field of each row shadows the outer field inside its record.
    assert_eq!(definitions(&mut client, &uri, x[2].start), vec![x[1]]);
    assert_eq!(definitions(&mut client, &uri, x[3].start), vec![x[0]]);
    assert_eq!(definitions(&mut client, &uri, x[5].start), vec![x[4]]);
    let edits = rename(&mut client, &uri, x[0].start, "outer");
    assert_edits(&edits, &[x[0], x[3]], "outer");
    let edits = rename(&mut client, &uri, x[5].start, "row");
    assert_edits(&edits, &[x[4], x[5]], "row");
    client.shutdown();
}

#[test]
fn requests_use_the_latest_text_and_validate_document_identity() {
    let mut client = Client::new(json!({}));
    let uri: Uri = "untitled:latest".parse().unwrap();
    for method in ["textDocument/definition", "textDocument/references"] {
        let mut request = params(&uri, Position::new(0, 0));
        request["context"] = json!({"includeDeclaration": true});
        assert_eq!(
            client
                .request(method, request)
                .response_result
                .unwrap_err()
                .code,
            -32602
        );
    }
    open(&mut client, &uri, "x: int\nlet y = x");
    // Before the debounce runs, requests already see the edit.
    client.change(
        &uri,
        2,
        vec![TextDocumentContentChangeEvent {
            range: Some(Range::new(Position::new(0, 0), Position::new(0, 0))),
            range_length: None,
            text: "\n".into(),
        }],
    );
    assert_eq!(
        definitions(&mut client, &uri, Position::new(2, 8)),
        vec![Range::new(Position::new(1, 0), Position::new(1, 1))]
    );
    // A position past the last line is a parameter error.
    assert_eq!(
        client
            .request("textDocument/definition", params(&uri, Position::new(9, 0)))
            .response_result
            .unwrap_err()
            .code,
        -32602
    );
    assert!(client.diagnostics(&uri, Some(2)).diagnostics.is_empty());
    client.shutdown();
}
