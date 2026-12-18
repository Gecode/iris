//! Resolve readers, settings and result schemas before input exists.
//!
//! Preparation binds every name to an absolute scope level and value slot,
//! expands named readers at each use, and classifies how each open
//! repetition looks for its next element. Execution then follows the plan
//! without consulting the source tree.
mod expressions;
mod patterns;
mod readers;
mod scope;
mod settings;
mod statements;

use crate::{Error, ErrorCode};
use gecode_iris_syntax::{
    Parse, SourceLocation, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Schema {
    Int,
    Bool,
    String,
    Array(Box<Schema>),
    /// Rows of equal length that keep both dimensions, even with no rows.
    Matrix(Box<Schema>),
    Record(Vec<Field>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub schema: Schema,
}
#[derive(Debug, Clone)]
pub struct Prepared {
    pub body: Block,
    pub schema: Schema,
    pub settings: Settings,
}
/// The cursor settings of a reader spec.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Prefixes that make a line, after its padding, a comment line.
    pub comments: Vec<String>,
    /// The prefix that makes a line, after its padding, end logical input.
    pub stop: Option<String>,
    /// Scalars that separate tokens besides space, tab and line breaks.
    pub separators: Vec<char>,
    /// Whether every line boundary skips blank lines.
    pub ignore_blank_lines: bool,
}
/// The statements of one scope. Every statement that binds a value pushes it
/// to the scope's frame in statement order, so a slot is a push index.
#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Statement>,
    /// The fields of the record this block reads. An inline block writes the
    /// enclosing record's fields instead and has none of its own.
    pub fields: Vec<Field>,
}
/// Where a read stores its value: a field of the record being written.
#[derive(Debug, Clone)]
pub struct Target {
    pub name: String,
    pub field: usize,
}
#[derive(Debug, Clone)]
pub enum Statement {
    /// Read a value. Without a target the value is discarded and unbound.
    Read {
        reader: Reader,
        target: Option<Target>,
    },
    /// Bind a computed value, stored in `field` unless it is a local.
    Compute {
        name: String,
        expression: Expression,
        field: Option<usize>,
    },
    Check {
        expression: Expression,
        /// An explicit `at` path to a scalar, which locates a failure in
        /// place of the condition's witness.
        at: Option<Expression>,
        message: String,
        span: TextRange,
    },
    /// Consume one token equal to `text`.
    Expect { text: String, span: TextRange },
    /// Consume one line of copies of `symbol`, after trimming its padding.
    LineOf {
        keyword: TextRange,
        symbol: char,
        span: TextRange,
    },
    /// Consume blank lines at a line boundary.
    SkipBlankLines { keyword: TextRange },
    /// Read a block or pattern in its own scope, writing the fields of the
    /// enclosing record. Afterwards the values in the reader's `exports`
    /// slots are bound in the enclosing scope, in order.
    Inline { reader: Reader, exports: Vec<usize> },
}
#[derive(Debug, Clone)]
pub struct Reader {
    pub kind: ReaderKind,
    pub schema: Schema,
    pub span: TextRange,
}
impl Reader {
    /// The reader a named reader stands for, or this reader.
    pub fn base(&self) -> &Reader {
        match &self.kind {
            ReaderKind::Named(inner) => inner.base(),
            _ => self,
        }
    }
}
#[derive(Debug, Clone)]
pub enum ReaderKind {
    Int {
        lower: Option<Expression>,
        upper: Option<Expression>,
        exclusive: bool,
        adjustment: Option<Adjustment>,
    },
    Word,
    /// The rest of a bounded line, without its outer padding.
    Rest,
    /// The rest of a bounded line, exactly.
    Raw,
    Repeat {
        count: Count,
        /// Whether each element runs in a scope binding its index.
        index: bool,
        element: Box<Reader>,
    },
    Line {
        keyword: TextRange,
        element: Box<Reader>,
    },
    /// `matrix[rows, columns] element`, with int cells read row by row.
    Matrix {
        rows: Expression,
        columns: Expression,
        element: Box<Reader>,
        boundary: RowBoundary,
    },
    Record(Block),
    /// One line matched against a pattern, read in its own scope.
    Pattern {
        keyword: TextRange,
        pattern: Pattern,
    },
    /// A named reader, expanded where it is used.
    Named(Arc<Reader>),
}
/// How the input lines bound the rows of a matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowBoundary {
    /// Each row takes the next tokens across any lines.
    Free,
    /// Each row is exactly one physical line.
    Strict { keyword: TextRange },
    /// Each row starts on a fresh nonblank line and finishes the last line
    /// it uses, which may be several lines later.
    Wrapped { keyword: TextRange },
}
/// `subtract amount`, applied after the bounds.
#[derive(Debug, Clone)]
pub struct Adjustment {
    pub amount: Expression,
    pub keyword: TextRange,
}
/// How a repetition decides its number of elements.
#[derive(Debug, Clone)]
pub enum Count {
    /// An int expression, evaluated before the first element.
    Evaluated(Expression),
    /// An int token, read before the first element.
    Read(Box<Reader>),
    /// Elements while the input has a next item.
    Open {
        start: InputStart,
        brackets: TextRange,
    },
    /// Elements until a blank line, or also the logical end.
    UntilBlank { or_eof: bool, keyword: TextRange },
    /// Elements until a token converts to the sentinel.
    Sentinel { value: Sentinel, keyword: TextRange },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sentinel {
    Int(i64),
    String(String),
}
/// The first input operation of a reader: a token, or a physical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputStart {
    Token,
    /// `keyword` is the `line` that starts the line, which a partly used
    /// line is finished for.
    Line {
        keyword: TextRange,
    },
}
#[derive(Debug, Clone)]
pub struct Pattern {
    pub items: Vec<PatternItem>,
    /// The quoted pattern string.
    pub span: TextRange,
}
#[derive(Debug, Clone)]
pub enum PatternItem {
    /// Literal text. Padding may precede a leading colon and follow a
    /// trailing one.
    Text(String),
    /// One or more spaces or tabs, or none when `optional` beside a colon.
    Blank { optional: bool },
    Capture {
        reader: Box<Reader>,
        target: Option<Target>,
    },
}
#[derive(Debug, Clone)]
pub struct Expression {
    pub kind: ExpressionKind,
    pub schema: Schema,
    pub span: TextRange,
}
#[derive(Debug, Clone)]
pub enum ExpressionKind {
    Int(i64),
    Bool(bool),
    String(String),
    /// The value in `slot` of the frame at absolute scope `level`.
    Binding {
        level: usize,
        slot: usize,
    },
    Field {
        base: Box<Expression>,
        slot: usize,
    },
    Index {
        subscript: TextRange,
        base: Box<Expression>,
        index: Box<Expression>,
    },
    Unary {
        operator_span: TextRange,
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        operator_span: TextRange,
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Call {
        function: Function,
        name_span: TextRange,
        argument: Box<Expression>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    /// `-`, on an int.
    Negate,
    /// `!`, on a bool.
    Not,
}
/// A binary operator, grouped by the types of its operands and result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    /// Short-circuiting, from bools to a bool.
    Logical(LogicalOperator),
    /// From ints to a bool.
    Comparison(ComparisonOperator),
    /// Checked, from ints to an int.
    Arithmetic(ArithmeticOperator),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOperator {
    And,
    Or,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonOperator {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}
/// A function of one array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    /// The number of elements.
    Size,
    /// Whether no two int elements are equal.
    Distinct,
    /// The checked sum of int elements, zero when empty.
    Sum,
    /// The least int element, failing when empty.
    Min,
    /// The greatest int element, failing when empty.
    Max,
}

/// Prepare the reader spec of a parse without diagnostics.
pub fn prepare(parsed: &Parse) -> Result<Prepared, Error> {
    if let Some(diagnostic) = parsed.diagnostics().first() {
        return Err(diagnostic.into());
    }
    let mut resolver = Resolver::new(parsed);
    let (settings, body) = resolver.root(&parsed.syntax())?;
    Ok(Prepared {
        schema: Schema::Record(body.fields.clone()),
        body,
        settings,
    })
}

/// Whether a reader is resolved inside a bounded line. Definitions of named
/// readers are checked without knowing where they will be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum LineContext {
    Unbounded,
    Bounded,
    Unknown,
}
struct Resolver<'a> {
    parsed: &'a Parse,
    source: String,
    settings: Settings,
    scopes: scope::Scopes,
}
impl<'a> Resolver<'a> {
    fn new(parsed: &'a Parse) -> Self {
        Self {
            parsed,
            source: parsed.syntax().to_string(),
            settings: Settings::default(),
            scopes: scope::Scopes::default(),
        }
    }
    fn error(&self, code: ErrorCode, span: TextRange, message: &str) -> Error {
        let prefix = &self.source[..usize::from(span.start())];
        Error {
            code,
            message: message.into(),
            range: span,
            owner: None,
            location: SourceLocation {
                origin: self.parsed.origin().into(),
                line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
                column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
            },
        }
    }
    /// A construct the live reader does not implement yet.
    fn unsupported(&self, span: TextRange, construct: &str) -> Error {
        self.error(
            ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Syntax),
            span,
            &format!("{construct} is not implemented yet"),
        )
    }
}
/// The significant tokens directly inside `node`.
fn tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
        .collect()
}
/// The range from the first to the last significant token of `node`.
fn span(node: &SyntaxNode) -> TextRange {
    let mut significant = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment));
    let first = significant.next().expect("a node has a significant token");
    let last = significant.last().unwrap_or_else(|| first.clone());
    TextRange::new(first.text_range().start(), last.text_range().end())
}
/// The span of the first token of `node` spelled `text`.
fn keyword(node: &SyntaxNode, text: &str) -> Option<TextRange> {
    tokens(node)
        .into_iter()
        .find(|token| token.text() == text)
        .map(|token| token.text_range())
}
