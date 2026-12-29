//! Expressions as calls of the Java builder's typed operands.
//!
//! An operand has the Java type that the builder gives it. An operation that
//! the builder does not type for its operands goes through `dynamic()`, whose
//! operands take any expression.
use super::builder::{FieldPath, Writer};
use super::layout::Node;
use super::quoted;
use crate::program::{Binary, DefId, DefKind, Expr, Function, Op, Quantifier, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// A literal, which Java writes bare as an argument and in `lit(...)`
/// elsewhere.
#[derive(Debug, Clone)]
pub(super) enum Literal {
    Int(i64),
    /// Decimal digits with an optional `-`.
    BigInt(String),
    Float(f64),
    Str(String),
    Bool(bool),
}

/// An expression in Java.
#[derive(Debug, Clone)]
pub(super) struct Operand {
    /// The call or name, or the literal in `lit(...)`.
    node: Node,
    pub(super) value: Value,
    pub(super) literal: Option<Literal>,
    /// The field whose record, or element, the operand is.
    pub(super) path: Option<Rc<FieldPath>>,
}

/// An int as a `long` argument.
pub(super) fn long_literal(value: i64) -> Node {
    Node::Atom(if value == i64::MIN {
        "Long.MIN_VALUE".into()
    } else if i32::try_from(value).is_ok() {
        value.to_string()
    } else {
        format!("{value}L")
    })
}

/// A bigint as a `BigInteger` argument.
pub(super) fn big_literal(digits: &str) -> Node {
    match digits.parse() {
        Ok(value) => Node::atom("BigInteger").method("valueOf", vec![long_literal(value)]),
        Err(_) => Node::call("new BigInteger", vec![Node::Atom(quoted(digits))]),
    }
}

/// The decimal of a float that `Double.toString` gives: the shortest one that reads back as the
/// same float, except that a single digit gives way to two digits closer to it. Error Prone
/// rejects another literal of a subnormal number.
fn float(value: f64) -> String {
    let shortest = format!("{value:?}");
    let digits = shortest.split('e').next().unwrap_or_default();
    if digits.trim_start_matches('-').len() == 1 {
        let closer = format!("{value:.1e}");
        if !closer.contains(".0e") && closer.parse() == Ok(value) {
            return closer;
        }
    }
    shortest
}

impl Literal {
    fn value(&self) -> Value {
        match self {
            Self::Int(_) => Value::Int,
            Self::BigInt(_) => Value::BigInt,
            Self::Float(_) => Value::Float,
            Self::Str(_) => Value::Str,
            Self::Bool(_) => Value::Bool,
        }
    }

    /// The Java literal, with a bigint as a `BigInteger`.
    fn bare(&self) -> Node {
        match self {
            Self::Int(value) => long_literal(*value),
            Self::BigInt(digits) => big_literal(digits),
            Self::Float(value) => Node::Atom(float(*value)),
            Self::Str(text) => Node::Atom(quoted(text)),
            Self::Bool(value) => Node::Atom(value.to_string()),
        }
    }

    /// The literal where the parameter's kind is known, so that a `long`
    /// gives a bigint too.
    pub(super) fn argument(&self) -> Node {
        match self {
            Self::BigInt(digits) => digits
                .parse()
                .map_or_else(|_| big_literal(digits), long_literal),
            _ => self.bare(),
        }
    }
}

impl Operand {
    pub(super) fn new(node: Node, value: Value) -> Self {
        Self {
            node,
            value,
            literal: None,
            path: None,
        }
    }

    fn literal(literal: Literal) -> Self {
        Self {
            node: Node::call("lit", vec![literal.bare()]),
            value: literal.value(),
            literal: Some(literal),
            path: None,
        }
    }

    /// The name of a handle or a variable.
    pub(super) fn name(&self) -> String {
        match &self.node {
            Node::Atom(name) => name.clone(),
            node => unreachable!("{node:?} has no name"),
        }
    }

    /// Whether the operand is an int literal.
    pub(super) fn is_int(&self) -> bool {
        matches!(self.literal, Some(Literal::Int(_)))
    }

    /// The operand as an expression, whatever its type.
    pub(super) fn expression(self) -> Node {
        self.node
    }

    fn dynamic(self) -> Node {
        if self.value == Value::Dyn {
            self.node
        } else {
            self.node.method("dynamic", vec![])
        }
    }

    /// The operand as an expression of type `want`.
    pub(super) fn converted(self, want: Value) -> Node {
        if self.value == want {
            return self.node;
        }
        let node = self.dynamic();
        let method = match want {
            Value::Int => "asInt",
            Value::BigInt => "asBigInt",
            Value::Float => "asFloat",
            Value::Bool => "asBool",
            Value::Str => "asString",
            Value::Record => "asRecord",
            Value::Dyn | Value::Matrix(_) => return node,
        };
        node.method(method, vec![])
    }

    /// The operand for a parameter that takes expressions of type `want` and
    /// dynamic ones, but no literals.
    pub(super) fn typed(self, want: Value) -> Node {
        if self.value == want || self.value == Value::Dyn {
            self.node
        } else {
            self.dynamic()
        }
    }

    /// The operand for a parameter that takes literals of type `want` too.
    pub(super) fn argument(self, want: Value) -> Node {
        match &self.literal {
            Some(literal) if literal.value() == want && want != Value::Bool => literal.argument(),
            _ => self.typed(want),
        }
    }

    /// The operand for an operation on a dynamic expression.
    fn open_argument(self, comparison: bool, equality: bool) -> Node {
        match &self.literal {
            Some(literal @ (Literal::Int(_) | Literal::Float(_))) => literal.bare(),
            Some(literal @ Literal::Str(_)) if comparison => literal.bare(),
            Some(literal @ Literal::Bool(_)) if equality => literal.bare(),
            _ => self.node,
        }
    }

    fn binary(self, op: Binary, right: Operand) -> Operand {
        use Binary::{Add, And, Div, Eq, Ge, Gt, Le, Lt, Mul, Ne, Or, Rem, Sub};
        let method = match op {
            Or => "or",
            And => "and",
            Eq => "eq",
            Ne => "ne",
            Lt => "lt",
            Le => "le",
            Gt => "gt",
            Ge => "ge",
            Add => "plus",
            Sub => "minus",
            Mul => "times",
            Div => "div",
            Rem => "rem",
        };
        let comparison = matches!(op, Eq | Ne | Lt | Le | Gt | Ge);
        let typed = match self.value {
            Value::Int => !matches!(op, Or | And),
            Value::Float => !matches!(op, Or | And | Rem),
            Value::BigInt => comparison || matches!(op, Add | Sub),
            Value::Str => comparison,
            Value::Bool => matches!(op, Or | And | Eq | Ne),
            Value::Record | Value::Matrix(_) | Value::Dyn => false,
        } && (right.value == self.value || right.value == Value::Dyn);
        if typed {
            let value = self.value;
            let argument = right.argument(value);
            let result = if comparison { Value::Bool } else { value };
            return Operand::new(self.node.method(method, vec![argument]), result);
        }
        let argument = right.open_argument(comparison, matches!(op, Eq | Ne));
        let result = if comparison { Value::Bool } else { Value::Dyn };
        Operand::new(self.dynamic().method(method, vec![argument]), result)
    }

    fn call(self, function: Function) -> Operand {
        let numeric = matches!(
            self.value,
            Value::Int | Value::BigInt | Value::Float | Value::Dyn
        );
        let (argument, value, path) = match function {
            Function::Size => (self.node, Value::Int, None),
            Function::Distinct | Function::Present => (self.node, Value::Bool, None),
            Function::Flatten => (self.node, self.value, None),
            Function::Sum | Function::Min | Function::Max if numeric => {
                (self.node, self.value, None)
            }
            Function::Sum | Function::Min | Function::Max => (self.dynamic(), Value::Dyn, None),
            Function::Floor | Function::Ceil | Function::Round => {
                (self.typed(Value::Float), Value::Int, None)
            }
        };
        Operand {
            path,
            ..Operand::new(Node::call(function.name(), vec![argument]), value)
        }
    }
}

/// Where each comprehension of a postfix expression binds its binder.
struct Binders {
    /// The binder that the operator at an index comes first in the scope of.
    starts: HashMap<usize, DefId>,
    names: HashMap<DefId, String>,
}

impl Writer<'_> {
    /// The scopes and the parameters of the binders of `expr`. Lambdas side
    /// by side share a name; nested ones do not.
    fn binders(&self, expr: &Expr) -> Binders {
        // Where each operand that is on the stack starts.
        let mut stack: Vec<usize> = Vec::new();
        // Each comprehension with the start of its binder's scope.
        let mut scopes: Vec<(usize, usize, DefId)> = Vec::new();
        for (index, op) in expr.ops.iter().enumerate() {
            let operands = match op {
                Op::Binary(_) | Op::At => 2,
                Op::Comprehension { filter, .. } => 2 + usize::from(*filter),
                Op::Neg | Op::Not | Op::Is(_) | Op::MemberOf(_) | Op::Member(_) | Op::Call(_) => 1,
                _ => 0,
            };
            let starts = stack.split_off(stack.len() - operands);
            if let Op::Comprehension { binder, .. } = op {
                scopes.push((index, starts[1], *binder));
            }
            stack.push(starts.first().copied().unwrap_or(index));
        }
        let mut binders = Binders {
            starts: HashMap::new(),
            names: HashMap::new(),
        };
        // From the outermost in: a later operator encloses earlier ones.
        let mut open: Vec<(usize, String)> = Vec::new();
        for (index, start, binder) in scopes.into_iter().rev() {
            while open.last().is_some_and(|(scope, _)| index < *scope) {
                open.pop();
            }
            let definition = &self.program.definitions[binder];
            let name = if definition.used {
                let around = self
                    .parameters
                    .iter()
                    .chain(open.iter().map(|(_, name)| name));
                self.identifiers.parameter(&definition.name, around)
            } else {
                "_".to_owned()
            };
            binders.starts.insert(start, binder);
            binders.names.insert(binder, name.clone());
            open.push((start, name));
        }
        binders
    }

    /// `expr` in Java.
    pub(super) fn render(&mut self, expr: &Expr) -> Operand {
        let binders = self.binders(expr);
        let mut stack: Vec<Operand> = Vec::new();
        let mut ops = expr.ops.iter().enumerate().peekable();
        while let Some((index, op)) = ops.next() {
            if let Some(&binder) = binders.starts.get(&index) {
                // The domain is the operand on top.
                let domain = stack.last().expect("a domain");
                self.bindings[binder].value = domain.value;
                self.bindings[binder].path = domain.path.clone();
                self.bindings[binder].name = binders.names[&binder].clone();
            }
            let mut pop = || stack.pop().expect("an operand");
            let operand = match op {
                Op::Int(value) => Operand::literal(Literal::Int(*value)),
                Op::BigInt(digits) => Operand::literal(Literal::BigInt(digits.clone())),
                Op::Float(value) => Operand::literal(Literal::Float(*value)),
                Op::Str(text) => Operand::literal(Literal::Str(text.clone())),
                Op::Bool(value) => Operand::literal(Literal::Bool(*value)),
                Op::Ref(def) => self.reference(*def),
                Op::Name(name) => match ops.next_if(|(_, op)| matches!(op, Op::Member(_))) {
                    Some((_, Op::Member(member))) => {
                        let arguments = vec![Node::Atom(quoted(name)), Node::Atom(quoted(member))];
                        Operand::new(Node::call("library", arguments), Value::Dyn)
                    }
                    _ => {
                        let arguments = vec![Node::Atom(quoted(name))];
                        Operand::new(Node::call("name", arguments), Value::Dyn)
                    }
                },
                Op::Neg => {
                    let operand = pop();
                    match operand.value {
                        Value::Int | Value::BigInt | Value::Float => {
                            let value = operand.value;
                            Operand::new(operand.node.method("neg", vec![]), value)
                        }
                        _ => Operand::new(operand.dynamic().method("neg", vec![]), Value::Dyn),
                    }
                }
                Op::Not => {
                    let operand = pop();
                    if operand.value == Value::Bool {
                        Operand::new(operand.node.method("not", vec![]), Value::Bool)
                    } else {
                        Operand::new(operand.dynamic().method("not", vec![]), Value::Dyn)
                    }
                }
                Op::Binary(op) => {
                    let right = pop();
                    pop().binary(*op, right)
                }
                Op::Is(tag) => {
                    let variant = pop().typed(Value::Record);
                    let arguments = vec![Node::Atom(quoted(tag))];
                    Operand::new(variant.method("is", arguments), Value::Bool)
                }
                Op::MemberOf(def) => {
                    let name = self.program.definitions[*def].name.clone();
                    self.member(pop(), &name, Some(*def))
                }
                Op::Member(name) => self.member(pop(), name, None),
                Op::At => {
                    let index = pop().argument(Value::Int);
                    let array = pop();
                    Operand {
                        node: array.node.method("at", vec![index]),
                        ..array
                    }
                }
                Op::Call(function) => pop().call(*function),
                Op::Comprehension {
                    quantifier,
                    binder,
                    filter,
                } => {
                    let parameter = &binders.names[binder];
                    let lambda = |body: Node| vec![Node::Lambda(parameter.clone(), Box::new(body))];
                    let body = pop();
                    let filter = filter.then(|| pop().typed(Value::Bool));
                    let mut over = Node::call("over", vec![pop().node]);
                    if let Some(filter) = filter {
                        over = over.method("filter", lambda(filter));
                    }
                    match quantifier {
                        Quantifier::All | Quantifier::Any => {
                            let method = if *quantifier == Quantifier::All {
                                "all"
                            } else {
                                "any"
                            };
                            let body = body.typed(Value::Bool);
                            Operand::new(over.method(method, lambda(body)), Value::Bool)
                        }
                        Quantifier::Sum => {
                            let value = match body.value {
                                Value::Int | Value::BigInt | Value::Float => body.value,
                                _ => Value::Dyn,
                            };
                            let body = body.converted(value);
                            Operand::new(over.method("sum", lambda(body)), value)
                        }
                    }
                }
            };
            stack.push(operand);
        }
        stack.pop().expect("a value")
    }

    /// The variable or constant of a definition.
    fn reference(&mut self, def: DefId) -> Operand {
        self.touch(def);
        let binding = &self.bindings[def];
        Operand {
            node: Node::atom(binding.name.clone()),
            value: binding.value,
            literal: None,
            path: binding.path.clone(),
        }
    }

    /// `receiver.name`, by the handle of the field where the receiver's
    /// field is known.
    fn member(&mut self, receiver: Operand, name: &str, def: Option<DefId>) -> Operand {
        let field = receiver.path.as_ref().map(|path| Rc::new(path.child(name)));
        let handle = field.and_then(|path| {
            // The definition can be that of another arm of a choice above.
            let def = def.filter(|def| {
                self.program.definitions[*def].kind == DefKind::Field
                    && self.bindings[*def].path.as_deref() == Some(&*path)
            });
            match def {
                Some(def) => Some(self.reference(def)),
                None => self.result_handle(&path),
            }
        });
        let record = receiver.typed(Value::Record);
        match handle {
            Some(handle) => Operand {
                node: record.method("get", vec![handle.node]),
                ..handle
            },
            None => {
                let arguments = vec![Node::Atom(quoted(name))];
                Operand::new(record.method("member", arguments), Value::Dyn)
            }
        }
    }
}
