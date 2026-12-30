//! The layout of ktfmt's kotlinlang style for the Kotlin that the backend
//! writes.
//!
//! [`Printer`] gives the layout engine the levels and breaks that ktfmt gives
//! calls, chains of calls, operators, lambdas and declarations. ktfmt adds a
//! comma to a list that has a line break in its source, and keeps the lines of
//! a lambda that starts on one, so its layout depends on that of the text it
//! reads. [`declaration`] lays a text out until these lists and lambdas are
//! those of the text itself, which ktfmt then leaves as it is.
use crate::jvm::doc::{CONTINUATION, Document, Indent, Mode, Tag};

/// The indentation of a block.
pub(super) const BLOCK: usize = 4;
const INNER: isize = BLOCK.cast_signed();
/// A first part shorter than this keeps the call after it beside it.
const SHORT: usize = 4;

/// A Kotlin expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    /// A name or a literal.
    Atom(String),
    Call(Call),
    /// `first`, then at least one part, as in `first.name(arguments)[index]`.
    Chain(Box<Node>, Vec<Part>),
    /// Operands with operators of one kind between them, which associate to
    /// the left.
    Binary(Operator, Box<Node>, Vec<(String, Node)>),
    /// `-operand` or `!operand`.
    Prefix(&'static str, Box<Node>),
    Parentheses(Box<Node>),
}

/// The kinds of operators, by precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Operator {
    /// A named infix function.
    Infix,
    Range,
    Additive,
    Multiplicative,
}

/// `name<of>(arguments) { ... }`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    pub(super) name: String,
    /// The type argument, if the call names it.
    pub(super) of: Option<Type>,
    /// `None` for a call without parentheses, which has a lambda.
    pub(super) arguments: Option<Vec<Argument>>,
    pub(super) lambda: Option<Lambda>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Argument {
    pub(super) name: Option<&'static str>,
    pub(super) value: Node,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lambda {
    pub(super) parameter: Option<String>,
    pub(super) statements: Vec<Statement>,
    /// Whether each statement has a line of its own even where they fit on
    /// one.
    pub(super) block: bool,
}

/// What follows the first expression of a chain.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Part {
    /// `.name`.
    Name(String),
    /// `.name(arguments)`.
    Call(Call),
    /// `[index]`.
    Index(Node),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Statement {
    Expression(Node),
    /// `val name = value`.
    Val(String, Node),
}

/// A type with at most one argument, such as `IntField<List<Long?>>`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Type {
    pub(super) name: String,
    pub(super) argument: Option<Box<Type>>,
    pub(super) nullable: bool,
}

impl Type {
    pub(super) fn of(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            argument: None,
            nullable: false,
        }
    }

    /// `name<argument>`.
    pub(super) fn with(name: &str, argument: Type) -> Self {
        Self {
            argument: Some(Box::new(argument)),
            ..Self::of(name)
        }
    }
}

impl Node {
    pub(super) fn call(name: &str, arguments: Vec<Node>) -> Self {
        let arguments = arguments.into_iter().map(Argument::from).collect();
        Self::Call(Call {
            name: name.to_owned(),
            of: None,
            arguments: Some(arguments),
            lambda: None,
        })
    }

    /// `self`, then `part`.
    pub(super) fn then(self, part: Part) -> Self {
        match self {
            Self::Chain(first, mut parts) => {
                parts.push(part);
                Self::Chain(first, parts)
            }
            first => Self::Chain(Box::new(first), vec![part]),
        }
    }
}

impl From<Node> for Argument {
    fn from(value: Node) -> Self {
        Self { name: None, value }
    }
}

/// Write a declaration `indent` columns in, as ktfmt leaves it.
fn declaration(indent: usize, write: impl Fn(&mut Printer)) -> String {
    let mut broken: Vec<bool> = Vec::new();
    loop {
        let mut printer = Printer {
            doc: Document::new(),
            regions: 0,
            broken: &broken,
        };
        write(&mut printer);
        let regions = printer.regions;
        let (text, lines) = printer.doc.marked_lines(indent);
        let next: Vec<bool> = (0..regions)
            .map(|region| lines[&(2 * region)] != lines[&(2 * region + 1)])
            .collect();
        // Forced breaks stay, so that the regions only grow.
        if next == broken || broken.is_empty() && !next.contains(&true) {
            return text;
        }
        broken = next;
    }
}

/// Writes Kotlin into a document.
struct Printer<'a> {
    doc: Document,
    /// The lists and lambdas so far.
    regions: usize,
    /// Those that have a line break.
    broken: &'a [bool],
}

impl Printer<'_> {
    /// Start a list or a lambda, and tell whether it has a line break.
    fn region(&mut self) -> (usize, bool) {
        let region = self.regions;
        self.regions += 1;
        self.doc.mark(2 * region);
        let broken = self.broken.get(region).copied().unwrap_or(false);
        (region, broken)
    }

    fn end_region(&mut self, region: usize) {
        self.doc.mark(2 * region + 1);
    }

    fn unified(&mut self, flat: &'static str) {
        self.doc.line_break(Mode::Unified, flat);
    }

    fn break_at(&mut self, mode: Mode, flat: &'static str, indent: impl Into<Indent>) {
        self.doc.line_break_with(mode, flat, indent.into(), None);
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Atom(text) => self.doc.token(text.clone()),
            Node::Call(call) => self.call(call),
            Node::Chain(first, parts) => self.chain(first, parts),
            Node::Binary(operator, first, rest) => self.binary(*operator, first, rest),
            Node::Prefix(operator, operand) => {
                self.doc.open(0);
                self.doc.token(*operator);
                self.node(operand);
                self.doc.close();
            }
            Node::Parentheses(inner) => {
                self.doc.token("(");
                self.node(inner);
                self.doc.token(")");
            }
        }
    }

    fn call(&mut self, call: &Call) {
        self.doc.open(0);
        self.doc.open(0);
        self.doc.token(call.name.clone());
        self.doc.open(CONTINUATION);
        self.arguments(call);
        self.doc.close();
        self.doc.close();
        self.trailing_lambda(call.lambda.as_ref());
        self.doc.close();
    }

    fn trailing_lambda(&mut self, lambda: Option<&Lambda>) {
        if let Some(lambda) = lambda {
            self.doc.token(" ");
            self.lambda(lambda, None);
        }
    }

    fn arguments(&mut self, call: &Call) {
        if let Some(argument) = &call.of {
            self.doc.open(0);
            self.list("<", ">", std::slice::from_ref(argument), Self::typed);
            self.doc.close();
        }
        let Some(arguments) = &call.arguments else {
            return;
        };
        self.list("(", ")", arguments, |printer, argument| {
            if let Some(name) = argument.name {
                printer.doc.token(format!("{name} ="));
                printer.doc.open(CONTINUATION);
                printer.doc.line_break(Mode::Fill, " ");
            } else {
                printer.doc.open(0);
            }
            printer.node(&argument.value);
            printer.doc.close();
        });
    }

    /// A list between brackets: on one line, or each item on a line of its
    /// own, with a comma after the last if there are several.
    fn list<T>(
        &mut self,
        open: &'static str,
        close: &'static str,
        items: &[T],
        mut item: impl FnMut(&mut Self, &T),
    ) {
        self.doc.token(open);
        if items.is_empty() {
            self.doc.token(close);
            return;
        }
        let (region, broken) = self.region();
        let comma = broken && items.len() > 1;
        let mode = if comma { Mode::Forced } else { Mode::Unified };
        self.doc.line_break(mode, "");
        for (index, value) in items.iter().enumerate() {
            if index > 0 {
                self.doc.token(",");
                self.doc.line_break(mode, " ");
            }
            item(self, value);
        }
        if comma {
            self.doc.token(",");
        }
        self.break_at(mode, "", -CONTINUATION);
        self.end_region(region);
        self.doc.open(-CONTINUATION);
        self.doc.token(close);
        self.doc.close();
    }

    /// `{ parameter -> statements }`. Where a break with `tag` came before
    /// the lambda, its lines are indented once more.
    fn lambda(&mut self, lambda: &Lambda, tag: Option<Tag>) {
        let indent = |broken: isize, flat: isize| {
            tag.map_or(Indent::By(flat), |tag| Indent::If(tag, broken, flat))
        };
        let block = indent(INNER + CONTINUATION, INNER);
        let brace = indent(CONTINUATION, 0);
        self.doc.token("{");
        if lambda.parameter.is_none() && lambda.statements.is_empty() {
            self.doc.token("}");
            return;
        }
        let (region, broken) = self.region();
        if let Some(parameter) = &lambda.parameter {
            self.doc.token(" ");
            self.doc.open(indent(2 * CONTINUATION, CONTINUATION));
            self.doc.open(0);
            self.unified("");
            self.doc.token(parameter.clone());
            self.doc.close();
            self.doc.close();
            self.doc.open(block);
            self.doc.line_break(Mode::Fill, " ");
            self.doc.token("->");
            self.doc.close();
        }
        self.break_at(Mode::Unified, " ", brace);
        self.break_at(Mode::Unified, "", block);
        self.doc.open(block);
        let lines = lambda.block || broken || lambda.statements.len() > 1;
        for statement in &lambda.statements {
            if lines {
                self.doc.line_break(Mode::Forced, "");
            }
            self.statement(statement);
        }
        self.break_at(Mode::Unified, " ", brace);
        self.doc.close();
        self.break_at(Mode::Unified, "", brace);
        self.end_region(region);
        self.doc.open(brace);
        self.doc.token("}");
        self.doc.close();
    }

    fn statement(&mut self, statement: &Statement) {
        self.doc.open(0);
        match statement {
            Statement::Expression(node) => self.node(node),
            Statement::Val(name, value) => {
                self.doc.token(format!("val {name}"));
                self.initializer(value);
            }
        }
        self.doc.close();
    }

    fn initializer(&mut self, value: &Node) {
        self.doc.token(" =");
        self.break_at(Mode::Unified, " ", CONTINUATION);
        self.doc.open(CONTINUATION);
        self.node(value);
        self.doc.close();
    }

    fn binary(&mut self, operator: Operator, first: &Node, rest: &[(String, Node)]) {
        self.node(first);
        for (index, (name, operand)) in rest.iter().enumerate() {
            if operator != Operator::Range {
                self.doc.token(" ");
            }
            if index == 0 {
                self.doc.open(CONTINUATION);
            }
            self.doc.token(name.clone());
            if operator != Operator::Range {
                self.unified(" ");
            }
            self.node(operand);
        }
        self.doc.close();
    }

    fn index(&mut self, index: &Node) {
        self.doc.open(0);
        self.doc.token("[");
        self.break_at(Mode::Unified, "", CONTINUATION);
        self.doc.open(CONTINUATION);
        self.doc.open(0);
        self.unified("");
        self.node(index);
        self.doc.close();
        self.doc.close();
        self.doc.close();
        self.doc.token("]");
    }

    fn chain(&mut self, first: &Node, parts: &[Part]) {
        // An index is part of a chain only right after a call or a name.
        if let [rest @ .., Part::Index(index)] = parts
            && matches!(rest.last(), None | Some(Part::Index(_)))
        {
            if rest.is_empty() {
                self.node(first);
            } else {
                self.chain(first, rest);
            }
            self.index(index);
            return;
        }
        let last = parts.len() - 1;
        let block_like =
            has_lambda(&parts[last]) && parts.iter().filter(|part| has_lambda(part)).count() == 1;
        let groups = Groups::new(first, parts, block_like);
        let tag = self.doc.tag();
        self.doc.open(CONTINUATION);
        (0..groups.open[0]).for_each(|_| self.doc.open(0));
        self.node(first);
        for (index, part) in parts.iter().enumerate() {
            if !matches!(part, Part::Index(_)) {
                self.doc
                    .line_break_with(Mode::Unified, "", Indent::By(0), Some(tag));
            }
            (0..groups.open[index + 1]).for_each(|_| self.doc.open(0));
            let name = match part {
                Part::Index(value) => {
                    self.index(value);
                    self.doc.close();
                    continue;
                }
                Part::Name(name) => name,
                Part::Call(call) => &call.name,
            };
            self.doc.token(format!(".{name}"));
            if groups.close[index] {
                self.doc.close();
            }
            if let Part::Call(call) = part {
                let block_like = block_like && index == last;
                if block_like {
                    self.doc.close();
                }
                let arguments = if index == last { 0 } else { CONTINUATION };
                let outdent = if block_like { CONTINUATION } else { 0 };
                self.doc.open(Indent::If(tag, 0, -outdent));
                self.doc.open(Indent::If(tag, 0, outdent));
                self.doc.open(Indent::If(tag, CONTINUATION, arguments));
                self.arguments(call);
                self.doc.close();
                self.doc.close();
                self.trailing_lambda(call.lambda.as_ref());
                self.doc.close();
            }
        }
        self.doc.close();
    }

    fn typed(&mut self, declared: &Type) {
        self.doc.token(declared.name.clone());
        if let Some(argument) = &declared.argument {
            self.doc.open(CONTINUATION);
            self.list("<", ">", std::slice::from_ref(&**argument), Self::typed);
            self.doc.close();
        }
        if declared.nullable {
            self.doc.token("?");
        }
    }

    /// `name: declared`.
    fn typed_name(&mut self, name: &str, declared: &Type) {
        self.doc.token(name);
        self.doc.open(CONTINUATION);
        self.doc.token(":");
        self.unified(" ");
        self.typed(declared);
        self.doc.close();
    }
}

fn has_lambda(part: &Part) -> bool {
    matches!(part, Part::Call(call) if call.lambda.is_some())
}

/// The levels of a chain that keep some of its parts together.
struct Groups {
    /// How many open before the first expression and before each part.
    open: Vec<usize>,
    /// Whether one closes after the name of each part.
    close: Vec<bool>,
}

impl Groups {
    fn new(first: &Node, parts: &[Part], block_like: bool) -> Self {
        let mut groups = Self {
            open: vec![0; parts.len() + 1],
            close: vec![false; parts.len()],
        };
        let mut open_at = 0;
        for (index, part) in parts.iter().enumerate() {
            if matches!(part, Part::Index(_)) {
                groups.open[open_at] += 1;
            } else if open_at == 0 && beside(first, parts, index) {
                groups.open[0] += 1;
                groups.close[index] = true;
            } else {
                open_at = index + 1;
            }
        }
        groups.open[0] += usize::from(block_like);
        groups
    }
}

/// Whether the part at `index`, a name or a call, stays beside what is before
/// it.
fn beside(first: &Node, parts: &[Part], index: usize) -> bool {
    let capital = |name: &str| name.starts_with(|first: char| first.is_ascii_uppercase());
    // Whether what is before the part is a call, a plain name, or starts with
    // a capital.
    let (after_call, after_name, after_capital) = match index.checked_sub(1).map(|at| &parts[at]) {
        None => match first {
            Node::Atom(name) if name.len() < SHORT => return true,
            Node::Atom(name) => (false, true, capital(name)),
            Node::Call(_) => (true, false, false),
            _ => (false, false, false),
        },
        Some(Part::Name(name)) => (false, true, capital(name)),
        Some(Part::Call(_)) => (true, false, false),
        Some(Part::Index(_)) => (false, false, false),
    };
    match &parts[index] {
        Part::Name(name) => after_name || capital(name),
        Part::Call(_) => !after_call && (after_capital || index == parts.len() - 1),
        Part::Index(_) => false,
    }
}

/// `modifiers val name: declared = value`.
pub(super) fn property(
    indent: usize,
    modifiers: &str,
    name: &str,
    declared: Option<&Type>,
    value: &Node,
) -> String {
    declaration(indent, |printer| {
        printer.doc.token(format!("{modifiers} val "));
        printer.doc.open(0);
        match declared {
            Some(declared) => printer.typed_name(name, declared),
            None => printer.doc.token(name),
        }
        printer.initializer(value);
        printer.doc.close();
    })
}

/// A function of a scope, whose body has at least one statement:
/// `private fun Scope.name(parameters) { ... }`.
pub(super) fn scope_function(
    scope: &str,
    name: &str,
    parameters: &[(String, Type)],
    statements: &[Statement],
) -> String {
    declaration(0, |printer| {
        printer.doc.open(0);
        printer.doc.token("private fun ");
        printer.doc.open(0);
        printer.doc.token(scope);
        printer.break_at(Mode::Fill, "", CONTINUATION);
        printer.doc.token(format!(".{name}"));
        printer.doc.close();
        printer.doc.open(CONTINUATION);
        printer.list("(", ")", parameters, |printer, (name, declared)| {
            printer.doc.open(0);
            printer.typed_name(name, declared);
            printer.doc.close();
        });
        printer.doc.close();
        printer.doc.token(" {");
        printer.doc.open(INNER);
        for statement in statements {
            printer.doc.line_break(Mode::Forced, "");
            printer.statement(statement);
        }
        printer.doc.close();
        printer.doc.line_break(Mode::Forced, "");
        printer.doc.token("}");
        printer.doc.close();
    })
}

/// `head = name { ... }`.
pub(super) fn lambda_function(head: &str, name: &str, lambda: &Lambda) -> String {
    declaration(0, |printer| {
        printer.doc.token(format!("{head} ="));
        let tag = printer.doc.tag();
        let indent = Indent::By(CONTINUATION);
        printer
            .doc
            .line_break_with(Mode::Fill, " ", indent, Some(tag));
        printer.doc.token(format!("{name} "));
        printer.lambda(lambda, Some(tag));
    })
}
