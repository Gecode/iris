//! The Kotlin builder backend: a program that calls
//! `dev.gecode.iris.kotlin.build`.
//!
//! The lowered program becomes Kotlin's nodes. An operator is an operator or
//! an infix function, a block is the last lambda of its statement, with the
//! arrays and lines before it as an opening, and a block that is a method is
//! an extension of the scope whose statements it has.
use super::layout::{
    Argument, Call, Lambda, Node, Operator, Part, Statement, Type, lambda_function, property,
    scope_function,
};
use super::names::WORDS;
use super::{Imports, factory, quoted};
use crate::jvm::tree::{self, Body, ConstantValue, Literal, Scope, Step, Variable};
use crate::jvm::{
    Purpose, expression_class, float_literal, lower, packing_name, param_names, value_kind,
};
use crate::program::{Binary, Program};

/// The builder program of `program`, whose handles have the names `names`.
pub(crate) fn builder_program(program: &Program, names: Vec<String>) -> String {
    let tree = lower(program, &names, &WORDS);
    let mut writer = Writer::default();
    let constants: String = tree
        .constants
        .iter()
        .map(|constant| writer.constant(constant))
        .collect();
    writer.imports.class("Builder");
    writer.imports.function("irisBuilder");
    let mut members = Vec::new();
    if !constants.is_empty() {
        members.push(constants);
    }
    let body = Lambda {
        parameter: None,
        statements: writer.statements(tree.statements),
        block: true,
    };
    members.push(lambda_function(
        "fun specBuilder(): Builder",
        "irisBuilder",
        &body,
    ));
    for method in tree.methods {
        members.push(writer.function(method));
    }
    members.push("fun main() {\n    print(specBuilder().source())\n}\n".into());
    format!("{}\n{}", writer.imports.lines(), members.join("\n"))
}

/// The sums in each other before one names its type. kotlinc infers the type
/// of a sum from its lambda, and with it those of the sums inside, which it
/// gives up somewhere between 64 and 128 of them.
const DEEPEST_INFERRED: usize = 4;

/// Writes Kotlin and notes what it names.
#[derive(Default)]
struct Writer {
    imports: Imports,
    /// The sums whose lambdas are open.
    sums: usize,
}

impl Writer {
    fn constant(&mut self, constant: &tree::Constant) -> String {
        let value = match &constant.value {
            ConstantValue::Handle { handle, path, .. } => {
                factory(*handle, path, Purpose::Builder, &mut self.imports)
            }
            ConstantValue::Param(param, value) => {
                let (factory, _) = param_names(*value);
                self.call(factory, vec![Node::Atom(quoted(param))])
            }
        };
        property(0, "private", &constant.name, None, &value)
    }

    /// The function of a block.
    fn function(&mut self, method: tree::Method) -> String {
        let scope = match method.scope {
            Scope::Statements => "StatementScope",
            Scope::Branches => "ChoiceScope",
            Scope::Arms => "SectionsScope",
        };
        self.imports.function(scope);
        let parameters: Vec<(String, Type)> = method
            .parameters
            .into_iter()
            .map(|parameter| (parameter.name, self.variable_type(parameter.variable)))
            .collect();
        let statements = self.statements(method.statements);
        scope_function(scope, &method.name, &parameters, &statements)
    }

    fn variable_type(&mut self, variable: Variable) -> Type {
        let (class, kind) = match variable {
            Variable::Expr(value) => {
                let class = expression_class(value);
                self.imports.class(class);
                return Type::of(class);
            }
            Variable::Reader { value, scalar } => {
                (if scalar { "Scalar" } else { "Reader" }, value_kind(value))
            }
        };
        self.imports.class(class);
        let kind = kind.map_or_else(
            || "*".to_owned(),
            |kind| {
                self.imports.class("ValueKind");
                format!("ValueKind.{kind}")
            },
        );
        Type::with(class, Type::of(kind))
    }

    /// A call of a function of the builder.
    fn call(&mut self, name: &str, arguments: Vec<Node>) -> Node {
        self.imports.function(name);
        Node::call(name, arguments)
    }

    fn statements(&mut self, statements: Vec<tree::Statement>) -> Vec<Statement> {
        statements
            .into_iter()
            .map(|statement| self.statement(statement))
            .collect()
    }

    fn statement(&mut self, statement: tree::Statement) -> Statement {
        Statement::Expression(match statement {
            // The reader of these can have a block.
            tree::Statement::Call(name @ ("read" | "discard" | "defineType"), arguments) => {
                self.reading(name, arguments)
            }
            tree::Statement::Call(name, arguments) => {
                let name = if name == "when" { "whenToken" } else { name };
                self.with_lambda(name, arguments)
            }
            tree::Statement::Local(variable, value) => {
                let value = match value {
                    tree::Node::Call(name @ "defineType", arguments) => {
                        self.reading(name, arguments)
                    }
                    tree::Node::Call(name, arguments) => self.with_lambda(name, arguments),
                    value => self.node(value),
                };
                return Statement::Val(variable, value);
            }
            tree::Statement::Arm(arm) => self.arm(arm),
            tree::Statement::Sections {
                until,
                skip_other,
                body,
            } => {
                let mut arguments = vec![Argument::from(self.node(until))];
                if skip_other {
                    arguments.push(named("skipOther", Node::Atom("true".into())));
                }
                self.block_call("sections", arguments, None, body)
            }
            tree::Statement::Instances { count, key, body } => {
                let count = count.map(|count| named("count", self.node(count)));
                let key = key.map(|key| named("key", self.node(key)));
                self.block_call(
                    "instances",
                    count.into_iter().chain(key).collect(),
                    None,
                    body,
                )
            }
        })
    }

    /// A statement whose last argument is a reader, which gives it its block.
    fn reading(&mut self, name: &str, mut arguments: Vec<tree::Node>) -> Node {
        let reader = arguments.pop().expect("a reader");
        let mut arguments: Vec<Argument> = self.arguments(arguments);
        match split_block(reader) {
            Ok(Split { calls, index, body }) => {
                arguments.extend(self.opening(calls).map(Argument::from));
                self.block_call(name, arguments, index, body)
            }
            Err(reader) => {
                arguments.push(self.node(reader).into());
                Node::Call(Call {
                    name: name.to_owned(),
                    of: None,
                    arguments: Some(arguments),
                    lambda: None,
                })
            }
        }
    }

    /// `array(n).line()` for the calls around a block, from the outside in,
    /// or `None` without any.
    fn opening(&mut self, calls: Vec<(&'static str, Vec<tree::Node>)>) -> Option<Node> {
        let mut opening: Option<Node> = None;
        for (name, arguments) in calls {
            let arguments = self.call_arguments(name, arguments);
            let call = Call {
                name: name.to_owned(),
                of: None,
                arguments: Some(arguments),
                lambda: None,
            };
            opening = Some(match opening {
                Some(outer) => outer.then(Part::Call(call)),
                None => {
                    self.imports.function(name);
                    Node::Call(call)
                }
            });
        }
        opening
    }

    fn arm(&mut self, arm: tree::Arm) -> Node {
        let name = if arm.field.is_some() {
            "arm"
        } else {
            "discardArm"
        };
        let mut arguments: Vec<Argument> = self.arguments(arm.field.into_iter().collect());
        let mut labels: Vec<Node> = arm
            .labels
            .iter()
            .map(|label| Node::Atom(quoted(label)))
            .collect();
        if arm.after {
            labels = vec![self.call("after", labels)];
        } else if labels.len() != 1 {
            labels = vec![self.call("labels", labels)];
        }
        arguments.extend(labels.into_iter().map(Argument::from));
        let occurs = arm.occurs.map(|occurs| Argument::from(self.node(occurs)));
        let (opening, index, body) = match split_payload(arm.payload, arm.after) {
            Ok(payload) => payload,
            Err(payload) => {
                arguments.push(self.node(payload).into());
                arguments.extend(occurs);
                return Node::Call(Call {
                    name: name.to_owned(),
                    of: None,
                    arguments: Some(arguments),
                    lambda: None,
                });
            }
        };
        let opening = match opening {
            PayloadOpening::Keyed(keys) => {
                let keys = self.node(keys);
                Some(self.call("keyed", vec![keys]))
            }
            PayloadOpening::Reader(calls) => self.opening(calls),
        };
        arguments.extend(opening.map(Argument::from));
        arguments.extend(occurs);
        self.block_call(name, arguments, index, body)
    }

    /// `name(arguments) { ... }`, whose block takes `index` if it is given.
    fn block_call(
        &mut self,
        name: &str,
        arguments: Vec<Argument>,
        index: Option<String>,
        body: Body,
    ) -> Node {
        let lambda = Lambda {
            parameter: index,
            ..self.body(body)
        };
        Node::Call(Call {
            name: name.to_owned(),
            of: None,
            arguments: (!arguments.is_empty()).then_some(arguments),
            lambda: Some(lambda),
        })
    }

    fn body(&mut self, body: Body) -> Lambda {
        match body {
            Body::Statements(statements) => Lambda {
                parameter: None,
                statements: self.statements(statements),
                block: true,
            },
            Body::Method(name, arguments) => {
                let arguments = arguments.into_iter().map(Node::Atom).collect();
                Lambda {
                    parameter: None,
                    statements: vec![Statement::Expression(Node::call(&name, arguments))],
                    block: false,
                }
            }
        }
    }

    /// `name(arguments)`, whose last argument is after the parentheses if it
    /// is a block or a lambda.
    fn with_lambda(&mut self, name: &str, mut arguments: Vec<tree::Node>) -> Node {
        let lambda = match arguments.pop() {
            Some(tree::Node::Body(body)) => Some(self.body(body)),
            Some(tree::Node::Lambda(parameter, value)) => Some(Lambda {
                parameter: Some(parameter),
                statements: vec![Statement::Expression(self.node(*value))],
                block: false,
            }),
            last => {
                arguments.extend(last);
                None
            }
        };
        let arguments = self.call_arguments(name, arguments);
        Node::Call(Call {
            name: name.to_owned(),
            of: None,
            arguments: (lambda.is_none() || !arguments.is_empty()).then_some(arguments),
            lambda,
        })
    }

    fn arguments(&mut self, arguments: Vec<tree::Node>) -> Vec<Argument> {
        arguments
            .into_iter()
            .map(|argument| self.node(argument).into())
            .collect()
    }

    /// The arguments of a call of `name`: the first number of the rows of
    /// `keyed` has its name.
    fn call_arguments(&mut self, name: &str, arguments: Vec<tree::Node>) -> Vec<Argument> {
        let mut arguments = self.arguments(arguments);
        if name == "keyed"
            && let [_, _, from] = arguments.as_mut_slice()
        {
            from.name = Some("from");
        }
        arguments
    }

    fn node(&mut self, tree: tree::Node) -> Node {
        match tree {
            tree::Node::Name(name) => Node::Atom(name),
            tree::Node::Literal(value) => self.literal(&value),
            tree::Node::Packing(packing) => {
                self.imports.class("Layout");
                Node::Atom("Layout".into())
                    .then(Part::Name("Packing".into()))
                    .then(Part::Name(packing_name(packing)))
            }
            tree::Node::Call("range", mut ends) if !ends.iter().all(is_literal) => {
                let high = ends.pop().map(|end| self.operand(end, Level::Additive));
                let low = ends.pop().map(|end| self.operand(end, Level::Additive));
                let (Some(low), Some(high)) = (low, high) else {
                    unreachable!("a range has two ends");
                };
                self.imports.function("rangeTo");
                Node::Binary(Operator::Range, Box::new(low), vec![("..".into(), high)])
            }
            tree::Node::Call(name, arguments) => {
                let name = match name {
                    "intType" => "int",
                    "bigintType" => "bigint",
                    "floatType" => "float",
                    name => name,
                };
                self.imports.function(name);
                self.with_lambda(name, arguments)
            }
            tree::Node::Chain(first, steps) => {
                let first = match number_on_the_left(&first, steps.first()) {
                    Some((function, number)) => {
                        self.imports.function(function);
                        self.literal(number)
                    }
                    None => self.node(*first),
                };
                steps
                    .into_iter()
                    .fold(first, |receiver, step| self.step(receiver, step))
            }
            tree::Node::Lambda(..) | tree::Node::Body(_) => {
                unreachable!("a lambda is the last argument of a call")
            }
        }
    }

    fn literal(&mut self, literal: &Literal) -> Node {
        Node::Atom(match literal {
            Literal::Int(i64::MIN) => {
                return Node::Atom("Long".into()).then(Part::Name("MIN_VALUE".into()));
            }
            Literal::Int(value) => value.to_string(),
            Literal::BigInt(digits) => {
                self.imports.add("java.math.BigInteger");
                return match digits.parse() {
                    Ok(value) => {
                        let value = self.literal(&Literal::Int(value));
                        Node::Atom("BigInteger".into()).then(method("valueOf", vec![value]))
                    }
                    Err(_) => Node::call("BigInteger", vec![Node::Atom(quoted(digits))]),
                };
            }
            Literal::Float(value) => float_literal(*value),
            Literal::Str(text) => quoted(text),
            Literal::Bool(value) => value.to_string(),
        })
    }

    /// `tree` as an operand that binds at least as tightly as `level`.
    fn operand(&mut self, tree: tree::Node, level: Level) -> Node {
        let node = self.node(tree);
        in_level(node, level)
    }

    fn step(&mut self, receiver: Node, step: Step) -> Node {
        let argument = match step {
            Step::Binary(operator, right) => return self.binary(receiver, operator, right),
            Step::Method("is", arguments) => {
                self.imports.function("isTag");
                let tag = arguments.into_iter().next().expect("a tag");
                let tag = self.node(tag);
                let receiver = in_level(receiver, Level::Range);
                return infix(receiver, "isTag", tag);
            }
            Step::Neg => {
                self.imports.function("unaryMinus");
                return Node::Prefix("-", Box::new(in_level(receiver, Level::Postfix)));
            }
            Step::Not => return Node::Prefix("!", Box::new(in_level(receiver, Level::Postfix))),
            Step::Get(field) => Part::Index(self.node(field)),
            Step::Method(name, arguments) => {
                let Node::Call(call) = self.with_lambda(name, arguments) else {
                    unreachable!("a call");
                };
                Part::Call(call)
            }
            Step::Sum(value, lambda) => {
                let of = (self.sums >= DEEPEST_INFERRED).then(|| {
                    let class = expression_class(value);
                    self.imports.class(class);
                    Type::of(class)
                });
                self.sums += 1;
                let Node::Call(mut call) = self.with_lambda("sum", vec![*lambda]) else {
                    unreachable!("a call");
                };
                self.sums -= 1;
                call.of = of;
                Part::Call(call)
            }
        };
        in_level(receiver, Level::Postfix).then(argument)
    }

    fn binary(&mut self, left: Node, operator: Binary, right: tree::Node) -> Node {
        let (kind, name) = match operator {
            Binary::Or => (Operator::Infix, "or"),
            Binary::And => (Operator::Infix, "and"),
            Binary::Eq => (Operator::Infix, "eq"),
            Binary::Ne => (Operator::Infix, "ne"),
            Binary::Lt => (Operator::Infix, "lt"),
            Binary::Le => (Operator::Infix, "le"),
            Binary::Gt => (Operator::Infix, "gt"),
            Binary::Ge => (Operator::Infix, "ge"),
            Binary::Add => (Operator::Additive, "+"),
            Binary::Sub => (Operator::Additive, "-"),
            Binary::Mul => (Operator::Multiplicative, "*"),
            Binary::Div => (Operator::Multiplicative, "/"),
            Binary::Rem => (Operator::Multiplicative, "%"),
        };
        match kind {
            Operator::Infix => {
                self.imports.function(name);
                let right = self.operand(right, Level::Range);
                // All infix functions have one precedence, so only a run of
                // one `and` or `or` goes without parentheses.
                if let Node::Binary(Operator::Infix, first, mut rest) = left {
                    if matches!(operator, Binary::And | Binary::Or)
                        && rest.iter().all(|(other, _)| other == name)
                    {
                        rest.push((name.to_owned(), right));
                        return Node::Binary(Operator::Infix, first, rest);
                    }
                    let left = Node::Binary(Operator::Infix, first, rest);
                    return infix(Node::Parentheses(Box::new(left)), name, right);
                }
                infix(left, name, right)
            }
            _ => {
                let (level, next) = if kind == Operator::Additive {
                    (Level::Additive, Level::Multiplicative)
                } else {
                    (Level::Multiplicative, Level::Prefix)
                };
                let right = self.operand(right, next);
                match in_level(left, level) {
                    Node::Binary(same, first, mut rest)
                        if same == kind && rest.iter().all(|(other, _)| other == name) =>
                    {
                        rest.push((name.to_owned(), right));
                        Node::Binary(kind, first, rest)
                    }
                    left => Node::Binary(kind, Box::new(left), vec![(name.to_owned(), right)]),
                }
            }
        }
    }
}

/// How tightly an expression binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Infix,
    Range,
    Additive,
    Multiplicative,
    Prefix,
    Postfix,
}

/// `node`, in parentheses if it binds less tightly than `level`.
fn in_level(node: Node, level: Level) -> Node {
    let own = match &node {
        Node::Binary(Operator::Infix, ..) => Level::Infix,
        Node::Binary(Operator::Range, ..) => Level::Range,
        Node::Binary(Operator::Additive, ..) => Level::Additive,
        Node::Binary(Operator::Multiplicative, ..) => Level::Multiplicative,
        Node::Prefix(..) => Level::Prefix,
        Node::Atom(text) if text.starts_with('-') => Level::Prefix,
        _ => Level::Postfix,
    };
    if own < level {
        Node::Parentheses(Box::new(node))
    } else {
        node
    }
}

fn infix(left: Node, name: &str, right: Node) -> Node {
    Node::Binary(
        Operator::Infix,
        Box::new(left),
        vec![(name.to_owned(), right)],
    )
}

fn method(name: &str, arguments: Vec<Node>) -> Part {
    let Node::Call(call) = Node::call(name, arguments) else {
        unreachable!("a call");
    };
    Part::Call(call)
}

fn named(name: &'static str, value: Node) -> Argument {
    Argument {
        name: Some(name),
        value,
    }
}

/// The Kotlin function of an arithmetic operator.
fn arithmetic(operator: Binary) -> Option<&'static str> {
    Some(match operator {
        Binary::Add => "plus",
        Binary::Sub => "minus",
        Binary::Mul => "times",
        Binary::Div => "div",
        Binary::Rem => "rem",
        _ => return None,
    })
}

/// The number in `first`, a `lit` of one, if `step` is arithmetic with an
/// expression on its other side, and the function of the operator. Two numbers
/// would be Kotlin's own arithmetic.
fn number_on_the_left<'a>(
    first: &'a tree::Node,
    step: Option<&Step>,
) -> Option<(&'static str, &'a Literal)> {
    let (tree::Node::Call("lit", arguments), Some(Step::Binary(operator, right))) = (first, step)
    else {
        return None;
    };
    let [tree::Node::Literal(number)] = arguments.as_slice() else {
        return None;
    };
    if is_literal(right) {
        return None;
    }
    Some((arithmetic(*operator)?, number))
}

fn is_literal(node: &tree::Node) -> bool {
    matches!(node, tree::Node::Literal(_))
}

/// A reader that ends in a block, as an opening and a last lambda.
struct Split {
    /// The calls around the block, from the outside in.
    calls: Vec<(&'static str, Vec<tree::Node>)>,
    /// The name of the index that the block takes, if an array names one.
    index: Option<String>,
    body: Body,
}

/// `reader` without its block, if it is one inside arrays and lines that an
/// opening can hold.
fn split_block(reader: tree::Node) -> Result<Split, tree::Node> {
    if !ends_in_block(&reader) {
        return Err(reader);
    }
    let mut calls = Vec::new();
    let mut index = None;
    let mut reader = reader;
    loop {
        let tree::Node::Call(name, mut arguments) = reader else {
            unreachable!("a reader that ends in a block is a call");
        };
        match arguments.pop() {
            Some(tree::Node::Body(body)) => {
                if name != "block" {
                    calls.push((name, arguments));
                }
                return Ok(Split { calls, index, body });
            }
            Some(tree::Node::Lambda(parameter, inner)) => {
                calls.push(("arrayIndexed", arguments));
                index = Some(parameter);
                reader = *inner;
            }
            Some(inner) => {
                calls.push((name, arguments));
                reader = inner;
            }
            None => unreachable!("a reader that ends in a block has an argument"),
        }
    }
}

/// Whether `split_block` can take the block of `reader`. One array can give
/// its index to the block, which then has the statements of a record, and the
/// arrays inside that one do not use the index.
fn ends_in_block(reader: &tree::Node) -> bool {
    let mut reader = reader;
    let mut index: Option<&str> = None;
    loop {
        let tree::Node::Call(name, arguments) = reader else {
            return false;
        };
        match (*name, arguments.as_slice()) {
            ("block", [tree::Node::Body(_)]) => return true,
            ("choice" | "keyed", [.., tree::Node::Body(_)]) => return index.is_none(),
            ("array", [_, tree::Node::Lambda(parameter, inner)]) if index.is_none() => {
                index = Some(parameter);
                reader = inner;
            }
            (
                "array" | "openArray" | "arrayUntilBlank" | "arrayUntilBlankOrEof" | "line",
                [before @ .., inner @ tree::Node::Call(..)],
            ) if index.is_none_or(|index| !before.iter().any(|node| node.uses(index))) => {
                reader = inner;
            }
            _ => return false,
        }
    }
}

/// What is between the label of an arm and its block.
enum PayloadOpening {
    /// `keyed` over a range.
    Keyed(tree::Node),
    /// The calls around the block of a reader, of which there can be none.
    Reader(Vec<(&'static str, Vec<tree::Node>)>),
}

/// `payload` without its block, if it has one that an arm can take, and the
/// index that the block takes. Only an arm whose label is `after` takes arrays
/// and lines around it.
fn split_payload(
    payload: tree::Node,
    after: bool,
) -> Result<(PayloadOpening, Option<String>, Body), tree::Node> {
    if after {
        return split_block(payload)
            .map(|split| (PayloadOpening::Reader(split.calls), split.index, split.body));
    }
    let tree::Node::Call(name, mut arguments) = payload else {
        return Err(payload);
    };
    match (name, arguments.pop()) {
        ("block", Some(tree::Node::Body(body))) => {
            Ok((PayloadOpening::Reader(Vec::new()), None, body))
        }
        ("keyed", Some(tree::Node::Body(body))) => {
            let keys = arguments.pop().expect("the range of the keys");
            Ok((PayloadOpening::Keyed(keys), None, body))
        }
        (_, last) => {
            arguments.extend(last);
            Err(tree::Node::Call(name, arguments))
        }
    }
}
