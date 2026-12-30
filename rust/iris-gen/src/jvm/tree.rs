//! A builder program as a tree of calls, before a language writes it.
//!
//! The calls have the names of the Java builder's methods. Kotlin has other
//! names and forms for some of them, which its backend gives them.
use super::HandleType;
use crate::program::{Binary, Packing, Value};

/// A builder program.
#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) constants: Vec<Constant>,
    /// The statements of the spec.
    pub(crate) statements: Vec<Statement>,
    /// The blocks that are methods, in the order in which they open.
    pub(crate) methods: Vec<Method>,
}

/// The constant of a handle or a parameter.
#[derive(Debug)]
pub(crate) struct Constant {
    pub(crate) name: String,
    pub(crate) value: ConstantValue,
}

#[derive(Debug)]
pub(crate) enum ConstantValue {
    Handle {
        handle: HandleType,
        path: Vec<String>,
        /// Whether it is a handle of the result, which readers of the data
        /// use, and not one that only the program needs.
        result: bool,
    },
    /// The parameter with this name and type.
    Param(String, Value),
}

/// A block outside the statement that it belongs to.
#[derive(Debug)]
pub(crate) struct Method {
    pub(crate) name: String,
    pub(crate) parameters: Vec<Parameter>,
    pub(crate) scope: Scope,
    pub(crate) statements: Vec<Statement>,
}

/// A local variable that a method takes.
#[derive(Debug)]
pub(crate) struct Parameter {
    pub(crate) name: String,
    pub(crate) variable: Variable,
}

/// The type of a local variable.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Variable {
    /// An expression, of a `let` or an index.
    Expr(Value),
    /// The reader of a `type`, and whether it reads a scalar.
    Reader { value: Value, scalar: bool },
}

/// The statements that a block holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Statements,
    Branches,
    Arms,
}

/// An expression, a reader or another argument.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    /// A constant, a variable or a parameter.
    Name(String),
    Literal(Literal),
    Packing(Packing),
    /// `name(arguments)`.
    Call(&'static str, Vec<Node>),
    /// Calls and operators after a first expression, with at least one.
    Chain(Box<Node>, Vec<Step>),
    /// A lambda with one parameter, `_` if its body does not use it.
    Lambda(String, Box<Node>),
    Body(Body),
}

/// A literal without `lit(...)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Literal {
    Int(i64),
    /// Decimal digits with an optional `-`.
    BigInt(String),
    Float(f64),
    Str(String),
    Bool(bool),
}

/// What follows an expression.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Method(&'static str, Vec<Node>),
    /// `sum(lambda)` of a comprehension, whose value has this type.
    Sum(Value, Box<Node>),
    Binary(Binary, Node),
    Neg,
    Not,
    /// The field of a record by its handle.
    Get(Node),
}

/// The block of a statement or a reader.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Body {
    Statements(Vec<Statement>),
    /// The call of a method, with the local variables that it takes.
    Method(String, Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Statement {
    Call(&'static str, Vec<Node>),
    /// A variable for the value of a call.
    Local(String, Node),
    Arm(Arm),
    Sections {
        until: Node,
        skip_other: bool,
        body: Body,
    },
    Instances {
        count: Option<Node>,
        key: Option<Node>,
        body: Body,
    },
}

/// An arm of `sections`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arm {
    /// The handle, or `None` for `_`.
    pub(crate) field: Option<Node>,
    pub(crate) labels: Vec<String>,
    /// Whether the payload starts on the line after the label: `after`.
    pub(crate) after: bool,
    /// How often the section occurs, unless it is once.
    pub(crate) occurs: Option<Node>,
    pub(crate) payload: Node,
}

impl Node {
    pub(crate) fn name(name: &str) -> Self {
        Self::Name(name.to_owned())
    }

    pub(crate) fn string(text: &str) -> Self {
        Self::Literal(Literal::Str(text.to_owned()))
    }

    pub(crate) fn int(value: i64) -> Self {
        Self::Literal(Literal::Int(value))
    }

    /// Whether this expression uses the variable `name`.
    pub(crate) fn uses(&self, name: &str) -> bool {
        let any = |nodes: &[Self]| nodes.iter().any(|node| node.uses(name));
        match self {
            Self::Name(other) => other == name,
            Self::Literal(_) | Self::Packing(_) | Self::Body(_) => false,
            Self::Call(_, arguments) => any(arguments),
            Self::Chain(first, steps) => {
                first.uses(name)
                    || steps.iter().any(|step| match step {
                        Step::Method(_, arguments) => any(arguments),
                        Step::Sum(_, node) => node.uses(name),
                        Step::Binary(_, node) | Step::Get(node) => node.uses(name),
                        Step::Neg | Step::Not => false,
                    })
            }
            Self::Lambda(_, value) => value.uses(name),
        }
    }

    /// `self`, then `step`.
    pub(crate) fn then(self, step: Step) -> Self {
        match self {
            Self::Chain(first, mut steps) => {
                steps.push(step);
                Self::Chain(first, steps)
            }
            first => Self::Chain(Box::new(first), vec![step]),
        }
    }

    /// `self.name(arguments)`.
    pub(crate) fn method(self, name: &'static str, arguments: Vec<Node>) -> Self {
        self.then(Step::Method(name, arguments))
    }
}
