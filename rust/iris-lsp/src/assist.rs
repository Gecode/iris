//! Hover, completion and inlay hints.
//!
//! Each request reads the buffer's own syntax tree for the place of the
//! cursor and the name index, repaired through incomplete edits, for what
//! the names there mean.
use crate::{
    builtins::{self, Kind},
    document::{Document, PositionEncoding, Positions},
    model::{token_at, visible_name},
    structure::{analyzed_document, respond, response_error},
};
use gecode_iris_core::summary;
use gecode_iris_sema::{
    LibraryValue,
    names::{Definition, DefinitionId, DefinitionKind, NameIndex, Site},
    prepare::Schema,
};
use gecode_iris_syntax::{
    SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange, TextSize,
};
use lsp_server::{ErrorCode, Request, Response, ResponseError};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Documentation,
    Hover, HoverContents, InlayHint, InlayHintKind, InlayHintLabel, InsertTextFormat,
    MarkupContent, MarkupKind, Position, Range, TextEdit, Uri,
    request::{Completion, HoverRequest, InlayHintRequest, Request as LspRequest},
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Options {
    pub(crate) hover_markdown: bool,
    pub(crate) completion_markdown: bool,
    pub(crate) snippets: bool,
}

#[allow(clippy::mutable_key_type)] // Uri's cache does not change its identity.
pub(crate) fn handle_request(
    request: Request,
    documents: &mut HashMap<Uri, Document>,
    encoding: PositionEncoding,
    options: &Options,
) -> Response {
    match request.method.as_str() {
        HoverRequest::METHOD => respond::<HoverRequest>(request, |params| {
            let params = params.text_document_position_params;
            let document = analyzed_document(documents, &params.text_document.uri)?;
            let offset = offset(document, params.position, encoding)?;
            let positions = Positions::new(&document.source, &document.lines, encoding);
            Ok(document
                .samples
                .hover(offset, &positions, options.hover_markdown)
                .or_else(|| hover(document, offset, &positions, options.hover_markdown)))
        }),
        Completion::METHOD => respond::<Completion>(request, |params| {
            let params = params.text_document_position;
            let document = analyzed_document(documents, &params.text_document.uri)?;
            let offset = offset(document, params.position, encoding)?;
            let positions = Positions::new(&document.source, &document.lines, encoding);
            Ok(Some(CompletionResponse::Array(completions(
                document, offset, &positions, options,
            ))))
        }),
        InlayHintRequest::METHOD => respond::<InlayHintRequest>(request, |params| {
            let document = analyzed_document(documents, &params.text_document.uri)?;
            if params.range.start > params.range.end {
                return Err(response_error(
                    ErrorCode::InvalidParams,
                    "reversed hint range",
                ));
            }
            let start = offset(document, params.range.start, encoding)?;
            let end = offset(document, params.range.end, encoding)?;
            let positions = Positions::new(&document.source, &document.lines, encoding);
            let range = TextRange::new(start, end);
            let declarations = inlay_hints(document, range, &positions);
            let samples = document
                .samples
                .hints(range, &positions, options.hover_markdown);
            Ok(Some(merge_hints(declarations, samples)))
        }),
        _ => unreachable!("the server dispatches only assist requests here"),
    }
}

fn offset(
    document: &Document,
    position: Position,
    encoding: PositionEncoding,
) -> Result<TextSize, ResponseError> {
    let offset = document
        .lines
        .byte_offset(&document.source, position, encoding)
        .map_err(|error| response_error(ErrorCode::InvalidParams, error))?;
    TextSize::try_from(offset)
        .map_err(|error| response_error(ErrorCode::InvalidParams, error.to_string()))
}

fn names(document: &Document) -> &NameIndex {
    &document
        .cached_analysis()
        .expect("the document was analyzed")
        .names
}

fn markup(value: String, markdown: bool) -> MarkupContent {
    MarkupContent {
        kind: if markdown {
            MarkupKind::Markdown
        } else {
            MarkupKind::PlainText
        },
        value,
    }
}

fn hover(
    document: &Document,
    offset: TextSize,
    positions: &Positions,
    markdown: bool,
) -> Option<Hover> {
    let names = names(document);
    let named = if let Some(id) = names.definition_at(offset) {
        let Site::Spec(range) = names.definition(id).site else {
            unreachable!("definition_at finds definitions in the reader spec")
        };
        Some((range, vec![id]))
    } else {
        names
            .reference_at(offset)
            .filter(|reference| !reference.targets.is_empty())
            .map(|reference| (reference.range, reference.targets.clone()))
            .or_else(|| {
                let valid = document
                    .cached_analysis()
                    .is_some_and(|analyzed| analyzed.analysis.is_valid());
                let root = document.cached_syntax().filter(|_| !valid)?;
                visible_name(&root, names, offset).map(|(range, id)| (range, vec![id]))
            })
    };
    if let Some((range, targets)) = named {
        let mut lines: Vec<String> = targets
            .iter()
            .map(|id| describe(names.definition(*id), markdown))
            .collect();
        lines.dedup();
        if targets.len() > 1 {
            lines.insert(0, format!("one of {} definitions:", targets.len()));
        }
        return Some(Hover {
            contents: HoverContents::Markup(markup(lines.join("\n\n"), markdown)),
            range: Some(positions.range(range)),
        });
    }
    let root = document.cached_syntax()?;
    let token = token_at(&root, offset)?;
    if token.kind() != K::Ident
        || token.parent().is_some_and(|node| {
            matches!(
                node.kind(),
                K::Name | K::Field | K::TypeName | K::Capture | K::TagTest
            )
        })
    {
        return None;
    }
    let documentation = builtins::documentation(token.text())?;
    Some(Hover {
        contents: HoverContents::Markup(documentation.markup(markdown)),
        range: Some(positions.range(token.text_range())),
    })
}

/// What a definition is and the shape of its value.
fn describe(definition: &Definition, markdown: bool) -> String {
    let code = |text: String| {
        if markdown { format!("`{text}`") } else { text }
    };
    let name = &definition.name;
    let shape = definition.schema.as_ref().map(schema_text);
    let typed = |what: &str| match &shape {
        Some(shape) => format!("{what} {}", code(format!("{name}: {shape}"))),
        None => format!("{what} {}", code(name.clone())),
    };
    // The language defines the `iris` namespace; libraries define the rest.
    let origin = match definition.site {
        Site::Intrinsic => "intrinsic",
        _ => "library",
    };
    let text = match definition.kind {
        DefinitionKind::Field => typed("field"),
        DefinitionKind::Capture => typed("captured field"),
        DefinitionKind::Local => typed("local value"),
        DefinitionKind::Parameter => typed("parameter"),
        DefinitionKind::Index => typed("repetition index"),
        DefinitionKind::Binder => typed("binder"),
        DefinitionKind::Reader => typed("named reader"),
        DefinitionKind::Tag => typed("choice tag"),
        DefinitionKind::Namespace => format!("{origin} namespace {}", code(name.clone())),
        DefinitionKind::Constant => {
            let value = definition
                .value
                .as_ref()
                .map(value_text)
                .unwrap_or_default();
            match &shape {
                Some(shape) => format!(
                    "{origin} constant {}",
                    code(format!("{name}: {shape} = {value}"))
                ),
                None => format!("{origin} constant {}", code(name.clone())),
            }
        }
    };
    summary::short_text(&text)
}

fn value_text(value: &LibraryValue) -> String {
    match value {
        LibraryValue::Int(value) => value.to_string(),
        LibraryValue::BigInt(value) => format!("{value}n"),
        LibraryValue::Float(value) => format!("{value:?}"),
        LibraryValue::String(text) => format!("{text:?}"),
        LibraryValue::Bool(value) => value.to_string(),
    }
}

/// A schema as Iris spells shapes, bounded for display.
pub(crate) fn schema_text(schema: &Schema) -> String {
    let mut text = String::new();
    write_schema(schema, &mut text, 0);
    crate::sample::bounded(&text, 400)
}

fn write_schema(schema: &Schema, text: &mut String, depth: usize) {
    if text.len() > 400 || depth > 8 {
        text.push('…');
        return;
    }
    match schema {
        Schema::Int => text.push_str("int"),
        Schema::BigInt => text.push_str("bigint"),
        Schema::Bool => text.push_str("bool"),
        Schema::String => text.push_str("string"),
        Schema::Float => text.push_str("float"),
        Schema::Decimal { places } => text.push_str(&format!("decimal places {places}")),
        Schema::Array(element) => {
            text.push('[');
            write_schema(element, text, depth + 1);
            text.push(']');
        }
        Schema::Matrix(cell) => {
            text.push_str("matrix ");
            write_schema(cell, text, depth + 1);
        }
        Schema::Optional(inner) => {
            text.push_str("optional ");
            write_schema(inner, text, depth + 1);
        }
        Schema::Record(fields) => write_fields(fields, text, depth),
        Schema::Variant(arms) => {
            text.push_str("choice { ");
            for (index, arm) in arms.iter().enumerate() {
                if index > 0 {
                    text.push_str(" | ");
                }
                text.push_str(&arm.tag);
                text.push(' ');
                write_fields(&arm.fields, text, depth + 1);
            }
            text.push_str(" }");
        }
        // A type of a later language version, which no spec here has.
        _ => text.push('…'),
    }
}

fn write_fields(fields: &[gecode_iris_sema::prepare::Field], text: &mut String, depth: usize) {
    if fields.is_empty() {
        text.push_str("{}");
        return;
    }
    text.push_str("{ ");
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            text.push_str(", ");
        }
        text.push_str(&field.name);
        text.push_str(": ");
        write_schema(&field.schema, text, depth + 1);
    }
    text.push_str(" }");
}

/// The shapes of locals, binders and computed fields, which the reader spec
/// does not spell, after their names.
fn inlay_hints(document: &Document, range: TextRange, positions: &Positions) -> Vec<InlayHint> {
    let root = document.cached_syntax().expect("the document was analyzed");
    let mut hints: Vec<_> = names(document)
        .definitions()
        .iter()
        .filter_map(|definition| {
            let Site::Spec(name) = definition.site else {
                return None;
            };
            let shown = match definition.kind {
                DefinitionKind::Local | DefinitionKind::Binder => true,
                DefinitionKind::Field => is_computed(&root, name),
                _ => false,
            };
            if !shown || !range.contains_inclusive(name.end()) {
                return None;
            }
            let schema = definition.schema.as_ref()?;
            Some(InlayHint {
                position: positions.at(name.end()),
                label: InlayHintLabel::String(format!(": {}", schema_text(schema))),
                kind: Some(InlayHintKind::TYPE),
                text_edits: None,
                tooltip: None,
                padding_left: None,
                padding_right: Some(true),
                data: None,
            })
        })
        .collect();
    hints.sort_by_key(|hint| (hint.position.line, hint.position.character));
    hints
}

/// Whether the name at `name` names a computed field, `NAME = expr`.
fn is_computed(root: &SyntaxNode, name: TextRange) -> bool {
    token_at(root, name.start())
        .and_then(|token| {
            std::iter::successors(token.next_token(), SyntaxToken::next_token)
                .find(|token| token.kind() != K::Whitespace)
        })
        .is_some_and(|token| token.text() == "=")
}

fn merge_hints(declarations: Vec<InlayHint>, samples: Vec<InlayHint>) -> Vec<InlayHint> {
    merge_hints_counted(declarations, samples, &mut HintWork::default())
}
#[derive(Default)]
struct HintWork {
    #[cfg(test)]
    visits: usize,
}
impl HintWork {
    #[inline]
    fn visit(&mut self) {
        #[cfg(test)]
        {
            self.visits += 1;
        }
    }
}
fn merge_hints_counted(
    declarations: Vec<InlayHint>,
    samples: Vec<InlayHint>,
    work: &mut HintWork,
) -> Vec<InlayHint> {
    let mut declarations = declarations.into_iter().peekable();
    let mut samples = samples.into_iter().peekable();
    let mut hints = Vec::new();
    while let (Some(a), Some(b)) = (declarations.peek(), samples.peek()) {
        work.visit();
        if a.position <= b.position {
            hints.push(declarations.next().expect("peeked"));
        } else {
            hints.push(samples.next().expect("peeked"));
        }
    }
    hints.extend(declarations);
    hints.extend(samples);
    hints
}

/// What the cursor can complete.
#[derive(Debug, PartialEq, Eq)]
enum Context {
    /// The start of a statement.
    Statement,
    /// A reader after `:`, `=` of `type`, `]` or a reader keyword.
    Reader,
    /// An expression.
    Expression,
    /// A field, member or constant after `.`; the node is the base.
    Member(SyntaxNode),
    /// A tag after `is`; the node is the operand.
    Tag(SyntaxNode),
    /// Inside a comment or string.
    None,
}

fn completions(
    document: &Document,
    offset: TextSize,
    positions: &Positions,
    options: &Options,
) -> Vec<CompletionItem> {
    let root = document.cached_syntax().expect("the document was analyzed");
    let names = names(document);
    let (context, word) = completion_site(&root, &document.source, offset);
    let prefix = &document.source[usize::from(word.start())..usize::from(offset)];
    let range = positions.range(word);
    let mut items = Items {
        range,
        prefix,
        offered: HashSet::new(),
        items: Vec::new(),
    };
    match context {
        Context::None => {}
        Context::Statement => {
            let top = !root
                .descendants()
                .any(|node| node.kind() == K::Block && node.text_range().contains(offset));
            for doc in builtins::starts(Kind::Statement)
                .chain(builtins::starts(Kind::Setting).filter(|_| top))
            {
                items.builtin(doc, options);
            }
        }
        Context::Reader => {
            for id in names.visible_at(offset) {
                let definition = names.definition(id);
                if definition.kind == DefinitionKind::Reader {
                    items.name(&definition.name, CompletionItemKind::CLASS, definition);
                }
            }
            // `line` starts a statement and also prefixes a reader.
            for doc in builtins::starts(Kind::Reader).chain(builtins::documentation("line")) {
                items.builtin(doc, options);
            }
        }
        Context::Expression => {
            for id in names.visible_at(offset) {
                let definition = names.definition(id);
                if !matches!(
                    definition.kind,
                    DefinitionKind::Reader | DefinitionKind::Tag
                ) && definition.name != "_"
                {
                    items.name(&definition.name, CompletionItemKind::VARIABLE, definition);
                }
            }
            for definition in names.definitions() {
                if definition.kind == DefinitionKind::Namespace {
                    items.name(&definition.name, CompletionItemKind::MODULE, definition);
                }
            }
            for word in ["true", "false"] {
                items.word(word, CompletionItemKind::KEYWORD);
            }
            for doc in builtins::starts(Kind::Function) {
                items.builtin(doc, options);
            }
        }
        Context::Member(base) => match base_of(&base, names, offset) {
            Some(Base::Namespace(namespace)) => {
                for (member, definition) in constants(names, namespace) {
                    items.name(member, CompletionItemKind::CONSTANT, definition);
                }
            }
            Some(Base::Value(schema)) => {
                for (field, schema) in members(&schema) {
                    items.typed(&field, CompletionItemKind::FIELD, &schema);
                }
            }
            None => {}
        },
        Context::Tag(operand) => {
            if let Some(Base::Value(schema)) = base_of(&operand, names, offset)
                && let Schema::Variant(arms) = variant(&schema)
            {
                for arm in arms {
                    items.typed(
                        &arm.tag,
                        CompletionItemKind::ENUM_MEMBER,
                        &Schema::Record(arm.fields.clone()),
                    );
                }
            }
        }
    }
    items.items
}

struct Items<'a> {
    range: Range,
    prefix: &'a str,
    offered: HashSet<String>,
    items: Vec<CompletionItem>,
}

impl Items<'_> {
    fn accepts(&mut self, label: &str) -> bool {
        label.starts_with(self.prefix) && self.offered.insert(label.to_owned())
    }
    fn word(&mut self, label: &str, kind: CompletionItemKind) {
        self.plain(label, kind, None::<fn() -> String>);
    }
    fn name(&mut self, label: &str, kind: CompletionItemKind, definition: &Definition) {
        self.plain(label, kind, Some(|| describe(definition, false)));
    }
    fn typed(&mut self, label: &str, kind: CompletionItemKind, schema: &Schema) {
        self.plain(label, kind, Some(|| schema_text(schema)));
    }
    /// Offers `label` as itself, with a detail computed only when offered.
    fn plain(
        &mut self,
        label: &str,
        kind: CompletionItemKind,
        detail: Option<impl FnOnce() -> String>,
    ) {
        if self.accepts(label) {
            self.items.push(CompletionItem {
                label: label.into(),
                kind: Some(kind),
                detail: detail.map(|detail| detail()),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
                    self.range,
                    label.into(),
                ))),
                ..CompletionItem::default()
            });
        }
    }
    fn builtin(&mut self, doc: &builtins::Documentation, options: &Options) {
        if !self.accepts(doc.name) {
            return;
        }
        let snippet = options.snippets && doc.kind == Kind::Function;
        let new_text = match (snippet, doc.name) {
            (false, name) => name.into(),
            (true, "all" | "any" | "sum") => format!(
                "{}(${{1:x}} in ${{2:values}}: ${{3:condition}})$0",
                doc.name
            ),
            (true, name) => format!("{name}(${{1}})$0"),
        };
        self.items.push(CompletionItem {
            label: doc.name.into(),
            kind: Some(match doc.kind {
                Kind::Reader => CompletionItemKind::CLASS,
                Kind::Function => CompletionItemKind::FUNCTION,
                _ => CompletionItemKind::KEYWORD,
            }),
            documentation: Some(Documentation::MarkupContent(
                doc.markup(options.completion_markdown),
            )),
            insert_text_format: Some(if snippet {
                InsertTextFormat::SNIPPET
            } else {
                InsertTextFormat::PLAIN_TEXT
            }),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
                self.range, new_text,
            ))),
            ..CompletionItem::default()
        });
    }
}

/// The context of the cursor at `offset` and the word it replaces.
fn completion_site(root: &SyntaxNode, source: &str, offset: TextSize) -> (Context, TextRange) {
    let mut word = TextRange::empty(offset);
    // The token that ends at or holds the cursor, and the one before it.
    let mut touching = None;
    let mut previous: Option<SyntaxToken> = None;
    for token in root
        .descendants_with_tokens()
        .filter_map(SyntaxElement::into_token)
    {
        let range = token.text_range();
        if range.start() >= offset {
            break;
        }
        if range.end() >= offset {
            touching = Some(token.clone());
        } else if !matches!(token.kind(), K::Whitespace | K::Comment) {
            previous = Some(token.clone());
        }
    }
    if let Some(token) = &touching {
        match token.kind() {
            K::Comment => return (Context::None, word),
            K::String | K::Invalid if token.text_range().end() > offset || !closed(token) => {
                return (Context::None, word);
            }
            K::Ident => {
                word = TextRange::new(token.text_range().start(), offset);
            }
            K::Whitespace => {}
            _ => previous = Some(token.clone()),
        }
    }
    let line_start = source[..usize::from(word.start())]
        .rfind(['\n', '\r'])
        .map_or(0, |at| at + 1);
    let starts_line = source[line_start..usize::from(word.start())]
        .trim()
        .is_empty();
    let Some(previous) = previous else {
        return (Context::Statement, word);
    };
    let parent = previous.parent().map(|node| node.kind());
    let context = match (previous.text(), parent) {
        (".", Some(K::Field)) => previous
            .parent()
            .and_then(|field| field.first_child())
            .map_or(Context::None, Context::Member),
        ("is", Some(K::TagTest)) => previous
            .parent()
            .and_then(|test| test.first_child())
            .map_or(Context::None, Context::Tag),
        (":", Some(K::Declaration | K::Capture | K::Arm | K::Param)) => Context::Reader,
        ("=", Some(K::TypeDefinition)) => Context::Reader,
        ("]", Some(K::ArrayReader)) => Context::Reader,
        ("line" | "then" | "else" | "after" | "of", _) if previous.kind() == K::Ident => {
            Context::Reader
        }
        ("{" | "}" | ",", Some(K::Block | K::Sections)) => Context::Statement,
        _ if starts_line && !inside_brackets(&previous) => Context::Statement,
        _ => Context::Expression,
    };
    (context, word)
}

/// Whether a string token has its closing quote.
fn closed(token: &SyntaxToken) -> bool {
    let text = token.text();
    text.len() >= 2 && text.ends_with('"') && !text.ends_with("\\\"")
}

/// Whether `token` lies inside parentheses or brackets that continue on
/// the next line.
fn inside_brackets(token: &SyntaxToken) -> bool {
    token.parent_ancestors().any(|node| {
        matches!(
            node.kind(),
            K::Parenthesized | K::Call | K::Comprehension | K::IndexExpression | K::Dimension
        ) && node
            .last_token()
            .is_none_or(|last| !matches!(last.text(), ")" | "]"))
    })
}

/// What the base of `.` or the operand of `is` denotes.
enum Base<'a> {
    Value(Schema),
    Namespace(&'a str),
}

/// The base expression `node` resolved from its spelling and the names
/// visible at `offset`, so that it works while the expression around it is
/// incomplete.
fn base_of<'a>(node: &SyntaxNode, names: &'a NameIndex, offset: TextSize) -> Option<Base<'a>> {
    match node.kind() {
        K::Name => {
            let name = node.first_token()?;
            let visible = names.visible_at(offset).into_iter().find(|id| {
                let definition = names.definition(*id);
                definition.name == name.text()
                    && !matches!(
                        definition.kind,
                        DefinitionKind::Reader | DefinitionKind::Tag
                    )
            });
            match visible {
                Some(id) => names.definition(id).schema.clone().map(Base::Value),
                None => names
                    .definitions()
                    .iter()
                    .find(|definition| {
                        definition.kind == DefinitionKind::Namespace
                            && definition.name == name.text()
                    })
                    .map(|definition| Base::Namespace(&definition.name)),
            }
        }
        K::Field => {
            let base = base_of(&node.first_child()?, names, offset)?;
            let member = node.last_token().filter(|token| token.kind() == K::Ident)?;
            match base {
                Base::Value(schema) => select(&schema, member.text()).map(Base::Value),
                Base::Namespace(namespace) => constants(names, namespace)
                    .find(|(name, _)| *name == member.text())
                    .and_then(|(_, definition)| definition.schema.clone())
                    .map(Base::Value),
            }
        }
        K::IndexExpression => match base_of(&node.first_child()?, names, offset)? {
            Base::Value(schema) => match schema.required() {
                Schema::Array(element) => Some(Base::Value((**element).clone())),
                Schema::Matrix(cell) => Some(Base::Value(Schema::Array(cell.clone()))),
                _ => None,
            },
            Base::Namespace(_) => None,
        },
        K::Parenthesized => base_of(&node.first_child()?, names, offset),
        _ => None,
    }
}

/// The constants of `namespace`.
fn constants<'a>(
    names: &'a NameIndex,
    namespace: &str,
) -> impl Iterator<Item = (&'a str, &'a Definition)> {
    let namespace = names
        .definitions()
        .iter()
        .position(|definition| {
            definition.kind == DefinitionKind::Namespace && definition.name == namespace
        })
        .map(DefinitionId);
    names
        .definitions()
        .iter()
        .enumerate()
        // A namespace's constants follow it.
        .skip_while(move |(id, _)| Some(DefinitionId(*id)) != namespace)
        .skip(1)
        .take_while(|(_, definition)| definition.kind == DefinitionKind::Constant)
        .map(|(_, definition)| (definition.name.as_str(), definition))
}

/// The field `name` of `schema`, projected through arrays and optional
/// values, or a member of a variant.
fn select(schema: &Schema, name: &str) -> Option<Schema> {
    match schema {
        Schema::Record(fields) => fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| field.schema.clone()),
        Schema::Array(element) => {
            select(element, name).map(|schema| Schema::Array(Box::new(schema)))
        }
        Schema::Optional(inner) => select(inner, name).map(Schema::optional),
        Schema::Variant(arms) => {
            let found: Vec<_> = arms
                .iter()
                .filter_map(|arm| arm.fields.iter().find(|field| field.name == name))
                .collect();
            let schema = found.first()?.schema.clone();
            Some(if found.len() == arms.len() {
                schema
            } else {
                schema.optional()
            })
        }
        _ => None,
    }
}

/// The fields and members `.` can select on values of `schema`.
fn members(schema: &Schema) -> Vec<(String, Schema)> {
    match schema {
        Schema::Record(fields) => fields
            .iter()
            .map(|field| (field.name.clone(), field.schema.clone()))
            .collect(),
        Schema::Array(element) | Schema::Optional(element) => members(element),
        Schema::Variant(arms) => {
            let mut members: Vec<(String, Schema)> = Vec::new();
            for field in arms.iter().flat_map(|arm| &arm.fields) {
                if !members.iter().any(|(name, _)| *name == field.name)
                    && let Some(schema) = select(schema, &field.name)
                {
                    members.push((field.name.clone(), schema));
                }
            }
            members
        }
        _ => Vec::new(),
    }
}

/// The variant inside arrays and optional values of `schema`.
fn variant(schema: &Schema) -> &Schema {
    match schema {
        Schema::Array(element) | Schema::Optional(element) => variant(element),
        _ => schema,
    }
}

#[cfg(test)]
mod sample_hint_tests {
    use super::*;
    #[test]
    fn hint_streams_merge_in_source_order_with_linear_work() {
        let measure = |n: u32| {
            let hint = |character| InlayHint {
                position: Position::new(0, character),
                label: InlayHintLabel::String("hint".into()),
                kind: None,
                text_edits: None,
                tooltip: None,
                padding_left: None,
                padding_right: None,
                data: None,
            };
            let mut work = HintWork::default();
            let hints = merge_hints_counted(
                (0..n).map(|i| hint(2 * i)).collect(),
                (0..n).map(|i| hint(2 * i + 1)).collect(),
                &mut work,
            );
            assert_eq!(hints.len(), 2 * n as usize);
            assert!(
                hints
                    .windows(2)
                    .all(|pair| pair[0].position < pair[1].position)
            );
            work.visits
        };
        let small = measure(128);
        let large = measure(512);
        assert!(large <= 6 * small);
        assert_eq!(large, 1023);
    }
}
