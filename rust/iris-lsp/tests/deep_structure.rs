//! Requests on a valid spec whose expressions and blocks nest as deeply as
//! the parser accepts, with the server on a thread of a main thread's size.
//!
//! Preparation recurses once per level, which the parser bounds at 256; an
//! unoptimized build needs most of this stack for it. The server's own
//! walks over the tree must not add a recursion of their own.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{Position, Uri};
use serde_json::{Value, json};
use support::Client;

/// The main thread's stack on Linux and macOS, where `iris lsp` serves.
const STACK: usize = 8 * 1024 * 1024;

/// The deepest forms the parser accepts: 255 chained operators, 255
/// parentheses and 256 nested blocks.
fn deep_spec() -> String {
    format!(
        "n: int\nlet s = n{}\nlet p = {}n{}\nr: {}int{}\ncheck s > p \"sum\"\n",
        "+1".repeat(255),
        "(".repeat(255),
        ")".repeat(255),
        "{ a: ".repeat(256),
        " }".repeat(256),
    )
}

fn params(uri: &Uri, extra: Value) -> Value {
    let mut params = json!({"textDocument": {"uri": uri}});
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    params
}

#[test]
fn requests_on_the_deepest_accepted_spec_fit_a_main_thread_stack() {
    let mut client = Client::with_server(
        json!({"textDocument": {"documentSymbol": {"hierarchicalDocumentSymbolSupport": true}}}),
        |connection| {
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn(move || gecode_iris_lsp::run(connection).map_err(|error| error.to_string()))
                .unwrap()
                .join()
                .unwrap()
        },
    );
    let uri: Uri = "file:///deep.iris".parse().unwrap();
    let source = deep_spec();
    client.open(&uri, 1, &source);
    assert!(client.diagnostics(&uri, Some(1)).diagnostics.is_empty());
    // The first operand of the chain, the innermost name in parentheses,
    // the innermost block's field and a use of the chain.
    let chained = Position::new(1, 8);
    let parenthesized = Position::new(2, 8 + 255);
    let innermost = Position::new(3, 3 + 5 * 255 + 2);
    let sum = Position::new(4, 6);
    let whole = json!({"start": {"line": 0, "character": 0}, "end": {"line": 5, "character": 0}});
    let options = json!({"tabSize": 4, "insertSpaces": true});
    for (method, extra) in [
        ("textDocument/documentSymbol", json!({})),
        ("textDocument/foldingRange", json!({})),
        ("textDocument/semanticTokens/full", json!({})),
        ("textDocument/hover", json!({"position": chained})),
        ("textDocument/hover", json!({"position": parenthesized})),
        ("textDocument/hover", json!({"position": innermost})),
        (
            "textDocument/completion",
            json!({"position": parenthesized}),
        ),
        ("textDocument/definition", json!({"position": chained})),
        (
            "textDocument/references",
            json!({"position": sum, "context": {"includeDeclaration": true}}),
        ),
        (
            "textDocument/rename",
            json!({"position": chained, "newName": "m"}),
        ),
        ("textDocument/inlayHint", json!({"range": whole})),
        ("textDocument/formatting", json!({"options": options})),
        (
            "textDocument/rangeFormatting",
            json!({"range": whole, "options": options}),
        ),
    ] {
        let response = client.request(method, params(&uri, extra));
        assert!(response.response_result.is_ok(), "{method}: {response:?}");
    }
    let definition = client.request(
        "textDocument/definition",
        params(&uri, json!({"position": parenthesized})),
    );
    assert_eq!(
        definition.response_result.unwrap()[0]["range"]["start"],
        json!({"line": 0, "character": 0})
    );
    client.shutdown();
}
