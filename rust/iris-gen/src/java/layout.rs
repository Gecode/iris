//! The layout of google-java-format for the Java that the backend writes.
//!
//! A formatted program is a sequence of tokens with levels and breaks. A
//! level that fits what is left of its line stays on it; otherwise its own
//! breaks take effect, all of them or, where a list of short items is filled,
//! those that must. That is google-java-format's algorithm, and [`Printer`]
//! feeds it the levels and breaks that it gives calls, chains of calls,
//! lambdas, declarations and parameter lists.

/// google-java-format's line width.
const LINE_WIDTH: usize = 100;
/// The indentation of a block.
const BLOCK: usize = 2;
/// The indentation of a continued line.
const CONTINUATION: usize = 4;
/// Arguments shorter than this fill lines when all of a call's are.
const SHORT_ARGUMENT: usize = 10;
/// The longest name of a first call whose only argument stays beside it.
const SHORT_NAME: usize = 4;
/// The width of a forced break: more than any line has.
const FORCED: usize = 1 << 20;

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

/// How a break behaves in a level that is broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// All of a level's breaks take effect.
    Unified,
    /// The breaks that must take effect.
    Fill,
    Forced,
}

/// A document: google-java-format's `Doc`.
#[derive(Debug)]
enum Doc {
    Token(String),
    Break {
        mode: Mode,
        /// The text where the break has no effect.
        flat: &'static str,
        indent: usize,
    },
    Level(Level),
}

#[derive(Debug, Default)]
struct Level {
    indent: usize,
    /// Whether it is indented once more where the level before it broke.
    hangs: bool,
    docs: Vec<Doc>,
    width: usize,
}

impl Level {
    fn push(&mut self, doc: Doc) {
        self.width = (self.width + doc.width()).min(FORCED);
        self.docs.push(doc);
    }
}

impl Doc {
    fn width(&self) -> usize {
        match self {
            Self::Token(text) => text.len(),
            Self::Break {
                mode: Mode::Forced, ..
            } => FORCED,
            Self::Break { flat, .. } => flat.len(),
            Self::Level(level) => level.width,
        }
    }
}

/// Builds a document and writes it.
pub(super) struct Printer {
    /// The open levels.
    levels: Vec<Level>,
    /// The level that tokens go to: the open one that the last break is in,
    /// so that what follows a level counts towards the width around it.
    /// A level that closed since is the last document of the one it is in.
    append: usize,
    /// How many of the levels at `append` and below have closed since.
    closed: usize,
}

impl Printer {
    pub(super) fn new() -> Self {
        Self {
            levels: vec![Level::default()],
            append: 0,
            closed: 0,
        }
    }

    fn open(&mut self, indent: usize) {
        self.open_level(indent, false);
    }

    fn open_level(&mut self, indent: usize, hangs: bool) {
        self.levels.push(Level {
            indent,
            hangs,
            ..Level::default()
        });
    }

    fn close(&mut self) {
        let level = self.levels.pop().expect("an open level");
        let depth = self.levels.len();
        if self.append == depth {
            // The level that tokens go to stays that one inside its parent.
            self.append = depth - 1;
            self.closed += 1;
        }
        self.last_level().push(Doc::Level(level));
    }

    /// The innermost open level.
    fn last_level(&mut self) -> &mut Level {
        self.levels.last_mut().expect("the root stays open")
    }

    /// Add a token to the level of the last break, which may be closed.
    fn token(&mut self, text: impl Into<String>) {
        let text = text.into();
        let mut level = &mut self.levels[self.append];
        for _ in 0..self.closed {
            level.width = (level.width + text.len()).min(FORCED);
            let Some(Doc::Level(inner)) = level.docs.last_mut() else {
                unreachable!("a closed level is the last of the one it is in");
            };
            level = inner;
        }
        level.push(Doc::Token(text));
    }

    fn line_break(&mut self, mode: Mode, flat: &'static str) {
        self.append = self.levels.len() - 1;
        self.closed = 0;
        self.levels[self.append].push(Doc::Break {
            mode,
            flat,
            indent: 0,
        });
    }

    /// `(arguments)`, one level of `indent` in.
    fn arguments(&mut self, arguments: &[Node], indent: usize) {
        self.list_in_parentheses(arguments, indent, false);
    }

    fn list_in_parentheses(&mut self, arguments: &[Node], indent: usize, hangs: bool) {
        // A lambda alone stays beside the parenthesis, unless its parameter
        // is too wide for the line.
        match arguments {
            [Node::Lambda(parameter, body)] => {
                self.token("(");
                self.open(CONTINUATION);
                self.line_break(Mode::Fill, "");
                self.token(format!("{parameter} ->"));
                self.close();
                self.lambda_body(body, true);
                self.token(")");
                return;
            }
            [block @ Node::Block(_)] => {
                self.token("(");
                self.node(block);
                self.token(")");
                return;
            }
            _ => {}
        }
        self.open_level(indent, hangs);
        self.token("(");
        if let [first, rest @ ..] = arguments {
            self.line_break(Mode::Unified, "");
            if !rest.is_empty() && is_format(first) {
                self.open(0);
                self.node(first);
                self.token(",");
                self.line_break(Mode::Unified, " ");
                self.list(rest);
                self.close();
            } else {
                self.list(arguments);
            }
        }
        self.token(")");
        self.close();
    }

    fn list(&mut self, arguments: &[Node]) {
        self.open(0);
        let short = arguments.iter().all(|node| node.width() < SHORT_ARGUMENT);
        let mode = if short { Mode::Fill } else { Mode::Unified };
        for (index, argument) in arguments.iter().enumerate() {
            if index > 0 {
                self.token(",");
                self.line_break(mode, " ");
            }
            self.node(argument);
        }
        self.close();
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Atom(text) => self.token(text.clone()),
            Node::Call(name, arguments) => {
                // The statements of a block that is the only argument are
                // indented from the line of the call.
                let alone = matches!(arguments.as_slice(), [Node::Block(_)]);
                self.open(if alone { 0 } else { CONTINUATION });
                self.token(name.clone());
                self.arguments(arguments, 0);
                self.close();
            }
            Node::Chain(first, calls) => self.chain(first, calls),
            Node::Lambda(parameter, body) => {
                self.token(format!("{parameter} ->"));
                self.lambda_body(body, false);
            }
            Node::Block(statements) => {
                self.token("() -> {");
                self.block(statements);
                self.token("}");
            }
        }
    }

    fn lambda_body(&mut self, body: &Node, hangs: bool) {
        self.open_level(CONTINUATION, hangs);
        self.line_break(Mode::Unified, " ");
        self.node(body);
        self.close();
    }

    fn chain(&mut self, first: &Node, calls: &[(String, Vec<Node>)]) {
        self.open(CONTINUATION);
        if let (Node::Atom(name), [(method, arguments)]) = (first, calls) {
            // A name stays beside its only call, unless they are too wide
            // for a line.
            self.open(0);
            self.token(name.clone());
            self.line_break(Mode::Fill, "");
            self.token(format!(".{method}"));
            self.close();
            self.list_in_parentheses(arguments, 0, true);
            self.close();
            return;
        }
        match first {
            Node::Call(name, arguments) if name.len() <= SHORT_NAME && arguments.len() == 1 => {
                self.open(0);
                self.open(0);
                self.token(format!("{name}("));
                self.node(&arguments[0]);
                self.close();
                self.token(")");
                self.close();
            }
            Node::Call(name, arguments) => {
                self.token(name.clone());
                self.arguments(arguments, CONTINUATION);
            }
            other => self.node(other),
        }
        let mut length = first.width();
        for (name, arguments) in calls {
            if length > CONTINUATION {
                self.line_break(Mode::Unified, "");
            }
            length += 1 + name.len() + 2;
            self.token(format!(".{name}"));
            self.arguments(arguments, CONTINUATION);
        }
        self.close();
    }

    /// The statements between the braces of a block, which stay open.
    fn block(&mut self, statements: &[Statement]) {
        if statements.is_empty() {
            return;
        }
        self.open(BLOCK);
        for statement in statements {
            self.line_break(Mode::Forced, "");
            self.open(0);
            match statement {
                Statement::Expression(node) => self.node(node),
                Statement::Local(name, value) => {
                    self.open(CONTINUATION);
                    self.token("var");
                    self.line_break(Mode::Fill, " ");
                    self.token(format!("{name} ="));
                    self.close();
                    self.open_level(CONTINUATION, true);
                    self.line_break(Mode::Unified, " ");
                    self.node(value);
                    self.close();
                }
                Statement::Return(node) => {
                    self.token("return ");
                    self.node(node);
                }
            }
            self.token(";");
            self.close();
        }
        self.close();
        self.line_break(Mode::Forced, "");
    }

    /// The lines of the document, below `indent` columns.
    fn lines(mut self, indent: usize) -> String {
        while self.levels.len() > 1 {
            self.close();
        }
        let root = self.levels.pop().expect("the root");
        let mut writer = Writer {
            text: " ".repeat(indent),
            column: indent,
        };
        writer.level(&root, indent);
        writer.text.push('\n');
        writer.text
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

/// Writes a document in the layout that fits.
struct Writer {
    text: String,
    column: usize,
}

impl Writer {
    fn level(&mut self, level: &Level, indent: usize) {
        if self.column + level.width <= LINE_WIDTH {
            self.flat(level);
            return;
        }
        let indent = indent + level.indent;
        let docs = &level.docs;
        let mut start = 0;
        let mut must_break = false;
        // Whether the last inner level took more than one line.
        let mut broke = false;
        let mut pending: Option<&Doc> = None;
        loop {
            let end = (start..docs.len())
                .find(|&at| matches!(docs[at], Doc::Break { .. }))
                .unwrap_or(docs.len());
            let split = &docs[start..end];
            let width = split.iter().map(Doc::width).sum::<usize>();
            if let Some(Doc::Break {
                mode,
                flat,
                indent: more,
            }) = pending
            {
                let breaks = match mode {
                    Mode::Unified | Mode::Forced => true,
                    Mode::Fill => must_break || self.column + flat.len() + width > LINE_WIDTH,
                };
                if breaks {
                    self.newline(indent + more);
                } else {
                    self.write(flat);
                }
            }
            let enough = self.column + width <= LINE_WIDTH;
            for doc in split {
                match doc {
                    Doc::Token(text) => self.write(text),
                    Doc::Level(inner) => {
                        let written = self.text.len();
                        let more = if inner.hangs && broke {
                            CONTINUATION
                        } else {
                            0
                        };
                        self.level(inner, indent + more);
                        broke = self.text[written..].contains('\n');
                    }
                    Doc::Break { .. } => unreachable!("splits have no breaks"),
                }
            }
            must_break = !enough;
            if end == docs.len() {
                return;
            }
            pending = Some(&docs[end]);
            start = end + 1;
        }
    }

    fn flat(&mut self, level: &Level) {
        for doc in &level.docs {
            match doc {
                Doc::Token(text) => self.write(text),
                Doc::Break { flat, .. } => self.write(flat),
                Doc::Level(inner) => self.flat(inner),
            }
        }
    }

    fn write(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text.len();
    }

    fn newline(&mut self, column: usize) {
        self.text.push('\n');
        self.text.extend(std::iter::repeat_n(' ', column));
        self.column = column;
    }
}

/// `modifiers type name = value;` as a member of a class.
pub(super) fn field(modifiers: &str, java_type: &str, name: &str, value: &Node) -> String {
    let head = format!("{modifiers} {java_type}");
    let mut printer = Printer::new();
    if BLOCK + head.len() + 1 + name.len() + 2 <= LINE_WIDTH {
        printer.token(format!("{head} {name} ="));
    } else {
        // The name goes to the next line, and the arguments of a type that
        // is too wide to one before it.
        printer.open(CONTINUATION);
        match java_type.split_once('<') {
            Some((class, arguments)) if BLOCK + head.len() > LINE_WIDTH => {
                printer.token(format!("{modifiers} {class}<"));
                printer.open(CONTINUATION);
                printer.line_break(Mode::Forced, "");
                printer.token(arguments);
                printer.close();
            }
            _ => printer.token(head),
        }
        printer.line_break(Mode::Forced, "");
        printer.token(format!("{name} ="));
    }
    printer.open(CONTINUATION);
    printer.line_break(Mode::Unified, " ");
    printer.node(value);
    printer.token(";");
    printer.lines(BLOCK)
}

/// `head(parameters) { body }` as a member of a class.
pub(super) fn method(head: &str, parameters: &[String], body: &[Statement]) -> String {
    let mut printer = Printer::new();
    printer.open(CONTINUATION);
    printer.token(format!("{head}("));
    if !parameters.is_empty() {
        printer.line_break(Mode::Unified, "");
        printer.open(0);
        for (index, parameter) in parameters.iter().enumerate() {
            if index > 0 {
                printer.token(",");
                printer.line_break(Mode::Unified, " ");
            }
            printer.token(parameter.clone());
        }
        printer.close();
    }
    printer.token(") {");
    printer.close();
    if body.is_empty() {
        printer.token("}");
    } else {
        printer.block(body);
        printer.token("}");
    }
    printer.lines(BLOCK)
}
