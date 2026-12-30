//! A reader spec as a flat list of builder events, for any host language.
//!
//! Events come in text order. A construct that holds statements or other
//! readers opens with its event and closes with [`Event::End`]. Expressions
//! are postfix, with references resolved to definitions where the names
//! resolve, so no backend needs recursion.

/// An index into [`Program::definitions`].
pub type DefId = usize;

/// The value type of a field or an expression, as a builder types it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Value {
    Int,
    BigInt,
    Float,
    Bool,
    Str,
    Record,
    /// A matrix with cells of this type: Int, Float or BigInt.
    Matrix(Cell),
    /// Left to the data.
    Dyn,
}

/// The cell type of a matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cell {
    Int,
    Float,
    BigInt,
}

impl Value {
    /// The type of the value in an expression: a matrix is indexed like an
    /// array of its cells.
    pub fn in_expression(self) -> Value {
        match self {
            Value::Matrix(Cell::Int) => Value::Int,
            Value::Matrix(Cell::Float) => Value::Float,
            Value::Matrix(Cell::BigInt) => Value::BigInt,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    Field,
    Local,
    Param,
    /// A `type`; its arrays are the depth its reader adds.
    Type,
    Index,
    Binder,
}

/// One name a builder program binds.
#[derive(Debug, Clone)]
pub struct Definition {
    /// The Iris name; empty for an index or binder named when printed.
    pub name: String,
    pub kind: DefKind,
    pub value: Value,
    /// Arrays from the root to the value, for a field; the arrays its
    /// reader adds, for a type.
    pub arrays: usize,
    /// Whether the builder types the field as possibly absent.
    pub maybe: bool,
    /// The result path of a field.
    pub path: Vec<String>,
    /// Whether an expression or a handle uses the definition.
    pub used: bool,
}

/// The settings and statements of a reader spec.
#[derive(Debug, Clone)]
pub enum Event {
    Format(String),
    Comment(Vec<String>),
    Stop(String),
    IgnoreBlankLines,
    Separators(String),
    Param {
        def: DefId,
        scalar: Scalar,
        default: Option<Expr>,
    },
    /// `name: ...` or `_: ...`: a reader chain follows, ended by a
    /// [`Finish`].
    Field(Option<DefId>),
    /// `type T = ...`: a reader chain follows, then `End`.
    Type(DefId),
    Prefix(Prefix),
    Finish(Finish),
    /// The `else` of an `if`, between its two reader chains, with the
    /// definition that the second chain finishes.
    Else(Option<DefId>),
    Compute {
        def: DefId,
        expr: Expr,
        /// The depth and presence of the field's handle when they are not
        /// those of its block, as for a computed array: `None` for a depth
        /// that is not static.
        typed: Option<(Option<usize>, bool)>,
    },
    Let {
        def: DefId,
        expr: Expr,
    },
    Check {
        condition: Expr,
        at: Option<Expr>,
        message: String,
    },
    Expect(String),
    SkipBlankLines,
    /// A capture that a later pattern of the same block holds.
    Capture {
        def: DefId,
        scalar: Scalar,
    },
    Line(Pattern),
    /// `line { ... }`, until `End`.
    LineBlock,
    LineOf(String),
    /// The pattern of the enclosing pattern reader or branch.
    SetPattern(Pattern),
    /// `sections until ... { ... }`, until `End`; holds `Arm` events.
    Sections {
        until: Option<Pattern>,
        skip_other: bool,
    },
    Arm {
        def: DefId,
        labels: Vec<String>,
        modifier: Modifier,
        payload: Payload,
    },
    /// A choice branch, until `End`.
    Branch {
        kind: BranchKind,
        tag: String,
    },
    /// `instances [count] { ... }`, until `End`.
    Instances(Option<Expr>),
    /// The `key path` of the enclosing `instances`, after its statements.
    Key(Expr),
    End,
}

/// What a reader chain starts with before its reader.
#[derive(Debug, Clone)]
pub enum Prefix {
    Each(Expr),
    /// `[n as i]`.
    EachAs(Expr, DefId),
    Count(Range),
    Open,
    UntilBlank,
    UntilBlankOrEof,
    UntilString(String),
    UntilNumber(i64),
    UntilBigInt(String),
    Line,
}

/// The reader that ends a chain.
#[derive(Debug, Clone)]
pub enum Finish {
    Read(Leaf),
    /// `{ ... }`, until `End`.
    Block,
    /// `line "pattern"`: a block whose `SetPattern` gives the pattern.
    Pattern,
    /// `keyed n by NAME from b line { ... }`, until `End`.
    Keyed {
        count: Expr,
        by: String,
        base: i64,
    },
    /// `choice { ... }`, holding `Branch` events, until `End`.
    Choice,
    /// `if cond then`: a chain, `Else`, a chain, then `End`.
    If(Expr),
}

/// A reader written without a block.
#[derive(Debug, Clone)]
pub enum Leaf {
    Scalar(Scalar),
    Matrix {
        rows: Expr,
        columns: Expr,
        cell: Scalar,
        layout: MatrixLayout,
    },
    Raw,
    Chars {
        alphabet: Option<String>,
        base: Option<i64>,
    },
    /// A named reader that is not a scalar.
    Named(DefId),
}

#[derive(Debug, Clone)]
pub enum MatrixLayout {
    Rows,
    Strict,
    Wrapped,
    Layout(Expr),
}

#[derive(Debug, Clone)]
pub struct Range {
    pub low: Option<Expr>,
    pub high: Option<Expr>,
    /// `..<` rather than `..`.
    pub exclusive: bool,
}

impl Range {
    /// The type of the ends, `int` when no end has a static type.
    pub fn value(&self, definitions: &[Definition]) -> Value {
        let ends = self.low.iter().chain(&self.high);
        ends.map(|end| end.value(definitions))
            .rfind(|value| *value != Value::Dyn)
            .unwrap_or(Value::Int)
    }
}

#[derive(Debug, Clone)]
pub enum Scalar {
    Int,
    Range(Range),
    Subtract(Box<Scalar>, Expr),
    Float,
    BigInt,
    Decimal {
        places: u32,
        bound: Option<Bound>,
    },
    Word,
    Rest,
    OneOf {
        labels: Vec<String>,
        base: Option<i64>,
    },
    Layouts(Vec<(String, Packing)>),
    Named(DefId),
}

#[derive(Debug, Clone)]
pub enum Bound {
    Compare(&'static str, Expr),
    Within(Range),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    Full,
    Lower { diagonal: bool, by_rows: bool },
    Upper { diagonal: bool, by_rows: bool },
}

#[derive(Debug, Clone)]
pub enum Modifier {
    None,
    Optional,
    Many,
    RequiredWhen(Expr),
}

#[derive(Debug, Clone)]
pub enum Payload {
    Read(Leaf),
    ReadOr(Scalar, Expr),
    /// `{ ... }`, until `End`.
    Block,
    /// `after`: a reader chain follows, until `End`.
    After,
    /// A reader on the rest of the label's line that is neither a leaf nor a
    /// block: a reader chain follows, until `End`.
    Inline,
    Keyed {
        low: Expr,
        high: Expr,
        payload: Box<Payload>,
    },
}

impl Payload {
    /// What one section reads: the payload itself, or that of a keyed arm.
    pub fn element(&self) -> &Self {
        match self {
            Self::Keyed { payload, .. } => payload,
            payload => payload,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Token,
    Line,
    Otherwise,
}

/// A line pattern: literal text and captures.
#[derive(Debug, Clone, Default)]
pub struct Pattern {
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone)]
pub enum Piece {
    /// Decoded literal text, braces included as they read.
    Text(String),
    /// A capture defined by an earlier `Capture` event.
    Capture(DefId),
    /// `{_:T}`.
    Discard(Scalar),
}

/// A postfix expression.
#[derive(Debug, Clone, Default)]
pub struct Expr {
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone)]
pub enum Op {
    Int(i64),
    /// Decimal digits with an optional `-`.
    BigInt(String),
    Float(f64),
    Str(String),
    Bool(bool),
    Ref(DefId),
    /// A name that resolves to no definition here.
    Name(String),
    Neg,
    Not,
    Binary(Binary),
    Is(String),
    /// `.name` to a definition.
    MemberOf(DefId),
    /// `.name` that resolves to no definition.
    Member(String),
    At,
    Call(Function),
    /// Pops the body, the filter when there is one, then the domain.
    Comprehension {
        quantifier: Quantifier,
        binder: DefId,
        filter: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binary {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    Size,
    Distinct,
    Sum,
    Min,
    Max,
    Flatten,
    Present,
    Floor,
    Ceil,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    All,
    Any,
    Sum,
}

/// How a builder program produces a handle of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleSource {
    /// The variable of the definition has the handle's type.
    Same(DefId),
    /// The definition may be absent where a successful read has it, so
    /// the program asserts that with `required`.
    Required(DefId),
    /// The definition is present where a read can lack it, so the program
    /// weakens it with `maybe`.
    Maybe(DefId),
    /// The program declares the handle by its path: no definition has its
    /// type.
    Declared,
}

impl Expr {
    pub fn op(op: Op) -> Self {
        Self { ops: vec![op] }
    }

    /// The value type a typed builder gives the expression: an operator
    /// that the builder does not type for its operands gives [`Value::Dyn`].
    pub fn value(&self, definitions: &[Definition]) -> Value {
        let mut stack: Vec<Value> = Vec::new();
        for op in &self.ops {
            let value = match op {
                Op::Int(_) => Value::Int,
                Op::BigInt(_) => Value::BigInt,
                Op::Float(_) => Value::Float,
                Op::Str(_) => Value::Str,
                Op::Bool(_) => Value::Bool,
                Op::Ref(def) | Op::MemberOf(def) => {
                    if matches!(op, Op::MemberOf(_)) {
                        stack.pop();
                    }
                    definitions[*def].value.in_expression()
                }
                Op::Name(_) => Value::Dyn,
                Op::Member(_) => {
                    stack.pop();
                    Value::Dyn
                }
                Op::Neg => {
                    let operand = stack.pop().unwrap_or(Value::Dyn);
                    if operand.additive() {
                        operand
                    } else {
                        Value::Dyn
                    }
                }
                Op::Not => {
                    let operand = stack.pop().unwrap_or(Value::Dyn);
                    if operand == Value::Bool {
                        operand
                    } else {
                        Value::Dyn
                    }
                }
                Op::Binary(binary) => {
                    let right = stack.pop().unwrap_or(Value::Dyn);
                    let left = stack.pop().unwrap_or(Value::Dyn);
                    binary.value(left, right)
                }
                Op::Is(_) => {
                    stack.pop();
                    Value::Bool
                }
                Op::At => {
                    stack.pop();
                    stack.pop().unwrap_or(Value::Dyn)
                }
                Op::Call(function) => {
                    let operand = stack.pop().unwrap_or(Value::Dyn);
                    function.value(operand)
                }
                Op::Comprehension {
                    quantifier, filter, ..
                } => {
                    let body = stack.pop().unwrap_or(Value::Dyn);
                    if *filter {
                        stack.pop();
                    }
                    stack.pop();
                    match quantifier {
                        Quantifier::Sum if body.additive() => body,
                        Quantifier::Sum => Value::Dyn,
                        Quantifier::All | Quantifier::Any => Value::Bool,
                    }
                }
            };
            stack.push(value);
        }
        stack.pop().unwrap_or(Value::Dyn)
    }
}

impl Value {
    /// Whether `+`, `-` and unary `-` are typed for the value.
    pub fn additive(self) -> bool {
        matches!(self, Value::Int | Value::BigInt | Value::Float | Value::Dyn)
    }

    /// Whether `*` and `/` are typed for the value.
    pub fn multiplicative(self) -> bool {
        matches!(self, Value::Int | Value::Float | Value::Dyn)
    }

    /// Whether `<`, `<=`, `>` and `>=` are typed for the value.
    pub fn ordered(self) -> bool {
        matches!(
            self,
            Value::Int | Value::BigInt | Value::Float | Value::Str | Value::Dyn
        )
    }

    /// Whether `==` and `!=` are typed for the value.
    pub fn equatable(self) -> bool {
        !matches!(self, Value::Record | Value::Matrix(_))
    }
}

impl Binary {
    /// Whether the builder types the operator for operands of `value`.
    pub fn accepts(self, value: Value) -> bool {
        match self {
            Binary::Or | Binary::And => matches!(value, Value::Bool | Value::Dyn),
            Binary::Eq | Binary::Ne => value.equatable(),
            Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => value.ordered(),
            Binary::Add | Binary::Sub => value.additive(),
            Binary::Mul | Binary::Div => value.multiplicative(),
            Binary::Rem => matches!(value, Value::Int | Value::Dyn),
        }
    }

    /// The type of `left op right`, with mismatched operands made dynamic.
    pub fn value(self, left: Value, right: Value) -> Value {
        // The right operand coerces to the type of the left one.
        let same = if left == right || right == Value::Dyn {
            left
        } else {
            Value::Dyn
        };
        let operands = if self.accepts(same) { same } else { Value::Dyn };
        match self {
            Binary::Or | Binary::And => Value::Bool,
            Binary::Eq | Binary::Ne | Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => {
                Value::Bool
            }
            _ => operands,
        }
    }

    pub fn spelling(self) -> &'static str {
        match self {
            Binary::Or => "||",
            Binary::And => "&&",
            Binary::Eq => "==",
            Binary::Ne => "!=",
            Binary::Lt => "<",
            Binary::Le => "<=",
            Binary::Gt => ">",
            Binary::Ge => ">=",
            Binary::Add => "+",
            Binary::Sub => "-",
            Binary::Mul => "*",
            Binary::Div => "/",
            Binary::Rem => "%",
        }
    }
}

impl Function {
    pub fn name(self) -> &'static str {
        match self {
            Function::Size => "size",
            Function::Distinct => "distinct",
            Function::Sum => "sum",
            Function::Min => "min",
            Function::Max => "max",
            Function::Flatten => "flatten",
            Function::Present => "present",
            Function::Floor => "floor",
            Function::Ceil => "ceil",
            Function::Round => "round",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [
            Function::Size,
            Function::Distinct,
            Function::Sum,
            Function::Min,
            Function::Max,
            Function::Flatten,
            Function::Present,
            Function::Floor,
            Function::Ceil,
            Function::Round,
        ]
        .into_iter()
        .find(|function| function.name() == name)
    }

    /// The type of the call on an operand of type `operand`.
    pub fn value(self, operand: Value) -> Value {
        match self {
            Function::Size | Function::Floor | Function::Ceil | Function::Round => Value::Int,
            Function::Distinct | Function::Present => Value::Bool,
            Function::Sum if operand.additive() => operand,
            Function::Min | Function::Max if operand.ordered() => operand,
            Function::Flatten => operand,
            Function::Sum | Function::Min | Function::Max => Value::Dyn,
        }
    }
}

/// A lowered reader spec.
#[derive(Debug, Clone, Default)]
pub struct Program {
    pub events: Vec<Event>,
    pub definitions: Vec<Definition>,
    /// The result handles, in [`crate::view::handles`] order, with their
    /// sources.
    pub handles: Vec<(crate::view::HandleSpec, HandleSource)>,
}

impl Event {
    /// Every expression of the event and every definition its readers and
    /// patterns name.
    pub fn parts(&self, expr: &mut dyn FnMut(&Expr), named: &mut dyn FnMut(DefId)) {
        let mut scalars: Vec<&Scalar> = Vec::new();
        let range = |range: &Range, expr: &mut dyn FnMut(&Expr)| {
            range.low.iter().chain(&range.high).for_each(&mut *expr);
        };
        if let Event::Line(pattern)
        | Event::SetPattern(pattern)
        | Event::Sections {
            until: Some(pattern),
            ..
        } = self
        {
            for piece in &pattern.pieces {
                match piece {
                    Piece::Capture(def) => named(*def),
                    Piece::Discard(scalar) => scalars.push(scalar),
                    Piece::Text(_) => {}
                }
            }
        }
        match self {
            Event::Param {
                scalar, default, ..
            } => {
                scalars.push(scalar);
                default.iter().for_each(&mut *expr);
            }
            Event::Prefix(Prefix::Each(count) | Prefix::EachAs(count, _)) => expr(count),
            Event::Prefix(Prefix::Count(bounds)) => range(bounds, expr),
            Event::Finish(finish) => match finish {
                Finish::Read(leaf) => match leaf {
                    Leaf::Scalar(scalar) => scalars.push(scalar),
                    Leaf::Matrix {
                        rows,
                        columns,
                        cell,
                        layout,
                    } => {
                        expr(rows);
                        expr(columns);
                        scalars.push(cell);
                        if let MatrixLayout::Layout(path) = layout {
                            expr(path);
                        }
                    }
                    Leaf::Named(def) => named(*def),
                    Leaf::Raw | Leaf::Chars { .. } => {}
                },
                Finish::Keyed { count, .. } => expr(count),
                Finish::If(condition) => expr(condition),
                Finish::Block | Finish::Pattern | Finish::Choice => {}
            },
            Event::Compute { expr: value, .. } | Event::Let { expr: value, .. } => expr(value),
            Event::Check { condition, at, .. } => {
                expr(condition);
                at.iter().for_each(&mut *expr);
            }
            Event::Capture { scalar, .. } => scalars.push(scalar),
            Event::Arm {
                modifier, payload, ..
            } => {
                if let Modifier::RequiredWhen(condition) = modifier {
                    expr(condition);
                }
                let mut payload = payload;
                loop {
                    match payload {
                        Payload::Read(Leaf::Scalar(scalar)) => scalars.push(scalar),
                        Payload::Read(Leaf::Named(def)) => named(*def),
                        Payload::ReadOr(scalar, default) => {
                            scalars.push(scalar);
                            expr(default);
                        }
                        Payload::Keyed {
                            low,
                            high,
                            payload: inner,
                        } => {
                            expr(low);
                            expr(high);
                            payload = inner;
                            continue;
                        }
                        _ => {}
                    }
                    break;
                }
            }
            Event::Instances(Some(count)) | Event::Key(count) => expr(count),
            _ => {}
        }
        // Scalars hold expressions and named readers, one level at a time.
        while let Some(scalar) = scalars.pop() {
            match scalar {
                Scalar::Range(bounds) => range(bounds, expr),
                Scalar::Subtract(inner, amount) => {
                    expr(amount);
                    scalars.push(inner);
                }
                Scalar::Decimal {
                    bound: Some(Bound::Compare(_, limit)),
                    ..
                } => expr(limit),
                Scalar::Decimal {
                    bound: Some(Bound::Within(bounds)),
                    ..
                } => range(bounds, expr),
                Scalar::Named(def) => named(*def),
                _ => {}
            }
        }
    }

    /// The definitions the event uses.
    pub fn references(&self) -> Vec<DefId> {
        let mut references = Vec::new();
        let mut named = Vec::new();
        self.parts(
            &mut |expr| {
                for op in &expr.ops {
                    if let Op::Ref(def) | Op::MemberOf(def) = op {
                        references.push(*def);
                    }
                }
            },
            &mut |def| named.push(def),
        );
        references.extend(named);
        references
    }
}

impl Program {
    /// Mark the definitions that an expression, a reader, a pattern or a
    /// handle uses.
    pub fn mark_used(&mut self) {
        let mut used = vec![false; self.definitions.len()];
        for event in &self.events {
            for def in event.references() {
                used[def] = true;
            }
        }
        for (_, source) in &self.handles {
            if let HandleSource::Same(def)
            | HandleSource::Required(def)
            | HandleSource::Maybe(def) = source
            {
                used[*def] = true;
            }
        }
        for (definition, used) in self.definitions.iter_mut().zip(used) {
            definition.used = used;
        }
    }
}
