//! The Java builder backend: a program that calls `dev.gecode.iris.build`.
//!
//! The lowered program becomes Java's nodes: an operator is a method call,
//! and a block a lambda or, where it is a method, a reference to it.
use super::layout::{self, Node, Statement, field, method};
use super::names::WORDS;
use super::{factory, imports, java_type, quoted};
use crate::jvm::tree::{self, Body, Constant, ConstantValue, Literal, Step, Variable};
use crate::jvm::{
    Purpose, expression_class, float_literal, lower, packing_name, param_names, value_kind,
};
use crate::program::{Binary, Program};

/// The builder program of `program`, whose handles have the names `names`.
pub(crate) fn builder_program(program: &Program, names: Vec<String>) -> String {
    let tree = lower(program, &names, &WORDS);
    let builder = Statement::Return(Node::call("builder", vec![Node::atom("SpecBuilder::body")]));
    let mut members = vec![
        "  private SpecBuilder() {}\n".to_owned(),
        method("static Builder specBuilder", &[], &[builder]),
        method(
            "private static void body",
            &[],
            &statements(tree.statements),
        ),
    ];
    if !tree.constants.is_empty() {
        members.insert(0, tree.constants.iter().map(constant).collect());
    }
    members.extend(tree.methods.into_iter().map(block_method));
    members.push(
        "  public static void main(String[] args) {\n    \
         System.out.print(specBuilder().source());\n  }\n"
            .into(),
    );
    let class = format!("final class SpecBuilder {{\n{}}}\n", members.join("\n"));
    format!("{}\n{class}", imports(&class, Purpose::Builder))
}

fn constant(constant: &Constant) -> String {
    let name = &constant.name;
    match &constant.value {
        ConstantValue::Handle {
            handle,
            path,
            result,
        } => {
            let modifiers = if *result {
                "static final"
            } else {
                "private static final"
            };
            let java_type = java_type(*handle, Purpose::Builder);
            field(modifiers, &java_type, name, &factory(*handle, path))
        }
        ConstantValue::Param(param, value) => {
            let (factory, class) = param_names(*value);
            let factory = Node::call(factory, vec![Node::Atom(quoted(param))]);
            field("private static final", class, name, &factory)
        }
    }
}

/// The method of a block.
fn block_method(block: tree::Method) -> String {
    let parameters: Vec<String> = block
        .parameters
        .iter()
        .map(|parameter| format!("{} {}", variable_type(parameter.variable), parameter.name))
        .collect();
    let head = format!("private static void {}", block.name);
    method(&head, &parameters, &statements(block.statements))
}

fn variable_type(variable: Variable) -> String {
    match variable {
        Variable::Expr(value) => expression_class(value).into(),
        Variable::Reader { value, scalar } => {
            let class = if scalar { "Scalar" } else { "Reader" };
            match value_kind(value) {
                Some(kind) => format!("{class}<ValueKind.{kind}>"),
                None => format!("{class}<? extends ValueKind>"),
            }
        }
    }
}

/// An int as a `long` argument.
fn long_literal(value: i64) -> Node {
    Node::Atom(if value == i64::MIN {
        "Long.MIN_VALUE".into()
    } else if i32::try_from(value).is_ok() {
        value.to_string()
    } else {
        format!("{value}L")
    })
}

fn literal(literal: &Literal) -> Node {
    match literal {
        Literal::Int(value) => long_literal(*value),
        Literal::BigInt(digits) => match digits.parse() {
            Ok(value) => Node::atom("BigInteger").method("valueOf", vec![long_literal(value)]),
            Err(_) => Node::call("new BigInteger", vec![Node::Atom(quoted(digits))]),
        },
        Literal::Float(value) => Node::Atom(float_literal(*value)),
        Literal::Str(text) => Node::Atom(quoted(text)),
        Literal::Bool(value) => Node::Atom(value.to_string()),
    }
}

fn nodes(nodes: Vec<tree::Node>) -> Vec<Node> {
    nodes.into_iter().map(node).collect()
}

/// The arguments of the call `name`. An array, a line and a statement take the
/// body of a record in place of its reader.
fn reader_arguments(name: &str, mut arguments: Vec<tree::Node>) -> Vec<Node> {
    if matches!(
        name,
        "read"
            | "discard"
            | "defineType"
            | "line"
            | "array"
            | "openArray"
            | "arrayUntilBlank"
            | "arrayUntilBlankOrEof"
    ) {
        let last = arguments.pop().map(record_body);
        arguments.extend(last);
    }
    nodes(arguments)
}

/// The body of `block(body)`, and any other reader as it is.
fn record_body(reader: tree::Node) -> tree::Node {
    match reader {
        tree::Node::Call("block", mut arguments) => arguments.pop().expect("a block has a body"),
        reader => reader,
    }
}

fn node(tree: tree::Node) -> Node {
    match tree {
        tree::Node::Name(name) => Node::Atom(name),
        tree::Node::Literal(value) => literal(&value),
        tree::Node::Packing(packing) => {
            Node::Atom(format!("Layout.Packing.{}", packing_name(packing)))
        }
        tree::Node::Call(name, arguments) => Node::call(name, reader_arguments(name, arguments)),
        tree::Node::Chain(first, steps) => steps.into_iter().fold(node(*first), step),
        tree::Node::Lambda(parameter, value) => Node::Lambda(parameter, Box::new(node(*value))),
        tree::Node::Body(block) => body(block),
    }
}

fn step(receiver: Node, step: Step) -> Node {
    match step {
        Step::Method(name, arguments) => receiver.method(name, nodes(arguments)),
        Step::Sum(_, lambda) => receiver.method("sum", vec![node(*lambda)]),
        Step::Binary(operator, right) => {
            receiver.method(operator_name(operator), vec![node(right)])
        }
        Step::Neg => receiver.method("neg", vec![]),
        Step::Not => receiver.method("not", vec![]),
        Step::Get(field) => receiver.method("get", vec![node(field)]),
    }
}

/// The method of an operator.
fn operator_name(operator: Binary) -> &'static str {
    match operator {
        Binary::Or => "or",
        Binary::And => "and",
        Binary::Eq => "eq",
        Binary::Ne => "ne",
        Binary::Lt => "lt",
        Binary::Le => "le",
        Binary::Gt => "gt",
        Binary::Ge => "ge",
        Binary::Add => "plus",
        Binary::Sub => "minus",
        Binary::Mul => "times",
        Binary::Div => "div",
        Binary::Rem => "rem",
    }
}

fn body(body: Body) -> Node {
    match body {
        Body::Statements(block) => Node::Block(statements(block)),
        Body::Method(name, arguments) if arguments.is_empty() => {
            Node::Atom(format!("SpecBuilder::{name}"))
        }
        Body::Method(name, arguments) => {
            let arguments = arguments.into_iter().map(Node::Atom).collect();
            Node::Lambda("()".into(), Box::new(Node::call(&name, arguments)))
        }
    }
}

fn statements(block: Vec<tree::Statement>) -> Vec<layout::Statement> {
    block.into_iter().map(statement).collect()
}

fn statement(statement: tree::Statement) -> Statement {
    match statement {
        tree::Statement::Call(name, arguments) => call(name, reader_arguments(name, arguments)),
        tree::Statement::Local(name, value) => Statement::Local(name, node(value)),
        tree::Statement::Arm(arm) => {
            let name = if arm.field.is_some() {
                "arm"
            } else {
                "discardArm"
            };
            let mut labels: Vec<Node> = arm
                .labels
                .iter()
                .map(|label| Node::Atom(quoted(label)))
                .collect();
            if arm.after {
                labels = vec![Node::call("after", labels)];
            } else if labels.len() != 1 {
                labels = vec![Node::call("labels", labels)];
            }
            let mut arguments: Vec<Node> = arm.field.into_iter().map(node).collect();
            arguments.extend(labels);
            arguments.extend(arm.occurs.map(node));
            arguments.push(node(record_body(arm.payload)));
            call(name, arguments)
        }
        tree::Statement::Sections {
            until,
            skip_other,
            body: block,
        } => {
            let mut arguments = vec![node(until)];
            arguments.extend(skip_other.then(|| Node::call("skipOther", vec![])));
            arguments.push(body(block));
            call("sections", arguments)
        }
        tree::Statement::Instances {
            count,
            key,
            body: block,
        } => {
            let mut arguments: Vec<Node> = count.into_iter().map(node).collect();
            arguments.extend(key.map(|path| Node::call("key", vec![node(path)])));
            arguments.push(body(block));
            call("instances", arguments)
        }
    }
}

fn call(name: &str, arguments: Vec<Node>) -> Statement {
    Statement::Expression(Node::call(name, arguments))
}
