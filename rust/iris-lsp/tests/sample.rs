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
#[test]
fn preparation_diagnostics_remain_live_and_navigation_is_explicitly_pending() {
    let dir = tempfile::tempdir().unwrap();
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    client.open(&uri, 1, "rows: [0] { x: 0..<missing }");
    let diagnostics = client.diagnostics(&uri, Some(1));
    assert!(!diagnostics.diagnostics.is_empty());
    let response = client.request(
        "textDocument/definition",
        json!({"textDocument":{"uri":uri},"position":{"line":0,"character":21}}),
    );
    assert!(
        response
            .response_result
            .unwrap_err()
            .message
            .contains("v1-066")
    );
    client.shutdown();
}

#[test]
fn editor_defaults_stop_a_huge_count_as_a_host_failure() {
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
        Some(lsp_types::NumberOrString::String("sample-file".into()))
    );
    assert!(diagnostic.code_description.is_none());
    assert!(diagnostic.message.contains("resource"));
    client.shutdown();
}
