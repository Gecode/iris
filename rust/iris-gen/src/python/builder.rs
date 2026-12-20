//! The Python builder backend: a program that calls `gecode_iris.build`.
//!
//! A block is a `with` statement, so the program reads in the order of the
//! spec. The arms of an `if` and the body of a `type` are functions, as
//! the builder takes them; a block nested too deep for one function moves
//! into a function of its own beside the others. The events are walked
//! with a loop and a stack of open constructs, so nothing recurses with
//! the spec.
use super::expr::{Operand, Renderer, Scope};
use super::names::Identifiers;
use super::{Doc, Handles, LINE_WIDTH, TAB, declared, handle_type, indented, quoted, spec_type};
use crate::program::{
    Bound, BranchKind, DefId, DefKind, Event, Expr, Finish, HandleSource, Leaf, MatrixLayout,
    Modifier, Packing, Pattern, Payload, Piece, Prefix, Program, Range, Scalar, Value,
};
use std::collections::{HashMap, HashSet};

/// The deepest indentation of a block's statements before the block moves
/// into a function of its own; CPython refuses more than 20 nested blocks
/// in one function.
const DEEPEST_INDENT: usize = 10;
/// The narrowest width an expression gets, however deep its block.
const NARROWEST: usize = 30;
/// Separates the items of a `with` statement until they are laid out.
const WITH_ITEMS: char = '\u{1}';
/// The variables of the program itself.
const OWN: &[&str] = &["b", "ib", "r", "builder", "handles", "Handles", "dataclass"];

/// How a call's value is taken apart.
#[derive(Debug, Clone)]
enum Bind {
    Var(DefId),
    Skip,
    Tuple(Vec<Bind>),
}

/// A variable that holds a definition.
#[derive(Debug, Clone)]
struct Var {
    name: String,
    /// A block or a choice, whose handle is its `record`.
    record: bool,
    /// The function that defines it.
    home: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FunctionKind {
    Builder,
    /// The arm of an `if` or the body of a `type`.
    Read,
    /// A block moved out of its function.
    Helper,
}

struct Function {
    kind: FunctionKind,
    /// The function whose names it sees.
    parent: Option<usize>,
    /// The parameters of a helper: the block's scope first, then the
    /// variables it uses from the functions that call it.
    parameters: Vec<String>,
    /// Lines with their indentation in the module.
    lines: Vec<(usize, String)>,
    /// The definitions its variables hold, in order.
    bound: Vec<DefId>,
}

/// One argument of a call: keyword, text and whether it may move into a
/// variable.
#[derive(Debug, Clone)]
struct Arg {
    keyword: Option<&'static str>,
    doc: Doc,
    movable: bool,
}

impl Arg {
    fn new(text: String) -> Self {
        let movable = text.len() > 8;
        Self {
            keyword: None,
            doc: Doc::Atom(text),
            movable,
        }
    }

    fn doc(doc: Doc) -> Self {
        Self {
            keyword: None,
            doc,
            movable: true,
        }
    }

    fn fixed(text: String) -> Self {
        Self {
            keyword: None,
            doc: Doc::Atom(text),
            movable: false,
        }
    }

    fn text(&self) -> String {
        match self.keyword {
            Some(keyword) => format!("{keyword}={}", self.doc.flat()),
            None => self.doc.flat(),
        }
    }
}

/// A receiver and the method calls after it.
#[derive(Debug, Clone)]
struct Chain {
    receiver: String,
    calls: Vec<(String, Vec<Arg>)>,
    /// The definition the chain finishes.
    target: Option<DefId>,
    /// Whether the chain is the value of its function, an `if` arm or a
    /// `type` body.
    value: bool,
}

impl Chain {
    fn new(receiver: String, target: Option<DefId>) -> Self {
        Self {
            receiver,
            calls: Vec::new(),
            target,
            value: false,
        }
    }

    fn call(&mut self, method: &str, arguments: Vec<Arg>) {
        self.calls.push((method.to_owned(), arguments));
    }

    fn text(&self) -> String {
        let mut text = self.receiver.clone();
        for (method, arguments) in &self.calls {
            let arguments: Vec<String> = arguments.iter().map(Arg::text).collect();
            text.push_str(&format!(".{method}({})", arguments.join(", ")));
        }
        text
    }
}

/// What an open construct is.
enum Kind {
    Root,
    /// A `with` block whose statements call its scope.
    Scope,
    Arms,
    Choice,
    /// The reader chain of an `after` arm.
    After,
    /// The two arms of an `if`, written when both are known.
    If(Box<IfArms>),
    /// A function whose value is a reader chain: an `if` arm or a `type`
    /// body.
    Read {
        /// The definition of a `type`.
        type_def: Option<DefId>,
    },
}

struct IfArms {
    /// The chain that `if_` ends.
    chain: Chain,
    condition: Arg,
    /// Each arm's function, as a lambda or a name, and its value.
    arms: Vec<(Doc, Bind)>,
    /// Whether the `if` is the value of the enclosing function.
    value: bool,
}

struct Context {
    kind: Kind,
    /// The variable that its statements call.
    receiver: String,
    /// Whether a statement called the receiver.
    used: bool,
    /// The indentation of its statements.
    indent: usize,
    /// The function its statements go into.
    function: usize,
    /// The `with` line: its function and index.
    with_line: Option<(usize, usize)>,
    /// The definition whose record the block reads.
    def: Option<DefId>,
    /// The helper that holds the block's statements.
    helper: Option<usize>,
    /// The lines of the function when it opened.
    start: usize,
    chain: Option<Chain>,
    /// The value of a `Read` function and what it binds.
    value: Option<(String, Bind)>,
    /// The levels its statements lose when `with` statements merge.
    saved: usize,
    /// The ordinal of a `with` that opened while its body was empty.
    first_with: Option<usize>,
    /// The ordinal of its own `with`.
    ordinal: Option<usize>,
}

struct Writer<'a> {
    program: &'a Program,
    names: Vec<String>,
    handle_names: Vec<String>,
    identifiers: Identifiers,
    numbers: HashMap<&'static str, usize>,
    vars: Vec<Option<Var>>,
    /// The Python type of each definition in an expression.
    values: Vec<Value>,
    /// The last event that uses each definition.
    last_use: Vec<usize>,
    /// Whether an event uses each definition.
    referenced: Vec<bool>,
    event: usize,
    functions: Vec<Function>,
    /// The functions being written, outermost first.
    open: Vec<usize>,
    contexts: Vec<Context>,
    /// Where the current statement of `builder` starts.
    anchor: usize,
    /// Helpers to place in `builder`, each before its statement.
    helpers: Vec<(usize, Vec<(usize, String)>)>,
    /// The `with` statements opened so far.
    withs: usize,
    /// The ordinals of the `with` statements that an earlier pass merged
    /// into the one around them, whose statements are laid out for that.
    merges: HashSet<usize>,
    /// The ordinals of the `with` statements that this pass merged.
    merged: HashSet<usize>,
}

/// The most passes that lay out a program for its merged `with`
/// statements: each pass merges at least those of the one before.
const PASSES: usize = 8;

/// The builder program of `program`, whose handles have the identifiers
/// `handle_names`.
pub(crate) fn builder_program(program: &Program, handle_names: Vec<String>) -> String {
    // A merged `with` moves its statements out by one level, which leaves
    // them room that the next pass lays them out for.
    let mut merges = HashSet::new();
    for _ in 0..PASSES {
        let (text, merged) = write_program(program, handle_names.clone(), merges.clone());
        if merged == merges {
            return text;
        }
        merges = merged;
    }
    write_program(program, handle_names, merges).0
}

/// The program, laid out as if the `with` statements of `merges` merged,
/// and the ones that did.
fn write_program(
    program: &Program,
    handle_names: Vec<String>,
    merges: HashSet<usize>,
) -> (String, HashSet<usize>) {
    let mut identifiers = Identifiers::default();
    for name in OWN {
        identifiers.reserve(name);
    }
    let names = program
        .definitions
        .iter()
        .map(|definition| {
            if definition.kind == DefKind::Binder && definition.name.len() > 12 {
                identifiers.fresh("x")
            } else if definition.used && definition.name != "_" {
                identifiers.fresh(&definition.name)
            } else {
                String::new()
            }
        })
        .collect();
    let count = program.definitions.len();
    let mut last_use = vec![0; count];
    let mut referenced = vec![false; count];
    for (index, event) in program.events.iter().enumerate() {
        for def in event.references() {
            last_use[def] = index;
            referenced[def] = true;
        }
    }
    let values = program
        .definitions
        .iter()
        .map(|definition| match definition.kind {
            DefKind::Index => Value::Int,
            _ if definition.arrays > crate::view::DEEPEST_STATIC => Value::Dyn,
            _ => match definition.value {
                Value::Matrix(_) => Value::Dyn,
                value => value,
            },
        })
        .collect();
    let mut writer = Writer {
        program,
        names,
        handle_names,
        identifiers,
        numbers: HashMap::new(),
        vars: vec![None; count],
        values,
        last_use,
        referenced,
        event: 0,
        functions: vec![Function {
            kind: FunctionKind::Builder,
            parent: None,
            parameters: Vec::new(),
            lines: vec![(1, "b = ib.SpecBuilder()".into())],
            bound: Vec::new(),
        }],
        open: vec![0],
        contexts: vec![Context {
            kind: Kind::Root,
            receiver: "b".into(),
            used: true,
            indent: 1,
            function: 0,
            with_line: None,
            def: None,
            helper: None,
            start: 0,
            chain: None,
            value: None,
            saved: 0,
            first_with: None,
            ordinal: None,
        }],
        anchor: 1,
        helpers: Vec::new(),
        withs: 0,
        merges,
        merged: HashSet::new(),
    };
    for (index, event) in program.events.iter().enumerate() {
        writer.event = index;
        writer.handle(event);
    }
    let merged = std::mem::take(&mut writer.merged);
    (writer.finish(), merged)
}

impl Scope for Writer<'_> {
    fn reference(&mut self, def: DefId) -> Option<(String, Value)> {
        let var = self.visible(def)?;
        let text = if var.record {
            format!("{}.record", var.name)
        } else {
            var.name
        };
        Some((text, self.values[def]))
    }

    fn handle(&mut self, def: DefId) -> Option<String> {
        self.reference(def).map(|(text, _)| text)
    }

    /// The binder's name, or `_` for a binder that the body never uses.
    fn binder(&self, def: DefId) -> String {
        match self.names[def].as_str() {
            "" => "_".into(),
            name => name.into(),
        }
    }

    fn fresh(&mut self, prefix: &str) -> String {
        let prefix: &'static str = match prefix {
            "e" => "e",
            "r" => "r",
            "h" => "h",
            "body_" => "body_",
            "block_" => "block_",
            _ => "read_",
        };
        let number = self.numbers.entry(prefix).or_insert(0);
        *number += 1;
        let number = *number;
        self.identifiers.numbered(prefix, number)
    }
}

impl Writer<'_> {
    fn context(&mut self) -> &mut Context {
        self.contexts.last_mut().expect("the root stays")
    }

    fn indent(&self) -> usize {
        self.contexts.last().expect("the root stays").indent
    }

    /// The indentation that its statements will have once `with`
    /// statements merge, which their layout is for.
    fn layout_indent(&self) -> usize {
        let context = self.contexts.last().expect("the root stays");
        context.indent - context.saved
    }

    fn saved(&self) -> usize {
        self.contexts.last().expect("the root stays").saved
    }

    /// The lines of `doc` at `indent`, laid out for `saved` levels less.
    fn doc_lines(doc: Doc, indent: usize, saved: usize) -> Vec<(usize, String)> {
        doc.lines(indent - saved, "", "")
            .into_iter()
            .map(|(level, text)| (level + saved, text))
            .collect()
    }

    fn current(&self) -> usize {
        self.contexts.last().expect("the root stays").function
    }

    /// The widest expression that keeps to its line.
    fn width(&self) -> usize {
        LINE_WIDTH
            .saturating_sub((self.layout_indent() + 1) * TAB + 16)
            .max(NARROWEST)
    }

    /// `text` as a statement of the innermost construct.
    fn line(&mut self, text: String) {
        let indent = self.indent();
        let function = self.current();
        if self.contexts.len() == 1 {
            self.anchor = self.functions[0].lines.len();
        }
        self.functions[function].lines.push((indent, text));
    }

    fn lines(&mut self, lines: Vec<(usize, String)>) {
        let function = self.current();
        if self.contexts.len() == 1 {
            self.anchor = self.functions[0].lines.len();
        }
        self.functions[function].lines.extend(lines);
    }

    /// The receiver of a statement of the innermost construct.
    fn receiver(&mut self) -> String {
        let context = self.context();
        context.used = true;
        context.receiver.clone()
    }

    /// The functions whose variables the current one sees.
    fn lexical(&self) -> Vec<usize> {
        let mut chain = vec![self.current()];
        while let Some(parent) = self.functions[*chain.last().expect("one")].parent {
            chain.push(parent);
        }
        chain
    }

    /// The variable of `def` where the current function can use it: a
    /// helper that does not see it takes it as a parameter.
    fn visible(&mut self, def: DefId) -> Option<Var> {
        let var = self.vars[def].clone()?;
        if self.lexical().contains(&var.home) {
            return Some(var);
        }
        let position = self.open.iter().position(|id| *id == var.home)?;
        let current = self.current();
        let below = self.open.iter().position(|id| *id == current)?;
        for &id in &self.open[position + 1..=below] {
            let function = &mut self.functions[id];
            if function.kind == FunctionKind::Helper && !function.parameters.contains(&var.name) {
                function.parameters.push(var.name.clone());
            }
        }
        Some(var)
    }

    /// Whether the program keeps `def` in a variable: an expression or a
    /// pattern uses it, or a handle in `builder`.
    fn named(&self, def: DefId) -> bool {
        !self.names[def].is_empty() && (self.referenced[def] || self.current() == 0)
    }

    fn bind(&mut self, def: DefId, record: bool) -> String {
        let name = self.names[def].clone();
        if name.is_empty() {
            return name;
        }
        let home = self.current();
        self.vars[def] = Some(Var {
            name: name.clone(),
            record,
            home,
        });
        self.functions[home].bound.push(def);
        name
    }

    fn render(&mut self, expr: &Expr) -> Operand {
        let width = self.width();
        let mut renderer = Renderer::new(&self.program.definitions, width);
        let operand = renderer.render(self, expr);
        let indent = self.indent();
        let preamble: Vec<(usize, String)> = renderer
            .preamble
            .into_iter()
            .map(|(relative, text)| (indent + relative, text))
            .collect();
        self.lines(preamble);
        operand
    }

    fn argument(&mut self, expr: &Expr, want: Value) -> Arg {
        let operand = self.render(expr);
        Arg::new(operand.argument(want))
    }

    /// An `ib` expression where the builder wants one, rather than a
    /// Python literal.
    fn expression(&mut self, expr: &Expr) -> Arg {
        let operand = self.render(expr);
        if operand.value == Value::Bool && operand.text.len() <= 5 {
            let text = operand.text.clone();
            if text == "True" || text == "False" {
                return Arg::new(format!("ib.lit({text})"));
            }
        }
        Arg::new(operand.text)
    }

    /// Write `head`, `chain` and `tail` as one statement, moving wide
    /// arguments and then the start of the chain into variables until it
    /// fits.
    fn statement(&mut self, head: &str, mut chain: Chain, tail: &str) {
        let text = self.fit(head, &mut chain, tail);
        self.line(text);
    }

    /// The text of the statement `head chain tail`, made to fit.
    fn fit(&mut self, head: &str, chain: &mut Chain, tail: &str) -> String {
        loop {
            let text = format!("{head}{}{tail}", chain.text());
            if self.layout_indent() * TAB + text.len() <= LINE_WIDTH {
                return text;
            }
            if self.hoist_argument(chain) {
                continue;
            }
            if chain.calls.len() > 1 {
                let name = self.fresh("r");
                let mut take = 1;
                while take + 1 < chain.calls.len() {
                    let prefix = Chain {
                        calls: chain.calls[..=take].to_vec(),
                        ..chain.clone()
                    };
                    if self.layout_indent() * TAB + name.len() + 3 + prefix.text().len()
                        > LINE_WIDTH
                    {
                        break;
                    }
                    take += 1;
                }
                let prefix = Chain {
                    calls: chain.calls[..take].to_vec(),
                    ..chain.clone()
                };
                self.line(format!("{name} = {}", prefix.text()));
                chain.receiver = name;
                chain.calls.drain(..take);
                continue;
            }
            return text;
        }
    }

    /// Move the widest movable argument of `chain` into a variable.
    fn hoist_argument(&mut self, chain: &mut Chain) -> bool {
        let widest = chain
            .calls
            .iter()
            .enumerate()
            .flat_map(|(call, (_, arguments))| {
                arguments
                    .iter()
                    .enumerate()
                    .filter(|(_, argument)| argument.movable)
                    .map(move |(index, argument)| (argument.doc.flat().len(), call, index))
            })
            .max();
        let Some((_, call, index)) = widest else {
            return false;
        };
        let argument = &mut chain.calls[call].1[index];
        let doc = std::mem::replace(&mut argument.doc, Doc::Atom(String::new()));
        let name = self.fresh("e");
        let doc = Doc::Keyword(format!("{name} = "), Box::new(doc));
        let lines = Self::doc_lines(doc, self.indent(), self.saved());
        self.lines(lines);
        let argument = &mut chain.calls[call].1[index];
        argument.doc = Doc::Atom(name);
        argument.movable = false;
        true
    }

    fn handle(&mut self, event: &Event) {
        match event {
            Event::Format(name) => self.simple("format", vec![Arg::new(quoted(name))]),
            Event::Comment(prefixes) => {
                let prefixes = prefixes.iter().map(|text| Arg::new(quoted(text))).collect();
                self.simple("comment", prefixes);
            }
            Event::Stop(text) => self.simple("stop", vec![Arg::new(quoted(text))]),
            Event::IgnoreBlankLines => self.simple("ignore_blank_lines", Vec::new()),
            Event::Separators(text) => self.simple("separators", vec![Arg::new(quoted(text))]),
            Event::Param {
                def,
                scalar,
                default,
            } => {
                let name = Arg::new(quoted(&self.program.definitions[*def].name));
                let reader = self.scalar(scalar);
                let mut arguments = vec![name, reader];
                let method = match default {
                    Some(default) => {
                        let value = self.program.definitions[*def].value;
                        arguments.push(self.argument(default, value));
                        "param_or"
                    }
                    None => "param",
                };
                self.assign(Some(*def), method, arguments);
            }
            Event::Field(target) => {
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, *target);
                match target {
                    Some(def) => {
                        let name = quoted(&self.program.definitions[*def].name);
                        chain.call("field", vec![Arg::new(name)]);
                    }
                    None => chain.call("discard", Vec::new()),
                }
                self.context().chain = Some(chain);
            }
            Event::Type(def) => {
                self.open_read(Some(*def));
                let mut chain = Chain::new("r".into(), Some(*def));
                chain.value = true;
                self.context().chain = Some(chain);
            }
            Event::Prefix(prefix) => self.prefix(prefix),
            Event::Finish(finish) => self.finish_chain(finish),
            Event::Else(def) => {
                self.close();
                self.open_read(None);
                let mut chain = Chain::new("r".into(), *def);
                chain.value = true;
                self.context().chain = Some(chain);
            }
            Event::Compute { def, expr, typed } => {
                let name = Arg::new(quoted(&self.program.definitions[*def].name));
                let operand = self.render(expr);
                let value = operand.value_text();
                let mut arguments = vec![name, Arg::new(value)];
                let definition = &self.program.definitions[*def];
                match typed {
                    Some((depth, maybe)) => {
                        let doc = handle_type(definition.value, *depth, *maybe, Handles::Builder);
                        arguments.push(Arg {
                            keyword: Some("as_"),
                            doc,
                            movable: true,
                        });
                        self.values[*def] = match depth {
                            Some(_) if !matches!(definition.value, Value::Matrix(_)) => {
                                definition.value
                            }
                            _ => Value::Dyn,
                        };
                    }
                    None => self.values[*def] = operand.value,
                }
                self.assign(Some(*def), "compute", arguments);
            }
            Event::Let { def, expr } => {
                let name = Arg::new(quoted(&self.program.definitions[*def].name));
                let operand = self.render(expr);
                self.values[*def] = operand.value;
                let value = operand.value_text();
                self.assign(Some(*def), "let", vec![name, Arg::new(value)]);
            }
            Event::Check {
                condition,
                at,
                message,
            } => {
                let condition = self.argument(condition, Value::Bool);
                let message = Arg::new(quoted(message));
                match at {
                    Some(at) => {
                        let at = self.expression(at);
                        self.simple("check_at", vec![condition, at, message]);
                    }
                    None => self.simple("check", vec![condition, message]),
                }
            }
            Event::Expect(text) => self.simple("expect", vec![Arg::new(quoted(text))]),
            Event::SkipBlankLines => self.simple("skip_blank_lines", Vec::new()),
            Event::Capture { def, scalar } => {
                let name = Arg::new(quoted(&self.program.definitions[*def].name));
                let reader = self.scalar(scalar);
                self.assign(Some(*def), "capture", vec![name, reader]);
            }
            Event::Line(pattern) => {
                let pattern = self.pattern(pattern);
                self.simple("line", vec![pattern]);
            }
            Event::LineOf(text) => self.simple("line_of", vec![Arg::new(quoted(text))]),
            Event::SetPattern(pattern) => {
                let pattern = self.pattern(pattern);
                self.simple("pattern", vec![pattern]);
            }
            Event::LineBlock => {
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, None);
                chain.call("line_block", Vec::new());
                self.open_with(chain, Kind::Scope, None, "s");
            }
            Event::Sections { until, skip_other } => {
                let until = match until {
                    Some(pattern) => {
                        let pattern = self.pattern(pattern);
                        Arg::doc(Doc::Call("ib.until".into(), vec![pattern.doc]))
                    }
                    None => Arg::fixed("ib.eof()".into()),
                };
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, None);
                let mut arguments = vec![until];
                if *skip_other {
                    arguments.push(Arg {
                        keyword: Some("skip_other"),
                        doc: Doc::Atom("True".into()),
                        movable: false,
                    });
                }
                chain.call("sections", arguments);
                self.open_with(chain, Kind::Arms, None, "arms");
            }
            Event::Arm {
                def,
                labels,
                modifier,
                payload,
            } => self.arm(*def, labels, modifier, payload),
            Event::Branch { kind, tag } => {
                let method = match kind {
                    BranchKind::Token => "token",
                    BranchKind::Line => "line",
                    BranchKind::Otherwise => "otherwise",
                };
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, None);
                chain.call(method, vec![Arg::new(quoted(tag))]);
                self.open_with(chain, Kind::Scope, None, "s");
            }
            Event::Instances(count) => {
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, None);
                chain.call("instances", Vec::new());
                self.open_with(chain, Kind::Scope, None, "instances");
                if let Some(count) = count {
                    let count = self.argument(count, Value::Int);
                    self.simple("count", vec![count]);
                }
            }
            Event::Key(path) => {
                let path = self.expression(path);
                self.simple("key", vec![path]);
            }
            Event::End => self.close(),
        }
    }

    /// `receiver.method(arguments)` as a statement.
    fn simple(&mut self, method: &str, arguments: Vec<Arg>) {
        let receiver = self.receiver();
        let mut chain = Chain::new(receiver, None);
        chain.call(method, arguments);
        self.statement("", chain, "");
    }

    /// `name = receiver.method(arguments)`, or the call alone when nothing
    /// uses the definition.
    fn assign(&mut self, def: Option<DefId>, method: &str, arguments: Vec<Arg>) {
        let receiver = self.receiver();
        let mut chain = Chain::new(receiver, None);
        chain.call(method, arguments);
        let head = match def {
            Some(def) if self.named(def) => format!("{} = ", self.bind(def, false)),
            _ => String::new(),
        };
        self.statement(&head, chain, "");
    }

    fn prefix(&mut self, prefix: &Prefix) {
        let (method, arguments) = match prefix {
            Prefix::Each(count) => ("each", vec![self.argument(count, Value::Int)]),
            Prefix::EachAs(count, index) => {
                let count = self.argument(count, Value::Int);
                let mut chain = self.context().chain.take().expect("a reader chain");
                chain.call("each_as", vec![count]);
                let name = self.fresh("r");
                let index = if !self.named(*index) {
                    "_".to_owned()
                } else {
                    self.bind(*index, false)
                };
                self.statement(&format!("{name}, {index} = "), chain.clone(), "");
                chain.receiver = name;
                chain.calls.clear();
                self.context().chain = Some(chain);
                return;
            }
            Prefix::Count(range) => ("count", self.range(range, Value::Int)),
            Prefix::Open => ("open", Vec::new()),
            Prefix::UntilBlank => ("until_blank", Vec::new()),
            Prefix::UntilBlankOrEof => ("until_blank_or_eof", Vec::new()),
            Prefix::UntilString(text) => ("until", vec![Arg::new(quoted(text))]),
            Prefix::UntilNumber(number) => ("until_number", vec![Arg::new(number.to_string())]),
            Prefix::UntilBigInt(digits) => ("until_bigint", vec![Arg::new(quoted(digits))]),
            Prefix::Line => ("line", Vec::new()),
        };
        let chain = self.context().chain.as_mut().expect("a reader chain");
        chain.call(method, arguments);
    }

    /// The arguments of a range of `value`s: `low, high` or `low,
    /// below=high`, with an absent low end by keyword.
    fn range(&mut self, range: &Range, value: Value) -> Vec<Arg> {
        let mut arguments = Vec::new();
        let low = range.low.as_ref().map(|low| self.argument(low, value));
        let high = range.high.as_ref().map(|high| self.argument(high, value));
        let has_low = low.is_some();
        if let Some(low) = low {
            arguments.push(low);
        }
        if let Some(mut high) = high {
            if range.exclusive {
                high.keyword = Some("below");
            } else if !has_low {
                high.keyword = Some("high");
            }
            arguments.push(high);
        }
        arguments
    }

    fn scalar(&mut self, scalar: &Scalar) -> Arg {
        Arg::doc(self.scalar_doc(scalar))
    }

    fn scalar_doc(&mut self, scalar: &Scalar) -> Doc {
        let call = |callee: &str, arguments: Vec<Arg>| {
            let arguments = arguments
                .into_iter()
                .map(|argument| match argument.keyword {
                    Some(keyword) => Doc::Keyword(keyword.into(), Box::new(argument.doc)),
                    None => argument.doc,
                })
                .collect();
            Doc::Call(callee.into(), arguments)
        };
        match scalar {
            Scalar::Int => Doc::Atom("ib.int_".into()),
            Scalar::Range(range) => {
                let (function, value) = match range.value(&self.program.definitions) {
                    Value::Float => ("ib.float_range", Value::Float),
                    Value::BigInt => ("ib.bigint_range", Value::BigInt),
                    _ => ("ib.int_range", Value::Int),
                };
                let arguments = self.range(range, value);
                call(function, arguments)
            }
            Scalar::Subtract(inner, amount) => {
                let inner = self.scalar_doc(inner);
                let amount = self.argument(amount, Value::Int);
                call(&format!("{}.subtract", inner.flat()), vec![amount])
            }
            Scalar::Float => Doc::Atom("ib.float_".into()),
            Scalar::BigInt => Doc::Atom("ib.bigint".into()),
            Scalar::Decimal { places, bound } => {
                let decimal = format!("ib.decimal({places})");
                match bound {
                    None => Doc::Atom(decimal),
                    Some(Bound::Compare(op, limit)) => {
                        let method = match *op {
                            "<" => "lt",
                            "<=" => "le",
                            ">" => "gt",
                            _ => "ge",
                        };
                        let limit = self.argument(limit, Value::Int);
                        call(&format!("{decimal}.{method}"), vec![limit])
                    }
                    Some(Bound::Within(range)) => {
                        let arguments = self.range(range, Value::Int);
                        call(&format!("{decimal}.within"), arguments)
                    }
                }
            }
            Scalar::Word => Doc::Atom("ib.word".into()),
            Scalar::Rest => Doc::Atom("ib.rest".into()),
            Scalar::OneOf { labels, base } => {
                let labels = labels
                    .iter()
                    .map(|label| Doc::Atom(quoted(label)))
                    .collect();
                let one_of = Doc::Call("ib.one_of".into(), labels);
                match base {
                    Some(base) => Doc::Call(
                        format!("{}.as_indices_from", one_of.flat()),
                        vec![Doc::Atom(base.to_string())],
                    ),
                    None => one_of,
                }
            }
            Scalar::Layouts(packings) => {
                let items = packings
                    .iter()
                    .map(|(name, packing)| {
                        (
                            Doc::Atom(quoted(name)),
                            Doc::Atom(packing_text(*packing).into()),
                        )
                    })
                    .collect();
                Doc::Call("ib.layouts".into(), vec![Doc::Dict(items)])
            }
            Scalar::Named(def) => Doc::Atom(self.type_name(*def)),
        }
    }

    fn type_name(&mut self, def: DefId) -> String {
        self.visible(def)
            .map(|var| var.name)
            .expect("a type is defined before its use")
    }

    fn leaf(&mut self, leaf: &Leaf) -> Arg {
        match leaf {
            Leaf::Scalar(scalar) => self.scalar(scalar),
            Leaf::Matrix {
                rows,
                columns,
                cell,
                layout,
            } => {
                let rows = self.argument(rows, Value::Int);
                let columns = self.argument(columns, Value::Int);
                let cell = self.scalar_doc(cell);
                let mut arguments = vec![rows.doc, columns.doc, cell];
                match layout {
                    MatrixLayout::Rows => {}
                    MatrixLayout::Strict => {
                        arguments.push(Doc::Keyword("strict".into(), Box::new(atom("True"))));
                    }
                    MatrixLayout::Wrapped => {
                        arguments.push(Doc::Keyword("wrapped".into(), Box::new(atom("True"))));
                    }
                    MatrixLayout::Layout(path) => {
                        let path = self.argument(path, Value::Str);
                        arguments.push(Doc::Keyword("layout".into(), Box::new(path.doc)));
                    }
                }
                Arg::doc(Doc::Call("ib.matrix".into(), arguments))
            }
            Leaf::Raw => Arg::fixed("ib.raw".into()),
            Leaf::Chars { alphabet, base } => {
                let reader = match alphabet {
                    Some(alphabet) => format!("ib.chars_of({})", quoted(alphabet)),
                    None => "ib.chars".into(),
                };
                match base {
                    Some(base) => Arg::new(format!("{reader}.as_indices_from({base})")),
                    None => Arg::new(reader),
                }
            }
            Leaf::Named(def) => Arg::fixed(self.type_name(*def)),
        }
    }

    /// A pattern: a string for plain text, and otherwise a tuple of text,
    /// capture handles and discarded captures.
    fn pattern(&mut self, pattern: &Pattern) -> Arg {
        let mut parts = Vec::new();
        let mut plain = true;
        for piece in &pattern.pieces {
            match piece {
                Piece::Text(text) if text.is_empty() => {}
                Piece::Text(text) => parts.push(Doc::Atom(quoted(text))),
                Piece::Capture(def) => {
                    plain = false;
                    let var = self.visible(*def).expect("a capture before its pattern");
                    parts.push(Doc::Atom(var.name));
                }
                Piece::Discard(scalar) => {
                    plain = false;
                    let reader = self.scalar_doc(scalar);
                    parts.push(Doc::Call("ib.discard_capture".into(), vec![reader]));
                }
            }
        }
        if plain {
            let text: String = pattern
                .pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.as_str(),
                    _ => "",
                })
                .collect();
            return Arg::new(quoted(&text));
        }
        Arg::doc(Doc::Tuple(parts))
    }

    fn finish_chain(&mut self, finish: &Finish) {
        let mut chain = self.context().chain.take().expect("a reader chain");
        match finish {
            Finish::Read(leaf) => {
                let leaf = self.leaf(leaf);
                chain.call("read", vec![leaf]);
                self.finish_value(chain);
            }
            Finish::Block => {
                chain.call("block", Vec::new());
                self.open_block(chain, Kind::Scope);
            }
            Finish::Pattern => {
                chain.call("pattern", Vec::new());
                self.open_block(chain, Kind::Scope);
            }
            Finish::Keyed { count, by, base } => {
                let count = self.argument(count, Value::Int);
                chain.call(
                    "keyed",
                    vec![count, Arg::new(quoted(by)), Arg::new(base.to_string())],
                );
                self.open_block(chain, Kind::Scope);
            }
            Finish::Choice => {
                chain.call("choice", Vec::new());
                self.open_block(chain, Kind::Choice);
            }
            Finish::If(condition) => {
                let condition = self.argument(condition, Value::Bool);
                let target = chain.target;
                let value = chain.value;
                let indent = self.indent();
                let function = self.current();
                let start = self.functions[function].lines.len();
                self.contexts.push(Context {
                    kind: Kind::If(Box::new(IfArms {
                        chain,
                        condition,
                        arms: Vec::new(),
                        value,
                    })),
                    receiver: String::new(),
                    used: false,
                    indent,
                    function,
                    with_line: None,
                    def: target,
                    helper: None,
                    start,
                    chain: None,
                    value: None,
                    saved: self.saved(),
                    first_with: None,
                    ordinal: None,
                });
                self.open_read(None);
                let mut arm = Chain::new("r".into(), target);
                arm.value = true;
                self.context().chain = Some(arm);
            }
        }
    }

    /// A chain that a reader finished: the value of its function, or a
    /// statement.
    fn finish_value(&mut self, mut chain: Chain) {
        if chain.value {
            let text = self.fit("return ", &mut chain, "");
            let value = text.strip_prefix("return ").expect("a return").to_owned();
            let bind = self.chain_bind(chain.target);
            self.context().value = Some((value, bind));
            return;
        }
        let head = match chain.target {
            Some(def) if self.named(def) => format!("{} = ", self.bind(def, false)),
            _ => String::new(),
        };
        self.statement(&head, chain, "");
    }

    fn chain_bind(&self, target: Option<DefId>) -> Bind {
        match target {
            Some(def) if !self.names[def].is_empty() => Bind::Var(def),
            _ => Bind::Skip,
        }
    }

    /// A block that a chain opens, whose scope holds the record of the
    /// chain's definition.
    fn open_block(&mut self, chain: Chain, kind: Kind) {
        let target = chain.target;
        if chain.value {
            // The function returns the record of its block.
            let name = self.fresh_name("s");
            let bind = self.chain_bind(target);
            self.context().value = Some((format!("{name}.record"), bind));
            self.open_with_name(chain, kind, None, name);
            self.context().used = true;
            return;
        }
        match target {
            Some(def) if self.named(def) => {
                let name = self.bind(def, true);
                self.open_with_name(chain, kind, Some(def), name);
            }
            _ => self.open_with(chain, kind, None, "s"),
        }
    }

    fn fresh_name(&mut self, base: &str) -> String {
        self.identifiers.fresh(base)
    }

    fn open_with(&mut self, chain: Chain, kind: Kind, def: Option<DefId>, base: &str) {
        let name = self.fresh_name(base);
        self.open_with_name(chain, kind, def, name);
    }

    /// `with chain as name:`, its statements in a helper when they would
    /// be too deep.
    fn open_with_name(&mut self, mut chain: Chain, kind: Kind, def: Option<DefId>, name: String) {
        let text = self.fit("with ", &mut chain, &format!(" as {name}:"));
        self.line(text);
        let function = self.current();
        let with_line = Some((function, self.functions[function].lines.len() - 1));
        let ordinal = self.withs;
        self.withs += 1;
        let lines = self.functions[function].lines.len();
        let parent = self.context();
        if matches!(parent.kind, Kind::Scope | Kind::Arms | Kind::Choice)
            && parent.function == function
            && lines == parent.start + 1
        {
            parent.first_with = Some(ordinal);
        }
        let saved = self.body_saved(ordinal);
        let indent = self.indent() + 1;
        let (indent, function, helper) = if indent > DEEPEST_INDENT {
            let id = self.functions.len();
            self.functions.push(Function {
                kind: FunctionKind::Helper,
                parent: Some(0),
                parameters: vec![name.clone()],
                lines: Vec::new(),
                bound: Vec::new(),
            });
            self.open.push(id);
            (2, id, Some(id))
        } else {
            (indent, function, None)
        };
        let start = self.functions[function].lines.len();
        self.contexts.push(Context {
            kind,
            receiver: name,
            used: false,
            indent,
            function,
            with_line,
            def,
            helper,
            start,
            chain: None,
            value: None,
            saved: if helper.is_some() { 0 } else { saved },
            first_with: None,
            ordinal: Some(ordinal),
        });
    }

    /// The levels that the statements of `with` statement `ordinal` lose
    /// to merges, when it opens in the current construct.
    fn body_saved(&self, ordinal: usize) -> usize {
        self.saved() + usize::from(self.merges.contains(&ordinal))
    }

    /// A function whose value is a reader chain on its parameter `r`.
    fn open_read(&mut self, type_def: Option<DefId>) {
        let id = self.functions.len();
        let parent = self.current();
        self.functions.push(Function {
            kind: FunctionKind::Read,
            parent: Some(parent),
            parameters: vec!["r".into()],
            lines: Vec::new(),
            bound: Vec::new(),
        });
        self.open.push(id);
        let indent = self.indent() + 1;
        self.contexts.push(Context {
            kind: Kind::Read { type_def },
            receiver: "r".into(),
            used: true,
            indent,
            function: id,
            with_line: None,
            def: None,
            helper: None,
            start: 0,
            chain: None,
            value: None,
            saved: self.saved(),
            first_with: None,
            ordinal: None,
        });
    }

    fn arm(&mut self, def: DefId, labels: &[String], modifier: &Modifier, payload: &Payload) {
        let name = &self.program.definitions[def].name;
        let labels: Vec<Arg> = labels.iter().map(|label| Arg::new(quoted(label))).collect();
        let receiver = self.receiver();
        let mut chain = Chain::new(receiver, Some(def));
        if name == "_" {
            chain.target = None;
            chain.call("discard", labels);
        } else {
            let mut arguments = vec![Arg::new(quoted(name))];
            arguments.extend(labels);
            chain.call("arm", arguments);
        }
        match modifier {
            Modifier::None => {}
            Modifier::Optional => chain.call("optional", Vec::new()),
            Modifier::Many => chain.call("many", Vec::new()),
            Modifier::RequiredWhen(condition) => {
                let condition = self.argument(condition, Value::Bool);
                chain.call("required_when", vec![condition]);
            }
        }
        let value = self.program.definitions[def].value;
        let mut payload = payload;
        loop {
            match payload {
                Payload::Read(leaf) => {
                    let leaf = self.leaf(leaf);
                    chain.call("read", vec![leaf]);
                    self.finish_value(chain);
                }
                Payload::ReadOr(scalar, default) => {
                    let reader = self.scalar(scalar);
                    let default = self.argument(default, value);
                    chain.call("read_or", vec![reader, default]);
                    self.finish_value(chain);
                }
                Payload::Block => {
                    chain.call("block", Vec::new());
                    self.open_block(chain, Kind::Scope);
                }
                Payload::After => {
                    chain.call("after", Vec::new());
                    let indent = self.indent();
                    let function = self.current();
                    self.contexts.push(Context {
                        kind: Kind::After,
                        receiver: String::new(),
                        used: true,
                        indent,
                        function,
                        with_line: None,
                        def: None,
                        helper: None,
                        start: 0,
                        chain: Some(chain),
                        value: None,
                        saved: self.saved(),
                        first_with: None,
                        ordinal: None,
                    });
                }
                Payload::Keyed {
                    low,
                    high,
                    payload: inner,
                } => {
                    let low = self.argument(low, Value::Int);
                    let high = self.argument(high, Value::Int);
                    chain.call("keyed", vec![low, high]);
                    payload = inner;
                    continue;
                }
            }
            break;
        }
    }

    /// Close the innermost construct.
    fn close(&mut self) {
        let context = self.contexts.pop().expect("an open construct");
        match context.kind {
            Kind::Root => unreachable!("the root never closes"),
            Kind::After => {}
            Kind::Read { type_def } => self.close_read(context, type_def),
            Kind::If(_) => self.close_if(context),
            Kind::Scope | Kind::Arms | Kind::Choice => self.close_with(context),
        }
    }

    fn close_with(&mut self, context: Context) {
        let keep = context.used || context.def.is_some();
        if let Some(id) = context.helper {
            let saved = self.body_saved(context.ordinal.expect("a with"));
            self.close_helper(id, saved);
        } else if self.functions[context.function].lines.len() == context.start {
            self.functions[context.function]
                .lines
                .push((context.indent, "pass".into()));
        }
        if !keep && context.helper.is_none() {
            let (function, index) = context.with_line.expect("a with line");
            let line = &mut self.functions[function].lines[index].1;
            let suffix = format!(" as {}:", context.receiver);
            if let Some(stripped) = line.strip_suffix(&suffix) {
                *line = format!("{stripped}:");
            }
        }
        if context.helper.is_none() {
            self.merge_with(&context);
        }
    }

    /// One `with` of two items where a block holds just another block, as
    /// ruff's SIM117 wants.
    fn merge_with(&mut self, context: &Context) {
        let (function, index) = context.with_line.expect("a with line");
        let lines = &mut self.functions[function].lines;
        let start = context.start;
        let inner_with = lines.get(start).is_some_and(|(indent, text)| {
            *indent == context.indent && text.starts_with("with ") && text.ends_with(':')
        });
        if function != context.function
            || start != index + 1
            || !inner_with
            || lines[start + 1..]
                .iter()
                .any(|(indent, _)| *indent <= context.indent)
        {
            return;
        }
        let (_, inner) = lines.remove(start);
        let outer = &lines[index].1;
        let items = |text: &str| {
            text.strip_prefix("with ")
                .and_then(|text| text.strip_suffix(':'))
                .expect("a with line")
                .to_owned()
        };
        lines[index].1 = format!("with {}{WITH_ITEMS}{}:", items(outer), items(&inner));
        for line in &mut lines[start..] {
            line.0 -= 1;
        }
        self.merged.extend(context.first_with);
    }

    /// The definitions of function `id` that later events use, now held by
    /// the function that called it.
    fn exports(&mut self, id: usize) -> Vec<DefId> {
        let exports: Vec<DefId> = self.functions[id]
            .bound
            .iter()
            .copied()
            .filter(|def| {
                self.last_use[*def] > self.event
                    && self.vars[*def].as_ref().is_some_and(|var| var.home == id)
            })
            .collect();
        exports
    }

    fn rehome(&mut self, exports: &[DefId]) {
        let home = self.current();
        for def in exports {
            if let Some(var) = &mut self.vars[*def] {
                var.home = home;
            }
            self.functions[home].bound.push(*def);
        }
    }

    /// Close helper `id`, whose call goes in a `with` body that loses
    /// `saved` levels to merges.
    fn close_helper(&mut self, id: usize, saved: usize) {
        self.open.pop();
        let exports = self.exports(id);
        let name = self.fresh("block_");
        let function = &mut self.functions[id];
        if function.lines.is_empty() {
            function.lines.push((2, "pass".into()));
        }
        let parameters = function.parameters.clone();
        let mut lines = vec![(1, format!("def {name}({}):", parameters.join(", ")))];
        lines.append(&mut function.lines);
        let returned: Vec<String> = exports
            .iter()
            .map(|def| self.vars[*def].as_ref().expect("a variable").name.clone())
            .collect();
        if !returned.is_empty() {
            lines.push((2, format!("return {}", returned.join(", "))));
        }
        self.helpers.push((self.anchor, lines));
        // The call goes in the `with` block of the function around it.
        let caller = self.current();
        let indent = self.contexts.last().expect("the root stays").indent + 1;
        let arguments = parameters
            .iter()
            .map(|parameter| Doc::Atom(parameter.clone()))
            .collect();
        let call = Doc::Call(name, arguments);
        let head = if returned.is_empty() {
            String::new()
        } else {
            format!("{} = ", returned.join(", "))
        };
        let lines = Self::doc_lines(Doc::Keyword(head, Box::new(call)), indent, saved);
        self.functions[caller].lines.extend(lines);
        self.rehome(&exports);
        // A parameter that a helper takes from its caller is one that the
        // caller may take from its own.
        for parameter in parameters.iter().skip(1) {
            if let Some(def) = self.bound_named(parameter) {
                self.visible(def);
            }
        }
    }

    fn bound_named(&self, name: &str) -> Option<DefId> {
        self.vars
            .iter()
            .position(|var| var.as_ref().is_some_and(|var| var.name == name))
    }

    fn close_read(&mut self, context: Context, type_def: Option<DefId>) {
        self.open.pop();
        let id = context.function;
        let (value, bind) = context.value.expect("a reader chain finishes the function");
        let exports = if type_def.is_none() {
            self.exports(id)
        } else {
            Vec::new()
        };
        let mut returned = vec![value.clone()];
        returned.extend(
            exports
                .iter()
                .map(|def| self.vars[*def].as_ref().expect("a variable").name.clone()),
        );
        let bind = if exports.is_empty() {
            bind
        } else {
            let mut parts = vec![bind];
            parts.extend(exports.iter().map(|def| Bind::Var(*def)));
            Bind::Tuple(parts)
        };
        let lambda = format!("lambda r: {value}");
        let function = if self.functions[id].lines.is_empty() && exports.is_empty() {
            Doc::Atom(lambda)
        } else {
            let name = self.fresh("read_");
            let indent = self.indent();
            let mut lines = vec![(indent, format!("def {name}(r):"))];
            lines.append(&mut self.functions[id].lines);
            lines.push((indent + 1, format!("return {}", returned.join(", "))));
            self.lines(lines);
            Doc::Atom(name)
        };
        self.rehome(&exports);
        match type_def {
            Some(def) => {
                let name = quoted(&self.program.definitions[def].name);
                let receiver = self.receiver();
                let mut chain = Chain::new(receiver, None);
                chain.call(
                    "define_type",
                    vec![
                        Arg::new(name),
                        Arg {
                            keyword: None,
                            doc: function,
                            movable: false,
                        },
                    ],
                );
                let head = if self.names[def].is_empty() {
                    String::new()
                } else {
                    format!("{} = ", self.bind(def, false))
                };
                self.function_statement(&head, &mut chain, "");
                self.statement(&head, chain, "");
            }
            None => {
                let Some(Context {
                    kind: Kind::If(arms),
                    ..
                }) = self.contexts.last_mut()
                else {
                    unreachable!("an if arm closes into its if");
                };
                arms.arms.push((function, bind));
                // The `End` of the second arm ends the `if`.
                if arms.arms.len() == 2 {
                    let context = self.contexts.pop().expect("an if");
                    self.close_if(context);
                }
            }
        }
    }

    /// A statement with lambdas among its arguments: those become functions
    /// beside it, first to last, until it fits.
    fn function_statement(&mut self, head: &str, chain: &mut Chain, tail: &str) {
        loop {
            let text = format!("{head}{}{tail}", chain.text());
            if self.layout_indent() * TAB + text.len() <= LINE_WIDTH {
                return;
            }
            let lambda = chain
                .calls
                .iter_mut()
                .flat_map(|(_, arguments)| arguments)
                .find(|argument| {
                    matches!(&argument.doc, Doc::Atom(text) if text.starts_with("lambda r: "))
                });
            let Some(argument) = lambda else {
                return;
            };
            let Doc::Atom(text) = &argument.doc else {
                unreachable!("a lambda");
            };
            let value = text["lambda r: ".len()..].to_owned();
            let name = self.fresh("read_");
            argument.doc = Doc::Atom(name.clone());
            let indent = self.indent();
            self.lines(vec![
                (indent, format!("def {name}(r):")),
                (indent + 1, format!("return {value}")),
            ]);
        }
    }

    fn close_if(&mut self, context: Context) {
        let Kind::If(arms) = context.kind else {
            unreachable!("an if");
        };
        let IfArms {
            mut chain,
            condition,
            arms,
            value,
        } = *arms;
        let bind = Bind::Tuple(arms.iter().map(|(_, bind)| bind.clone()).collect());
        let mut arguments = vec![condition];
        arguments.extend(arms.into_iter().map(|(doc, _)| Arg {
            keyword: None,
            doc,
            movable: false,
        }));
        chain.call("if_", arguments);
        if value {
            self.function_statement("return ", &mut chain, "");
            let text = self.fit("return ", &mut chain, "");
            let text = text.strip_prefix("return ").expect("a return").to_owned();
            self.context().value = Some((text, bind));
            return;
        }
        let pattern = self.pattern_text(&bind, true);
        let head = if pattern.is_empty() {
            String::new()
        } else {
            for def in bound(&bind) {
                if self.named(def) {
                    self.bind(def, false);
                }
            }
            format!("{pattern} = ")
        };
        self.function_statement(&head, &mut chain, "");
        self.statement(&head, chain, "");
    }

    /// The target of an assignment that takes `bind` apart, empty when it
    /// keeps nothing.
    fn pattern_text(&self, bind: &Bind, top: bool) -> String {
        match bind {
            Bind::Var(def) if self.named(*def) => self.names[*def].clone(),
            Bind::Var(_) | Bind::Skip => String::new(),
            Bind::Tuple(parts) => {
                if bound(bind).iter().all(|def| !self.named(*def)) {
                    return String::new();
                }
                let parts: Vec<String> = parts
                    .iter()
                    .map(|part| {
                        let text = self.pattern_text(part, false);
                        if text.is_empty() { "_".into() } else { text }
                    })
                    .collect();
                if top {
                    parts.join(", ")
                } else {
                    format!("({})", parts.join(", "))
                }
            }
        }
    }

    fn finish(mut self) -> String {
        let program = self.program;
        let handle_names = std::mem::take(&mut self.handle_names);
        let mut fields = Vec::new();
        let mut arguments = Vec::new();
        let mut declares = false;
        for ((spec, source), name) in program.handles.iter().zip(&handle_names) {
            let reachable = |def: &DefId| {
                self.vars[*def]
                    .as_ref()
                    .filter(|var| var.home == 0)
                    .map(|var| {
                        if var.record {
                            format!("{}.record", var.name)
                        } else {
                            var.name.clone()
                        }
                    })
            };
            let value =
                match source {
                    HandleSource::Same(def) => reachable(def).map(Doc::Atom),
                    HandleSource::Required(def) => reachable(def)
                        .map(|text| Doc::Call("b.required".into(), vec![Doc::Atom(text)])),
                    HandleSource::Maybe(def) => reachable(def)
                        .map(|text| Doc::Call("ib.maybe".into(), vec![Doc::Atom(text)])),
                    HandleSource::Declared => None,
                };
            // A computed field whose expression the builder types otherwise
            // is declared by its path.
            let typed = match source {
                HandleSource::Same(def)
                | HandleSource::Required(def)
                | HandleSource::Maybe(def) => {
                    let definition = &program.definitions[*def];
                    self.values[*def] == definition.value
                        || matches!(definition.value, Value::Matrix(_))
                        || definition.arrays > crate::view::DEEPEST_STATIC
                }
                HandleSource::Declared => true,
            };
            // A declared handle is the data API's, which the field's type
            // names too.
            let (field_type, value) = match value.filter(|_| typed) {
                Some(value) => (spec_type(spec, Handles::Builder), value),
                None => {
                    declares = true;
                    (spec_type(spec, Handles::Data), declared(spec))
                }
            };
            fields.push(Doc::Keyword(format!("{name}: "), Box::new(field_type)));
            arguments.push(Doc::Keyword(name.clone(), Box::new(value)));
        }
        let call = Doc::Call("Handles".into(), arguments);
        let lines = Doc::Keyword("handles = ".into(), Box::new(call)).lines(1, "", "");
        self.functions[0].lines.extend(lines);
        self.functions[0]
            .lines
            .push((1, "return b, handles".into()));
        let mut body = std::mem::take(&mut self.functions[0].lines);
        for (anchor, lines) in self.helpers.into_iter().rev() {
            body.splice(anchor..anchor, lines);
        }
        let body = blank_lines(with_items(body));
        let mut structure = String::from("@dataclass(frozen=True)\nclass Handles:\n");
        if fields.is_empty() {
            structure.push_str("    pass\n");
        }
        for field in &fields {
            structure.push_str(&indented(&field.lines(1, "", "")));
        }
        let imports = if declares {
            "import gecode_iris as iris\nimport gecode_iris.build as ib\n"
        } else {
            "import gecode_iris.build as ib\n"
        };
        format!(
            "\"\"\"Builds a reader spec, generated by `iris gen builder --lang python`.\"\"\"\n\n\
             from dataclasses import dataclass\n\n{imports}\n\n\
             {structure}\n\n\
             def builder() -> tuple[ib.SpecBuilder, Handles]:\n{}\n\n\
             if __name__ == \"__main__\":\n    print(builder()[0].source(), end=\"\")\n",
            indented(&body).trim_end_matches('\n').to_owned() + "\n"
        )
    }
}

/// `lines` with each `with` statement of several items on one line when it
/// fits, and otherwise in parentheses, an item to a line, as ruff writes it.
fn with_items(lines: Vec<(usize, String)>) -> Vec<(usize, String)> {
    let mut out = Vec::with_capacity(lines.len());
    for (indent, text) in lines {
        if !text.contains(WITH_ITEMS) {
            out.push((indent, text));
            continue;
        }
        let one_line = text.replace(WITH_ITEMS, ", ");
        if indent * TAB + one_line.len() <= LINE_WIDTH {
            out.push((indent, one_line));
            continue;
        }
        let items = text
            .strip_prefix("with ")
            .and_then(|text| text.strip_suffix(':'))
            .expect("a with line");
        out.push((indent, "with (".into()));
        for item in items.split(WITH_ITEMS) {
            out.push((indent + 1, format!("{item},")));
        }
        out.push((indent, "):".into()));
    }
    out
}

/// The definitions that `bind` names.
fn bound(bind: &Bind) -> Vec<DefId> {
    match bind {
        Bind::Var(def) => vec![*def],
        Bind::Skip => Vec::new(),
        Bind::Tuple(parts) => parts.iter().flat_map(bound).collect(),
    }
}

fn atom(text: &str) -> Doc {
    Doc::Atom(text.into())
}

/// `lines` with the blank lines that ruff puts around a nested function:
/// one before it, unless it starts the body of a function, and one after
/// its body.
fn blank_lines(lines: Vec<(usize, String)>) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::with_capacity(lines.len());
    // The indentation of the functions whose bodies are open.
    let mut functions: Vec<usize> = Vec::new();
    for (indent, text) in lines {
        let mut closed = false;
        while functions.last().is_some_and(|open| indent <= *open) {
            functions.pop();
            closed = true;
        }
        let is_def = text.starts_with("def ");
        let after_header = out
            .last()
            .is_some_and(|(previous, line)| *previous + 1 == indent && line.starts_with("def "));
        let blank = (closed || (is_def && !after_header))
            && out.last().is_some_and(|(_, line)| !line.is_empty());
        if blank {
            out.push((0, String::new()));
        }
        if is_def {
            functions.push(indent);
        }
        out.push((indent, text));
    }
    out
}

fn packing_text(packing: Packing) -> &'static str {
    match packing {
        Packing::Full => "ib.Packing.FULL",
        Packing::Lower {
            diagonal: false,
            by_rows: true,
        } => "ib.Packing.LOWER_BY_ROWS",
        Packing::Lower {
            diagonal: false,
            by_rows: false,
        } => "ib.Packing.LOWER_BY_COLUMNS",
        Packing::Lower {
            diagonal: true,
            by_rows: true,
        } => "ib.Packing.LOWER_DIAGONAL_BY_ROWS",
        Packing::Lower {
            diagonal: true,
            by_rows: false,
        } => "ib.Packing.LOWER_DIAGONAL_BY_COLUMNS",
        Packing::Upper {
            diagonal: false,
            by_rows: true,
        } => "ib.Packing.UPPER_BY_ROWS",
        Packing::Upper {
            diagonal: false,
            by_rows: false,
        } => "ib.Packing.UPPER_BY_COLUMNS",
        Packing::Upper {
            diagonal: true,
            by_rows: true,
        } => "ib.Packing.UPPER_DIAGONAL_BY_ROWS",
        Packing::Upper {
            diagonal: true,
            by_rows: false,
        } => "ib.Packing.UPPER_DIAGONAL_BY_COLUMNS",
    }
}
