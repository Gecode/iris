//! The original checker diagnostic of a buffer, through opens, edits,
//! fixes and closes, in both position encodings.
mod support;

use lsp_server::Notification;
use lsp_types::{
    Diagnostic, DiagnosticSeverity, NumberOrString, Position, PositionEncodingKind,
    PublishDiagnosticsParams, Range, TextDocumentContentChangeEvent, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use support::{Client, position};

fn client() -> Client {
    Client::new(
        json!({"textDocument": {"publishDiagnostics": {"versionSupport": true, "codeDescriptionSupport": true}}}),
    )
}

fn edit(start: u32, end: u32, text: &str) -> TextDocumentContentChangeEvent {
    TextDocumentContentChangeEvent {
        range: Some(Range::new(Position::new(0, start), Position::new(0, end))),
        range_length: None,
        text: text.into(),
    }
}

fn replace(text: &str) -> TextDocumentContentChangeEvent {
    TextDocumentContentChangeEvent {
        range: None,
        range_length: None,
        text: text.into(),
    }
}

fn only_error(params: &PublishDiagnosticsParams, code: &str) -> Diagnostic {
    assert_eq!(params.diagnostics.len(), 1, "{params:?}");
    let diagnostic = &params.diagnostics[0];
    assert_eq!(diagnostic.code, Some(NumberOrString::String(code.into())));
    assert_eq!(diagnostic.source.as_deref(), Some("iris"));
    assert_eq!(diagnostic.severity, Some(DiagnosticSeverity::ERROR));
    assert!(!diagnostic.message.is_empty());
    let href = format!(
        "https://iris.gecode.dev/specification/1.0/errors/#{}",
        code.to_ascii_lowercase()
    );
    assert_eq!(
        diagnostic.code_description.as_ref().unwrap().href.as_str(),
        href
    );
    // Check the wire spelling as well as the typed value.
    assert_eq!(
        serde_json::to_value(diagnostic).unwrap()["codeDescription"]["href"],
        href
    );
    diagnostic.clone()
}

#[test]
fn diagnostics_follow_open_change_fix_and_close() {
    let mut client = client();
    assert_eq!(
        client.initialization.capabilities.position_encoding,
        Some(PositionEncodingKind::UTF16)
    );
    let Some(TextDocumentSyncCapability::Options(sync)) =
        &client.initialization.capabilities.text_document_sync
    else {
        panic!("missing synchronization capabilities")
    };
    assert_eq!(sync.open_close, Some(true));
    assert_eq!(sync.change, Some(TextDocumentSyncKind::INCREMENTAL));
    let uri = "untitled:lifecycle".parse().unwrap();
    client.open(&uri, 1, "x:");
    let error = only_error(&client.diagnostics(&uri, Some(1)), "E-SOURCE-SYNTAX");
    assert_eq!(
        error.range,
        Range::new(Position::new(0, 2), Position::new(0, 2))
    );
    client.change(&uri, 2, vec![edit(2, 2, " unknown")]);
    let error = only_error(&client.diagnostics(&uri, Some(2)), "E-SOURCE-NAME");
    assert_eq!(
        error.range,
        Range::new(Position::new(0, 3), Position::new(0, 10))
    );
    client.change(&uri, 4, vec![edit(3, 10, "int")]);
    assert!(client.diagnostics(&uri, Some(4)).diagnostics.is_empty());
    client.close(&uri);
    let clear = client.diagnostics(&uri, None);
    assert!(clear.diagnostics.is_empty());
    assert!(
        serde_json::to_value(clear)
            .unwrap()
            .get("version")
            .is_none()
    );
    client.shutdown();
}

#[test]
fn unicode_ranges_and_ordered_edits_use_the_negotiated_encoding() {
    // `let s = "é😀" @`: the emoji and the `@` in UTF-16 and UTF-8 units.
    for (capabilities, encoding, emoji_start, emoji_end, at) in [
        (json!({}), PositionEncodingKind::UTF16, 10, 12, 14),
        (
            json!({"general": {"positionEncodings": ["utf-16", "utf-8"]}}),
            PositionEncodingKind::UTF8,
            11,
            15,
            17,
        ),
    ] {
        let mut client = Client::new(capabilities);
        assert_eq!(
            client.initialization.capabilities.position_encoding,
            Some(encoding)
        );
        let uri = "untitled:unicode".parse().unwrap();
        client.open(&uri, 1, "let s = \"é😀\" @");
        let error = only_error(&client.diagnostics(&uri, Some(1)), "E-SOURCE-CHARACTER");
        assert_eq!(
            error.range,
            Range::new(Position::new(0, at), Position::new(0, at + 1))
        );
        // Replacing the emoji shifts the second edit's range in this same batch.
        let shifted = at - (emoji_end - emoji_start) + 1;
        client.change(
            &uri,
            2,
            vec![
                edit(emoji_start, emoji_end, "q"),
                edit(shifted, shifted + 1, ""),
            ],
        );
        assert!(client.diagnostics(&uri, Some(2)).diagnostics.is_empty());
        client.change(&uri, 3, vec![replace("x: unknown")]);
        only_error(&client.diagnostics(&uri, Some(3)), "E-SOURCE-NAME");
        client.shutdown();
    }
}

#[test]
fn invalid_batches_and_notification_parameters_preserve_the_buffer() {
    let mut client = client();
    let uri = "untitled:atomic".parse().unwrap();
    client.open(&uri, 1, "let s = \"é😀\" @");
    client.diagnostics(&uri, Some(1));
    // The first edit is valid, but the second splits a UTF-16 surrogate pair.
    client.change(&uri, 2, vec![edit(14, 15, ""), edit(11, 12, "q")]);
    client.send(
        Notification::new(
            "textDocument/didChange".into(),
            json!({"textDocument": {"uri": uri, "version": "bad"}}),
        )
        .into(),
    );
    // Version 2 is still available, and @ is still in the unchanged buffer.
    client.change(&uri, 2, vec![edit(14, 15, "")]);
    assert!(client.diagnostics(&uri, Some(2)).diagnostics.is_empty());
    client.change(&uri, 3, vec![edit(0, 999, "x: int")]);
    assert!(client.diagnostics(&uri, Some(3)).diagnostics.is_empty());
    client.shutdown();
}

#[test]
fn document_versions_deadlines_and_reopens_are_independent() {
    let mut client = client();
    let a = "untitled:a".parse().unwrap();
    let b = "untitled:b".parse().unwrap();
    client.open(&a, 10, "x: int");
    client.open(&b, 1, "x: int");
    assert!(client.diagnostics(&a, Some(10)).diagnostics.is_empty());
    assert!(client.diagnostics(&b, Some(1)).diagnostics.is_empty());
    client.change(&a, 11, vec![replace("x: unknown")]);
    client.change(&a, 10, vec![replace("x: int")]);
    client.change(&a, 11, vec![replace("x: int")]);
    // Keep B changing past A's deadline: other documents must not reset it.
    let until = Instant::now() + Duration::from_millis(300);
    let mut b_version = 1;
    while Instant::now() < until {
        b_version += 1;
        client.change(&b, b_version, vec![replace("x: int")]);
        assert_eq!(
            client
                .request("unsupported", Value::Null)
                .response_result
                .unwrap_err()
                .code,
            -32601
        );
    }
    // One more round trip receives anything the server published before it,
    // so a slow client thread cannot miss A's diagnostics.
    client.request("unsupported", Value::Null);
    assert!(client.pending_diagnostic_count(&a, Some(11)) > 0);
    only_error(&client.diagnostics(&a, Some(11)), "E-SOURCE-NAME");
    client.change(&b, b_version + 1, vec![replace("x: unknown")]);
    client.change(&b, b_version + 2, vec![replace("x: int")]);
    assert!(
        client
            .diagnostics(&b, Some(b_version + 2))
            .diagnostics
            .is_empty()
    );
    client.change(&a, 12, vec![replace("x: int")]);
    client.close(&a);
    assert!(client.diagnostics(&a, None).diagnostics.is_empty());
    let publications_before_close = client.pending_diagnostic_count(&a, Some(12));
    client.open(&a, 1, "x: unknown");
    only_error(&client.diagnostics(&a, Some(1)), "E-SOURCE-NAME");
    // A subsequent debounce interval exercises removal of the old deadline.
    client.change(&b, b_version + 3, vec![replace("x: int")]);
    assert!(
        client
            .diagnostics(&b, Some(b_version + 3))
            .diagnostics
            .is_empty()
    );
    assert_eq!(
        client.pending_diagnostic_count(&a, Some(12)),
        publications_before_close
    );
    client.shutdown();
}

#[test]
fn only_the_first_error_is_shown_at_its_physical_range() {
    let mut client = client();
    let uri = "untitled:ordering".parse().unwrap();
    client.open(&uri, 1, "x: bogus\ny: also_bogus");
    let error = only_error(&client.diagnostics(&uri, Some(1)), "E-SOURCE-NAME");
    assert_eq!(error.range.start.line, 0);
    // A capture's reader keeps its range inside the pattern's string.
    let source = "line \"é😀 {x:bogus}\"";
    client.change(&uri, 2, vec![replace(source)]);
    let error = only_error(&client.diagnostics(&uri, Some(2)), "E-SOURCE-NAME");
    assert_eq!(error.range, support::word(source, "bogus", 0, false));
    client.shutdown();
}

/// A source error's code and byte span.
type ExpectedError = (String, usize, usize);

/// The specs of the 1.0 conformance cases that need no host library, with
/// the source error each one expects, if any.
fn repository_cases() -> Vec<(PathBuf, String, Option<ExpectedError>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/1.0");
    let mut cases = Vec::new();
    let mut pending = vec![root];
    while let Some(directory) = pending.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                pending.push(path);
            }
        }
        let spec = directory.join("spec.iris");
        let Ok(case) = std::fs::read_to_string(directory.join("case.toml")) else {
            continue;
        };
        if case.contains("libraries") {
            continue;
        }
        // Cases with raw spec bytes cannot be an editor's text.
        let Some(source) = std::fs::read(&spec)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
        else {
            continue;
        };
        let expected = std::fs::read(directory.join("error.json"))
            .ok()
            .and_then(|bytes| {
                let error: Value = serde_json::from_slice(&bytes).unwrap();
                (error["class"] == "source").then(|| {
                    let span = &error["spec_span"];
                    (
                        error["code"].as_str().unwrap().to_owned(),
                        span["start"].as_u64().unwrap() as usize,
                        span["end"].as_u64().unwrap() as usize,
                    )
                })
            });
        cases.push((spec, source, expected));
    }
    cases
}

#[test]
fn repository_specs_show_their_original_error_or_none() {
    let cases = repository_cases();
    assert!(cases.len() > 200, "{}", cases.len());
    let mut client = client();
    // Open every case first so that their debounces overlap.
    let uris: Vec<Uri> = (0..cases.len())
        .map(|index| format!("untitled:case-{index}").parse().unwrap())
        .collect();
    for (uri, (_, source, _)) in uris.iter().zip(&cases) {
        client.open(uri, 1, source);
    }
    let mut errors = 0;
    for (uri, (path, source, expected)) in uris.iter().zip(&cases) {
        let published = client.diagnostics(uri, Some(1));
        match expected {
            Some((code, start, end)) => {
                errors += 1;
                let error = only_error(&published, code);
                assert_eq!(
                    error.range,
                    Range::new(
                        position(source, *start, false),
                        position(source, *end, false)
                    ),
                    "{}",
                    path.display()
                );
            }
            None => assert!(
                published.diagnostics.is_empty(),
                "{}: {published:?}",
                path.display()
            ),
        }
    }
    assert!(errors > 30, "{errors}");
    client.shutdown();
}

#[test]
fn lifecycle_errors_are_protocol_errors() {
    let mut client = client();
    assert_eq!(
        client
            .request("shutdown", json!({"unexpected": true}))
            .response_result
            .unwrap_err()
            .code,
        -32602
    );
    // A malformed shutdown must not prevent a subsequent orderly shutdown.
    client.shutdown();
    assert!(
        self::client()
            .exit_without_shutdown()
            .contains("without shutdown")
    );
}

#[test]
fn messages_quote_a_long_spec_token_in_part() {
    let mut client = client();
    let token = "q".repeat(1 << 20);
    let shown = format!("{}...", "q".repeat(100));
    for (index, (source, message)) in [
        (
            format!("{token}\n"),
            format!(
                "expected ':' or '=' after the name '{shown}', which starts no statement, \
                 found the end of the line"
            ),
        ),
        (
            format!("\"{token}\"\n"),
            format!("expected a statement, found \"{shown}\""),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let uri = format!("untitled:long-token-{index}").parse().unwrap();
        client.open(&uri, 1, &source);
        let error = only_error(&client.diagnostics(&uri, Some(1)), "E-SOURCE-SYNTAX");
        assert_eq!(error.message, message);
    }
    client.shutdown();
}
