//! `# iris: library PATH` registers host libraries for diagnostics,
//! navigation, completion and sample reads.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{
    CompletionItem, Diagnostic, Hover, HoverContents, Location, NumberOrString, Position, Range,
    TextDocumentContentChangeEvent, Uri,
};
use serde_json::{Value, json};
use std::path::Path;
use support::{Client, file_uri, position, word};

/// Non-ASCII text before the constant moves its UTF-8 and UTF-16 columns
/// apart.
const LIBRARY: &str = "# é😀\nlibrary Gecode\nlet  max_int = 2\nlet name = \"é😀\"\n";

fn params(uri: &Uri, at: Position) -> Value {
    json!({"textDocument": {"uri": uri}, "position": at})
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|diagnostic| match &diagnostic.code {
            Some(NumberOrString::String(code)) => code.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

fn replace(text: &str) -> TextDocumentContentChangeEvent {
    TextDocumentContentChangeEvent {
        range: None,
        range_length: None,
        text: text.into(),
    }
}

#[test]
fn library_constants_resolve_into_their_declaration_file() {
    for utf8 in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "gecode.iris-library", LIBRARY);
        let uri = file_uri(&dir.path().join("reader.iris"));
        let library = file_uri(&dir.path().join("gecode.iris-library"));
        let mut client = Client::new(json!({"general": {"positionEncodings": [
            if utf8 { "utf-8" } else { "utf-16" }
        ]}}));
        let source = "# iris: library gecode.iris-library\nn: 0..Gecode.max_int\n";
        client.open(&uri, 1, source);
        let diagnostics = client.diagnostics(&uri, Some(1)).diagnostics;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        // Definition lands on the constant's name in the library file.
        let constant = word(source, "max_int", 0, utf8);
        let found: Vec<Location> = serde_json::from_value(
            client
                .request("textDocument/definition", params(&uri, constant.start))
                .response_result
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            found,
            [Location::new(
                library.clone(),
                word(LIBRARY, "max_int", 0, utf8)
            )]
        );
        let namespace = word(source, "Gecode", 0, utf8);
        let found: Vec<Location> = serde_json::from_value(
            client
                .request("textDocument/definition", params(&uri, namespace.start))
                .response_result
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            found,
            [Location::new(library, word(LIBRARY, "Gecode", 0, utf8))]
        );
        // Hover shows the constant's value; the directive shows the library.
        let hover: Hover = serde_json::from_value(
            client
                .request("textDocument/hover", params(&uri, constant.start))
                .response_result
                .unwrap(),
        )
        .unwrap();
        let HoverContents::Markup(markup) = hover.contents else {
            panic!("expected markup")
        };
        assert_eq!(markup.value, "library constant max_int: int = 2");
        // The language's own constants are intrinsic.
        let extended = format!("{source}m: 0..iris.max_int\n");
        client.change(&uri, 2, vec![replace(&extended)]);
        assert!(client.diagnostics(&uri, Some(2)).diagnostics.is_empty());
        let intrinsic = word(&extended, "max_int", 1, utf8);
        let hover: Hover = serde_json::from_value(
            client
                .request("textDocument/hover", params(&uri, intrinsic.start))
                .response_result
                .unwrap(),
        )
        .unwrap();
        let HoverContents::Markup(markup) = hover.contents else {
            panic!("expected markup")
        };
        assert_eq!(
            markup.value,
            format!("intrinsic constant max_int: int = {}", i64::MAX)
        );
        let hover: Hover = serde_json::from_value(
            client
                .request("textDocument/hover", params(&uri, Position::new(0, 4)))
                .response_result
                .unwrap(),
        )
        .unwrap();
        let HoverContents::Markup(markup) = hover.contents else {
            panic!("expected markup")
        };
        assert!(markup.value.contains("library Gecode"), "{}", markup.value);
        // Members complete after the namespace.
        let items: Vec<CompletionItem> = serde_json::from_value(
            client
                .request(
                    "textDocument/completion",
                    params(&uri, position(source, source.find("max").unwrap(), utf8)),
                )
                .response_result
                .unwrap(),
        )
        .unwrap();
        let mut labels: Vec<_> = items.iter().map(|item| item.label.as_str()).collect();
        labels.sort_unstable();
        assert_eq!(labels, ["max_int", "name"]);
        // Library names are not the reader spec's to rename.
        assert_eq!(
            client
                .request(
                    "textDocument/rename",
                    json!({"textDocument": {"uri": uri}, "position": constant.start, "newName": "x"}),
                )
                .response_result
                .unwrap_err()
                .code,
            -32803
        );
        client.shutdown();
    }
}

#[test]
fn library_failures_are_shown_at_their_directive() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "good.iris-library",
        "library Gecode\nlet max_int = 2\n",
    );
    write(
        dir.path(),
        "same.iris-library",
        "library Gecode\nlet min_int = 0\n",
    );
    write(
        dir.path(),
        "bad.iris-library",
        "library Other\nlet max_int = 1 + 1\n",
    );
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    // Without a library, the namespace is unknown to the checker.
    client.open(&uri, 1, "n: 0..Gecode.max_int\n");
    assert_eq!(
        codes(&client.diagnostics(&uri, Some(1)).diagnostics),
        ["E-SOURCE-LIBRARY"]
    );
    // A missing file, a declaration error and a directive without a path.
    let source = "# iris: library missing.iris-library\n# iris: library bad.iris-library\n# iris: library\n# iris: library good.iris-library\nn: 0..Gecode.max_int\n";
    client.change(&uri, 2, vec![replace(source)]);
    let diagnostics = client.diagnostics(&uri, Some(2)).diagnostics;
    assert_eq!(
        codes(&diagnostics),
        ["library-file", "E-LIBRARY-SYNTAX", "library-directive"]
    );
    for (line, diagnostic) in diagnostics.iter().enumerate() {
        assert_eq!(diagnostic.range.start.line, line as u32);
    }
    assert!(diagnostics[0].code_description.is_none());
    // The declaration error links its documentation and its place in the file.
    assert!(diagnostics[1].code_description.is_some());
    let related = diagnostics[1].related_information.as_ref().unwrap();
    assert_eq!(
        related[0].location.uri,
        file_uri(&dir.path().join("bad.iris-library"))
    );
    assert_eq!(related[0].location.range.start.line, 1);
    // A namespace declared twice is the checker's one error, at the second
    // library's directive.
    let source = "# iris: library good.iris-library\n# iris: library same.iris-library\nn: 0..Gecode.max_int\n";
    client.change(&uri, 3, vec![replace(source)]);
    let diagnostics = client.diagnostics(&uri, Some(3)).diagnostics;
    assert_eq!(codes(&diagnostics), ["E-SOURCE-LIBRARY"]);
    assert_eq!(diagnostics[0].range.start.line, 1);
    let related = diagnostics[0].related_information.as_ref().unwrap();
    assert_eq!(
        related[0].location.uri,
        file_uri(&dir.path().join("same.iris-library"))
    );
    // So is one file named twice.
    let source = "# iris: library good.iris-library\n# iris: library good.iris-library\nn: 0..Gecode.max_int\n";
    client.change(&uri, 4, vec![replace(source)]);
    let diagnostics = client.diagnostics(&uri, Some(4)).diagnostics;
    assert_eq!(codes(&diagnostics), ["E-SOURCE-LIBRARY"]);
    assert_eq!(diagnostics[0].range.start.line, 1);
    // When a file named twice repeats an earlier namespace both times, the
    // error is at its first copy, where registration fails.
    let source = "# iris: library same.iris-library\n# iris: library good.iris-library\n# iris: library good.iris-library\nn: 0..Gecode.max_int\n";
    client.change(&uri, 5, vec![replace(source)]);
    let diagnostics = client.diagnostics(&uri, Some(5)).diagnostics;
    assert_eq!(codes(&diagnostics), ["E-SOURCE-LIBRARY"]);
    assert_eq!(diagnostics[0].range.start.line, 1);
    client.shutdown();
}

#[test]
fn sample_reads_register_the_libraries() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "gecode.iris-library", LIBRARY);
    write(dir.path(), "small", "2\n");
    write(dir.path(), "large", "3\n");
    let uri = file_uri(&dir.path().join("reader.iris"));
    let mut client = Client::new(json!({}));
    let source = "# iris: library gecode.iris-library\n# iris: sample small\n# iris: sample large\nn: 0..Gecode.max_int\n";
    client.open(&uri, 1, source);
    let diagnostics = client.diagnostics(&uri, Some(1)).diagnostics;
    // The library's bound accepts 2 and rejects 3.
    assert_eq!(codes(&diagnostics), ["E-INPUT-BOUNDS"]);
    assert_eq!(
        diagnostics[0].range,
        Range::new(
            position(source, source.find("0..").unwrap(), false),
            position(source, source.len() - 1, false)
        )
    );
    assert!(diagnostics[0].message.starts_with("sample large"));
    client.shutdown();
}
