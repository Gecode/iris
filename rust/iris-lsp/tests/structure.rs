//! Outline, folding and semantic tokens of Iris 1.0 reader specs.

// Each integration suite uses a different subset of the shared protocol client.
#[allow(dead_code)]
mod support;

use lsp_types::{
    DocumentSymbol, FoldingRange, FoldingRangeKind, OneOf, Position, Range, SemanticTokens,
    SymbolInformation, SymbolKind, TextDocumentContentChangeEvent, Uri,
};
use serde_json::{Value, json};
use support::{Client, word};

fn request(client: &mut Client, uri: &Uri, method: &str) -> Value {
    client
        .request(method, json!({"textDocument": {"uri": uri}}))
        .response_result
        .unwrap()
}

fn open(client: &mut Client, uri: &Uri, source: &str) {
    client.open(uri, 1, source);
    let diagnostics = client.diagnostics(uri, Some(1)).diagnostics;
    assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
}

fn names(symbols: &[DocumentSymbol]) -> Vec<(&str, SymbolKind)> {
    symbols
        .iter()
        .map(|symbol| (symbol.name.as_str(), symbol.kind))
        .collect()
}

const OUTLINE: &str = "param m: 1.. = 2
type Step = { machine: 0..<m, duration: 0.. }
let width = m * 2
instances key name {
  sections until \"end\" skip other {
    optional name: \"é😀 instance\" word
  }
  jobs: [2] line {
    steps: [m] Step
  }
  kind: choice { \"a\" => a { x: int }, \"b\" => b {} }
}";

#[test]
fn outline_nests_fields_readers_instances_sections_and_tags() {
    let mut client = Client::new(json!({"textDocument": {
        "documentSymbol": {
            "hierarchicalDocumentSymbolSupport": true,
            "symbolKind": {"valueSet": [2, 3, 5, 8, 10, 13, 14, 22]}
        }
    }}));
    assert_eq!(
        client.initialization.capabilities.document_symbol_provider,
        Some(OneOf::Left(true))
    );
    let capabilities = serde_json::to_value(&client.initialization.capabilities).unwrap();
    assert_eq!(capabilities["foldingRangeProvider"], true);
    assert_eq!(capabilities["semanticTokensProvider"]["full"], true);
    assert!(
        capabilities["semanticTokensProvider"]
            .get("range")
            .is_none()
    );
    let uri = "untitled:outline".parse().unwrap();
    open(&mut client, &uri, OUTLINE);
    let symbols: Vec<DocumentSymbol> =
        serde_json::from_value(request(&mut client, &uri, "textDocument/documentSymbol")).unwrap();
    assert_eq!(
        names(&symbols),
        [
            ("m", SymbolKind::CONSTANT),
            ("Step", SymbolKind::CLASS),
            ("width", SymbolKind::VARIABLE),
            ("instances key name", SymbolKind::MODULE),
        ]
    );
    let step = &symbols[1];
    assert_eq!(step.selection_range, word(OUTLINE, "Step", 0, false));
    assert_eq!(
        step.range,
        Range::new(Position::new(1, 0), Position::new(1, 45))
    );
    assert_eq!(
        names(step.children.as_ref().unwrap()),
        [
            ("machine", SymbolKind::FIELD),
            ("duration", SymbolKind::FIELD)
        ]
    );
    let instances = &symbols[3];
    assert_eq!(
        instances.range,
        Range::new(Position::new(3, 0), Position::new(11, 1))
    );
    assert_eq!(
        instances.selection_range,
        Range::new(Position::new(3, 0), Position::new(3, 9))
    );
    let body = instances.children.as_ref().unwrap();
    assert_eq!(
        names(body),
        [
            ("sections until \"end\" skip other", SymbolKind::NAMESPACE),
            ("jobs", SymbolKind::FIELD),
            ("kind", SymbolKind::FIELD),
        ]
    );
    let arm = &body[0].children.as_ref().unwrap()[0];
    assert_eq!((arm.name.as_str(), arm.kind), ("name", SymbolKind::FIELD));
    assert_eq!(arm.selection_range, word(OUTLINE, "name", 1, false));
    let steps = body[1].children.as_ref().unwrap();
    assert_eq!(names(steps), [("steps", SymbolKind::FIELD)]);
    assert!(steps[0].children.is_none());
    let tags = body[2].children.as_ref().unwrap();
    assert_eq!(
        names(tags),
        [
            ("a", SymbolKind::ENUM_MEMBER),
            ("b", SymbolKind::ENUM_MEMBER)
        ]
    );
    assert_eq!(
        names(tags[0].children.as_ref().unwrap()),
        [("x", SymbolKind::FIELD)]
    );
    client.shutdown();
}

#[test]
fn tags_use_a_baseline_symbol_kind_unless_the_client_lists_enum_member() {
    // Without symbolKind.valueSet, LSP 3.17 clients need only accept File
    // through Array.
    for capabilities in [
        json!({}),
        json!({"textDocument": {"documentSymbol": {"hierarchicalDocumentSymbolSupport": true}}}),
    ] {
        let mut client = Client::new(capabilities);
        let uri = "untitled:tags".parse().unwrap();
        open(&mut client, &uri, "k: choice {\n \"x\" => x {}\n}");
        let symbols = request(&mut client, &uri, "textDocument/documentSymbol");
        let kinds: Vec<_> = if symbols[0].get("children").is_some() {
            serde_json::from_value::<Vec<DocumentSymbol>>(symbols).unwrap()[0]
                .children
                .as_ref()
                .unwrap()
                .iter()
                .map(|symbol| symbol.kind)
                .collect()
        } else {
            serde_json::from_value::<Vec<SymbolInformation>>(symbols)
                .unwrap()
                .iter()
                .map(|symbol| symbol.kind)
                .collect()
        };
        assert!(kinds.contains(&SymbolKind::ENUM), "{kinds:?}");
        assert!(!kinds.contains(&SymbolKind::ENUM_MEMBER), "{kinds:?}");
        client.shutdown();
    }
}

#[test]
fn folding_covers_blocks_sections_and_separate_comment_runs() {
    for (line_only, utf8) in [(false, false), (false, true), (true, false)] {
        let mut client = Client::new(json!({
            "general": {"positionEncodings": [if utf8 {"utf-8"} else {"utf-16"}]},
            "textDocument": {"foldingRange": {"lineFoldingOnly": line_only}}
        }));
        let uri = "untitled:folds".parse().unwrap();
        let source = "# first\r\n# second\r\n\r\n# isolated\r\nrows: [2] {\r\n  sections until \"end\" {\r\n    n: \"é😀\" {\r\n      x: int\r\n    }\r\n  }\r\n}\r\n# last\r\n# pair";
        open(&mut client, &uri, source);
        let folds: Vec<FoldingRange> =
            serde_json::from_value(request(&mut client, &uri, "textDocument/foldingRange"))
                .unwrap();
        assert_eq!(folds.len(), 5, "{folds:?}");
        let blocks: Vec<_> = folds.iter().filter(|f| f.kind.is_none()).collect();
        assert_eq!(
            blocks
                .iter()
                .map(|f| (f.start_line, f.end_line))
                .collect::<Vec<_>>(),
            if line_only {
                vec![(4, 9), (5, 8), (6, 7)]
            } else {
                vec![(4, 10), (5, 9), (6, 8)]
            }
        );
        let comments: Vec<_> = folds
            .iter()
            .filter(|f| f.kind == Some(FoldingRangeKind::Comment))
            .collect();
        assert_eq!(
            comments
                .iter()
                .map(|f| (f.start_line, f.end_line))
                .collect::<Vec<_>>(),
            vec![(0, 1), (11, 12)]
        );
        if line_only {
            assert!(
                folds
                    .iter()
                    .all(|f| f.start_character.is_none() && f.end_character.is_none())
            );
        } else {
            assert_eq!(
                (blocks[2].start_character, blocks[2].end_character),
                (Some(if utf8 { 17 } else { 14 }), Some(4))
            );
        }
        client.shutdown();
    }
}

#[derive(Debug)]
struct Token {
    line: u32,
    start: u32,
    length: u32,
    kind: String,
    modifiers: Vec<String>,
}

fn tokens(client: &mut Client, uri: &Uri) -> Vec<Token> {
    let legend = serde_json::to_value(&client.initialization.capabilities).unwrap()["semanticTokensProvider"]["legend"].clone();
    let response: SemanticTokens =
        serde_json::from_value(request(client, uri, "textDocument/semanticTokens/full")).unwrap();
    let (mut line, mut start) = (0, 0);
    response
        .data
        .into_iter()
        .map(|token| {
            line += token.delta_line;
            start = if token.delta_line == 0 {
                start + token.delta_start
            } else {
                token.delta_start
            };
            assert!(token.length > 0);
            Token {
                line,
                start,
                length: token.length,
                kind: legend["tokenTypes"][token.token_type as usize]
                    .as_str()
                    .unwrap()
                    .into(),
                modifiers: legend["tokenModifiers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| token.token_modifiers_bitset & (1 << i) != 0)
                    .map(|(_, name)| name.as_str().unwrap().into())
                    .collect(),
            }
        })
        .collect()
}

fn assert_token(tokens: &[Token], at: Range, kind: &str, declaration: bool) {
    let token = tokens
        .iter()
        .find(|t| t.line == at.start.line && t.start == at.start.character)
        .unwrap_or_else(|| panic!("missing token at {at:?}: {tokens:?}"));
    assert_eq!(
        (token.length, token.kind.as_str()),
        (at.end.character - at.start.character, kind),
        "{at:?}"
    );
    assert_eq!(
        token.modifiers.iter().any(|m| m == "declaration"),
        declaration,
        "{at:?}"
    );
}

#[test]
fn semantic_tokens_classify_names_by_what_they_define_in_both_encodings() {
    for utf8 in [false, true] {
        let mut client = Client::new(if utf8 {
            json!({"general": {"positionEncodings": ["utf-8"]}})
        } else {
            json!({})
        });
        let uri = "untitled:tokens".parse().unwrap();
        let source = "type Natural = 0..\nparam amount: int = 1\nline \"é😀 {item:Natural}\"\nlet result = item + amount # tail\ncheck amount > 0 \"positive\"";
        open(&mut client, &uri, source);
        let tokens = tokens(&mut client, &uri);
        let at = |name: &str, nth: usize| word(source, name, nth, utf8);
        assert_token(&tokens, at("type", 0), "keyword", false);
        assert_token(&tokens, at("Natural", 0), "type", true);
        assert_token(&tokens, at("Natural", 1), "type", false);
        assert_token(&tokens, at("amount", 0), "parameter", true);
        assert_token(&tokens, at("line", 0), "keyword", false);
        assert_token(&tokens, at("item", 0), "variable", true);
        assert_token(&tokens, at("result", 0), "variable", true);
        assert_token(&tokens, at("item", 1), "variable", false);
        assert_token(&tokens, at("amount", 1), "parameter", false);
        let comment = source.find("# tail").unwrap();
        assert_token(
            &tokens,
            Range::new(
                support::position(source, comment, utf8),
                support::position(source, comment + 6, utf8),
            ),
            "comment",
            false,
        );
        assert_token(&tokens, at("amount", 2), "parameter", false);
        client.shutdown();
    }
}

#[test]
fn semantic_tokens_split_multiline_leaves_and_reset_delta_columns() {
    for utf8 in [false, true] {
        for multiline in [false, true] {
            let mut client = Client::new(json!({
                "general": {"positionEncodings": [if utf8 {"utf-8"} else {"utf-16"}]},
                "textDocument": {"semanticTokens": {
                    "requests": {"full": true}, "tokenTypes": [], "tokenModifiers": [], "formats": ["relative"],
                    "multilineTokenSupport": multiline
                }}
            }));
            let uri = "untitled:multiline".parse().unwrap();
            // A comment run and a string on separate physical lines, after
            // non-ASCII text.
            let source = "let text = \"é😀\"\n# a\n# b\nlet count = 1";
            open(&mut client, &uri, source);
            let tokens = tokens(&mut client, &uri);
            assert_token(
                &tokens,
                Range::new(
                    Position::new(0, 11),
                    Position::new(0, if utf8 { 19 } else { 16 }),
                ),
                "string",
                false,
            );
            assert_token(&tokens, word(source, "let", 1, utf8), "keyword", false);
            assert_token(&tokens, word(source, "count", 0, utf8), "variable", true);
            // Every wire token fits on its physical line and tokens never overlap.
            let lines: Vec<_> = source.split(['\r', '\n']).collect();
            let mut previous: Option<&Token> = None;
            for token in &tokens {
                let line = lines[token.line as usize];
                let width = if utf8 {
                    line.len()
                } else {
                    line.encode_utf16().count()
                } as u32;
                assert!(token.start + token.length <= width);
                if let Some(previous) = previous {
                    assert!(
                        token.line > previous.line
                            || token.start >= previous.start + previous.length
                    );
                }
                previous = Some(token);
            }
            client.shutdown();
        }
    }
}

#[test]
fn structure_requests_use_current_buffers_and_validate_document_identity() {
    let mut client = Client::new(json!({}));
    let uri: Uri = "untitled:changes".parse().unwrap();
    let methods = [
        "textDocument/documentSymbol",
        "textDocument/foldingRange",
        "textDocument/semanticTokens/full",
    ];
    for method in methods {
        assert_eq!(
            client
                .request(method, json!({"textDocument": {"uri": uri}}))
                .response_result
                .unwrap_err()
                .code,
            -32602
        );
        assert_eq!(
            client
                .request(method, json!({}))
                .response_result
                .unwrap_err()
                .code,
            -32602
        );
    }
    open(&mut client, &uri, "rows: [1] {\n x: int\n}");
    let symbols: Vec<SymbolInformation> =
        serde_json::from_value(request(&mut client, &uri, methods[0])).unwrap();
    assert_eq!(symbols[0].name, "rows");
    assert_eq!(symbols[1].name, "x");
    assert_eq!(symbols[0].location.uri, uri);
    client.change(
        &uri,
        2,
        vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "check 1 > 0 \"one\"".into(),
        }],
    );
    for method in &methods[..2] {
        assert_eq!(request(&mut client, &uri, method), json!([]));
    }
    client.change(
        &uri,
        3,
        vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "let fresh = 2".into(),
        }],
    );
    let current = tokens(&mut client, &uri);
    assert_token(
        &current,
        Range::new(Position::new(0, 4), Position::new(0, 9)),
        "variable",
        true,
    );
    client.close(&uri);
    for method in methods {
        assert_eq!(
            client
                .request(method, json!({"textDocument": {"uri": uri}}))
                .response_result
                .unwrap_err()
                .code,
            -32602
        );
    }
    client.shutdown();
}
