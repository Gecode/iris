//! Resolve readers, settings and result schemas before input exists.
//!
//! Preparation binds every name to an absolute scope level and value slot,
//! expands named readers at each use, and classifies how each open
//! repetition looks for its next element. Execution then follows the plan
//! without consulting the source tree.
mod choices;
mod expressions;
mod facts;
mod labels;
mod naming;
mod patterns;
mod prefixes;
mod readers;
mod scope;
mod sections;
mod settings;
mod shapes;
mod statements;

use crate::{BigInt, Error, ErrorCode, Library, names};
pub(crate) use expressions::INTRINSICS;
use gecode_iris_syntax::{
    DecodedString, Diagnostic, DiagnosticCode, Parse, SourceLocation, SyntaxKind as K, SyntaxNode,
    SyntaxToken, TextRange, TextSize, is_reserved_name,
};
pub use labels::Labels;
pub use prefixes::Prefixes;
use std::sync::Arc;

/// The type of a value in a result. Later language versions can add kinds
/// of value, so a match outside this crate needs a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Schema {
    Int,
    /// An exact signed integer of any size.
    BigInt,
    Bool,
    String,
    /// A finite IEEE 754 binary64 number.
    Float,
    /// An int read from exact decimal text, in units of 10 to the power
    /// `-places`.
    Decimal {
        places: u8,
    },
    Array(Box<Schema>),
    /// Rows of equal length that keep both dimensions, even with no rows.
    Matrix(Box<Schema>),
    Record(Vec<Field>),
    /// A value that may be absent, such as an optional section arm.
    Optional(Box<Schema>),
    /// A record of one of several tagged arms, as a `choice` reads it.
    Variant(Vec<VariantArm>),
}
impl Schema {
    /// This schema, or the schema it makes optional.
    pub fn required(&self) -> &Schema {
        match self {
            Self::Optional(inner) => inner,
            _ => self,
        }
    }
    /// How many schemas this one consists of, itself included.
    fn nodes(&self) -> usize {
        1 + match self {
            Self::Array(inner) | Self::Matrix(inner) | Self::Optional(inner) => inner.nodes(),
            Self::Record(fields) => fields.iter().map(|field| field.schema.nodes()).sum(),
            Self::Variant(arms) => arms
                .iter()
                .flat_map(|arm| &arm.fields)
                .map(|field| field.schema.nodes())
                .sum(),
            _ => 0,
        }
    }
    /// This schema made optional, unless it already is.
    pub fn optional(self) -> Schema {
        match self {
            Self::Optional(_) => self,
            _ => Self::Optional(Box::new(self)),
        }
    }
    /// The schema an operator sees in the required value: a decimal is
    /// its int.
    pub fn operand(&self) -> &Schema {
        match self.required() {
            Self::Decimal { .. } => &Self::Int,
            schema => schema,
        }
    }
    /// This schema with every decimal as a plain int, as a computed value
    /// has it.
    pub fn unscaled(&self) -> Schema {
        match self {
            Self::Decimal { .. } => Self::Int,
            Self::Array(element) => Self::Array(Box::new(element.unscaled())),
            Self::Matrix(element) => Self::Matrix(Box::new(element.unscaled())),
            Self::Optional(element) => Self::Optional(Box::new(element.unscaled())),
            Self::Record(fields) => Self::Record(unscaled_fields(fields)),
            Self::Variant(arms) => Self::Variant(
                arms.iter()
                    .map(|arm| VariantArm {
                        tag: arm.tag.clone(),
                        fields: unscaled_fields(&arm.fields),
                    })
                    .collect(),
            ),
            _ => self.clone(),
        }
    }
}
/// `fields` with every decimal as a plain int.
fn unscaled_fields(fields: &[Field]) -> Vec<Field> {
    fields
        .iter()
        .map(|field| Field {
            name: field.name.clone(),
            schema: field.schema.unscaled(),
        })
        .collect()
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub schema: Schema,
}
/// One arm of a variant: its tag and the fields of its record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantArm {
    pub tag: String,
    pub fields: Vec<Field>,
}
#[derive(Debug, Clone)]
pub struct Prepared {
    /// The statements before `instances`, or of the whole reader spec
    /// without it. Its fields are those of the result record: the prefix
    /// fields followed by those of an instance.
    pub body: Block,
    /// `instances`, which reads the rest of the file as instances sharing
    /// the prefix.
    pub instances: Option<Instances>,
    /// The schema of a successful read: the declared schema with the fields
    /// that successful checks guarantee made required.
    pub schema: Schema,
    /// The declared schema, in which execution stores the values it reads.
    pub storage: Schema,
    pub settings: Settings,
}
/// `instances [COUNT] [key PATH] { ... }`: the body read once per instance
/// in a scope inside the prefix's, writing the result record's fields after
/// the prefix fields.
#[derive(Debug, Clone)]
pub struct Instances {
    /// The `instances` keyword, which locates a body that reads no input.
    pub keyword: TextRange,
    /// The int number of instances, evaluated after the prefix. Without it
    /// instances follow while the input has a next item.
    pub count: Option<Expression>,
    /// How an uncounted body looks for its next instance.
    pub start: Option<InputStart>,
    pub statements: Vec<Statement>,
    /// The first of the result record's fields that the body writes. The
    /// prefix writes those before it.
    pub first_field: usize,
    /// The key path, resolved in the completed record without the facts of
    /// the body's checks. Its schema is an int or a string, possibly
    /// optional.
    pub key: Option<Expression>,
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
    /// The fields of the record this block reads, as declared. An inline
    /// block writes the enclosing record's fields instead and has none of its
    /// own.
    pub fields: Vec<Field>,
    /// The same fields as a successful read delivers them: optional fields
    /// that the block's checks guarantee are required.
    pub public: Vec<Field>,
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
    /// Read headed sections in any order, writing one field per bound arm
    /// and then the terminator's captures.
    Sections(Box<Sections>),
    /// Bind a caller's argument, or else the default, without a field.
    Param(Box<Parameter>),
}
/// `param NAME: SCALAR [= DEFAULT]`, which comes before the first executable
/// statement of the top level.
#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    /// The declared name, which locates a missing or invalid argument.
    pub name_span: TextRange,
    /// A token scalar reader with a fixed result type: no adjustment,
    /// exact decimal or index mapping.
    pub reader: Reader,
    /// The value when the caller supplies none, evaluated only then.
    pub default: Option<Expression>,
}
/// `sections until TERMINATOR [skip other] { ARMS }`.
#[derive(Debug, Clone)]
pub struct Sections {
    /// The `sections` keyword, which locates an unknown line.
    pub keyword: TextRange,
    pub terminator: Terminator,
    /// Whether a line that matches no label is skipped.
    pub skip_other: bool,
    pub arms: Vec<Arm>,
    /// Every label, by the index of its arm and its own index there.
    pub labels: Prefixes<(usize, usize)>,
    /// The scope slot of the first bound arm. The bound arms take
    /// consecutive slots in order, and the terminator's captures follow.
    pub slot: usize,
}
#[derive(Debug, Clone)]
pub enum Terminator {
    /// `until eof`: the logical end closes the sections.
    Eof { keyword: TextRange },
    /// `until "PATTERN"`: a whole line closes the sections. It commits on
    /// its leading literal word, or on a leading int token when it starts
    /// with an int capture.
    Line {
        keyword: TextRange,
        pattern: Pattern,
        commit: Commit,
    },
}
/// How a line commits to a section terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Commit {
    /// The first token equals this word.
    Word(String),
    /// The first token is a signed decimal integer.
    Integer,
}
/// One arm of `sections`.
#[derive(Debug, Clone)]
pub struct Arm {
    /// The field the arm writes, or `None` for `_`.
    pub target: Option<Target>,
    /// The aliases that start its header line.
    pub labels: Vec<Label>,
    /// Whether the header is a whole line before the body, as in
    /// `after "Points"`, rather than the start of the line it reads.
    pub after: bool,
    pub occurrence: Occurrence,
    /// The earlier arms the reader uses, by index, in declaration order.
    /// Each must have occurred or been settled at this arm's header.
    pub prerequisites: Vec<usize>,
    /// The body, or the payload of a sparse keyed arm.
    pub reader: Reader,
    /// The declared schema of the arm's field.
    pub schema: Schema,
}
#[derive(Debug, Clone)]
pub struct Label {
    /// The decoded label with runs of spaces and tabs as one space and
    /// none at its ends or beside a colon: a header matches it with the
    /// padding of a pattern.
    pub text: String,
    /// The quoted label.
    pub span: TextRange,
}
/// How often an arm occurs and what it yields.
#[derive(Debug, Clone)]
pub enum Occurrence {
    /// Exactly once.
    Required,
    /// At most once; the field is absent otherwise.
    Optional,
    /// Any number of times, in input order, as an array.
    Many,
    /// `required when CONDITION`: at most once, and once when the
    /// condition holds at the close; the field is absent otherwise.
    RequiredWhen(Expression),
    /// At most once; the scalar default when absent. A default settles at
    /// the first header that depends on the arm, or at the close.
    Default(DefaultValue),
    /// `keyed LOWER..UPPER of PAYLOAD`: once per key, placed at the key
    /// minus the lower bound. Unfilled slots are absent or take the
    /// default.
    Keyed {
        keyword: TextRange,
        lower: Expression,
        upper: Expression,
        default: Option<DefaultValue>,
    },
}
/// `default VALUE`, checked against the arm's scalar reader when used.
#[derive(Debug, Clone)]
pub struct DefaultValue {
    pub value: Constant,
    pub span: TextRange,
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
impl ReaderKind {
    /// Whether the reader takes exactly one token.
    pub fn is_token(&self) -> bool {
        matches!(
            self,
            Self::Int { .. }
                | Self::BigInt { .. }
                | Self::Float { .. }
                | Self::Decimal { .. }
                | Self::Word
                | Self::OneOf { .. }
                | Self::Layouts(_)
        )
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
    /// An exact signed integer, optionally bounded by bigint expressions.
    BigInt {
        lower: Option<Expression>,
        upper: Option<Expression>,
        exclusive: bool,
    },
    /// A finite binary64 number, optionally bounded by float expressions.
    Float {
        lower: Option<Expression>,
        upper: Option<Expression>,
        exclusive: bool,
    },
    /// `decimal places p`: exact decimal text as an int in units of 10 to
    /// the power `-p`, bounded in those units.
    Decimal {
        places: u8,
        lower: Option<Limit>,
        upper: Option<Limit>,
    },
    Word,
    /// `one of "a" | "b"`: a token equal to one of the listed words, as
    /// its spelling, or with a base as the base plus its zero-based
    /// position.
    OneOf {
        words: Labels<String>,
        base: Option<i64>,
    },
    /// `chars [ALPHABET [as indices from BASE]]`: the rest of a bounded
    /// line as an array of one-scalar strings, which an alphabet restricts,
    /// or with a base as the base plus each scalar's position in it.
    Chars {
        alphabet: Option<Labels<char>>,
        base: Option<i64>,
    },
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
    /// `matrix[rows, columns] element`, with numeric cells read row by row,
    /// or in the order of a packed `layout`.
    Matrix {
        rows: Expression,
        columns: Expression,
        element: Box<Reader>,
        boundary: RowBoundary,
        layout: Option<MatrixLayout>,
    },
    /// `if condition then READER else READER`: the reader the condition
    /// selects, into one shared schema.
    Conditional {
        condition: Expression,
        then: Box<Reader>,
        otherwise: Box<Reader>,
    },
    /// `keyed count by key from base line { ... }`: one record per line,
    /// placed by its key.
    Keyed(Box<KeyedRows>),
    /// `layouts { ... }`: a word naming a cell order of a packed matrix.
    Layouts(Arc<LayoutTable>),
    Record(Block),
    /// One line matched against a pattern, read in its own scope.
    Pattern {
        keyword: TextRange,
        pattern: Pattern,
    },
    /// `choice { ... }`: the record of the first branch whose pattern
    /// matches the next item, tagged with its arm.
    Choice(Box<Choice>),
    /// A named reader, expanded where it is used.
    Named(Arc<Reader>),
}
/// `choice { BRANCH ... }`. Branch `i` reads arm `i` of the variant.
#[derive(Debug, Clone)]
pub struct Choice {
    /// The `choice` keyword, which locates a missing or unknown item.
    pub keyword: TextRange,
    /// What the patterns inspect.
    pub scope: ChoiceScope,
    /// The branches in source order. Only a final `otherwise` has no
    /// pattern.
    pub branches: Vec<Branch>,
    /// The leading text of each branch's pattern, by the branch's index, or
    /// `None` for the few branches that execution tests one by one.
    pub leading: Option<Prefixes<usize>>,
}
/// The item a choice inspects without consuming it until a branch commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceScope {
    /// The next token, which a matching pattern consumes.
    Token,
    /// The next line without its padding, which a matching pattern
    /// consumes before its body reads the following lines.
    Line,
}
#[derive(Debug, Clone)]
pub struct Branch {
    /// The pattern of the item, or `None` for `otherwise`, which reads from
    /// the untouched item.
    pub pattern: Option<Pattern>,
    /// The arm's record: the pattern's captures, then the body's fields.
    pub block: Block,
}
/// One end of a decimal reader's range, in its stored units.
#[derive(Debug, Clone)]
pub struct Limit {
    pub value: Expression,
    /// Whether the end itself is outside the range.
    pub exclusive: bool,
}
/// `keyed count by key from base line { ... }`.
#[derive(Debug, Clone)]
pub struct KeyedRows {
    /// The `keyed` keyword, which locates a bad key.
    pub keyword: TextRange,
    /// The number of lines, which is also the number of keys.
    pub count: Expression,
    /// The key of the first slot.
    pub base: i64,
    /// The `line` keyword, which bounds each row.
    pub line: TextRange,
    /// A record reader whose first statement reads the int key into field
    /// 0.
    pub row: Reader,
}
/// The words of a `layouts` declaration and their cell orders. Two tables
/// are equal when they map the same words to the same orders, whatever
/// their sequence.
#[derive(Debug, Clone, Default)]
pub struct LayoutTable {
    words: Labels<String>,
    orders: Vec<CellOrder>,
}
impl PartialEq for LayoutTable {
    fn eq(&self, other: &Self) -> bool {
        self.orders.len() == other.orders.len()
            && self
                .words
                .as_slice()
                .iter()
                .zip(&self.orders)
                .all(|(word, order)| other.order(word) == Some(*order))
    }
}
impl Eq for LayoutTable {}
impl LayoutTable {
    /// Add `word` naming `order`, and tell whether `word` was new.
    pub fn insert(&mut self, word: String, order: CellOrder) -> bool {
        let fresh = self.words.insert(word);
        if fresh {
            self.orders.push(order);
        }
        fresh
    }
    /// The words in declaration order.
    pub fn words(&self) -> &[String] {
        self.words.as_slice()
    }
    /// The cell order `word` names.
    pub fn order(&self, word: &str) -> Option<CellOrder> {
        self.words.position(word).map(|at| self.orders[at])
    }
}
/// The order in which a matrix reads its cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellOrder {
    /// Every cell in row order.
    Full,
    /// One triangle of a square matrix, mirrored across the diagonal.
    Packed {
        triangle: Triangle,
        /// Whether the diagonal is read rather than zero.
        diagonal: bool,
        traversal: Traversal,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Triangle {
    /// The cells below the diagonal: row above column.
    Lower,
    /// The cells above the diagonal: row below column.
    Upper,
}
/// The order of the pairs a packed matrix visits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Traversal {
    /// Row by row, each from its first column.
    Rows,
    /// Column by column, each from its first row.
    Columns,
}
/// `layout PATH`: the cell order a field read by a `layouts` reader names.
#[derive(Debug, Clone)]
pub struct MatrixLayout {
    /// The `layout` keyword, which locates a packed order on a matrix that
    /// is not square.
    pub keyword: TextRange,
    /// The string that names the order.
    pub selector: Expression,
    pub table: Arc<LayoutTable>,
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
    Sentinel { value: Constant, keyword: TextRange },
}
/// An int, bigint, float or string literal of the reader spec, such as a
/// sentinel or a default. A decimal reader's default is an int in its units.
#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Int(i64),
    BigInt(BigInt),
    /// A finite float, only as the default of a float reader.
    Float(f64),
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
    /// Literal text, which matches exactly.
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
    /// The type of the value, shared by the expressions that name it.
    pub schema: Arc<Schema>,
    pub span: TextRange,
}
#[derive(Debug, Clone)]
pub enum ExpressionKind {
    Int(i64),
    BigInt(BigInt),
    Float(f64),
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
    /// A field of the arms of a variant, projected through arrays like a
    /// record field. It is absent where the selected arm lacks it.
    Member {
        base: Box<Expression>,
        member: Arc<Member>,
    },
    /// `value is tag`: whether a present variant has the arm `arm`.
    TagTest {
        operand: Box<Expression>,
        arm: usize,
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
    /// `floor(x)`, `ceil(x)` or `round(x)`: a float converted to an int.
    Round {
        rounding: Rounding,
        name_span: TextRange,
        argument: Box<Expression>,
    },
    /// `present(path)`: whether the value at a path exists.
    Present {
        name_span: TextRange,
        argument: Box<Expression>,
    },
    /// `flatten(xs)`: drop absent elements, or concatenate array elements,
    /// as the declared element schema of `xs` decides.
    Flatten {
        name_span: TextRange,
        argument: Box<Expression>,
        layer: Layer,
    },
    /// `all(x in xs [where filter]: body)` or the same with `any`. The
    /// binder is slot 0 of scope `level`.
    Comprehension {
        quantifier: Quantifier,
        name_span: TextRange,
        level: usize,
        source: Box<Expression>,
        filter: Option<Box<Expression>>,
        body: Box<Expression>,
    },
    /// `sum(x in xs [where filter]: body)`: the sum of the numeric body
    /// over the selected elements, in order from zero like `sum`. The
    /// binder is slot 0 of scope `level`.
    Summation {
        name_span: TextRange,
        level: usize,
        source: Box<Expression>,
        filter: Option<Box<Expression>>,
        body: Box<Expression>,
    },
}
/// A field name of a variant and where its arms store it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// The arms that supply the field, ascending, with its slot in each.
    pub slots: Vec<(usize, usize)>,
}
impl Member {
    /// The slot of the field in arm `arm`, if that arm supplies it.
    pub fn slot(&self, arm: usize) -> Option<usize> {
        let at = self.slots.binary_search_by_key(&arm, |(arm, _)| *arm);
        at.ok().map(|at| self.slots[at].1)
    }
}
/// How `floor`, `ceil` and `round` choose an int.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// Toward negative infinity.
    Floor,
    /// Toward positive infinity.
    Ceil,
    /// To the nearest int, halves away from zero.
    Nearest,
}
/// The layer `flatten` removes from each element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Optional elements: keep the present ones.
    Optional,
    /// Array elements: concatenate them.
    Array,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    /// True unless an element fails the body, stopping there.
    All,
    /// False unless an element passes the body, stopping there.
    Any,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    /// `-`, on an int, a bigint or a float.
    Negate,
    /// `!`, on a bool.
    Not,
}
/// A binary operator, grouped by the types of its operands and result.
/// The operands of a comparison or an arithmetic operator have one type,
/// which their schemas give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    /// Short-circuiting, from bools to a bool.
    Logical(LogicalOperator),
    /// From like scalars to a bool: equality on any, order on numbers and
    /// strings.
    Comparison(ComparisonOperator),
    /// From numbers to a number of their type: checked on ints, exact on
    /// bigints, rounded once and finite on floats. Bigints take only
    /// addition and subtraction, and the remainder takes ints only.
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
    /// The sum of numeric elements in order from zero: checked on ints,
    /// exact on bigints, rounded at each step and finite on floats.
    Sum,
    /// The first least numeric element, failing when empty.
    Min,
    /// The first greatest numeric element, failing when empty.
    Max,
}

/// Prepare the reader spec of a parse, after registering `libraries` in
/// order. A parse with diagnostics fails, but an error that preparation
/// finds before the first malformed pattern comes first.
pub fn prepare(parsed: &Parse, libraries: &[Library]) -> Result<Prepared, Error> {
    resolve(&mut Resolver::new(parsed, libraries))
}

/// [`prepare`], recording where names are defined and used up to the first
/// error.
pub(crate) fn prepare_with_names(
    parsed: &Parse,
    libraries: &[Library],
) -> (Result<Prepared, Error>, names::NameIndex) {
    let mut resolver = Resolver::new(parsed, libraries);
    resolver.names = Some(names::Recorder::new(libraries));
    let prepared = resolve(&mut resolver);
    let names = resolver.names.take().expect("the name recorder stays");
    (prepared, names.finish())
}

fn resolve(resolver: &mut Resolver<'_>) -> Result<Prepared, Error> {
    let parsed = resolver.parsed;
    if let Some(diagnostic) = first_syntax_error(parsed.diagnostics()) {
        return Err(diagnostic.into());
    }
    // The libraries come before every other error of the reader spec.
    register(resolver.libraries)?;
    resolver.literal_error = resolver.first_literal_error();
    let resolved = resolver.root(&parsed.syntax());
    let (settings, body, instances) = match (resolved, resolver.literal_error.take()) {
        (Err(error), Some(literal))
            if error.range.start().max(resolver.reached) < literal.range.start() =>
        {
            return Err(error);
        }
        (_, Some(literal)) => return Err(literal),
        (resolved, None) => resolved?,
    };
    Ok(Prepared {
        schema: Schema::Record(body.public.clone()),
        storage: Schema::Record(body.fields.clone()),
        body,
        instances,
        settings,
    })
}

/// The first diagnostic of the outer grammar, which rejects encoding,
/// character, string and syntax errors anywhere in the spec before the prose
/// rules apply. A pattern error, which the decoded pattern's own rules find,
/// comes after every such error and in source order among the errors of
/// preparation. A nesting stop ends the parse and keeps its place among the
/// grammar errors.
fn first_syntax_error(diagnostics: &[Diagnostic]) -> Option<&Diagnostic> {
    diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code != DiagnosticCode::Pattern)
}

/// Fail at the namespace of the first library that repeats an earlier
/// namespace or has a name that Source reserves, `_` or the intrinsic `iris`.
fn register(libraries: &[Library]) -> Result<(), Error> {
    for (index, library) in libraries.iter().enumerate() {
        let message = if library.namespace() == "iris" {
            "the iris namespace is reserved"
        } else if library.namespace() == "_" || is_reserved_name(library.namespace()) {
            "a library cannot have a reserved name"
        } else if libraries[..index]
            .iter()
            .any(|earlier| earlier.namespace() == library.namespace())
        {
            "an earlier library has this namespace"
        } else {
            continue;
        };
        return Err(library.namespace_error(ErrorCode::Library, message));
    }
    Ok(())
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
    /// The registered libraries, whose namespaces form a scope outside the
    /// reader spec's.
    libraries: &'a [Library],
    source: String,
    settings: Settings,
    scopes: scope::Scopes,
    /// The number of records whose fields have been resolved so far, which
    /// identifies the record a field belongs to.
    records: usize,
    /// The `sections` statements around the reader being resolved, which can
    /// use the arms before its own.
    sections: Vec<sections::OpenSections>,
    /// The number of `sections` statements begun so far.
    sections_opened: usize,
    /// The `required when` arms resolved so far, which facts can guarantee.
    requirements: facts::Requirements,
    /// The named boolean tests, by number.
    tests: Vec<facts::NamedTest>,
    /// The facts that type the expression being prepared: a check also
    /// relies on those of the checks before it.
    trust: scope::Trust,
    /// The schemas of the paths resolved so far.
    shapes: shapes::Shapes,
    /// Where names are defined and used, when the caller asks.
    names: Option<names::Recorder>,
    /// How many readers and expressions are being resolved, one inside the
    /// other.
    depth: usize,
    /// The greatest `depth` reached, counting the expansions of named
    /// readers that were reused.
    deepest: usize,
    /// The schema nodes that the expansions of named readers have copied.
    expanded: usize,
    /// The first malformed pattern or unrepresentable number, which ends
    /// preparation unless an error before it does.
    literal_error: Option<Error>,
    /// How far into the spec preparation has come: the start of the last
    /// statement that it began, or the end of the body of `instances`. An
    /// error found from here on comes after everything before this point,
    /// even if it lies in the definition of a reader that is used here.
    reached: TextSize,
}
impl<'a> Resolver<'a> {
    fn new(parsed: &'a Parse, libraries: &'a [Library]) -> Self {
        Self {
            parsed,
            libraries,
            source: parsed.syntax().to_string(),
            settings: Settings::default(),
            scopes: scope::Scopes::default(),
            records: 0,
            sections: Vec::new(),
            sections_opened: 0,
            requirements: facts::Requirements::default(),
            tests: Vec::new(),
            trust: scope::Trust::Always,
            shapes: shapes::Shapes::default(),
            names: None,
            depth: 0,
            deepest: 0,
            expanded: 0,
            literal_error: None,
            reached: TextSize::default(),
        }
    }
    /// The first malformed pattern or number that no int or finite binary64
    /// represents, whichever starts first.
    fn first_literal_error(&self) -> Option<Error> {
        let pattern = self
            .parsed
            .syntax()
            .descendants()
            .filter(|node| node.kind() == K::Pattern)
            .find_map(|node| self.pattern_fault(&node));
        let number = self
            .parsed
            .syntax()
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find_map(|token| unrepresentable(&token));
        let number = number.map(|(range, message)| {
            self.error(ErrorCode::Syntax(DiagnosticCode::Number), range, message)
        });
        pattern
            .into_iter()
            .chain(number)
            .min_by_key(|error| error.range.start())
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
}
/// The significant tokens directly inside `node`.
fn tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
        .collect()
}
/// The spelling of a number token. A token of a capture's reader keeps the
/// raw source of its pattern, so its escapes are decoded here.
fn spelling(token: &SyntaxToken) -> String {
    let text = token.text();
    if text.contains('\\') {
        DecodedString::new(&format!("\"{text}\"")).text
    } else {
        text.to_owned()
    }
}
/// The range of the number `token`, with the sign that negates it, and what
/// is wrong if no value represents it.
fn unrepresentable(token: &SyntaxToken) -> Option<(TextRange, &'static str)> {
    let negated = || {
        token
            .parent()
            .filter(|literal| literal.kind() == K::Literal)
            .and_then(|literal| literal.parent())
            .filter(|unary| unary.kind() == K::Unary && tokens(unary)[0].text() == "-")
    };
    match token.kind() {
        K::Integer => {
            let (range, text) = match negated() {
                Some(unary) => (span(&unary), format!("-{}", spelling(token))),
                None => (token.text_range(), spelling(token)),
            };
            text.parse::<i64>()
                .is_err()
                .then_some((range, "integer is outside the signed 64-bit range"))
        }
        K::Float => (!spelling(token).parse::<f64>().is_ok_and(f64::is_finite)).then(|| {
            (
                negated().map_or(token.text_range(), |unary| span(&unary)),
                "the float is beyond the finite binary64 range",
            )
        }),
        _ => None,
    }
}
/// The range from the first to the last significant token of `node`.
/// Both ends are found without visiting the tokens between them, so the
/// span of every node on a path down the tree costs time in its depth.
fn span(node: &SyntaxNode) -> TextRange {
    let first = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(significant)
        .expect("a node has a significant token");
    let start = node.text_range().start();
    let mut last = node.last_token();
    while let Some(token) = last.take_if(|token| !significant(token)) {
        last = token
            .prev_token()
            .filter(|before| before.text_range().start() >= start);
    }
    // A node that ends in an empty node has no last token of its own.
    let last = last.unwrap_or_else(|| {
        node.descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(significant)
            .last()
            .expect("a node has a significant token")
    });
    TextRange::new(first.text_range().start(), last.text_range().end())
}
fn significant(token: &SyntaxToken) -> bool {
    !matches!(token.kind(), K::Whitespace | K::Comment)
}
/// The span of the first token of `node` spelled `text`.
fn keyword(node: &SyntaxNode, text: &str) -> Option<TextRange> {
    tokens(node)
        .into_iter()
        .find(|token| token.text() == text)
        .map(|token| token.text_range())
}
