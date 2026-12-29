//! Requests on a valid spec whose expressions and blocks nest as deeply as
//! the parser accepts, with the server on a thread of a main thread's size.
//!
//! Preparation recurses once per level, which `MAX_NESTING` bounds. The
//! server's own walks over the tree must not add a recursion of their own.
//! The `nesting` test of iris-driver serves every form in which a reader spec
//! nests through `iris lsp`.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use std::path::Path;

use gecode_iris_syntax::MAX_NESTING;
use lsp_types::{Position, Uri};
use serde_json::{Value, json};
use support::Client;

/// The main thread's stack on Linux and macOS, and that of `iris lsp`.
const STACK: usize = 8 * 1024 * 1024;

/// The URI of a file in the root directory.
fn absolute_uri(name: &str) -> Uri {
    let root = Path::new(if cfg!(windows) { "C:\\" } else { "/" });
    support::file_uri(&root.join(name))
}

/// Chained operators, parentheses and blocks nested as deeply as the parser
/// accepts.
fn deep_spec() -> String {
    format!(
        "n: int\nlet s = n{}\nlet p = {}n{}\nr: {}int{}\ncheck s > p \"sum\"\n",
        "+1".repeat(MAX_NESTING),
        "(".repeat(MAX_NESTING),
        ")".repeat(MAX_NESTING),
        "{ a: ".repeat(MAX_NESTING),
        " }".repeat(MAX_NESTING),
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

/// A client of a server on a thread with the main thread's stack.
fn client() -> Client {
    Client::with_server(
        json!({"textDocument": {"documentSymbol": {"hierarchicalDocumentSymbolSupport": true}}}),
        |connection| {
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn(move || gecode_iris_lsp::run(connection).map_err(|error| error.to_string()))
                .unwrap()
                .join()
                .unwrap()
        },
    )
}

#[test]
fn requests_on_the_deepest_accepted_spec_fit_a_main_thread_stack() {
    let mut client = client();
    let uri = absolute_uri("deep.iris");
    let source = deep_spec();
    client.open(&uri, 1, &source);
    assert!(client.diagnostics(&uri, Some(1)).diagnostics.is_empty());
    // The first operand of the chain, the innermost name in parentheses,
    // the innermost block's field and a use of the chain.
    let levels = u32::try_from(MAX_NESTING).unwrap();
    let chained = Position::new(1, 8);
    let parenthesized = Position::new(2, 8 + levels);
    let innermost = Position::new(3, 3 + 5 * (levels - 1) + 2);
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

#[test]
fn nesting_beyond_the_maximum_is_one_stop_that_every_request_survives() {
    let mut client = client();
    let mut named = "type T0 = int\n".to_owned();
    for level in 1..2_000 {
        named += &format!("type T{level} = [1] T{}\n", level - 1);
    }
    named += "x: T1999\n";
    let sources = [
        format!(
            "r: {}int{}\n",
            "{ a: ".repeat(MAX_NESTING + 1),
            " }".repeat(MAX_NESTING + 1)
        ),
        format!("let p = {}1{}\n", "(".repeat(100_000), ")".repeat(100_000)),
        named,
    ];
    let options = json!({"tabSize": 4, "insertSpaces": true});
    for (version, source) in (1..).zip(sources) {
        let uri = absolute_uri(&format!("deep{version}.iris"));
        client.open(&uri, version, &source);
        let diagnostics = client.diagnostics(&uri, Some(version)).diagnostics;
        let [diagnostic] = &diagnostics[..] else {
            panic!("{diagnostics:?}")
        };
        // A stop of this implementation, not an error of the language.
        assert_eq!(
            diagnostic.code,
            Some(lsp_types::NumberOrString::String("nesting-limit".into()))
        );
        assert!(diagnostic.code_description.is_none());
        assert!(
            diagnostic.message.ends_with("for this implementation"),
            "{diagnostic:?}"
        );
        let start = Position::new(0, 4);
        for (method, extra) in [
            ("textDocument/documentSymbol", json!({})),
            ("textDocument/foldingRange", json!({})),
            ("textDocument/semanticTokens/full", json!({})),
            ("textDocument/hover", json!({"position": start})),
            ("textDocument/completion", json!({"position": start})),
            ("textDocument/definition", json!({"position": start})),
            ("textDocument/formatting", json!({"options": options})),
        ] {
            let response = client.request(method, params(&uri, extra));
            assert!(response.response_result.is_ok(), "{method}: {response:?}");
        }
    }
    client.shutdown();
}
