mod expressions;
mod patterns;
mod sections;
mod tree;
mod types;
mod work;

use crate::{
    Diagnostic, DiagnosticCode as C, DiagnosticPhase, ParseCheck, ParseCheckKind as Check,
    SHOWN_BYTES, SourceLocation, SyntaxKind as K, TextSize,
    diagnostic::text_range,
    lexer::{Lexed, Token},
    shown_text,
};
use std::{borrow::Borrow, collections::HashMap, ops::Range, sync::Arc};
pub(crate) use tree::BuiltTree;
use tree::TreeBuilder;

type PResult<T = ()> = Result<T, ()>;

/// The nesting maxima of this implementation. Exceeding one stops the parse
/// with a [`C::Nesting`] diagnostic, a resource stop rather than a language
/// error (Specification, errors.md, "Resource and I/O stops"). They bound
/// the depth of the tree rather than of the parser's own calls, since every
/// later pass over the tree recurses: a flat operator chain counts each
/// operator, and the reader of a block field counts as a reader inside the
/// reader of its block. Each kind reaches its maximum alone within the 2 MiB
/// stack of a spawned thread in a debug build, which parsing, formatting and
/// generating views measured with half the stack or more to spare.
/// Preparation counts readers and expressions together against its own
/// maximum, since named readers nest further than any definition and the
/// kinds nest in one another.
pub(crate) const MAX_BLOCK_DEPTH: usize = 256;
/// The deepest nesting of readers, which at least 256 blocks need.
pub(crate) const MAX_READER_DEPTH: usize = 320;
pub(crate) const MAX_EXPRESSION_DEPTH: usize = 256;

struct Stream {
    text: String,
    tokens: Vec<Token>,
    pos: usize,
    /// None for outer source; otherwise indexed by decoded byte boundary.
    raw_offsets: Option<Vec<usize>>,
    eof_line: usize,
}

impl Stream {
    fn new(text: String, tokens: Vec<Token>) -> Self {
        let eof_line = text.bytes().filter(|&byte| byte == b'\n').count() + 1;
        Self {
            text,
            tokens,
            pos: 0,
            raw_offsets: None,
            eof_line,
        }
    }
    fn significant(&self, from: usize) -> usize {
        let mut pos = from;
        while self.tokens.get(pos).is_some_and(Token::is_trivia) {
            pos += 1;
        }
        pos
    }
    fn raw_offset(&self, offset: usize) -> usize {
        self.raw_offsets.as_ref().map_or(offset, |map| map[offset])
    }
    fn raw_range(&self, range: Range<usize>) -> Range<usize> {
        self.raw_offset(range.start)..self.raw_offset(range.end)
    }
}

struct Parser<'a> {
    source: &'a str,
    origin: Arc<str>,
    stream: Stream,
    builder: TreeBuilder,
    diagnostics: Vec<Diagnostic>,
    checks: Vec<ParseCheck>,
    /// Where the statement or section arm being parsed starts.
    owner: TextSize,
    block_depth: usize,
    reader_depth: usize,
    expression_depth: usize,
    /// Whether a nesting maximum stopped the parse: every later token reads
    /// as the end of the spec, and only the stop is reported.
    stopped: bool,
    // Declaration order supports scope rollback; counts retain shadowed names.
    type_names: Vec<TypeName>,
    type_name_counts: HashMap<TypeName, usize>,
}

/// A declared type name. Scaling tests count comparisons with source text,
/// so a scan over earlier declarations shows up as work.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TypeName(String);
impl PartialEq<str> for TypeName {
    fn eq(&self, other: &str) -> bool {
        work::record();
        self.0 == other
    }
}
impl Borrow<str> for TypeName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

pub(crate) fn parse(
    source: &str,
    origin: Arc<str>,
    lexed: Lexed,
) -> (BuiltTree, Vec<Diagnostic>, Vec<ParseCheck>) {
    let mut parser = Parser {
        source,
        origin,
        stream: Stream::new(source.into(), lexed.tokens),
        builder: TreeBuilder::default(),
        diagnostics: lexed.diagnostics,
        checks: Vec::new(),
        owner: TextSize::new(0),
        block_depth: 0,
        reader_depth: 0,
        expression_depth: 0,
        stopped: false,
        type_names: Vec::new(),
        type_name_counts: HashMap::new(),
    };
    parser.start(K::Root);
    while !parser.eof() {
        parser.statement(true, false);
        parser.separator();
    }
    parser.rest();
    parser.finish();
    (parser.builder.finish(), parser.diagnostics, parser.checks)
}

impl Parser<'_> {
    fn raw_position(&self) -> TextSize {
        TextSize::new(
            self.stream.raw_offset(
                self.token()
                    .map_or(self.stream.text.len(), |t| t.range.start),
            ) as u32,
        )
    }
    fn checkpoint(&mut self, kind: Check, target: TextSize) {
        let range = self
            .token()
            .map_or(self.stream.text.len()..self.stream.text.len(), |t| {
                t.range.clone()
            });
        let range = self.stream.raw_range(range);
        self.checks.push(ParseCheck {
            kind,
            target,
            owner: self.owner,
            range: text_range(range.start, range.end),
            location: SourceLocation {
                origin: self.origin.clone(),
                line: self.line(),
                column: None,
            },
        });
    }
    /// Parse what starts at the current token, which owns the checks in it.
    fn owning<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        let start = self.raw_position();
        let outer = std::mem::replace(&mut self.owner, start);
        let result = parse(self);
        self.owner = outer;
        result
    }
    fn start(&mut self, kind: K) {
        self.builder.start_node(kind.into());
    }
    fn finish(&mut self) {
        self.builder.finish_node();
    }
    fn position(&self) -> usize {
        self.stream.significant(self.stream.pos)
    }
    fn token(&self) -> Option<&Token> {
        if self.stopped {
            return None;
        }
        self.stream.tokens.get(self.position())
    }
    fn kind(&self) -> Option<K> {
        self.token().map(|token| token.kind)
    }
    fn text(&self) -> &str {
        self.token()
            .map_or("", |token| &self.stream.text[token.range.clone()])
    }
    fn at(&self, text: &str) -> bool {
        matches!(self.kind(), Some(K::Ident | K::Punct)) && self.text() == text
    }
    fn eof(&self) -> bool {
        self.token().is_none()
    }
    fn line(&self) -> usize {
        self.token()
            .map_or(self.stream.eof_line, |token| token.line)
    }
    fn raw_token(&mut self, kind: K, range: Range<usize>) {
        self.builder.token(kind.into(), &self.source[range]);
    }
    fn emit_current(&mut self) {
        let token = &self.stream.tokens[self.stream.pos];
        let kind = token.kind;
        let range = self.stream.raw_range(token.range.clone());
        self.raw_token(kind, range);
        self.stream.pos += 1;
    }
    fn trivia(&mut self) {
        while self
            .stream
            .tokens
            .get(self.stream.pos)
            .is_some_and(Token::is_trivia)
        {
            self.emit_current();
        }
    }
    fn bump(&mut self) {
        self.trivia();
        if !self.eof() {
            self.emit_current();
        }
    }
    fn eat(&mut self, text: &str) -> bool {
        if self.at(text) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn require(&mut self, text: &str) -> PResult {
        if self.eat(text) {
            Ok(())
        } else {
            self.fail(C::Syntax, format!("expected '{text}'"))
        }
    }
    fn require_kind(&mut self, kind: K) -> PResult {
        if self.kind() == Some(kind) {
            self.bump();
            Ok(())
        } else {
            self.fail(
                C::Syntax,
                format!(
                    "expected {}",
                    match kind {
                        K::Ident => "a field name",
                        K::Integer => "an integer",
                        K::String => "a string",
                        _ => unreachable!("required token class"),
                    }
                ),
            )
        }
    }
    fn diagnostic(&mut self, code: C, message: impl Into<String>) {
        let range = self
            .token()
            .map_or(self.stream.text.len()..self.stream.text.len(), |token| {
                token.range.clone()
            });
        let range = self.stream.raw_range(range);
        self.report(code, message.into(), range, self.line());
    }
    fn diagnostic_at(&mut self, code: C, message: impl Into<String>, token: &Token) {
        self.report(
            code,
            message.into(),
            self.stream.raw_range(token.range.clone()),
            token.line,
        );
    }
    fn report(&mut self, code: C, message: String, range: Range<usize>, line: usize) {
        if self.stopped {
            return;
        }
        self.checkpoint(
            Check::Diagnostic(self.diagnostics.len()),
            TextSize::new(range.start as u32),
        );
        self.diagnostics.push(Diagnostic {
            code,
            message,
            range: text_range(range.start, range.end),
            location: SourceLocation {
                origin: self.origin.clone(),
                line,
                column: Some(
                    self.source[..range.start]
                        .rsplit('\n')
                        .next()
                        .unwrap_or("")
                        .len()
                        + 1,
                ),
            },
            phase: DiagnosticPhase::Parsing,
        });
        self.start(K::Error);
        self.finish();
    }
    fn found(&self) -> String {
        match self.kind() {
            None => "end of spec".into(),
            Some(K::String) => format!(
                "\"{}\"",
                shown_text(&crate::lexer::decode_string_start(self.text(), SHOWN_BYTES))
            ),
            _ => format!("'{}'", shown_text(self.text())),
        }
    }
    /// Stop the parse at the current token: a nesting maximum is exceeded.
    fn stop<T>(&mut self, message: &str) -> PResult<T> {
        self.diagnostic(C::Nesting, format!("{message} for this implementation"));
        self.stopped = true;
        Err(())
    }
    /// The tokens that remain in the current stream, in an error node if any
    /// is significant: those a stop or a failure left unparsed.
    fn rest(&mut self) {
        if self.stream.significant(self.stream.pos) < self.stream.tokens.len() {
            self.start(K::Error);
            while self.stream.significant(self.stream.pos) < self.stream.tokens.len() {
                self.trivia();
                self.emit_current();
            }
            self.finish();
        }
        self.trivia();
    }
    fn fail<T>(&mut self, code: C, message: impl Into<String>) -> PResult<T> {
        let message = message.into();
        let message = if message.starts_with("expected ") {
            format!("{message}, found {}", self.found())
        } else {
            message
        };
        self.diagnostic(code, message);
        Err(())
    }
    /// A name. Whether it may be declared, the discard name `_` included,
    /// is for name resolution.
    fn name(&mut self) -> PResult<String> {
        self.described_name("a name")
    }
    fn described_name(&mut self, description: &str) -> PResult<String> {
        if self.kind() != Some(K::Ident) {
            return self.fail(C::Syntax, format!("expected {description}"));
        }
        let name = self.text().to_owned();
        self.bump();
        Ok(name)
    }
    fn declaration_ahead(&self) -> bool {
        let mut pos = self.position();
        if self
            .stream
            .tokens
            .get(pos)
            .is_none_or(|token| token.kind != K::Ident)
        {
            return false;
        }
        pos = self.stream.significant(pos + 1);
        while self.token_at(pos, "[") {
            let mut depth = 1;
            pos += 1;
            while pos < self.stream.tokens.len() && depth > 0 {
                if self.token_at(pos, "[") {
                    depth += 1;
                }
                if self.token_at(pos, "]") {
                    depth -= 1;
                }
                pos += 1;
            }
            if depth != 0 {
                return false;
            }
            pos = self.stream.significant(pos);
        }
        self.token_at(pos, ":") || self.token_at(pos, "=")
    }
    fn token_at(&self, pos: usize, text: &str) -> bool {
        self.stream.tokens.get(pos).is_some_and(|token| {
            matches!(token.kind, K::Ident | K::Punct)
                && &self.stream.text[token.range.clone()] == text
        })
    }
    fn option(&self, text: &str) -> bool {
        self.at(text) && !self.declaration_ahead()
    }

    /// Statement owns its node and recovery; production methods only recognize
    /// their contents. A failed statement cannot leave the builder unbalanced.
    fn statement(&mut self, top: bool, first_in_repeat: bool) {
        let before = self.position();
        let declaration = !(top && self.at("format")) && self.declaration_ahead();
        let kind = if declaration {
            K::Declaration
        } else {
            match self.text() {
                "format" => K::Format,
                "comment" | "stop" | "separators" | "ignore" => K::Setting,
                "expect" => K::Expect,
                "param" => K::Param,

                "type" => K::TypeDefinition,
                "line" => K::Line,

                "skip" => K::Skip,

                "instances" => K::Instances,
                "sections" => K::Sections,

                "let" => K::Let,
                "check" => K::Check,
                _ => K::Error,
            }
        };
        self.trivia();
        self.start(kind);
        let result = self.owning(|parser| parser.statement_contents(kind, first_in_repeat));
        if result.is_err() {
            self.recover_statement(before, top);
        }
        self.finish();
    }
    fn statement_contents(&mut self, kind: K, first_in_repeat: bool) -> PResult {
        if kind == K::Declaration {
            return self.declaration();
        }
        if kind == K::Error {
            // A statement can start with a name, which `:` or `=` follows:
            // the token after it is the unexpected one.
            if self.kind() != Some(K::Ident) {
                return self.fail(C::Syntax, "expected a statement");
            }
            let name = self.text().to_owned();
            self.bump();
            return self.fail(C::Syntax, after_unknown_statement(&name));
        }
        // Settings, `format` and `instances` parse in every block; where
        // they may occur is for preparation to check.
        if kind == K::Format {
            return self.format();
        }
        if kind == K::Each && !first_in_repeat {
            self.bump();
            return self.fail(
                C::Placement,
                "'each' must be the first statement of a repeat, and comes at most once",
            );
        }
        let keyword = self.text().to_owned();
        self.bump();
        match kind {
            K::Setting => match keyword.as_str() {
                "comment" => self.strings("a line prefix"),
                "stop" => self.string("a line prefix"),
                "ignore" => self.require_words(&["blank", "lines"]),
                _ => self.string("separator characters"),
            },
            K::Expect => self.string("a literal token"),
            K::Each => self.described_name("a name for each record").map(|_| ()),
            K::Param => {
                self.described_name("a parameter name")?;
                self.require(":")?;
                self.read_type()?;
                if self.eat("=") {
                    self.expression()?;
                }
                Ok(())
            }
            K::Let => {
                self.name()?;
                self.require("=")?;
                self.expression().map(|_| ())
            }
            K::Check => {
                self.expression()?;
                if self.eat("at") {
                    self.path()?;
                }
                self.require_kind(K::String)
            }
            K::TypeDefinition => {
                let target = self.raw_position();
                let name = self.described_name("a type name")?;
                self.checkpoint(Check::TypeDefinitionName, target);
                self.require("=")?;
                self.read_type()?;
                self.checkpoint(Check::TypeDefinitionComplete, target);
                work::record();
                let name = TypeName(name);
                *self.type_name_counts.entry(name.clone()).or_default() += 1;
                self.type_names.push(name);
                Ok(())
            }
            K::List => {
                self.name()?;
                self.require(":")?;
                let target = self.raw_position();
                self.read_type()?;
                self.checkpoint(Check::ReadForm, target);
                self.require("until")?;
                if !self.eat("eol") {
                    self.expression()?;
                }
                self.expression_option("offset", K::Offset)
            }
            K::Line => self.line_statement(),
            K::Find => self.pattern(),
            K::Skip => self.require_words(&["blank", "lines"]),
            K::Index => self.expression().map(|_| ()),
            K::Repeat => {
                if self.eat("until") {
                    if !self.eat("eof") {
                        self.terminators()?;
                    }
                } else {
                    self.expression()?;
                }
                if self.eat("as") {
                    self.described_name("a name for the records")?;
                }
                self.block(true)
            }
            K::Instances => {
                self.instances_header()?;
                self.block(false)
            }
            K::Sections => self.sections(),
            K::If => self.if_contents(),
            _ => unreachable!("statement kind is dispatched above"),
        }
    }
    /// The optional count atom and `key PATH` between `instances` and its
    /// block. Only a bare `key` starts the key path, so `instances (key)`
    /// counts with a value called key.
    fn instances_header(&mut self) -> PResult {
        if !self.at("{") && !self.at("key") {
            self.postfix()?;
        }
        if self.eat("key") {
            self.path()?;
        }
        Ok(())
    }
    /// `line of STRING`, a whole-line pattern, or a block read from one line.
    fn line_statement(&mut self) -> PResult {
        if self.eat("of") {
            self.string("the repeated character")
        } else if self.at("{") {
            self.block(false)
        } else {
            self.pattern()
        }
    }
    fn require_words(&mut self, words: &[&str]) -> PResult {
        words.iter().try_for_each(|word| self.require(word))
    }
    fn declaration(&mut self) -> PResult {
        self.name()?;
        if self.eat("=") {
            self.expression().map(|_| ())
        } else {
            self.require(":")?;
            self.read_type()
        }
    }
    fn separator(&mut self) {
        if self.eat(",") || self.eof() || self.at("}") {
            return;
        }
        if !self.newline_before() {
            self.diagnostic(C::Syntax, "expected a newline or comma between statements");
        }
    }
    /// Whether the trivia before the current token contains a line break.
    fn newline_before(&self) -> bool {
        self.stream.tokens[self.stream.pos..self.position()]
            .iter()
            .any(|token| self.stream.text[token.range.clone()].contains('\n'))
    }
    fn expression_option(&mut self, keyword: &str, kind: K) -> PResult {
        if self.option(keyword) {
            let target = self.raw_position();
            self.start(kind);
            self.bump();
            self.checkpoint(
                if kind == K::Layout {
                    Check::Layout
                } else {
                    Check::Offset
                },
                target,
            );
            let result = self.expression();
            self.finish();
            result?;
        }
        Ok(())
    }
    fn string(&mut self, description: &str) -> PResult {
        if self.kind() == Some(K::String) {
            self.bump();
            Ok(())
        } else {
            self.fail(C::Syntax, format!("expected {description} (a string)"))
        }
    }
    fn strings(&mut self, description: &str) -> PResult {
        self.string(description)?;
        while self.kind() == Some(K::String) {
            self.bump();
        }
        Ok(())
    }
    fn terminators(&mut self) -> PResult {
        self.start(K::Terminators);
        let result = (|| {
            self.strings("a terminating token")?;
            if self.eat("store") {
                self.name()?;
            }
            Ok(())
        })();
        self.finish();
        result
    }
    fn format(&mut self) -> PResult {
        self.bump();
        if !matches!(self.kind(), Some(K::Ident | K::String)) {
            return self.fail(C::Syntax, "expected a format name");
        }
        self.bump();
        loop {
            let pos = self.position();
            if !(self.at("-") || self.at(".")) {
                break;
            }
            let join = &self.stream.tokens[pos];
            let previous = &self.stream.tokens[self.stream.pos - 1];
            let next = self.stream.tokens.get(pos + 1);
            if previous.range.end != join.range.start
                || next.is_none_or(|next| {
                    next.range.start != join.range.end
                        || !matches!(next.kind, K::Ident | K::Integer)
                })
            {
                break;
            }
            self.bump();
            self.bump();
        }
        Ok(())
    }
    fn block(&mut self, repeat: bool) -> PResult {
        self.start(K::Block);
        let result = (|| {
            self.require("{")?;
            if self.block_depth == MAX_BLOCK_DEPTH {
                return self.stop("blocks are nested too deeply");
            }
            self.block_depth += 1;
            let scope = self.type_names.len();
            let mut first = repeat;
            while !self.eof() && !self.at("}") {
                self.statement(false, first);
                self.separator();
                first = false;
            }
            let result = if self.eof() {
                self.fail(C::Syntax, "missing '}'")
            } else {
                self.require("}")
            };
            for name in self.type_names.drain(scope..) {
                work::record();
                let count = self
                    .type_name_counts
                    .get_mut(&name)
                    .expect("every recorded type has a live count");
                *count -= 1;
                if *count == 0 {
                    self.type_name_counts.remove(&name);
                }
            }
            self.block_depth -= 1;
            result
        })();
        self.finish();
        result
    }
    fn if_contents(&mut self) -> PResult {
        self.expression()?;
        self.block(false)?;
        if self.eat("else") {
            if self.at("if") {
                if self.block_depth == MAX_BLOCK_DEPTH {
                    return self.stop("blocks are nested too deeply");
                }
                self.block_depth += 1;
                self.statement(false, false);
                self.block_depth -= 1;
            } else {
                self.block(false)?;
            }
        }
        Ok(())
    }
    fn statement_ahead(&self) -> bool {
        self.declaration_ahead()
            || (self.kind() == Some(K::Ident) && STATEMENT_KEYWORDS.contains(&self.text()))
    }
    fn recover_statement(&mut self, before: usize, top: bool) {
        self.start(K::Error);
        let mut depth = 0usize;
        while !self.eof() {
            if depth == 0
                && ((self.at("}") && !top) || (self.position() > before && self.statement_ahead()))
            {
                break;
            }
            if self.at("{") || self.at("[") || self.at("(") {
                depth += 1;
            }
            if self.at("}") || self.at("]") || self.at(")") {
                depth = depth.saturating_sub(1);
            }
            self.bump();
        }
        self.finish();
    }
}

/// The keywords that begin a statement or setting.
pub(super) const STATEMENT_KEYWORDS: [&str; 14] = [
    "check",
    "comment",
    "expect",
    "format",
    "ignore",
    "instances",
    "let",
    "line",
    "param",
    "sections",
    "separators",
    "skip",
    "stop",
    "type",
];
/// The message at the token after a name that starts no statement: the
/// name of a declaration needs `:` or `=`, unless it is a misspelled keyword.
fn after_unknown_statement(name: &str) -> String {
    let message = format!(
        "expected ':' or '=' after the name '{}', which starts no statement",
        shown_text(name)
    );
    match crate::closest_name(name, STATEMENT_KEYWORDS) {
        Some(keyword) => format!("{message} (did you mean '{keyword}'?)"),
        None => message,
    }
}
