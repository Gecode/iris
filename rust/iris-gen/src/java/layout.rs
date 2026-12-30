//! The layout of google-java-format for the Java that the backend writes.
//!
//! [`Printer`] gives the layout engine the levels and breaks that
//! google-java-format gives calls, chains of calls, lambdas, declarations and
//! parameter lists.
use crate::jvm::doc::{CONTINUATION, Document, FORCED, LINE_WIDTH, Mode};

/// The indentation of a block.
const BLOCK: usize = 2;
/// Arguments shorter than this fill lines when all of a call's are.
const SHORT_ARGUMENT: usize = 10;
/// The longest name of a first call whose only argument stays beside it.
const SHORT_NAME: usize = 4;

/// A Java expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    /// A name, a literal or a method reference, which nothing splits.
    Atom(String),
    /// `name(arguments)`; the name of a constructor call has `new ` before it.
    Call(String, Vec<Node>),
    /// `first.name(arguments)...`, with at least one call.
    Chain(Box<Node>, Vec<(String, Vec<Node>)>),
    /// `parameter -> body`.
    Lambda(String, Box<Node>),
    /// `() -> { ... }`.
    Block(Vec<Statement>),
}

/// A Java statement.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Statement {
    Expression(Node),
    /// `var name = value;`.
    Local(String, Node),
    Return(Node),
}

impl Node {
    pub(super) fn atom(text: impl Into<String>) -> Self {
        Self::Atom(text.into())
    }

    pub(super) fn call(name: &str, arguments: Vec<Node>) -> Self {
        Self::Call(name.to_owned(), arguments)
    }

    /// `self.name(arguments)`.
    pub(super) fn method(self, name: &str, arguments: Vec<Node>) -> Self {
        match self {
            Self::Chain(first, mut calls) => {
                calls.push((name.to_owned(), arguments));
                Self::Chain(first, calls)
            }
            first => Self::Chain(Box::new(first), vec![(name.to_owned(), arguments)]),
        }
    }

    /// The width on one line; a block has none.
    fn width(&self) -> usize {
        let list = |arguments: &[Node]| {
            2 + arguments.iter().map(Node::width).sum::<usize>()
                + 2 * arguments.len().saturating_sub(1)
        };
        match self {
            Self::Atom(text) => text.len(),
            Self::Call(name, arguments) => name.len() + list(arguments),
            Self::Chain(first, calls) => {
                first.width()
                    + calls
                        .iter()
                        .map(|(name, arguments)| 1 + name.len() + list(arguments))
                        .sum::<usize>()
            }
            Self::Lambda(parameter, body) => parameter.len() + 4 + body.width(),
            Self::Block(statements) if statements.is_empty() => 8,
            Self::Block(_) => FORCED,
        }
    }
}

/// Writes Java into a document.
struct Printer {
    doc: Document,
}

impl Printer {
    fn new() -> Self {
        Self {
            doc: Document::new(),
        }
    }

    fn open(&mut self, indent: isize, hangs: bool) {
        if hangs {
            self.doc.open_hanging(indent);
        } else {
            self.doc.open(indent);
        }
    }

    /// `(arguments)`, one level of `indent` in.
    fn arguments(&mut self, arguments: &[Node], indent: isize) {
        self.list_in_parentheses(arguments, indent, false);
    }

    fn list_in_parentheses(&mut self, arguments: &[Node], indent: isize, hangs: bool) {
        // A lambda alone stays beside the parenthesis, unless its parameter
        // is too wide for the line.
        match arguments {
            [Node::Lambda(parameter, body)] => {
                self.doc.token("(");
                self.doc.open(CONTINUATION);
                self.doc.line_break(Mode::Fill, "");
                self.doc.token(format!("{parameter} ->"));
                self.doc.close();
                self.lambda_body(body, true);
                self.doc.token(")");
                return;
            }
            [block @ Node::Block(_)] => {
                self.doc.token("(");
                self.node(block);
                self.doc.token(")");
                return;
            }
            _ => {}
        }
        self.open(indent, hangs);
        self.doc.token("(");
        if let [first, rest @ ..] = arguments {
            self.doc.line_break(Mode::Unified, "");
            if !rest.is_empty() && is_format(first) {
                self.doc.open(0);
                self.node(first);
                self.doc.token(",");
                self.doc.line_break(Mode::Unified, " ");
                self.list(rest);
                self.doc.close();
            } else {
                self.list(arguments);
            }
        }
        self.doc.token(")");
        self.doc.close();
    }

    fn list(&mut self, arguments: &[Node]) {
        self.doc.open(0);
        let short = arguments.iter().all(|node| node.width() < SHORT_ARGUMENT);
        let mode = if short { Mode::Fill } else { Mode::Unified };
        for (index, argument) in arguments.iter().enumerate() {
            if index > 0 {
                self.doc.token(",");
                self.doc.line_break(mode, " ");
            }
            self.node(argument);
        }
        self.doc.close();
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Atom(text) => self.doc.token(text.clone()),
            Node::Call(name, arguments) => {
                // The statements of a block that is the only argument are
                // indented from the line of the call.
                let alone = matches!(arguments.as_slice(), [Node::Block(_)]);
                self.doc.open(if alone { 0 } else { CONTINUATION });
                self.doc.token(name.clone());
                self.arguments(arguments, 0);
                self.doc.close();
            }
            Node::Chain(first, calls) => self.chain(first, calls),
            Node::Lambda(parameter, body) => {
                self.doc.token(format!("{parameter} ->"));
                self.lambda_body(body, false);
            }
            Node::Block(statements) => {
                self.doc.token("() -> {");
                self.block(statements);
                self.doc.token("}");
            }
        }
    }

    fn lambda_body(&mut self, body: &Node, hangs: bool) {
        self.open(CONTINUATION, hangs);
        self.doc.line_break(Mode::Unified, " ");
        self.node(body);
        self.doc.close();
    }

    fn chain(&mut self, first: &Node, calls: &[(String, Vec<Node>)]) {
        self.doc.open(CONTINUATION);
        if let (Node::Atom(name), [(method, arguments)]) = (first, calls) {
            // A name stays beside its only call, unless they are too wide
            // for a line.
            self.doc.open(0);
            self.doc.token(name.clone());
            self.doc.line_break(Mode::Fill, "");
            self.doc.token(format!(".{method}"));
            self.doc.close();
            self.list_in_parentheses(arguments, 0, true);
            self.doc.close();
            return;
        }
        match first {
            Node::Call(name, arguments) if name.len() <= SHORT_NAME && arguments.len() == 1 => {
                self.doc.open(0);
                self.doc.open(0);
                self.doc.token(format!("{name}("));
                self.node(&arguments[0]);
                self.doc.close();
                self.doc.token(")");
                self.doc.close();
            }
            Node::Call(name, arguments) => {
                self.doc.token(name.clone());
                self.arguments(arguments, CONTINUATION);
            }
            other => self.node(other),
        }
        let mut length = first.width();
        for (name, arguments) in calls {
            if length > CONTINUATION.unsigned_abs() {
                self.doc.line_break(Mode::Unified, "");
            }
            length += 1 + name.len() + 2;
            self.doc.token(format!(".{name}"));
            self.arguments(arguments, CONTINUATION);
        }
        self.doc.close();
    }

    /// The statements between the braces of a block, which stay open.
    fn block(&mut self, statements: &[Statement]) {
        if statements.is_empty() {
            return;
        }
        self.doc.open(BLOCK.cast_signed());
        for statement in statements {
            self.doc.line_break(Mode::Forced, "");
            self.doc.open(0);
            match statement {
                Statement::Expression(node) => self.node(node),
                Statement::Local(name, value) => {
                    self.doc.open(CONTINUATION);
                    self.doc.token("var");
                    self.doc.line_break(Mode::Fill, " ");
                    self.doc.token(format!("{name} ="));
                    self.doc.close();
                    self.doc.open_hanging(CONTINUATION);
                    self.doc.line_break(Mode::Unified, " ");
                    self.node(value);
                    self.doc.close();
                }
                Statement::Return(node) => {
                    self.doc.token("return ");
                    self.node(node);
                }
            }
            self.doc.token(";");
            self.doc.close();
        }
        self.doc.close();
        self.doc.line_break(Mode::Forced, "");
    }
}

/// Whether google-java-format takes a call with this first argument for a
/// format call, whose other arguments are a list of their own: a string with
/// `%` or a digit between braces.
fn is_format(first: &Node) -> bool {
    let Node::Atom(text) = first else {
        return false;
    };
    text.starts_with('"')
        && (text.contains('%')
            || text
                .as_bytes()
                .windows(3)
                .any(|w| w[0] == b'{' && w[1].is_ascii_digit() && w[2] == b'}'))
}

/// `modifiers type name = value;` as a member of a class.
pub(super) fn field(modifiers: &str, java_type: &str, name: &str, value: &Node) -> String {
    let head = format!("{modifiers} {java_type}");
    let mut printer = Printer::new();
    if BLOCK + head.len() + 1 + name.len() + 2 <= LINE_WIDTH {
        printer.doc.token(format!("{head} {name} ="));
    } else {
        // The name goes to the next line, and the arguments of a type that
        // is too wide to one before it.
        printer.doc.open(CONTINUATION);
        match java_type.split_once('<') {
            Some((class, arguments)) if BLOCK + head.len() > LINE_WIDTH => {
                printer.doc.token(format!("{modifiers} {class}<"));
                printer.doc.open(CONTINUATION);
                printer.doc.line_break(Mode::Forced, "");
                printer.doc.token(arguments);
                printer.doc.close();
            }
            _ => printer.doc.token(head),
        }
        printer.doc.line_break(Mode::Forced, "");
        printer.doc.token(format!("{name} ="));
    }
    printer.doc.open(CONTINUATION);
    printer.doc.line_break(Mode::Unified, " ");
    printer.node(value);
    printer.doc.token(";");
    printer.doc.lines(BLOCK)
}

/// `head(parameters) { body }` as a member of a class.
pub(super) fn method(head: &str, parameters: &[String], body: &[Statement]) -> String {
    let mut printer = Printer::new();
    printer.doc.open(CONTINUATION);
    printer.doc.token(format!("{head}("));
    if !parameters.is_empty() {
        printer.doc.line_break(Mode::Unified, "");
        printer.doc.open(0);
        for (index, parameter) in parameters.iter().enumerate() {
            if index > 0 {
                printer.doc.token(",");
                printer.doc.line_break(Mode::Unified, " ");
            }
            printer.doc.token(parameter.clone());
        }
        printer.doc.close();
    }
    printer.doc.token(") {");
    printer.doc.close();
    if body.is_empty() {
        printer.doc.token("}");
    } else {
        printer.block(body);
        printer.doc.token("}");
    }
    printer.doc.lines(BLOCK)
}
