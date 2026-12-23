#[allow(dead_code)]
mod support;
use serde_json::json;
use support::{Client, file_uri};

#[test]
fn an_opening_sample_shows_record_data_and_a_field_count() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("input"), "3\n1 0 7\n0\n1 0 9\n").unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    let source = format!(
        "# iris: sample input\n{}",
        include_str!(
            "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
        )
    );
    client.open(&uri, 1, &source);
    assert!(client.diagnostics(&uri, Some(1)).diagnostics.is_empty());
    let hover: lsp_types::Hover = serde_json::from_value(
        client
            .request(
                "textDocument/hover",
                json!({
                    "textDocument":{"uri":uri},"position":{"line":0,"character":4}
                }),
            )
            .response_result
            .unwrap(),
    )
    .unwrap();
    let lsp_types::HoverContents::Markup(contents) = hover.contents else {
        panic!()
    };
    assert!(contents.value.contains("jobs: array 3"));
    let hints: Vec<lsp_types::InlayHint> = serde_json::from_value(
        client.request("textDocument/inlayHint", json!({
                "textDocument":{"uri":uri},"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":20}}
        })).response_result.unwrap()
    ).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].position, lsp_types::Position::new(0, 20));
    let lsp_types::InlayHintLabel::String(label) = &hints[0].label else {
        panic!()
    };
    assert!(label.contains("2 fields"));
    client.shutdown();
}
fn hover_text(client: &mut Client, uri: &lsp_types::Uri, line: u32) -> String {
    let hover: lsp_types::Hover = serde_json::from_value(
        client
            .request(
                "textDocument/hover",
                json!({"textDocument":{"uri":uri},"position":{"line":line,"character":4}}),
            )
            .response_result
            .unwrap(),
    )
    .unwrap();
    let lsp_types::HoverContents::Markup(contents) = hover.contents else {
        panic!()
    };
    contents.value
}

#[test]
fn samples_select_an_instance_by_index_or_typed_key() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("input"), "A\n1\nB\n22\n").unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    client.open(
        &uri,
        1,
        "# iris: sample input index=1\n# iris: sample input key=A\n# iris: sample input instance=0\ninstances key id {\n  id: line word\n  v: line int\n}",
    );
    let diagnostics = client.diagnostics(&uri, Some(1)).diagnostics;
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].range.start.line, 2);
    assert!(
        diagnostics[0]
            .message
            .contains("index=N (zero-based) or key=K")
    );
    assert!(hover_text(&mut client, &uri, 0).contains("22"));
    let first = hover_text(&mut client, &uri, 1);
    assert!(first.contains('1') && !first.contains("22"), "{first}");
    client.shutdown();
}

#[test]
fn a_resolution_error_keeps_navigation_on_the_rest_of_the_spec() {
    let dir = tempfile::tempdir().unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    let source = "n: int\nrows: [0] { x: 0..<missing }\ncheck n > 0 \"positive\"";
    client.open(&uri, 1, source);
    let diagnostics = client.diagnostics(&uri, Some(1)).diagnostics;
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].range,
        support::word(source, "missing", 0, false)
    );
    let response = client.request(
        "textDocument/definition",
        json!({"textDocument":{"uri":uri},"position":support::word(source, "n", 1, false).start}),
    );
    let locations: Vec<lsp_types::Location> =
        serde_json::from_value(response.response_result.unwrap()).unwrap();
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].range, support::word(source, "n", 0, false));
    client.shutdown();
}

#[test]
fn editor_defaults_stop_a_huge_count_at_the_work_limit() {
    // The default budget is finite, so this read ends without a wall clock;
    // the 60 s guard only catches a hang. Server unit tests check a small
    // budget deterministically.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("input"), "").unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    client.open(
        &uri,
        1,
        "# iris: sample input\nrows: [9223372036854775807] {}",
    );
    let diagnostics = client.diagnostics(&uri, Some(1));
    assert_eq!(diagnostics.diagnostics.len(), 1);
    let diagnostic = &diagnostics.diagnostics[0];
    assert_eq!(
        diagnostic.code,
        Some(lsp_types::NumberOrString::String("sample-limit".into()))
    );
    assert!(diagnostic.code_description.is_none());
    assert!(diagnostic.message.contains("work limit of 10000000 steps"));
    client.shutdown();
}

#[test]
fn a_fix_clears_its_diagnostics_before_the_sample_read_ends() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("input"), "abc\n").unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    client.open(&uri, 1, "# iris: sample input\nx: @\n");
    let broken = client.diagnostics(&uri, Some(1)).diagnostics;
    assert_eq!(broken.len(), 1, "{broken:?}");
    client.change(
        &uri,
        2,
        vec![lsp_types::TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "# iris: sample input\nx: int\n".into(),
        }],
    );
    // The syntax error goes at once; the read's failure follows it.
    assert!(client.diagnostics(&uri, Some(2)).diagnostics.is_empty());
    let read = client.diagnostics(&uri, Some(2)).diagnostics;
    assert_eq!(read.len(), 1, "{read:?}");
    assert!(read[0].message.contains("integer"), "{read:?}");
    client.shutdown();
}
