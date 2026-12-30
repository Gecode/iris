//! The C++ builder backend: a program that calls `iris::build`.
//!
//! Every closure of the Rust backend is a lambda here: a block's statements
//! take its scope as `auto &s1`, and a reader chain's lambda takes its
//! reader as `auto r1`. A lambda returns the variables that later
//! statements use, as one value or a `std::tuple`, and the statement that
//! calls it takes them apart with a structured binding. The events are
//! walked with a loop and a stack of open lambdas, so nothing recurses with
//! the spec.
use super::expr::{Operand, Renderer, int_literal};
use super::layout::{Arg, Lambda, Line, Shape, Statement, fits};
use super::names::Identifiers;
use super::{LINE_WIDTH, TAB, handle_type, quoted, standard_headers};
use crate::program::{
    Bound, BranchKind, DefId, DefKind, Event, Expr, Finish, HandleSource, Leaf, MatrixLayout,
    Modifier, Packing, Pattern, Payload, Piece, Prefix, Program, Range, Scalar, Value,
};
use std::collections::{HashMap, HashSet};

/// The narrowest width an expression gets, however deep its block.
const NARROWEST: usize = 24;
/// The widest expression, wherever it is.
const WIDEST: usize = 60;

/// What an event does to the stack of open lambdas.
enum Step {
    Open {
        transparent: bool,
    },
    /// Close the first arm of an `if` and open the second.
    Swap,
    Close,
    Stay,
}

fn step(event: &Event) -> Step {
    match event {
        Event::Finish(Finish::If(_)) => Step::Open { transparent: true },
        Event::Finish(_) if !matches!(event, Event::Finish(Finish::Read(_))) => {
            Step::Open { transparent: false }
        }
        Event::Else(_) => Step::Swap,
        Event::Branch { .. }
        | Event::Sections { .. }
        | Event::Instances(_)
        | Event::LineBlock
        | Event::Type(_) => Step::Open { transparent: false },
        Event::Arm { payload, .. } => match payload.element() {
            Payload::After | Payload::Inline => Step::Open { transparent: true },
            Payload::Block => Step::Open { transparent: false },
            _ => Step::Stay,
        },
        Event::End => Step::Close,
        _ => Step::Stay,
    }
}

/// The definition an event binds to a variable where it is.
fn binds(event: &Event) -> Option<DefId> {
    match event {
        Event::Field(Some(def))
        | Event::Else(Some(def))
        | Event::Compute { def, .. }
        | Event::Let { def, .. }
        | Event::Param { def, .. }
        | Event::Capture { def, .. }
        | Event::Type(def)
        | Event::Arm { def, .. }
        | Event::Prefix(Prefix::EachAs(_, def)) => Some(*def),
        _ => None,
    }
}

/// The deepest lambda whose definitions a program returns to `builder`
/// only to make handles of them. Deeper ones are declared by path, so
/// nested blocks do not return ever longer tuples.
const DEEPEST_RETURNED: usize = 8;

/// What each lambda of a program exchanges with the code around it.
struct Flow {
    /// For each lambda, in the order they open, the variables it returns:
    /// those defined in it and used after it closes. A lambda whose value
    /// is a reader chain returns that, and is left out.
    exports: Vec<Vec<DefId>>,
    /// For each definition, whether its handle is declared by path instead,
    /// and so whether nothing uses its variable.
    declared: Vec<Declared>,
    /// For each lambda, the definitions used in it but bound outside it,
    /// which a function of its block takes as parameters.
    free: Vec<Vec<DefId>>,
}

/// The flow of the variables of `program` through its lambdas. This is the
/// analysis of the Rust backend.
fn exports(program: &Program) -> Flow {
    let mut stack: Vec<(usize, bool)> = Vec::new();
    let mut next = 0;
    let effective = |stack: &[(usize, bool)]| -> Vec<usize> {
        stack.iter().filter(|c| !c.1).map(|c| c.0).collect()
    };
    let count = program.definitions.len();
    let mut bound: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut uses: Vec<Vec<Vec<usize>>> = vec![Vec::new(); count];
    let mut order = Vec::new();
    for event in &program.events {
        let here = effective(&stack);
        for def in event.references() {
            uses[def].push(here.clone());
        }
        if let Some(def) = binds(event) {
            bound[def] = here;
            order.push(def);
        }
        match step(event) {
            Step::Open { transparent } => {
                stack.push((next, transparent));
                next += 1;
            }
            Step::Swap => {
                stack.pop();
                stack.push((next, true));
                next += 1;
            }
            Step::Close => {
                stack.pop();
            }
            Step::Stay => {}
        }
    }
    let mut declared = vec![Declared::No; count];
    for (_, source) in &program.handles {
        if let HandleSource::Same(def) | HandleSource::Required(def) | HandleSource::Maybe(def) =
            source
        {
            if bound[*def].len() <= DEEPEST_RETURNED || uses[*def].iter().any(Vec::is_empty) {
                uses[*def].push(Vec::new());
            } else if uses[*def].is_empty() {
                declared[*def] = Declared::Unused;
            } else {
                declared[*def] = Declared::Used;
            }
        }
    }
    let mut free = vec![Vec::new(); next];
    for (def, used) in uses.iter().enumerate() {
        if program.definitions[def].kind == DefKind::Binder {
            continue;
        }
        for closure in used.iter().flatten() {
            if !bound[def].contains(closure) && !free[*closure].contains(&def) {
                free[*closure].push(def);
            }
        }
    }
    let mut exports = vec![Vec::new(); next];
    for def in order {
        for used in &uses[def] {
            for closure in &bound[def] {
                if !used.contains(closure) && !exports[*closure].contains(&def) {
                    exports[*closure].push(def);
                }
            }
        }
    }
    Flow {
        exports,
        declared,
        free,
    }
}

/// Whether a handle is declared by path rather than returned from the
/// lambda that defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declared {
    No,
    /// And the lambda uses the variable.
    Used,
    /// And nothing uses the variable, which therefore has no name.
    Unused,
}

/// How a call's value is taken apart.
#[derive(Debug, Clone)]
enum Bind {
    Var(DefId),
    Skip,
    Tuple(Vec<Bind>),
}

/// A lambda being written.
enum Kind {
    Root,
    /// A block of statements: a scope, sections' arms or a choice.
    Block,
    /// A lambda whose value is a reader chain.
    Read,
    /// The two arms of an `if_`, written when both are known.
    If(Box<IfArms>),
}

struct IfArms {
    /// The calls of the receiver, the first with its receiver.
    calls: Vec<String>,
    condition: String,
    /// Each arm's lambda and value.
    arms: Vec<(Lambda, Bind)>,
}

/// What surrounds a lambda, written when it closes.
struct Closing {
    /// The receiver and calls before the call that takes the lambda.
    calls: Vec<String>,
    /// That call's method, with its receiver if `calls` is empty.
    method: String,
    /// Its arguments before the lambda.
    arguments: Vec<Arg>,
    /// The variables of the call's value; `None` takes them from the value
    /// of a `Read` lambda's chain.
    bind: Option<Bind>,
    /// Whether the value is a pair of a handle and what the lambda returns.
    pair: bool,
}

/// A reader chain in progress.
struct Chain {
    /// The calls, the first with its receiver.
    calls: Vec<String>,
    /// The definition it finishes.
    target: Option<DefId>,
    /// Whether it starts with `discard()`, whose finishes give no handle.
    discard: bool,
}

struct Context {
    kind: Kind,
    id: usize,
    /// The column of the body's lines.
    column: usize,
    lines: Vec<Line>,
    parameter: String,
    closing: Option<Closing>,
    chain: Option<Chain>,
    /// For a `Read` lambda: the value its `return` gives.
    value: Option<Bind>,
    /// For a `Read` lambda: whether it returns the handle alone, as the
    /// reader of a type does.
    handle_only: bool,
    /// For a block that goes to a function of its own: the type of its
    /// scope.
    helper: Option<String>,
}

struct Writer<'a> {
    program: &'a Program,
    names: Vec<String>,
    handle_names: Vec<String>,
    exports: Vec<Vec<DefId>>,
    declared: Vec<Declared>,
    /// For each lambda, the definitions it uses from outside.
    free: Vec<Vec<DefId>>,
    /// The temporaries and lambda parameters the writer has made.
    made: HashSet<String>,
    identifiers: Identifiers,
    /// The parameter of each kind of lambda at each depth.
    parameters: HashMap<(char, usize), String>,
    contexts: Vec<Context>,
    next_closure: usize,
    temporaries: usize,
    near_std_number: bool,
    /// The functions of blocks nested too deep, each before its callers.
    helpers: Vec<Line>,
    next_helper: usize,
}

/// The builder program of `program`, whose handles have the identifiers
/// `handle_names`.
pub(crate) fn builder_program(program: &Program, handle_names: Vec<String>) -> String {
    let mut identifiers = Identifiers::new();
    let Flow {
        exports,
        declared,
        free,
    } = exports(program);
    let names = program
        .definitions
        .iter()
        .zip(&declared)
        .map(|(definition, declared)| {
            if definition.kind == DefKind::Binder
                || (definition.used && *declared != Declared::Unused)
            {
                identifiers.fresh(&definition.name)
            } else {
                String::new()
            }
        })
        .collect();
    let mut writer = Writer {
        program,
        names,
        handle_names,
        exports,
        declared,
        free,
        made: HashSet::new(),
        identifiers,
        parameters: HashMap::new(),
        contexts: vec![Context {
            kind: Kind::Root,
            id: usize::MAX,
            column: TAB,
            lines: vec![Line {
                column: TAB,
                text: "SpecBuilder b;".into(),
            }],
            parameter: "b".into(),
            closing: None,
            chain: None,
            value: None,
            handle_only: false,
            helper: None,
        }],
        next_closure: 0,
        temporaries: 0,
        near_std_number: false,
        helpers: Vec::new(),
        next_helper: 0,
    };
    for event in &program.events {
        writer.event(event);
    }
    writer.finish()
}

/// Whether `text` names `name` outside strings.
fn mentions(text: &str, name: &str) -> bool {
    let bytes = text.as_bytes();
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut string = false;
    let mut escaped = false;
    for (at, &byte) in bytes.iter().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if string => escaped = true,
            b'"' => string = !string,
            _ if string => {}
            _ if text[at..].starts_with(name)
                && (at == 0 || !word(bytes[at - 1]))
                && bytes.get(at + name.len()).is_none_or(|&b| !word(b)) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// The most lambdas that nest in one function before a block goes to a
/// function of its own.
const DEEPEST_LAMBDAS: usize = 8;

/// The variables among `outside` that `lines` use but do not declare, in
/// the order they first appear.
fn free_variables(lines: &[Line], outside: &HashSet<String>) -> Vec<String> {
    let mut declared = HashSet::new();
    let mut used = Vec::new();
    for line in lines {
        let words = words(&line.text);
        for (index, word) in words.iter().enumerate() {
            // `auto x`, `auto [x, y]`, `auto &x` and `const auto &x`.
            let declares = index > 0
                && (words[index - 1] == "auto"
                    || (!words[..index].iter().any(|w| w == "=")
                        && words[..index].iter().any(|w| w == "auto")));
            if declares {
                declared.insert(word.clone());
            } else if !used.contains(word) {
                used.push(word.clone());
            }
        }
    }
    used.into_iter()
        .filter(|word| !declared.contains(word) && outside.contains(word))
        .collect()
}

/// The identifiers of a line outside strings, and `=`, leaving out the
/// names of members after `.`, `::` and `->`, such as the `field` of
/// `s2.field("x")` and the `from` of `.from = 1`.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut string = false;
    let mut escaped = false;
    // Whether the word being read follows `.`, `::` or `->`.
    let mut member = false;
    let mut previous = ' ';
    for character in text.chars() {
        let part = character.is_ascii_alphanumeric() || character == '_';
        let accessor = !string
            && (character == '.'
                || (character == ':' && previous == ':')
                || (character == '>' && previous == '-'));
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            _ if part => {
                word.push(character);
                previous = character;
                continue;
            }
            '=' => {
                if !std::mem::take(&mut member) && !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                word.clear();
                words.push("=".into());
                previous = character;
                continue;
            }
            _ => {}
        }
        if !std::mem::take(&mut member) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.clear();
        member = accessor;
        previous = character;
    }
    if !member && !word.is_empty() {
        words.push(word);
    }
    words
}

/// Whether `lambda` mentions `name`, which it may declare again.
fn declares(lambda: &Lambda, name: &str) -> bool {
    lambda.body.iter().any(|line| mentions(&line.text, name))
}

/// Whether nothing in `bind` has a name.
fn unnamed(bind: &Bind, names: &[String]) -> bool {
    match bind {
        Bind::Var(def) => names[*def].is_empty(),
        Bind::Skip => true,
        Bind::Tuple(items) => items.iter().all(|item| unnamed(item, names)),
    }
}

/// Whether every part of `bind` has a name, so that structured bindings
/// can take it apart.
fn structured(bind: &Bind, names: &[String]) -> bool {
    match bind {
        Bind::Var(def) => !names[*def].is_empty(),
        Bind::Skip => false,
        Bind::Tuple(items) => items.iter().all(|item| structured(item, names)),
    }
}

/// The variables of a value with the indices that reach them.
fn accessors(bind: &Bind, names: &[String]) -> Vec<(String, Vec<usize>)> {
    let mut found = Vec::new();
    let mut pending = vec![(bind, Vec::new())];
    while let Some((bind, path)) = pending.pop() {
        match bind {
            Bind::Var(def) if !names[*def].is_empty() => found.push((names[*def].clone(), path)),
            Bind::Tuple(items) => {
                for (index, item) in items.iter().enumerate().rev() {
                    let mut path = path.clone();
                    path.push(index);
                    pending.push((item, path));
                }
            }
            _ => {}
        }
    }
    found
}

fn packing_text(packing: Packing) -> &'static str {
    match packing {
        Packing::Full => "Packing::Full",
        Packing::Lower { diagonal, by_rows } => match (diagonal, by_rows) {
            (false, true) => "Packing::LowerByRows",
            (false, false) => "Packing::LowerByColumns",
            (true, true) => "Packing::LowerDiagonalByRows",
            (true, false) => "Packing::LowerDiagonalByColumns",
        },
        Packing::Upper { diagonal, by_rows } => match (diagonal, by_rows) {
            (false, true) => "Packing::UpperByRows",
            (false, false) => "Packing::UpperByColumns",
            (true, true) => "Packing::UpperDiagonalByRows",
            (true, false) => "Packing::UpperDiagonalByColumns",
        },
    }
}

/// `items` as a braced list.
fn braced(items: &[String]) -> String {
    format!("{{{}}}", items.join(", "))
}

impl Writer<'_> {
    fn context(&mut self) -> &mut Context {
        self.contexts.last_mut().expect("the root stays")
    }

    fn top(&self) -> &Context {
        self.contexts.last().expect("the root stays")
    }

    fn column(&self) -> usize {
        self.top().column
    }

    fn parameter(&self) -> String {
        self.top().parameter.clone()
    }

    fn line(&mut self, text: String) {
        let column = self.column();
        self.context().lines.push(Line { column, text });
    }

    fn temporary(&mut self, base: &str) -> String {
        self.temporaries += 1;
        let name = self
            .identifiers
            .fresh(&format!("{base}{}", self.temporaries));
        self.made.insert(name.clone());
        name
    }

    /// The parameter of a lambda of `letter`'s kind at the current depth.
    fn parameter_for(&mut self, letter: char) -> String {
        let depth = self.contexts.len();
        if let Some(name) = self.parameters.get(&(letter, depth)) {
            return name.clone();
        }
        let name = self.identifiers.fresh(&format!("{letter}{depth}"));
        self.made.insert(name.clone());
        self.parameters.insert((letter, depth), name.clone());
        name
    }

    /// The width an expression gets in the current block.
    fn budget(&self) -> usize {
        LINE_WIDTH
            .saturating_sub(self.column() + 20)
            .clamp(NARROWEST, WIDEST)
    }

    fn render(&mut self, expr: &Expr) -> Operand {
        let mut renderer = Renderer {
            names: &self.names,
            definitions: &self.program.definitions,
            width: self.budget(),
            near_std_number: false,
        };
        let mut hoisted = Vec::new();
        let identifiers = &mut self.identifiers;
        let temporaries = &mut self.temporaries;
        let made = &mut self.made;
        let operand = renderer.render(expr, &mut |text| {
            *temporaries += 1;
            let name = identifiers.fresh(&format!("e{temporaries}"));
            made.insert(name.clone());
            hoisted.push((name.clone(), text));
            name
        });
        self.near_std_number |= renderer.near_std_number;
        for (name, text) in hoisted {
            self.assign(&name, Arg::movable(text));
        }
        operand
    }

    fn argument(&mut self, expr: &Expr, want: Value) -> Arg {
        Arg::movable(self.render(expr).argument(want))
    }

    /// `auto name = value;`.
    fn assign(&mut self, name: &str, value: Arg) {
        let text = value.text;
        let head = format!("auto {name} = ");
        // A call goes through the layouts of calls.
        if let Some(call) = split_call(&text) {
            let column = self.column() + TAB;
            let lambda = match call.lambda {
                Some((parameter, body)) => {
                    body_lines(&body, column).map(|body| Some(Lambda::new(&parameter, body)))
                }
                None => Some(None),
            };
            if let Some(lambda) = lambda {
                self.statement(&head, &call.callee, call.arguments, lambda, ";");
                return;
            }
        }
        let column = self.column();
        let one_line = format!("{head}{text};");
        if fits(column, &one_line) {
            self.line(one_line);
        } else if fits(column + super::CONTINUATION, &format!("{text};")) {
            self.line(head.trim_end().to_owned());
            self.context().lines.push(Line {
                column: column + super::CONTINUATION,
                text: format!("{text};"),
            });
        } else {
            self.verbatim(one_line);
        }
    }

    /// A line between `// clang-format off` and `// clang-format on`.
    fn verbatim(&mut self, text: String) {
        self.line("// clang-format off".into());
        self.line(text);
        self.line("// clang-format on".into());
    }

    /// `head callee(arguments, lambda)suffix` as clang-format lays it out,
    /// with arguments in `auto`s until a layout fits that splits none of
    /// them, and with leading calls of `callee` in an `auto` when that
    /// helps.
    fn statement(
        &mut self,
        head: &str,
        callee: &str,
        mut arguments: Vec<Arg>,
        lambda: Option<Lambda>,
        suffix: &str,
    ) {
        let column = self.column();
        let mut callee = callee.to_owned();
        loop {
            let statement = Statement {
                head,
                callee: &callee,
                lambda: lambda.as_ref(),
                suffix,
                column,
            };
            let layout = statement.layout(&arguments);
            // clang-format may break a chain of calls before a dot rather
            // than after a bracket, so in a layout that breaks after one the
            // calls before the last go into an `auto` first.
            if let Some((shape, _)) = &layout
                && !matches!(
                    shape,
                    Shape::OneLine | Shape::AfterAssignment | Shape::Expanded
                )
                && let Some(shorter) = self.split_chain(&callee)
            {
                callee = shorter;
                continue;
            }
            if let Some((shape, _)) = &layout
                && shape.breaks_after_bracket()
                && let Some(index) = arguments
                    .iter()
                    .enumerate()
                    .filter(|(_, argument)| argument.splittable() && argument.can_shrink())
                    .max_by_key(|(_, argument)| argument.text.len())
                    .map(|(index, _)| index)
            {
                self.shrink(&mut arguments[index]);
                continue;
            }
            if let Some((_, lines)) = layout {
                self.context().lines.extend(lines);
                return;
            }
            if let Some(shorter) = self.split_chain(&callee) {
                callee = shorter;
                continue;
            }
            let widest = arguments
                .iter()
                .enumerate()
                .filter(|(_, argument)| argument.can_shrink())
                .max_by_key(|(_, argument)| argument.text.len())
                .map(|(index, _)| index);
            match widest {
                Some(index) => self.shrink(&mut arguments[index]),
                None => {
                    if let Some(lines) = statement.spread(&arguments) {
                        self.context().lines.extend(lines);
                        return;
                    }
                    let lines = statement.verbatim(&arguments);
                    let lines = strip_markers(lines);
                    self.context().lines.extend(lines);
                    return;
                }
            }
        }
    }

    /// Move an argument into an `auto`.
    fn shrink(&mut self, argument: &mut Arg) {
        let hoisted = argument.hoist.take().expect("a movable argument");
        let name = self.temporary("e");
        self.assign(&name, Arg::fixed(hoisted));
        argument.text = name;
    }

    /// `callee` with its leading calls in an `auto`, if it has more than
    /// one call after its receiver.
    fn split_chain(&mut self, callee: &str) -> Option<String> {
        let calls = chain_calls(callee);
        if calls.len() < 2 {
            return None;
        }
        let (prefix, method) = calls.split_at(calls.len() - 1);
        let name = self.temporary("r");
        self.assign(&name, Arg::fixed(prefix.concat()));
        Some(format!("{name}{}", method[0]))
    }

    /// A statement on the current receiver.
    fn simple(&mut self, head: &str, method: &str, arguments: Vec<Arg>) {
        let receiver = self.parameter();
        self.statement(head, &format!("{receiver}.{method}"), arguments, None, ";");
    }

    /// `auto x = ` for a definition that has a variable.
    fn head_of(&self, def: Option<DefId>) -> String {
        match def {
            Some(def) if !self.names[def].is_empty() => format!("auto {} = ", self.names[def]),
            _ => String::new(),
        }
    }

    /// `range({...})` and the like for an Iris range.
    fn range_reader(&mut self, range: &Range) -> String {
        let (function, value) = match range.value(&self.program.definitions) {
            Value::Float => ("float_range", Value::Float),
            Value::BigInt => ("bigint_range", Value::BigInt),
            _ => ("range", Value::Int),
        };
        format!("{function}({})", self.bounds(range, value))
    }

    /// `{.from = a, .below = b}`; two ends of different types are both
    /// dynamic.
    fn bounds(&mut self, range: &Range, value: Value) -> String {
        let low = range.low.as_ref().map(|e| self.render(e));
        let high = range.high.as_ref().map(|e| self.render(e));
        let dynamic = low.iter().chain(&high).any(|end| end.value != value)
            && low.is_some()
            && high.is_some();
        let mut parts = Vec::new();
        if let Some(low) = &low {
            parts.push(format!(".from = {}", low.bound(dynamic)));
        }
        if let Some(high) = &high {
            let name = if range.exclusive { "below" } else { "to" };
            parts.push(format!(".{name} = {}", high.bound(dynamic)));
        }
        braced(&parts)
    }

    fn strings(strings: &[String]) -> String {
        let items: Vec<String> = strings.iter().map(|text| quoted(text)).collect();
        braced(&items)
    }

    /// A scalar reader: `wanted` is set where a `Scalar` is wanted rather
    /// than any reader.
    fn scalar(&mut self, scalar: &Scalar, wanted: bool) -> String {
        match scalar {
            Scalar::Int => "int_()".into(),
            Scalar::Range(range) => self.range_reader(range),
            Scalar::Subtract(inner, amount) => {
                let inner = self.scalar(inner, true);
                let amount = self.argument(amount, Value::Int).text;
                format!("{inner}.subtract({amount})")
            }
            Scalar::Float => "float_()".into(),
            Scalar::BigInt => "bigint()".into(),
            Scalar::Decimal { places, bound } => match bound {
                None if wanted => format!("decimal({places}).unbounded()"),
                None => format!("decimal({places})"),
                Some(Bound::Compare(op, limit)) => {
                    let method = match *op {
                        "<" => "lt",
                        "<=" => "le",
                        ">" => "gt",
                        _ => "ge",
                    };
                    let limit = self.argument(limit, Value::Int).text;
                    format!("decimal({places}).{method}({limit})")
                }
                Some(Bound::Within(range)) => {
                    format!(
                        "decimal({places}).within({})",
                        self.bounds(range, Value::Int)
                    )
                }
            },
            Scalar::Word => "word()".into(),
            Scalar::Rest => "rest()".into(),
            Scalar::OneOf { labels, base } => {
                let labels = Self::strings(labels);
                match base {
                    Some(base) => {
                        format!("one_of({labels}).as_indices_from({})", int_literal(*base))
                    }
                    None => format!("one_of({labels})"),
                }
            }
            Scalar::Layouts(packings) => {
                let items: Vec<String> = packings
                    .iter()
                    .map(|(name, packing)| {
                        format!("{{{}, {}}}", quoted(name), packing_text(*packing))
                    })
                    .collect();
                format!("layouts({})", braced(&items))
            }
            Scalar::Named(def) if wanted => format!("ty({}).scalar()", self.names[*def]),
            Scalar::Named(def) => format!("ty({})", self.names[*def]),
        }
    }

    fn leaf(&mut self, leaf: &Leaf) -> String {
        match leaf {
            Leaf::Scalar(scalar) => self.scalar(scalar, false),
            Leaf::Matrix {
                rows,
                columns,
                cell,
                layout,
            } => {
                let rows = self.argument(rows, Value::Int).text;
                let columns = self.argument(columns, Value::Int).text;
                let cell = self.scalar(cell, true);
                let layout = match layout {
                    MatrixLayout::Rows => String::new(),
                    MatrixLayout::Strict => ".strict()".into(),
                    MatrixLayout::Wrapped => ".wrapped()".into(),
                    MatrixLayout::Layout(path) => format!(".layout({})", self.render(path).text),
                };
                format!("matrix({rows}, {columns}, {cell}){layout}")
            }
            Leaf::Raw => "raw()".into(),
            Leaf::Chars { alphabet, base } => {
                let reader = match alphabet {
                    Some(alphabet) => format!("chars_of({})", quoted(alphabet)),
                    None => "chars()".into(),
                };
                match base {
                    Some(base) => format!("{reader}.as_indices_from({})", int_literal(*base)),
                    None => reader,
                }
            }
            Leaf::Named(def) => format!("ty({})", self.names[*def]),
        }
    }

    /// `pattern(..)` for a pattern, or a string for plain text where
    /// `plain` allows it.
    fn pattern(&mut self, pattern: &Pattern, plain: bool) -> Arg {
        let mut text = String::new();
        let mut arguments = Vec::new();
        for piece in &pattern.pieces {
            match piece {
                Piece::Text(literal) => {
                    text.push_str(&literal.replace('{', "{{").replace('}', "}}"));
                }
                Piece::Capture(def) => {
                    text.push_str("{}");
                    arguments.push(self.names[*def].clone());
                }
                Piece::Discard(scalar) => {
                    text.push_str("{}");
                    let scalar = self.scalar(scalar, true);
                    arguments.push(format!("discard_capture({scalar})"));
                }
            }
        }
        if plain && arguments.is_empty() {
            let literal: String = pattern
                .pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.as_str(),
                    _ => "",
                })
                .collect();
            return Arg::fixed(quoted(&literal));
        }
        let mut parts = vec![quoted(&text)];
        parts.extend(arguments);
        Arg::movable(format!("pattern({})", parts.join(", ")))
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Format(name) => self.simple("", "format", vec![Arg::fixed(quoted(name))]),
            Event::Comment(prefixes) => {
                self.simple("", "comment", vec![Arg::fixed(Self::strings(prefixes))]);
            }
            Event::Stop(text) => self.simple("", "stop", vec![Arg::fixed(quoted(text))]),
            Event::IgnoreBlankLines => self.simple("", "ignore_blank_lines", Vec::new()),
            Event::Separators(text) => {
                self.simple("", "separators", vec![Arg::fixed(quoted(text))]);
            }
            Event::Param {
                def,
                scalar,
                default,
            } => {
                let name = Arg::fixed(quoted(&self.program.definitions[*def].name));
                let value = self.program.definitions[*def].value;
                let scalar = Arg::movable(self.scalar(scalar, true));
                let head = self.head_of(Some(*def));
                match default {
                    Some(default) => {
                        let default = self.argument(default, value);
                        self.simple(&head, "param_or", vec![name, scalar, default]);
                    }
                    None => self.simple(&head, "param", vec![name, scalar]),
                }
            }
            Event::Field(target) => {
                let receiver = self.parameter();
                let first = match target {
                    Some(def) => format!(
                        "{receiver}.field({})",
                        quoted(&self.program.definitions[*def].name)
                    ),
                    None => format!("{receiver}.discard()"),
                };
                self.context().chain = Some(Chain {
                    calls: vec![first],
                    target: *target,
                    discard: target.is_none(),
                });
            }
            Event::Type(def) => {
                let name = quoted(&self.program.definitions[*def].name);
                let receiver = self.parameter();
                self.open_read(
                    Closing {
                        calls: Vec::new(),
                        method: format!("{receiver}.define_type"),
                        arguments: vec![Arg::fixed(name)],
                        bind: Some(Bind::Var(*def)),
                        pair: false,
                    },
                    Some(*def),
                    true,
                );
            }
            Event::Prefix(prefix) => self.prefix(prefix),
            Event::Finish(finish) => self.finish_chain(finish),
            Event::Else(def) => {
                self.close();
                self.open_read_arm(*def);
            }
            Event::Compute { def, expr, typed } => {
                let name = Arg::fixed(quoted(&self.program.definitions[*def].name));
                let value = self.argument(expr, Value::Dyn);
                let receiver = self.parameter();
                let method = match typed {
                    None => "compute".to_owned(),
                    Some((depth, maybe)) => {
                        let depth = depth.map_or_else(|| "dynamic_depth".into(), |d| d.to_string());
                        let presence = if *maybe { "Maybe" } else { "Required" };
                        let template = if receiver == "b" { "" } else { "template " };
                        format!("{template}compute_as<{depth}, Presence::{presence}>")
                    }
                };
                let head = self.head_of(Some(*def));
                self.simple(&head, &method, vec![name, value]);
            }
            Event::Let { def, expr } => {
                let name = Arg::fixed(quoted(&self.program.definitions[*def].name));
                let value = self.argument(expr, Value::Dyn);
                let head = self.head_of(Some(*def));
                self.simple(&head, "let", vec![name, value]);
            }
            Event::Check {
                condition,
                at,
                message,
            } => {
                let condition = self.argument(condition, Value::Bool);
                let message = Arg::fixed(quoted(message));
                match at {
                    Some(at) => {
                        let at = Arg::movable(self.render(at).text);
                        self.simple("", "check_at", vec![condition, at, message]);
                    }
                    None => self.simple("", "check", vec![condition, message]),
                }
            }
            Event::Expect(text) => self.simple("", "expect", vec![Arg::fixed(quoted(text))]),
            Event::SkipBlankLines => self.simple("", "skip_blank_lines", Vec::new()),
            Event::Capture { def, scalar } => {
                let name = Arg::fixed(quoted(&self.program.definitions[*def].name));
                let scalar = Arg::movable(self.scalar(scalar, true));
                let head = self.head_of(Some(*def));
                self.simple(&head, "capture", vec![name, scalar]);
            }
            Event::Line(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple("", "line", vec![pattern]);
            }
            Event::LineOf(text) => self.simple("", "line_of", vec![Arg::fixed(quoted(text))]),
            Event::SetPattern(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple("", "pattern", vec![pattern]);
            }
            Event::LineBlock => {
                let receiver = self.parameter();
                self.open_block(
                    's',
                    Closing {
                        calls: Vec::new(),
                        method: format!("{receiver}.line_block"),
                        arguments: Vec::new(),
                        bind: None,
                        pair: false,
                    },
                );
            }
            Event::Sections { until, skip_other } => {
                let until = match until {
                    Some(pattern) => format!("until({})", self.pattern(pattern, true).text),
                    None => "eof()".into(),
                };
                let receiver = self.parameter();
                let mut calls = vec![format!("{receiver}.sections({until})")];
                if *skip_other {
                    calls.push(".skip_other()".into());
                }
                self.open_block(
                    'a',
                    Closing {
                        calls,
                        method: ".arms".into(),
                        arguments: Vec::new(),
                        bind: None,
                        pair: false,
                    },
                );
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
                let receiver = self.parameter();
                self.open_block(
                    's',
                    Closing {
                        calls: Vec::new(),
                        method: format!("{receiver}.{method}"),
                        arguments: vec![Arg::fixed(quoted(tag))],
                        bind: None,
                        pair: false,
                    },
                );
            }
            Event::Instances(count) => {
                let count = count.as_ref().map(|count| self.argument(count, Value::Int));
                self.open_block(
                    'i',
                    Closing {
                        calls: Vec::new(),
                        method: "b.instances".into(),
                        arguments: Vec::new(),
                        bind: None,
                        pair: false,
                    },
                );
                if let Some(count) = count {
                    self.simple("", "count", vec![count]);
                }
            }
            Event::Key(path) => {
                let path = Arg::movable(self.render(path).text);
                self.simple("", "key", vec![path]);
            }
            Event::End => self.close(),
        }
    }

    fn prefix(&mut self, prefix: &Prefix) {
        let call = match prefix {
            Prefix::Each(count) => format!(".each({})", self.argument(count, Value::Int).text),
            Prefix::EachAs(count, index) => {
                let count = self.argument(count, Value::Int);
                let chain = self.context().chain.take().expect("a chain");
                let name = self.temporary("r");
                let callee = format!("{}.each_as", chain.calls.concat());
                if self.names[*index].is_empty() {
                    self.statement(
                        &format!("auto {name} = "),
                        &callee,
                        vec![count],
                        None,
                        ".first;",
                    );
                } else {
                    let head = format!("auto [{name}, {}] = ", self.names[*index]);
                    self.statement(&head, &callee, vec![count], None, ";");
                }
                self.context().chain = Some(Chain {
                    calls: vec![name],
                    ..chain
                });
                return;
            }
            Prefix::Count(range) => format!(".count({})", self.bounds(range, Value::Int)),
            Prefix::Open => ".open()".into(),
            Prefix::UntilBlank => ".until_blank()".into(),
            Prefix::UntilBlankOrEof => ".until_blank_or_eof()".into(),
            Prefix::UntilString(text) => format!(".until({})", quoted(text)),
            Prefix::UntilNumber(value) => format!(".until_number({})", int_literal(*value)),
            Prefix::UntilBigInt(digits) => format!(".until_bigint({})", quoted(digits)),
            Prefix::Line => ".line()".into(),
        };
        if let Some(chain) = &mut self.context().chain {
            chain.calls.push(call);
        }
    }

    /// Whether the current lambda's value is the reader chain it finishes.
    fn in_read(&self) -> bool {
        matches!(self.top().kind, Kind::Read)
    }

    /// The value of a reader chain that finishes in the current context.
    fn finish_chain(&mut self, finish: &Finish) {
        let chain = self.context().chain.take().expect("a chain");
        let in_read = self.in_read();
        match finish {
            Finish::Read(leaf) => {
                let leaf = Arg::movable(self.leaf(leaf));
                let callee = format!("{}.read", chain.calls.concat());
                if in_read {
                    self.statement("return ", &callee, vec![leaf], None, ";");
                    self.context().value = Some(chain.target.map_or(Bind::Skip, Bind::Var));
                } else {
                    let head = self.head_of(chain.target);
                    self.statement(&head, &callee, vec![leaf], None, ";");
                }
            }
            Finish::If(condition) => {
                let condition = self.argument(condition, Value::Bool).text;
                let column = self.column();
                let parameter = self.parameter();
                self.contexts.push(Context {
                    kind: Kind::If(Box::new(IfArms {
                        calls: chain.calls,
                        condition,
                        arms: Vec::new(),
                    })),
                    id: usize::MAX,
                    column,
                    lines: Vec::new(),
                    parameter,
                    closing: None,
                    chain: None,
                    value: None,
                    handle_only: false,
                    helper: None,
                });
                self.open_read_arm(chain.target);
            }
            _ => {
                let (letter, method, arguments) = match finish {
                    Finish::Block => ('s', ".block", Vec::new()),
                    Finish::Pattern => ('s', ".pattern", Vec::new()),
                    Finish::Choice => ('c', ".choice", Vec::new()),
                    Finish::Keyed { count, by, base } => {
                        let count = self.argument(count, Value::Int);
                        let arguments = vec![
                            count,
                            Arg::fixed(quoted(by)),
                            Arg::fixed(int_literal(*base)),
                        ];
                        ('s', ".keyed", arguments)
                    }
                    Finish::Read(_) | Finish::If(_) => unreachable!("handled above"),
                };
                let id = self.next_closure;
                let pair = !chain.discard;
                let bind = self.pair_bind(id, pair, chain.target);
                self.open_block(
                    letter,
                    Closing {
                        calls: chain.calls,
                        method: method.into(),
                        arguments,
                        bind: Some(bind),
                        pair: pair && !self.exports[id].is_empty(),
                    },
                );
                if matches!(finish, Finish::Block) && pair {
                    self.extract(chain.target);
                }
            }
        }
    }

    /// The value of a call that gives a handle of `target`, when `pair`,
    /// and what lambda `id` returns.
    fn pair_bind(&self, id: usize, pair: bool, target: Option<DefId>) -> Bind {
        let exports = self.exports_bind(id);
        let handle = target.map_or(Bind::Skip, Bind::Var);
        match (pair, exports) {
            (false, exports) => exports.unwrap_or(Bind::Skip),
            (true, None) => handle,
            (true, Some(exports)) => Bind::Tuple(vec![handle, exports]),
        }
    }

    fn exports_bind(&self, id: usize) -> Option<Bind> {
        let exports = &self.exports[id];
        match exports.len() {
            0 => None,
            1 => Some(Bind::Var(exports[0])),
            _ => Some(Bind::Tuple(
                exports.iter().map(|def| Bind::Var(*def)).collect(),
            )),
        }
    }

    /// Open a lambda of statements, whose call `closing` describes.
    fn open_block(&mut self, letter: char, mut closing: Closing) {
        let id = self.next_closure;
        if closing.bind.is_none() {
            closing.bind = Some(self.exports_bind(id).unwrap_or(Bind::Skip));
        }
        self.open(Kind::Block, letter, closing);
    }

    fn open(&mut self, kind: Kind, letter: char, closing: Closing) {
        let id = self.next_closure;
        self.next_closure += 1;
        let parameter = self.parameter_for(letter);
        let column = self.column() + TAB;
        self.contexts.push(Context {
            kind,
            id,
            column,
            lines: Vec::new(),
            parameter,
            closing: Some(closing),
            chain: None,
            value: None,
            handle_only: false,
            helper: None,
        });
    }

    /// Open a lambda whose value is a reader chain on its parameter.
    fn open_read(&mut self, closing: Closing, target: Option<DefId>, handle_only: bool) {
        self.open(Kind::Read, 'r', closing);
        let parameter = self.parameter();
        let context = self.context();
        context.handle_only = handle_only;
        context.chain = Some(Chain {
            calls: vec![parameter],
            target,
            discard: false,
        });
    }

    /// Open an arm of the `if_` on top.
    fn open_read_arm(&mut self, target: Option<DefId>) {
        let closing = Closing {
            calls: Vec::new(),
            method: String::new(),
            arguments: Vec::new(),
            bind: None,
            pair: false,
        };
        self.open_read(closing, target, false);
    }

    fn arm(&mut self, def: DefId, labels: &[String], modifier: &Modifier, payload: &Payload) {
        let name = &self.program.definitions[def].name;
        let discard = name == "_";
        let labels = Self::strings(labels);
        let receiver = self.parameter();
        let mut calls = vec![if discard {
            format!("{receiver}.discard({labels})")
        } else {
            format!("{receiver}.arm({}, {labels})", quoted(name))
        }];
        match modifier {
            Modifier::None => {}
            Modifier::Optional => calls.push(".optional()".into()),
            Modifier::Many => calls.push(".many()".into()),
            Modifier::RequiredWhen(condition) => {
                let condition = self.argument(condition, Value::Bool).text;
                calls.push(format!(".required_when({condition})"));
            }
        }
        let target = (!discard).then_some(def);
        let value = self.program.definitions[def].value;
        let mut payload = payload;
        loop {
            match payload {
                Payload::Read(leaf) => {
                    let leaf = Arg::movable(self.leaf(leaf));
                    let head = self.head_of(target);
                    let callee = format!("{}.read", calls.concat());
                    self.statement(&head, &callee, vec![leaf], None, ";");
                }
                Payload::ReadOr(scalar, default) => {
                    let scalar = Arg::movable(self.scalar(scalar, true));
                    let default = self.argument(default, value);
                    let head = self.head_of(target);
                    let callee = format!("{}.read_or", calls.concat());
                    self.statement(&head, &callee, vec![scalar, default], None, ";");
                }
                Payload::Block => {
                    let id = self.next_closure;
                    let bind = self.pair_bind(id, !discard, target);
                    self.open_block(
                        's',
                        Closing {
                            calls,
                            method: ".block".into(),
                            arguments: Vec::new(),
                            bind: Some(bind),
                            pair: !discard && !self.exports[id].is_empty(),
                        },
                    );
                }
                Payload::After | Payload::Inline => {
                    let method = match payload {
                        Payload::After => ".after",
                        _ => ".inline_",
                    };
                    self.open_read(
                        Closing {
                            calls,
                            method: method.into(),
                            arguments: Vec::new(),
                            bind: None,
                            pair: false,
                        },
                        target,
                        false,
                    );
                }
                Payload::Keyed {
                    low,
                    high,
                    payload: inner,
                } => {
                    let low = self.argument(low, Value::Int).text;
                    let high = self.argument(high, Value::Int).text;
                    calls.push(format!(".keyed({low}, {high})"));
                    payload = inner;
                    continue;
                }
            }
            break;
        }
    }

    /// Close the innermost lambda and write it into its parent.
    fn close(&mut self) {
        let context = self.contexts.pop().expect("an open lambda");
        match context.kind {
            Kind::Read => self.close_read(context),
            Kind::If(_) => unreachable!("an if closes with its last arm"),
            Kind::Root => unreachable!("the root stays open"),
            Kind::Block => self.close_block(context),
        }
    }

    /// The parameter of a lambda, without a name if the body does not use it.
    fn lambda_parameter(kind: &str, parameter: &str, body: &[Line]) -> String {
        if body.iter().any(|line| mentions(&line.text, parameter)) {
            format!("{kind}{parameter}")
        } else {
            kind.trim_end().to_owned()
        }
    }

    /// Make the block just opened a function of its own when lambdas nest
    /// [`DEEPEST_LAMBDAS`] deep in the function that holds it and the type
    /// of its scope, that of the record of `target`, is known: compilers
    /// bound the nesting of brackets, and a scope of a known type keeps the
    /// function from being a template.
    fn extract(&mut self, target: Option<DefId>) {
        let nested = self
            .contexts
            .iter()
            .rev()
            .skip(1)
            .take_while(|context| context.helper.is_none() && !matches!(context.kind, Kind::Root))
            .count();
        if nested + 1 < DEEPEST_LAMBDAS {
            return;
        }
        let Some(target) = target else {
            return;
        };
        let scope = self.program.handles.iter().find_map(|(spec, source)| {
            let maybe = match source {
                HandleSource::Same(def) if *def == target => spec.maybe,
                HandleSource::Required(def) if *def == target => true,
                HandleSource::Maybe(def) if *def == target => false,
                _ => return None,
            };
            let presence = if maybe { "Maybe" } else { "Required" };
            Some(format!("Scope<{}, Presence::{presence}>", spec.depth?))
        });
        if let Some(scope) = scope {
            let context = self.context();
            context.helper = Some(scope);
            context.column = TAB;
        }
    }

    /// The function of a block whose lines `lines` are, which takes its
    /// scope `parameter` and the variables it uses from outside, and the
    /// call of it.
    fn helper_function(
        &mut self,
        id: usize,
        scope: &str,
        parameter: &str,
        lines: Vec<Line>,
    ) -> Line {
        self.next_helper += 1;
        let name = format!("block_{}", self.next_helper);
        let mut names: HashSet<String> = self.free[id]
            .iter()
            .map(|def| self.names[*def].clone())
            .filter(|name| !name.is_empty())
            .collect();
        names.extend(self.made.iter().cloned());
        let mut outside = free_variables(&lines, &names);
        outside.retain(|name| name != parameter);
        let mut parameters = vec![
            if lines.iter().any(|line| mentions(&line.text, parameter)) {
                format!("{scope} &{parameter}")
            } else {
                format!("{scope} & /*{parameter}*/")
            },
        ];
        parameters.extend(outside.iter().map(|name| format!("const auto &{name}")));
        let mut arguments = vec![parameter.to_owned()];
        arguments.extend(outside);
        self.helpers.extend(signature(&name, &parameters));
        let returns = lines
            .last()
            .is_some_and(|line| line.text.starts_with("return "));
        self.helpers.extend(lines);
        self.helpers.push(Line {
            column: 0,
            text: "}".into(),
        });
        self.helpers.push(Line {
            column: 0,
            text: String::new(),
        });
        let call = format!("{name}({})", arguments.join(", "));
        Line {
            column: self.column() + TAB,
            text: if returns {
                format!("return {call};")
            } else {
                format!("{call};")
            },
        }
    }

    /// A lambda of statements: it returns its exports.
    fn close_block(&mut self, mut context: Context) {
        let exports = self.exports[context.id].clone();
        let names: Vec<String> = exports.iter().map(|def| self.names[*def].clone()).collect();
        if !names.is_empty() {
            // The return statement is laid out where the body is.
            self.contexts.push(Context {
                lines: Vec::new(),
                closing: None,
                chain: None,
                value: None,
                kind: Kind::Block,
                id: usize::MAX,
                column: context.column,
                parameter: String::new(),
                handle_only: false,
                helper: None,
            });
            if names.len() == 1 {
                self.line(format!("return {};", names[0]));
            } else {
                let arguments = names.into_iter().map(Arg::fixed).collect();
                self.statement("return ", "std::tuple", arguments, None, ";");
            }
            let returned = self.contexts.pop().expect("the return").lines;
            context.lines.extend(returned);
        }
        let closing = context.closing.expect("a lambda has its call");
        let lines = match &context.helper {
            Some(scope) => {
                let call =
                    self.helper_function(context.id, scope, &context.parameter, context.lines);
                vec![call]
            }
            None => context.lines,
        };
        let parameter = Self::lambda_parameter("auto &", &context.parameter, &lines);
        self.write_call(closing, &parameter, lines, None);
    }

    /// Write the call that a lambda ends, with the lambda's body: as a
    /// statement of the parent that takes its value apart, or as the value
    /// that a `Read` lambda returns.
    fn write_call(
        &mut self,
        closing: Closing,
        parameter: &str,
        body: Vec<Line>,
        value: Option<Bind>,
    ) {
        let Closing {
            calls,
            method,
            arguments,
            bind,
            pair,
        } = closing;
        let bind = bind.or(value).unwrap_or(Bind::Skip);
        let lambda = Lambda::new(parameter, body);
        let callee = format!("{}{method}", calls.concat());
        self.call_value(&callee, arguments, Some(lambda), bind, pair);
    }

    /// A call whose value `bind` takes apart, in the current context: a
    /// statement, or the `return` of a `Read` lambda, which also records
    /// the value.
    fn call_value(
        &mut self,
        callee: &str,
        arguments: Vec<Arg>,
        lambda: Option<Lambda>,
        bind: Bind,
        pair: bool,
    ) {
        if self.in_read() {
            let handle_only = self.top().handle_only;
            let (suffix, bind) = match (&bind, handle_only && pair) {
                (Bind::Tuple(items), true) => (".first;", items[0].clone()),
                _ => (";", bind),
            };
            self.statement("return ", callee, arguments, lambda, suffix);
            self.context().value = Some(bind);
            return;
        }
        if unnamed(&bind, &self.names) {
            self.statement("", callee, arguments, lambda, ";");
            return;
        }
        match &bind {
            Bind::Var(def) => {
                let name = self.names[*def].clone();
                // A name that the lambda declares again would shadow the
                // variable, which is in scope in its own initializer.
                if lambda
                    .as_ref()
                    .is_some_and(|lambda| declares(lambda, &name))
                {
                    let temporary = self.temporary("t");
                    let head = format!("auto {temporary} = ");
                    self.statement(&head, callee, arguments, lambda, ";");
                    self.line(format!("auto {name} = {temporary};"));
                } else {
                    let head = format!("auto {name} = ");
                    self.statement(&head, callee, arguments, lambda, ";");
                }
            }
            Bind::Tuple(_) if structured(&bind, &self.names) => {
                let mut nested = Vec::new();
                // A name that the lambda declares again would shadow the
                // binding, which is in scope in its own initializer.
                // A long binding goes through a temporary, which keeps it
                // out of the call's layout.
                let long = accessors(&bind, &self.names)
                    .iter()
                    .map(|(name, _)| name.len() + 2)
                    .sum::<usize>()
                    > LINE_WIDTH / 2;
                let shadowed = long
                    || lambda.as_ref().is_some_and(|lambda| {
                        accessors(&bind, &self.names)
                            .iter()
                            .any(|(name, _)| declares(lambda, name))
                    });
                if shadowed {
                    let name = self.temporary("t");
                    self.statement(&format!("auto {name} = "), callee, arguments, lambda, ";");
                    nested.push((name, bind.clone()));
                } else {
                    let names = self.binding(&bind, &mut nested);
                    let head = format!("auto [{}] = ", names.join(", "));
                    self.statement(&head, callee, arguments, lambda, ";");
                }
                let mut at = 0;
                while let Some((name, inner)) = nested.get(at).cloned() {
                    at += 1;
                    let names = self.binding(&inner, &mut nested);
                    self.destructure(&names, &name);
                }
            }
            _ => {
                let name = self.temporary("t");
                self.statement(&format!("auto {name} = "), callee, arguments, lambda, ";");
                for (variable, path) in accessors(&bind, &self.names) {
                    let mut access = name.clone();
                    for index in path {
                        access = format!("std::get<{index}>({access})");
                    }
                    self.assign(&variable, Arg::fixed(access));
                }
            }
        }
    }

    /// `auto [names] = source;`, laid out as clang-format lays it out.
    fn destructure(&mut self, names: &[String], source: &str) {
        let column = self.column();
        let list = names.join(", ");
        let one_line = format!("auto [{list}] = {source};");
        let head = format!("auto [{list}] =");
        if fits(column, &one_line) {
            self.line(one_line);
        } else if fits(column, &head) && fits(column + super::CONTINUATION, source) {
            self.line(head);
            self.context().lines.push(Line {
                column: column + super::CONTINUATION,
                text: format!("{source};"),
            });
        } else {
            let align = column + "auto [".len();
            let tail = format!("] = {source};");
            match super::layout::pack(align, align, names, &tail) {
                Some(packed) => {
                    let mut packed = packed.into_iter();
                    let first = packed.next().unwrap_or_default();
                    self.line(format!("auto [{first}"));
                    for text in packed {
                        self.context().lines.push(Line {
                            column: align,
                            text,
                        });
                    }
                }
                None => self.verbatim(one_line),
            }
        }
    }

    /// The names of the structured binding `[a, t1, b]` of `bind`, with a
    /// temporary for each nested tuple pushed onto `nested`.
    fn binding(&mut self, bind: &Bind, nested: &mut Vec<(String, Bind)>) -> Vec<String> {
        let Bind::Tuple(items) = bind else {
            unreachable!("only tuples are taken apart")
        };
        let mut names = Vec::new();
        for item in items {
            match item {
                Bind::Var(def) => names.push(self.names[*def].clone()),
                _ => {
                    let name = self.temporary("t");
                    nested.push((name.clone(), item.clone()));
                    names.push(name);
                }
            }
        }
        names
    }

    /// A lambda whose value is a reader chain.
    fn close_read(&mut self, context: Context) {
        let value = context.value.clone().unwrap_or(Bind::Skip);
        let parameter = Self::lambda_parameter("auto ", &context.parameter, &context.lines);
        if let Kind::If(arms) = &mut self.context().kind {
            arms.arms
                .push((Lambda::new(&parameter, context.lines), value));
            if arms.arms.len() == 2 {
                let context = self.contexts.pop().expect("the if");
                self.close_if(context);
            }
            return;
        }
        let closing = context.closing.expect("a lambda has its call");
        self.write_call(closing, &parameter, context.lines, Some(value));
    }

    /// `auto name = lambda;`.
    fn lambda_variable(&mut self, name: &str, lambda: Lambda) {
        let head = format!("auto {name} = ");
        if let Some(joined) = &lambda.joined
            && fits(self.column(), &format!("{head}{joined};"))
        {
            self.line(format!("{head}{joined};"));
            return;
        }
        self.line(format!("{head}{} {{", lambda.introducer));
        self.context().lines.extend(lambda.body);
        self.line("};".into());
    }

    /// Write `receiver.if_(condition, a, b)` once both arms are known, with
    /// the arms as lambda variables before it.
    fn close_if(&mut self, context: Context) {
        let Kind::If(arms) = context.kind else {
            unreachable!("an if context");
        };
        let IfArms {
            calls,
            condition,
            arms,
        } = *arms;
        let mut values = Vec::new();
        let mut arguments = vec![Arg::movable(condition)];
        for (lambda, value) in arms {
            let name = self.temporary("f");
            self.lambda_variable(&name, lambda);
            arguments.push(Arg::fixed(name));
            values.push(value);
        }
        let callee = format!("{}.if_", calls.concat());
        self.call_value(&callee, arguments, None, Bind::Tuple(values), true);
    }

    fn finish(self) -> String {
        let mut writer = self;
        let program = writer.program;
        let handle_names = std::mem::take(&mut writer.handle_names);
        let mut fields = Vec::new();
        let mut members = Vec::new();
        for ((spec, source), name) in program.handles.iter().zip(&handle_names) {
            let member = format!("  {} {name};", handle_type(spec, false));
            members.push(if fits(0, &member) {
                member
            } else {
                format!("  {}\n      {name};", handle_type(spec, false))
            });
            let source = match source {
                HandleSource::Same(def)
                | HandleSource::Required(def)
                | HandleSource::Maybe(def)
                    if writer.declared[*def] != Declared::No =>
                {
                    &HandleSource::Declared
                }
                source => source,
            };
            let value = match source {
                HandleSource::Same(def) => writer.names[*def].clone(),
                HandleSource::Required(def) => format!("b.required({})", writer.names[*def]),
                HandleSource::Maybe(def) => format!("{}.maybe()", writer.names[*def]),
                HandleSource::Declared => format!(
                    "{}({})",
                    handle_type(spec, false),
                    quoted(&spec.path.join("."))
                ),
            };
            let field = format!(".{name} = {value},");
            if fits(3 * TAB, &field) {
                fields.push(field);
            } else {
                let temporary = writer.temporary("h");
                writer.assign(&temporary, Arg::fixed(value));
                fields.push(format!(".{name} = {temporary},"));
            }
        }
        if fields.is_empty() {
            writer.line("return {std::move(b), Handles{}};".into());
        } else {
            writer.line("Handles handles{".into());
            for field in fields {
                writer.context().lines.push(Line {
                    column: 3 * TAB,
                    text: field,
                });
            }
            writer.line("};".into());
            writer.line("return {std::move(b), handles};".into());
        }
        let root = writer.contexts.pop().expect("the root");
        let mut body = String::new();
        for line in &root.lines {
            if !line.text.is_empty() {
                body.push_str(&" ".repeat(line.column));
                body.push_str(&line.text);
            }
            body.push('\n');
        }
        let structure = if members.is_empty() {
            "struct Handles {};\n".to_owned()
        } else {
            format!("struct Handles {{\n{}\n}};\n", members.join("\n"))
        };
        let (begin, end) = if writer.near_std_number {
            // A builder prints each literal as the spec writes it, so a
            // literal near a constant of `std::numbers` stays a literal.
            (
                "// NOLINTBEGIN(modernize-use-std-numbers)\n",
                "// NOLINTEND(modernize-use-std-numbers)\n",
            )
        } else {
            ("", "")
        };
        let views = body.contains("\"sv");
        let literals = if views {
            "using namespace std::string_view_literals;\n"
        } else {
            ""
        };
        let mut helpers = String::new();
        for line in &writer.helpers {
            if !line.text.is_empty() {
                helpers.push_str(&" ".repeat(line.column));
                helpers.push_str(&line.text);
            }
            helpers.push('\n');
        }
        let code = format!(
            "namespace {{\n\nusing namespace iris::build;\n{literals}\n{structure}\n{helpers}{begin}\
             std::pair<SpecBuilder, Handles> builder() {{\n{body}}}\n{end}\n}} // namespace\n\n\
             int main() {{\n  try {{\n    std::cout << builder().first.source();\n  }} catch \
             (const std::exception &error) {{\n    std::cerr << error.what() << '\\n';\n    \
             return 1;\n  }}\n  return 0;\n}}\n"
        );
        let mut text = String::from("#include <iris/build.hpp>\n\n");
        for header in standard_headers(&code) {
            text.push_str(&format!("#include <{header}>\n"));
        }
        text.push('\n');
        text.push_str(&code);
        text
    }
}

/// The lines of a lambda's one statement `body` at `column`: one line, or
/// a `return` of a call laid out as clang-format lays it out. The call's
/// arguments may use the lambda's parameter, so none moves into an `auto`,
/// and a chain of calls takes no layout in which clang-format might break
/// before a dot.
fn body_lines(body: &str, column: usize) -> Option<Vec<Line>> {
    if fits(column, body) {
        return Some(vec![Line {
            column,
            text: body.to_owned(),
        }]);
    }
    let call = split_call(body.strip_prefix("return ")?.strip_suffix(';')?)?;
    let lambda = match call.lambda {
        Some((parameter, body)) => Some(Lambda::new(&parameter, body_lines(&body, column + TAB)?)),
        None => None,
    };
    let statement = Statement {
        head: "return ",
        callee: &call.callee,
        lambda: lambda.as_ref(),
        suffix: ";",
        column,
    };
    let (shape, lines) = statement.layout(&call.arguments)?;
    if chain_calls(&call.callee).len() > 1 && !matches!(shape, Shape::OneLine | Shape::Expanded) {
        // clang-format breaks a chain before a dot sooner than after a
        // bracket, but sooner still in a trailing lambda.
        return statement.expanded_only(&call.arguments);
    }
    let splits = shape.breaks_after_bracket() && call.arguments.iter().any(Arg::splittable);
    (!splits).then_some(lines)
}

/// The first line of the function `name`, as clang-format lays it out: its
/// parameters packed and aligned after the bracket, or else packed on lines
/// of their own after it.
fn signature(name: &str, parameters: &[String]) -> Vec<Line> {
    let open = format!("auto {name}(");
    let line = |column, text| Line { column, text };
    if let Some(packed) = super::layout::pack(open.len(), open.len(), parameters, ") {") {
        let mut packed = packed.into_iter();
        let first = format!("{open}{}", packed.next().unwrap_or_default());
        let mut lines = vec![line(0, first)];
        lines.extend(packed.map(|text| line(open.len(), text)));
        return lines;
    }
    let column = super::CONTINUATION;
    let packed = super::layout::pack(column, column, parameters, ") {")
        .unwrap_or_else(|| vec![format!("{}) {{", parameters.join(", "))]);
    let mut lines = vec![line(0, open)];
    lines.extend(packed.into_iter().map(|text| line(column, text)));
    lines
}

/// Lines without the inner `// clang-format` markers, which would end an
/// outer `off` early.
fn strip_markers(lines: Vec<Line>) -> Vec<Line> {
    let last = lines.len().saturating_sub(1);
    lines
        .into_iter()
        .enumerate()
        .filter(|(at, line)| {
            *at == 0
                || *at == last
                || !matches!(
                    line.text.as_str(),
                    "// clang-format off" | "// clang-format on"
                )
        })
        .map(|(_, line)| line)
        .collect()
}

/// The calls of a callee: its receiver with its first call, then each
/// further call, split at the dots outside brackets and strings.
fn chain_calls(callee: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let mut depth = 0usize;
    let mut string = false;
    let mut escaped = false;
    let mut start = 0;
    let mut seen_call = false;
    for (at, character) in callee.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 && character == ')' {
                    seen_call = true;
                }
            }
            '.' if depth == 0 && seen_call => {
                calls.push(callee[start..at].to_owned());
                start = at;
            }
            _ => {}
        }
    }
    calls.push(callee[start..].to_owned());
    calls
}

/// A call taken apart: `callee(arguments, [&](parameter) { body })`.
struct Call {
    callee: String,
    arguments: Vec<Arg>,
    /// The parameter and the one statement of a lambda that ends the
    /// arguments.
    lambda: Option<(String, String)>,
}

/// Each top-level item of `text`, split at the commas outside brackets and
/// strings, or None if its brackets do not balance.
pub(super) fn items(text: &str) -> Option<Vec<&str>> {
    let mut items = Vec::new();
    let (mut depth, mut start, mut string, mut escaped) = (0_usize, 0, false, false);
    for (at, character) in text.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                items.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    if depth != 0 || string {
        return None;
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        items.push(last);
    }
    Some(items)
}

/// The parameter and the one statement of `[&](parameter) { statement }`.
fn lambda_parts(text: &str) -> Option<(String, String)> {
    let rest = text.strip_prefix("[&](")?;
    let close = rest.find(')')?;
    let parameter = &rest[..close];
    let body = rest[close + 1..].strip_prefix(" { ")?.strip_suffix(" }")?;
    // One `return` statement, which may hold lambdas of its own.
    let statement = body.strip_prefix("return ")?.strip_suffix(';')?;
    let one = items(statement)?
        .iter()
        .all(|item| top_level(item).all(|c| c != ';'));
    one.then(|| (parameter.to_owned(), body.to_owned()))
}

/// The characters of `text` outside brackets and strings.
fn top_level(text: &str) -> impl Iterator<Item = char> + '_ {
    let (mut depth, mut string, mut escaped) = (0_usize, false, false);
    text.chars().filter(move |&character| {
        let outside = depth == 0 && !string && !escaped;
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        outside && !matches!(character, '"' | '(' | '[' | '{')
    })
}

/// `value` taken apart when it is one call, such as `over(xs).all(...)`,
/// whose arguments hold no lambda but at the end.
fn split_call(value: &str) -> Option<Call> {
    let inner = value.strip_suffix(')')?;
    // The callee is the text before the last call's `(`, which closes at
    // the end.
    let mut depth = 0usize;
    let mut open = None;
    let mut string = false;
    let mut escaped = false;
    let mut plain = true;
    for (at, character) in inner.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' => {
                if depth == 0 {
                    open = Some(at);
                }
                depth += 1;
            }
            '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            // Outside brackets, a callee holds names, dots and scopes alone.
            _ if depth == 0 => {
                plain &= character.is_ascii_alphanumeric() || "_.:<>".contains(character);
            }
            _ => {}
        }
    }
    let open = open?;
    let callee = &inner[..open];
    let starts_with_name = callee
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !plain || !starts_with_name || depth != 1 || string {
        return None;
    }
    let mut texts = items(&inner[open + 1..])?;
    let lambda = match texts.last() {
        Some(last) if last.starts_with("[&]") => {
            let parts = lambda_parts(last)?;
            texts.pop();
            Some(parts)
        }
        _ => None,
    };
    if texts.iter().any(|text| text.starts_with("[&]")) {
        return None;
    }
    Some(Call {
        callee: callee.to_owned(),
        arguments: texts.into_iter().map(argument).collect(),
        lambda,
    })
}

/// An argument from its text: a literal, a name or a braced list stays.
fn argument(text: &str) -> Arg {
    let fixed = text.starts_with(['"', '{'])
        || text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-');
    if fixed {
        Arg::fixed(text.to_owned())
    } else {
        Arg::movable(text.to_owned())
    }
}
