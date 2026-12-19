use crate::document::{Document, PositionEncoding, Positions};
use gecode_iris_syntax::{SyntaxKind as K, SyntaxNode, TextRange};
use lsp_server::{ErrorCode, Request, Response, ResponseError};
use lsp_types::{
    DocumentSymbol, DocumentSymbolResponse, FoldingRange, FoldingRangeKind, Location,
    SymbolInformation, SymbolKind, Uri,
    request::{DocumentSymbolRequest, FoldingRangeRequest, Request as LspRequest},
};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Options {
    pub(crate) hierarchical_symbols: bool,
    pub(crate) line_folding_only: bool,
    /// Whether the client lists `EnumMember` among its symbol kinds; LSP
    /// 3.17 lets a server assume only `File` through `Array` otherwise.
    pub(crate) enum_member_symbols: bool,
}

type Result<T> = std::result::Result<T, ResponseError>;

#[allow(clippy::mutable_key_type)] // Uri's internal cache does not change its identity.
pub(crate) fn handle_request(
    request: Request,
    documents: &mut HashMap<Uri, Document>,
    encoding: PositionEncoding,
    options: &Options,
) -> Response {
    match request.method.as_str() {
        DocumentSymbolRequest::METHOD => respond::<DocumentSymbolRequest>(request, |params| {
            let uri = &params.text_document.uri;
            let document = analyzed_document(documents, uri)?;
            let root = document.cached_syntax().expect("analysis retains the tree");
            let positions = Positions::new(&document.source, &document.lines, encoding);
            let mut symbols = Vec::new();
            let tag_kind = if options.enum_member_symbols {
                SymbolKind::ENUM_MEMBER
            } else {
                SymbolKind::ENUM
            };
            collect_symbols(&root, &document.source, &positions, tag_kind, &mut symbols);
            Ok(Some(if options.hierarchical_symbols {
                DocumentSymbolResponse::Nested(symbols)
            } else {
                let mut flat = Vec::new();
                flatten_symbols(symbols, uri, &mut flat);
                DocumentSymbolResponse::Flat(flat)
            }))
        }),
        FoldingRangeRequest::METHOD => respond::<FoldingRangeRequest>(request, |params| {
            let document = analyzed_document(documents, &params.text_document.uri)?;
            let root = document.cached_syntax().expect("analysis retains the tree");
            let positions = Positions::new(&document.source, &document.lines, encoding);
            Ok(Some(folding_ranges(
                &root,
                &positions,
                options.line_folding_only,
            )))
        }),
        _ => unreachable!("the server dispatches only structure requests here"),
    }
}

pub(crate) fn respond<R: LspRequest>(
    request: Request,
    handler: impl FnOnce(R::Params) -> Result<R::Result>,
) -> Response {
    let result = serde_json::from_value(request.params)
        .map_err(|error| response_error(ErrorCode::InvalidParams, error.to_string()))
        .and_then(handler)
        .and_then(|result| {
            serde_json::to_value(result)
                .map_err(|error| response_error(ErrorCode::RequestFailed, error.to_string()))
        });
    Response {
        id: request.id,
        response_result: result,
    }
}

#[allow(clippy::mutable_key_type)]
pub(crate) fn analyzed_document<'a>(
    documents: &'a mut HashMap<Uri, Document>,
    uri: &Uri,
) -> Result<&'a Document> {
    let document = documents
        .get_mut(uri)
        .ok_or_else(|| response_error(ErrorCode::InvalidParams, "document is not open"))?;
    document
        .analyze(uri.as_str())
        .map_err(|error| response_error(ErrorCode::RequestFailed, error.to_string()))?;
    Ok(document)
}

pub(crate) fn response_error(code: ErrorCode, message: impl Into<String>) -> ResponseError {
    ResponseError {
        code: code as i32,
        message: message.into(),
        data: None,
    }
}

/// The outline: fields, named readers, parameters, locals, instances,
/// sections and choice tags, nested as the reader spec nests them.
fn collect_symbols(
    node: &SyntaxNode,
    source: &str,
    positions: &Positions,
    tag_kind: SymbolKind,
    symbols: &mut Vec<DocumentSymbol>,
) {
    let kind = match node.kind() {
        K::Declaration | K::Arm => Some(SymbolKind::FIELD),
        K::TypeDefinition => Some(SymbolKind::CLASS),
        K::Param => Some(SymbolKind::CONSTANT),
        K::Let => Some(SymbolKind::VARIABLE),
        K::Branch => Some(tag_kind),
        K::Instances => Some(SymbolKind::MODULE),
        K::Sections => Some(SymbolKind::NAMESPACE),
        _ => None,
    };
    let mut children = Vec::new();
    for child in node.children().filter(|child| !is_expression(child.kind())) {
        collect_symbols(&child, source, positions, tag_kind, &mut children);
    }
    let Some(kind) = kind else {
        symbols.append(&mut children);
        return;
    };
    let Some((name, selection)) = symbol_name(node, source) else {
        // An unfinished statement names nothing yet; keep what it holds.
        symbols.append(&mut children);
        return;
    };
    #[allow(deprecated)]
    symbols.push(DocumentSymbol {
        name,
        detail: None,
        kind,
        tags: None,
        deprecated: None,
        range: positions.range(node.text_range()),
        selection_range: positions.range(selection),
        children: (!children.is_empty()).then_some(children),
    });
}

/// The name of a symbol and the range that selects it: the name a
/// statement defines, a branch's tag, or the header of `instances` and
/// `sections`.
fn symbol_name(node: &SyntaxNode, source: &str) -> Option<(String, TextRange)> {
    let tokens = node
        .children_with_tokens()
        .filter_map(|element| element.into_token());
    match node.kind() {
        K::Instances | K::Sections => {
            // Inspect only direct children: the header never includes the body.
            let mut header_end = node.text_range().end();
            for element in node.children_with_tokens() {
                if element.kind() == K::Block
                    || element.kind() == K::Arm
                    || element.as_token().is_some_and(|token| token.text() == "{")
                {
                    header_end = element.text_range().start();
                    break;
                }
            }
            let keyword = node.first_token()?.text_range();
            let header = &source[usize::from(node.text_range().start())..usize::from(header_end)];
            Some((header.trim().to_owned(), keyword))
        }
        K::Branch => {
            let tag = tokens
                .skip_while(|token| token.text() != "=>")
                .find(|token| token.kind() == K::Ident)?;
            Some((tag.text().to_owned(), tag.text_range()))
        }
        _ => {
            // The last identifier before the statement's `:` or `=`.
            let mut name = None;
            for token in tokens {
                match (token.kind(), token.text()) {
                    (K::Ident, _) => name = Some(token),
                    (K::Punct, ":" | "=") => break,
                    _ => {}
                }
            }
            let name = name?;
            Some((name.text().to_owned(), name.text_range()))
        }
    }
}

/// Expressions hold no symbols, and their left operands can nest far deeper
/// than any thread's stack (Specification §5.12), so the walk skips them.
/// What remains nests only as deep as blocks.
fn is_expression(kind: K) -> bool {
    matches!(
        kind,
        K::Literal
            | K::Name
            | K::HostConstant
            | K::Parenthesized
            | K::Unary
            | K::Binary
            | K::Power
            | K::Call
            | K::Comprehension
            | K::IndexExpression
            | K::Field
    )
}

fn flatten_symbols(symbols: Vec<DocumentSymbol>, uri: &Uri, flat: &mut Vec<SymbolInformation>) {
    for symbol in symbols {
        #[allow(deprecated)]
        flat.push(SymbolInformation {
            name: symbol.name,
            kind: symbol.kind,
            tags: None,
            deprecated: None,
            location: Location::new(uri.clone(), symbol.range),
            container_name: None,
        });
        if let Some(children) = symbol.children {
            flatten_symbols(children, uri, flat);
        }
    }
}

fn folding_ranges(root: &SyntaxNode, positions: &Positions, line_only: bool) -> Vec<FoldingRange> {
    let mut ranges = Vec::new();
    for node in root
        .descendants()
        .filter(|n| matches!(n.kind(), K::Block | K::Sections | K::Choice))
    {
        let mut open = None;
        let mut close = node.text_range().end();
        for token in node.children_with_tokens().filter_map(|e| e.into_token()) {
            if token.kind() == K::Punct {
                match token.text() {
                    "{" => open = Some(token.text_range().end()),
                    "}" => close = token.text_range().start(),
                    _ => {}
                }
            }
        }
        if let Some(open) = open {
            let start = positions.at(open);
            let end = positions.at(close);
            let end_line = if line_only {
                end.line.saturating_sub(1)
            } else {
                end.line
            };
            if start.line < end_line {
                ranges.push(FoldingRange {
                    start_line: start.line,
                    start_character: (!line_only).then_some(start.character),
                    end_line,
                    end_character: (!line_only).then_some(end.character),
                    ..FoldingRange::default()
                });
            }
        }
    }
    let mut comments: Option<TextRange> = None;
    for token in root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        if token.kind() == K::Whitespace {
            continue;
        }
        if token.kind() == K::Comment
            && let Some(run) = comments
            && positions.at(token.text_range().start()).line == positions.at(run.end()).line + 1
        {
            comments = Some(TextRange::new(run.start(), token.text_range().end()));
            continue;
        }
        if let Some(run) = comments.take() {
            push_comment_fold(run, positions, line_only, &mut ranges);
        }
        if token.kind() == K::Comment {
            comments = Some(token.text_range());
        }
    }
    if let Some(run) = comments {
        push_comment_fold(run, positions, line_only, &mut ranges);
    }
    ranges
}

fn push_comment_fold(
    run: TextRange,
    positions: &Positions,
    line_only: bool,
    ranges: &mut Vec<FoldingRange>,
) {
    let range = positions.range(run);
    if range.start.line < range.end.line {
        ranges.push(FoldingRange {
            start_line: range.start.line,
            start_character: (!line_only).then_some(range.start.character),
            end_line: range.end.line,
            end_character: (!line_only).then_some(range.end.character),
            kind: Some(FoldingRangeKind::Comment),
            ..FoldingRange::default()
        });
    }
}
