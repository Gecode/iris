//! The Rust builder backend: a program that calls `gecode_iris::build`.
//!
//! The output is what rustfmt writes, without rustfmt: every statement
//! keeps within rustfmt's widths for lines, calls and chains, and a part
//! that would not goes into a `let` first. The events are walked with a
//! loop and a stack of open closures, so nothing recurses with the spec.
use super::expr::{Operand, Renderer, int_literal};
use super::names::Identifiers;
use super::scan::{API, body_has_math_constant, imports};
use super::{declared, handle_type, quoted};
use crate::program::{
    Bound, BranchKind, DefId, DefKind, Event, Expr, Finish, HandleSource, Leaf, MatrixLayout,
    Modifier, Packing, Pattern, Payload, Piece, Prefix, Program, Range, Scalar, Value,
};

/// rustfmt's `max_width`.
const LINE_WIDTH: usize = 100;
/// The most nested closures that rustc's default `recursion_limit` of 128
/// instantiates, with room for the calls around them.
const DEEPEST_DEFAULT_RECURSION: usize = 100;
/// rustfmt's `fn_call_width` and `chain_width`.
const CALL_WIDTH: usize = 60;
/// The longest binder name that a comprehension's closure keeps.
const WIDEST_BINDER: usize = 8;
/// rustfmt's `struct_lit_width`.
const STRUCT_WIDTH: usize = 18;
/// rustfmt's `short_array_element_width_threshold`.
const SHORT_ITEM: usize = 10;
const TAB: usize = 4;
/// The narrowest width an expression gets, however deep its block.
const NARROWEST: usize = 24;

/// The variables of the program itself.
const OWN: &[&str] = &["a", "b", "c", "handles", "i", "r", "s"];

/// What an event does to the stack of open closures.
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

/// The definitions an event binds to variables where it is.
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

/// The deepest closure whose definitions a program returns to `builder`
/// only to make handles of them. Deeper ones are declared by path, so
/// nested blocks do not return ever longer tuples.
const DEEPEST_RETURNED: usize = 8;

/// For each closure, in the order they open, the variables it returns:
/// those defined in it and used after it closes. A closure whose value is
/// a reader chain returns that, and is left out. Also, for each
/// definition, whether its handle is declared by path instead, and so
/// whether nothing uses its variable.
fn exports(program: &Program) -> (Vec<Vec<DefId>>, Vec<Declared>) {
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
    (exports, declared)
}

/// Whether a handle is declared by path rather than returned from the
/// closure that defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declared {
    No,
    /// And the closure uses the variable.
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

#[derive(Debug, Clone)]
struct Line {
    indent: usize,
    text: String,
}

/// A closure being written.
enum Kind {
    Root,
    Scope,
    Arms,
    Choice,
    /// A closure whose value is a reader chain.
    Read,
    /// The two arms of an `if_`, written when both are known.
    If(Box<IfArms>),
}

struct IfArms {
    /// The receiver and the call, `r1.if_`.
    call: String,
    condition: String,
    /// Each arm's parameter use, inline text or lines, and value.
    arms: Vec<Arm>,
}

struct Arm {
    lines: Vec<Line>,
    tail: Vec<Line>,
    value: Bind,
}

/// What surrounds a closure, written when it closes.
#[derive(Default)]
struct Closing {
    /// The receiver and calls of the statement up to the closure's
    /// parameter, the last call open: `["b.field(\"x\")", ".block("]`.
    calls: Vec<String>,
    /// The variables of the call's value; `None` takes them from the value
    /// of a `Read` closure's chain.
    pattern: Option<Bind>,
    /// Whether the call is a statement of the parent, rather than the value
    /// of a `Read` closure.
    statement: bool,
}

struct Context {
    kind: Kind,
    id: usize,
    /// The indentation of the body's lines.
    indent: usize,
    lines: Vec<Line>,
    parameter: &'static str,
    closing: Closing,
    /// The calls of a reader chain in progress, the first with its
    /// receiver, and the definition it finishes.
    chain: Option<(Vec<String>, Option<DefId>)>,
    /// The value of a `Read` closure: its last expression and what it is.
    tail: Option<(Vec<Line>, Bind)>,
}

struct Writer<'a> {
    program: &'a Program,
    names: Vec<String>,
    /// The identifier of each handle.
    handle_names: Vec<String>,
    exports: Vec<Vec<DefId>>,
    /// Definitions whose handles are declared by path.
    declared: Vec<Declared>,
    identifiers: Identifiers,
    contexts: Vec<Context>,
    next_closure: usize,
    temporaries: usize,
    equal_operands: bool,
    /// The most closures open at once.
    deepest: usize,
}

/// The builder program of `program`, whose handles have the identifiers
/// `handle_names`.
pub(crate) fn builder_program(program: &Program, handle_names: Vec<String>) -> String {
    let mut identifiers = Identifiers::default();
    for name in API.iter().chain(OWN) {
        identifiers.reserve(name);
    }
    let (exports, declared) = exports(program);
    let names = program
        .definitions
        .iter()
        .zip(&declared)
        .map(|(definition, declared)| {
            if definition.kind == DefKind::Binder && definition.name.len() > WIDEST_BINDER {
                // The text gets fresh binder names, so a long one need not
                // widen every expression that uses it.
                identifiers.fresh("x")
            } else if definition.used && *declared != Declared::Unused {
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
        identifiers,
        contexts: vec![Context {
            kind: Kind::Root,
            id: usize::MAX,
            indent: 1,
            lines: vec![Line {
                indent: 1,
                text: "let b = SpecBuilder::new();".into(),
            }],
            parameter: "b",
            closing: Closing::default(),
            chain: None,
            tail: None,
        }],
        next_closure: 0,
        temporaries: 0,
        equal_operands: false,
        deepest: 0,
    };
    for event in &program.events {
        writer.event(event);
    }
    writer.finish()
}

/// The callee and arguments of `value`, a statement `callee(arguments);`
/// that calls a function, a macro or a method of a variable, with no
/// closure among its arguments.
fn split_call(value: &str) -> Option<(&str, Vec<String>)> {
    let (callee, rest) = value.split_once('(')?;
    let inner = rest.strip_suffix(");")?;
    let simple = callee.split('.').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_!".contains(c))
    });
    if !simple || callee.matches('.').count() > 1 {
        return None;
    }
    // Split at the commas outside strings and brackets; the call must close
    // at the end.
    let mut arguments = Vec::new();
    let (mut depth, mut start, mut string, mut escaped) = (0_usize, 0, false, false);
    for (at, character) in inner.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                arguments.push(inner[start..at].trim().to_owned());
                start = at + 1;
            }
            _ => {}
        }
    }
    // A closure cannot move into a `let` of its own.
    if depth != 0 || string || inner.contains('|') {
        return None;
    }
    if !inner.trim().is_empty() {
        arguments.push(inner[start..].trim().to_owned());
    }
    Some((callee, arguments))
}

/// The opener `receiver.method(|x| ` and the body of `argument` when it
/// ends with a call whose only argument is a closure.
fn closing_closure(argument: &str) -> Option<(&str, &str)> {
    let (mut depth, mut string, mut escaped) = (0_usize, false, false);
    for (at, character) in argument.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' if depth == 0 && argument[at + 1..].starts_with('|') => {
                let parameter = argument[at + 2..].find('|')?;
                let opener = &argument[..at + 2 + parameter + "| ".len()];
                let body = argument[opener.len()..].strip_suffix(')')?;
                // The call's parenthesis must be the one that ends the
                // argument.
                return closes(body).then_some((opener, body));
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

/// Whether the brackets outside strings in `text` balance.
fn closes(text: &str) -> bool {
    let (mut depth, mut string, mut escaped) = (0_usize, false, false);
    for character in text.chars() {
        match character {
            _ if escaped => escaped = false,
            '\\' if string => escaped = true,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => match depth.checked_sub(1) {
                Some(outer) => depth = outer,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0 && !string
}

fn pattern_text(bind: &Bind, names: &[String]) -> String {
    match bind {
        Bind::Var(def) if !names[*def].is_empty() => names[*def].clone(),
        Bind::Var(_) | Bind::Skip => "_".into(),
        Bind::Tuple(items) => {
            let items: Vec<String> = items.iter().map(|item| pattern_text(item, names)).collect();
            if items.iter().all(|item| item == "_") {
                "_".into()
            } else {
                format!("({})", items.join(", "))
            }
        }
    }
}

/// The accessor of the first variable of a value, such as `.0`.
fn first(bind: &Bind) -> String {
    let mut accessor = String::new();
    let mut bind = bind;
    while let Bind::Tuple(items) = bind {
        accessor.push_str(".0");
        bind = &items[0];
    }
    accessor
}

/// The variables of a value with their accessors, such as `.1.0`.
fn accessors(bind: &Bind, names: &[String]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut pending = vec![(bind, String::new())];
    while let Some((bind, path)) = pending.pop() {
        match bind {
            Bind::Var(def) if !names[*def].is_empty() => found.push((names[*def].clone(), path)),
            Bind::Tuple(items) => {
                for (index, item) in items.iter().enumerate().rev() {
                    pending.push((item, format!("{path}.{index}")));
                }
            }
            _ => {}
        }
    }
    found
}

impl Writer<'_> {
    fn context(&mut self) -> &mut Context {
        self.contexts.last_mut().expect("the root stays")
    }

    fn indent(&self) -> usize {
        self.contexts.last().expect("the root stays").indent
    }

    fn line(&mut self, text: String) {
        let indent = self.indent();
        self.context().lines.push(Line { indent, text });
    }

    fn fits(&self, text: &str) -> bool {
        self.indent() * TAB + text.len() <= LINE_WIDTH
    }

    fn temporary(&mut self, base: &str) -> String {
        self.temporaries += 1;
        self.identifiers
            .fresh(&format!("{base}{}", self.temporaries))
    }

    /// The width an expression gets in the current block.
    fn budget(&self) -> usize {
        LINE_WIDTH
            .saturating_sub(self.indent() * TAB + 20)
            .clamp(NARROWEST, CALL_WIDTH - 10)
    }

    fn render(&mut self, expr: &Expr) -> Operand {
        let mut renderer = Renderer {
            names: &self.names,
            definitions: &self.program.definitions,
            width: self.budget(),
            equal_operands: false,
        };
        let mut hoisted = Vec::new();
        let mut temporaries = self.temporaries;
        let identifiers = &mut self.identifiers;
        let operand = renderer.render(expr, &mut |text| {
            temporaries += 1;
            let name = identifiers.fresh(&format!("e{temporaries}"));
            hoisted.push(format!("let {name} = {text};"));
            name
        });
        self.temporaries = temporaries;
        self.equal_operands |= renderer.equal_operands;
        for line in hoisted {
            self.let_line(line);
        }
        operand
    }

    /// A statement line; a `let` puts its value on the next line when only
    /// that fits.
    fn let_line(&mut self, line: String) {
        let parts = line.split_once(" = ");
        // A call has rustfmt's rules for its arguments.
        if let Some((head, value)) = parts
            && let Some((callee, arguments)) = split_call(value)
        {
            self.call(&format!("{head} = "), callee, &arguments, ";");
            return;
        }
        if self.fits(&line) {
            self.line(line);
            return;
        }
        let Some((head, value)) = parts else {
            self.line(line);
            return;
        };
        if (self.indent() + 1) * TAB + value.len() <= LINE_WIDTH {
            self.line(format!("{head} ="));
            let indent = self.indent() + 1;
            self.context().lines.push(Line {
                indent,
                text: value.to_owned(),
            });
        } else {
            self.line(line);
        }
    }

    fn argument(&mut self, expr: &Expr, want: Value) -> String {
        self.render(expr).argument(want)
    }

    /// A Rust range of ints for an Iris range.
    /// The reader function of `range` by the type of its ends, and its
    /// argument: a Rust range whose two ends have one type.
    fn range_reader(&mut self, range: &Range) -> String {
        let (function, value) = match range.value(&self.program.definitions) {
            Value::Float => ("float_range", Value::Float),
            Value::BigInt => ("bigint_range", Value::BigInt),
            _ => ("range", Value::Int),
        };
        format!("{function}({})", self.range(range, value))
    }

    /// `range` as a Rust range over `value` expressions; two ends of
    /// different types are both dynamic.
    fn range(&mut self, range: &Range, value: Value) -> String {
        let low = range.low.as_ref().map(|e| self.render(e));
        let high = range.high.as_ref().map(|e| self.render(e));
        let dynamic = low.iter().chain(&high).any(|end| end.value != value)
            && low.is_some()
            && high.is_some();
        let end = |end: &Operand| end.bound(dynamic);
        let mut low = low.as_ref().map(end).unwrap_or_default();
        let mut high = high.as_ref().map(end);
        let text = |low: &str, high: &Option<String>| match (high, range.exclusive) {
            (None, _) => format!("{low}.."),
            (Some(high), true) => format!("{low}..{high}"),
            (Some(high), false) => format!("{low}..={high}"),
        };
        if text(&low, &high).len() > CALL_WIDTH {
            low = self.narrow(low, SHORT_ITEM);
            high = high.map(|high| self.narrow(high, SHORT_ITEM));
        }
        text(&low, &high)
    }

    /// `text`, or a variable bound to it when it is wider than `room`, so
    /// that the argument list it goes into stays one line.
    fn narrow(&mut self, text: String, room: usize) -> String {
        if text.len() <= room {
            return text;
        }
        let name = self.temporary("e");
        self.let_line(format!("let {name} = {text};"));
        name
    }

    /// An array of strings, through a `let` when it is wide.
    fn strings(&mut self, strings: &[String]) -> String {
        let items: Vec<String> = strings.iter().map(|text| quoted(text)).collect();
        self.array(items)
    }

    fn array(&mut self, items: Vec<String>) -> String {
        let one_line = format!("&[{}]", items.join(", "));
        if one_line.len() <= self.budget() {
            return one_line;
        }
        let name = self.temporary("e");
        // rustfmt keeps one item on its line, and more within its width.
        if items.len() == 1 || items.join(", ").len() <= CALL_WIDTH {
            let statement = format!("let {name} = [{}];", items.join(", "));
            if self.fits(&statement)
                || (self.indent() + 1) * TAB + statement.len() - name.len() - "let  = ".len()
                    <= LINE_WIDTH
            {
                self.let_line(statement);
                return format!("&{name}");
            }
        }
        self.line(format!("let {name} = ["));
        let indent = self.indent() + 1;
        if items.iter().all(|item| item.len() <= SHORT_ITEM) {
            let mut line = String::new();
            for item in &items {
                if !line.is_empty() && indent * TAB + line.len() + item.len() + 2 > LINE_WIDTH {
                    self.context().lines.push(Line {
                        indent,
                        text: std::mem::take(&mut line).trim_end().to_owned(),
                    });
                }
                line.push_str(item);
                line.push_str(", ");
            }
            let text = line.trim_end().to_owned();
            self.context().lines.push(Line { indent, text });
        } else {
            for item in items {
                self.context().lines.push(Line {
                    indent,
                    text: format!("{item},"),
                });
            }
        }
        self.line("];".into());
        format!("&{name}")
    }

    /// A scalar reader: `scalar` is set where a `Scalar` is wanted rather
    /// than any reader.
    fn scalar(&mut self, scalar: &Scalar, wanted: bool) -> String {
        match scalar {
            Scalar::Int => "int()".into(),
            Scalar::Range(range) => self.range_reader(range),
            Scalar::Subtract(inner, amount) => {
                let inner = self.scalar(inner, true);
                let amount = self.argument(amount, Value::Int);
                format!("{inner}.subtract({amount})")
            }
            Scalar::Float => "float()".into(),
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
                    let limit = self.argument(limit, Value::Int);
                    format!("decimal({places}).{method}({limit})")
                }
                Some(Bound::Within(range)) => {
                    format!(
                        "decimal({places}).within({})",
                        self.range(range, Value::Int)
                    )
                }
            },
            Scalar::Word => "word()".into(),
            Scalar::Rest => "rest()".into(),
            Scalar::OneOf { labels, base } => {
                let labels = self.strings(labels);
                match base {
                    Some(base) => {
                        format!("one_of({labels}).as_indices_from({})", int_literal(*base))
                    }
                    None => format!("one_of({labels})"),
                }
            }
            Scalar::Layouts(packings) => {
                let items = packings
                    .iter()
                    .map(|(name, packing)| {
                        format!("({}, {})", quoted(name), packing_text(*packing))
                    })
                    .collect();
                format!("layouts({})", self.array(items))
            }
            Scalar::Named(def) if wanted => format!("ty(&{}).scalar()", self.names[*def]),
            Scalar::Named(def) => format!("ty(&{})", self.names[*def]),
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
                let rows = self.argument(rows, Value::Int);
                let columns = self.argument(columns, Value::Int);
                let cell = self.scalar(cell, true);
                let cell = self.narrow(
                    cell,
                    CALL_WIDTH.saturating_sub(rows.len() + columns.len() + 4),
                );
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
            Leaf::Named(def) => format!("ty(&{})", self.names[*def]),
        }
    }

    /// `pattern!(..)` for a pattern, or a string for plain text.
    fn pattern(&mut self, pattern: &Pattern, plain: bool) -> String {
        let mut text = String::new();
        let mut arguments = Vec::new();
        for piece in &pattern.pieces {
            match piece {
                Piece::Text(literal) => {
                    text.push_str(&literal.replace('{', "{{").replace('}', "}}"))
                }
                Piece::Capture(def) => text.push_str(&format!("{{{}}}", self.names[*def])),
                Piece::Discard(scalar) => {
                    let name = self.temporary("d");
                    let scalar = self.scalar(scalar, true);
                    let scalar = self.narrow(scalar, CALL_WIDTH.saturating_sub(name.len() + 21));
                    text.push_str(&format!("{{{name}}}"));
                    arguments.push(format!("{name} = discard_capture({scalar})"));
                }
            }
        }
        if plain
            && arguments.is_empty()
            && !pattern
                .pieces
                .iter()
                .any(|p| matches!(p, Piece::Capture(_)))
        {
            let literal: String = pattern
                .pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.as_str(),
                    _ => "",
                })
                .collect();
            return quoted(&literal);
        }
        let mut parts = vec![quoted(&text)];
        parts.extend(arguments);
        let call = format!("pattern!({})", parts.join(", "));
        if call.len() > self.budget() || parts.join(", ").len() > CALL_WIDTH {
            let name = self.temporary("p");
            self.call(&format!("let {name} = "), "pattern!", &parts, ";");
            return name;
        }
        call
    }

    /// `head callee(arguments)suffix` as one statement: on one line when
    /// the arguments are narrow, its value on the next line when only that
    /// fits, and its arguments one to a line otherwise, as rustfmt writes
    /// calls.
    fn call(&mut self, head: &str, callee: &str, arguments: &[String], suffix: &str) {
        let joined = arguments.join(", ");
        // rustfmt keeps a single literal argument of any width.
        let literal = arguments.len() == 1 && arguments[0].starts_with('"');
        let value = format!("{callee}({joined}){suffix}");
        if joined.len() <= CALL_WIDTH || literal {
            if self.fits(&format!("{head}{value}")) {
                self.line(format!("{head}{value}"));
                return;
            }
            if !head.is_empty() && (self.indent() + 1) * TAB + value.len() <= LINE_WIDTH {
                self.line(head.trim_end().to_owned());
                let indent = self.indent() + 1;
                self.context().lines.push(Line {
                    indent,
                    text: value,
                });
                return;
            }
            // rustfmt breaks `receiver.method` before the method when the
            // call fits the next line without its receiver, unless it can
            // break the arguments of a call that is the only argument.
            let overflows = arguments.len() == 1
                && arguments[0].ends_with(')')
                && !arguments[0].ends_with("()");
            if let Some((receiver, method)) = callee.split_once('.')
                && !head.is_empty()
                && !overflows
                && (self.indent() + 1) * TAB + 1 + value.len() - callee.len() + method.len()
                    <= LINE_WIDTH
            {
                self.line(format!("{head}{receiver}"));
                let indent = self.indent() + 1;
                let text = format!(".{method}({joined}){suffix}");
                self.context().lines.push(Line { indent, text });
                return;
            }
        }
        // A name of its own would not make a word shorter.
        let word = |text: &str| text.chars().all(|c| c.is_alphanumeric() || c == '_');
        if arguments.len() == 1 && !literal && !word(&arguments[0]) {
            // rustfmt would overflow the argument into the call's lines.
            let argument = self.narrow(arguments[0].clone(), 0);
            self.call(head, callee, &[argument], suffix);
            return;
        }
        self.line(format!("{head}{callee}("));
        let indent = self.indent() + 1;
        for argument in arguments {
            // rustfmt puts the body of a closure that ends a wide argument
            // in a block of its own.
            let closure = (indent * TAB + argument.len() + ",".len() > LINE_WIDTH)
                .then(|| closing_closure(argument))
                .flatten();
            let lines = self.context();
            match closure {
                Some((opener, body)) => {
                    lines.lines.push(Line {
                        indent,
                        text: format!("{opener}{{"),
                    });
                    lines.lines.push(Line {
                        indent: indent + 1,
                        text: body.to_owned(),
                    });
                    lines.lines.push(Line {
                        indent,
                        text: "}),".into(),
                    });
                }
                None => lines.lines.push(Line {
                    indent,
                    text: format!("{argument},"),
                }),
            }
        }
        self.line(format!("){suffix}"));
    }

    /// A statement on the current receiver, binding `def` if it is used.
    fn simple(&mut self, def: Option<DefId>, method: &str, arguments: &[String]) {
        let receiver = self.contexts.last().expect("the root stays").parameter;
        let head = match def {
            Some(def) if !self.names[def].is_empty() => format!("let {} = ", self.names[def]),
            _ => String::new(),
        };
        self.call(&head, &format!("{receiver}.{method}"), arguments, ";");
    }

    /// Bind leading calls of a chain to variables until what remains, with
    /// `last`, fits a line after `head` and is narrow enough to be one
    /// line, as rustfmt keeps a chain of two calls or more.
    fn fit_chain(&mut self, calls: &mut Vec<String>, last: &str, head: usize) {
        while !calls.is_empty() {
            let text = format!("{}{last}", calls.concat());
            let links = calls.len() - 1
                + usize::from(calls[0].contains('('))
                + usize::from(!last.is_empty());
            let fits = self.indent() * TAB + head + text.len() + 2 <= LINE_WIDTH;
            if (links <= 1 || text.len() <= CALL_WIDTH) && fits || links <= 1 {
                return;
            }
            // Bind the longest run of calls that is narrow enough.
            let mut take = 1;
            while take < calls.len() && calls[..=take].concat().len() <= CALL_WIDTH {
                take += 1;
            }
            // A receiver that is a variable already takes its next call along,
            // however wide, or binding it again would change nothing.
            if take == 1 && !calls[0].contains('(') {
                take = 2;
            }
            let name = self.temporary("r");
            let bound = calls[..take].concat();
            self.let_line(format!("let {name} = {bound};"));
            let rest = calls.split_off(take);
            *calls = std::iter::once(name).chain(rest).collect();
        }
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Format(name) => self.simple(None, "format", &[quoted(name)]),
            Event::Comment(prefixes) => {
                let prefixes = self.strings(prefixes);
                self.simple(None, "comment", &[prefixes]);
            }
            Event::Stop(text) => self.simple(None, "stop", &[quoted(text)]),
            Event::IgnoreBlankLines => self.simple(None, "ignore_blank_lines", &[]),
            Event::Separators(text) => self.simple(None, "separators", &[quoted(text)]),
            Event::Param {
                def,
                scalar,
                default,
            } => {
                let name = quoted(&self.program.definitions[*def].name);
                let value = self.program.definitions[*def].value;
                let scalar = self.scalar(scalar, true);
                let scalar = self.narrow(scalar, CALL_WIDTH.saturating_sub(name.len() + 2));
                match default {
                    Some(default) => {
                        let default = self.argument(default, value);
                        self.simple(Some(*def), "param_or", &[name, scalar, default]);
                    }
                    None => self.simple(Some(*def), "param", &[name, scalar]),
                }
            }
            Event::Field(target) => {
                let receiver = self.contexts.last().expect("the root stays").parameter;
                let first = match target {
                    Some(def) => format!(
                        "{receiver}.field({})",
                        quoted(&self.program.definitions[*def].name)
                    ),
                    None => format!("{receiver}.discard()"),
                };
                self.context().chain = Some((vec![first], *target));
            }
            Event::Type(def) => {
                let name = quoted(&self.program.definitions[*def].name);
                let receiver = self.contexts.last().expect("the root stays").parameter;
                let calls = vec![format!("{receiver}.define_type({name}, ")];
                self.open(
                    Kind::Read,
                    "r",
                    Closing {
                        calls,
                        pattern: Some(Bind::Var(*def)),
                        statement: true,
                    },
                );
                self.context().chain = Some((vec!["r".into()], Some(*def)));
            }
            Event::Prefix(prefix) => self.prefix(prefix),
            Event::Finish(finish) => self.finish_chain(finish),
            Event::Else(def) => {
                self.close();
                // The second arm finishes its own handle of the field.
                self.open(Kind::Read, "r", Closing::default());
                self.context().chain = Some((vec!["r".into()], *def));
            }
            Event::Compute { def, expr, typed } => {
                let name = quoted(&self.program.definitions[*def].name);
                let value = self.render(expr).text;
                let method = match typed {
                    None => "compute".to_owned(),
                    Some((depth, maybe)) => {
                        let depth = depth.map_or_else(|| "DynDepth".into(), |d| format!("D{d}"));
                        let presence = if *maybe { "Maybe" } else { "Required" };
                        format!("compute_as::<{depth}, {presence}, _>")
                    }
                };
                self.simple(Some(*def), &method, &[name, value]);
            }
            Event::Let { def, expr } => {
                let name = quoted(&self.program.definitions[*def].name);
                let value = self.render(expr).text;
                self.simple(Some(*def), "let_", &[name, value]);
            }
            Event::Check {
                condition,
                at,
                message,
            } => {
                let condition = self.argument(condition, Value::Bool);
                match at {
                    Some(at) => {
                        let at = self.render(at).text;
                        self.simple(None, "check_at", &[condition, at, quoted(message)]);
                    }
                    None => self.simple(None, "check", &[condition, quoted(message)]),
                }
            }
            Event::Expect(text) => self.simple(None, "expect", &[quoted(text)]),
            Event::SkipBlankLines => self.simple(None, "skip_blank_lines", &[]),
            Event::Capture { def, scalar } => {
                let name = quoted(&self.program.definitions[*def].name);
                let scalar = self.scalar(scalar, true);
                let scalar = self.narrow(scalar, CALL_WIDTH.saturating_sub(name.len() + 2));
                self.simple(Some(*def), "capture", &[name, scalar]);
            }
            Event::Line(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple(None, "line", &[pattern]);
            }
            Event::LineOf(text) => self.simple(None, "line_of", &[quoted(text)]),
            Event::SetPattern(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple(None, "pattern", &[pattern]);
            }
            Event::LineBlock => {
                let receiver = self.contexts.last().expect("the root stays").parameter;
                self.statement_closure(
                    Kind::Scope,
                    "s",
                    vec![format!("{receiver}.line_block(")],
                    None,
                    true,
                );
            }
            Event::Sections { until, skip_other } => {
                let until = match until {
                    Some(pattern) => format!("until({})", self.pattern(pattern, true)),
                    None => "eof()".into(),
                };
                let receiver = self.contexts.last().expect("the root stays").parameter;
                let mut calls = vec![format!("{receiver}.sections({until})")];
                if *skip_other {
                    calls.push(".skip_other()".into());
                }
                calls.push(".arms(".into());
                self.statement_closure(Kind::Arms, "a", calls, None, true);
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
                self.statement_closure(
                    Kind::Scope,
                    "s",
                    vec![format!("c.{method}({}, ", quoted(tag))],
                    None,
                    true,
                );
            }
            Event::Instances(count) => {
                let count = count.as_ref().map(|count| self.argument(count, Value::Int));
                self.statement_closure(Kind::Scope, "i", vec!["b.instances(".into()], None, true);
                if let Some(count) = count {
                    self.simple(None, "count", &[count]);
                }
            }
            Event::Key(path) => {
                let path = self.render(path).text;
                self.simple(None, "key", &[path]);
            }
            Event::End => self.close(),
        }
    }

    fn prefix(&mut self, prefix: &Prefix) {
        let call = match prefix {
            Prefix::Each(count) => format!(".each({})", self.argument(count, Value::Int)),
            Prefix::EachAs(count, index) => {
                let count = self.argument(count, Value::Int);
                let (mut calls, target) = self.context().chain.take().expect("a chain");
                calls.push(format!(".each_as({count})"));
                self.fit_chain(&mut calls, "", 0);
                let name = self.temporary("r");
                let index = if self.names[*index].is_empty() {
                    "_".to_owned()
                } else {
                    self.names[*index].clone()
                };
                self.let_line(format!("let ({name}, {index}) = {};", calls.concat()));
                self.context().chain = Some((vec![name], target));
                return;
            }
            Prefix::Count(range) => format!(".count({})", self.range(range, Value::Int)),
            Prefix::Open => ".open()".into(),
            Prefix::UntilBlank => ".until_blank()".into(),
            Prefix::UntilBlankOrEof => ".until_blank_or_eof()".into(),
            Prefix::UntilString(text) => format!(".until({})", quoted(text)),
            Prefix::UntilNumber(value) => format!(".until_number({})", int_literal(*value)),
            Prefix::UntilBigInt(digits) => format!(".until_bigint({})", quoted(digits)),
            Prefix::Line => ".line()".into(),
        };
        if let Some((calls, _)) = &mut self.context().chain {
            calls.push(call);
        }
    }

    /// The value of a reader chain that finishes in the current context.
    fn finish_chain(&mut self, finish: &Finish) {
        let (mut calls, target) = self.context().chain.take().expect("a chain");
        let in_read = matches!(self.contexts.last().expect("a context").kind, Kind::Read);
        match finish {
            Finish::Read(leaf) => {
                let leaf = self.leaf(leaf);
                let leaf = self.narrow(leaf, CALL_WIDTH);
                let last = format!(".read({leaf})");
                let head = match target {
                    Some(def) if !in_read && !self.names[def].is_empty() => {
                        format!("let {} = ", self.names[def])
                    }
                    _ => String::new(),
                };
                self.fit_chain(&mut calls, &last, head.len());
                let text = format!("{}{last}", calls.concat());
                if in_read {
                    let indent = self.indent();
                    let value = target.map_or(Bind::Skip, Bind::Var);
                    self.context().tail = Some((vec![Line { indent, text }], value));
                } else {
                    self.let_line(format!("{head}{text};"));
                }
            }
            Finish::If(condition) => {
                let condition = self.argument(condition, Value::Bool);
                calls.push(".if_".into());
                // `if_` takes its arms as arguments, so its receiver is one
                // variable or a short chain.
                self.fit_chain(&mut calls, "(", 30);
                if calls.len() > 2 {
                    let name = self.temporary("r");
                    let last = calls.pop().expect("the call");
                    self.let_line(format!("let {name} = {};", calls.concat()));
                    calls = vec![name, last];
                }
                let indent = self.indent();
                self.contexts.push(Context {
                    kind: Kind::If(Box::new(IfArms {
                        call: calls.concat(),
                        condition,
                        arms: Vec::new(),
                    })),
                    id: usize::MAX,
                    indent,
                    lines: Vec::new(),
                    parameter: "r",
                    closing: Closing {
                        statement: !in_read,
                        ..Closing::default()
                    },
                    chain: None,
                    tail: None,
                });
                self.open(Kind::Read, "r", Closing::default());
                self.context().chain = Some((vec!["r".into()], target));
            }
            _ => {
                let (kind, parameter, call) = match finish {
                    Finish::Block => (Kind::Scope, "s", ".block(".to_owned()),
                    Finish::Pattern => (Kind::Scope, "s", ".pattern(".to_owned()),
                    Finish::Choice => (Kind::Choice, "c", ".choice(".to_owned()),
                    Finish::Keyed { count, by, base } => {
                        let count = self.argument(count, Value::Int);
                        let call =
                            format!(".keyed({count}, {}, {}, ", quoted(by), int_literal(*base));
                        (Kind::Scope, "s", call)
                    }
                    Finish::Read(_) | Finish::If(_) => unreachable!("handled above"),
                };
                calls.push(call);
                self.statement_closure(kind, parameter, calls, target, !in_read);
            }
        }
    }

    /// Open a closure that a statement (or, in a `Read` closure, the
    /// value) of the current context ends with: `calls` end with the
    /// method's `(` or its leading arguments.
    fn statement_closure(
        &mut self,
        kind: Kind,
        parameter: &'static str,
        calls: Vec<String>,
        target: Option<DefId>,
        statement: bool,
    ) {
        let id = self.next_closure;
        // A method that returns `(handle, closure value)`.
        let pair = calls.last().is_some_and(|last| {
            [".block(", ".pattern(", ".choice(", ".keyed("]
                .iter()
                .any(|call| last.starts_with(call))
        });
        let exports = self.exports_bind(id);
        let pattern = if pair {
            Bind::Tuple(vec![target.map_or(Bind::Skip, Bind::Var), exports])
        } else {
            exports
        };
        self.open(
            kind,
            parameter,
            Closing {
                calls,
                pattern: Some(pattern),
                statement,
            },
        );
    }

    fn exports_bind(&self, id: usize) -> Bind {
        let exports = &self.exports[id];
        match exports.len() {
            0 => Bind::Skip,
            1 => Bind::Var(exports[0]),
            _ => Bind::Tuple(exports.iter().map(|def| Bind::Var(*def)).collect()),
        }
    }

    fn open(&mut self, kind: Kind, parameter: &'static str, closing: Closing) {
        let id = self.next_closure;
        self.next_closure += 1;
        let parent = self.contexts.last().expect("the root stays");
        // The arms of an `if_` are its arguments, one level further in.
        let indent = match parent.kind {
            Kind::If(_) => parent.indent + 2,
            _ => parent.indent + 1,
        };
        self.contexts.push(Context {
            kind,
            id,
            indent,
            lines: Vec::new(),
            parameter,
            closing,
            chain: None,
            tail: None,
        });
        self.deepest = self.deepest.max(self.contexts.len());
    }

    fn arm(&mut self, def: DefId, labels: &[String], modifier: &Modifier, payload: &Payload) {
        let name = &self.program.definitions[def].name;
        let labels = self.strings(labels);
        let mut calls = vec![if name == "_" {
            format!("a.discard({labels})")
        } else {
            format!("a.arm({}, {labels})", quoted(name))
        }];
        match modifier {
            Modifier::None => {}
            Modifier::Optional => calls.push(".optional()".into()),
            Modifier::Many => calls.push(".many()".into()),
            Modifier::RequiredWhen(condition) => {
                let condition = self.argument(condition, Value::Bool);
                calls.push(format!(".required_when({condition})"));
            }
        }
        let mut payload = payload;
        let value = self.program.definitions[def].value;
        loop {
            match payload {
                Payload::Read(leaf) => {
                    let leaf = self.leaf(leaf);
                    let leaf = self.narrow(leaf, CALL_WIDTH);
                    self.arm_statement(def, calls, format!(".read({leaf})"));
                }
                Payload::ReadOr(scalar, default) => {
                    let scalar = self.scalar(scalar, true);
                    let default = self.argument(default, value);
                    let scalar = self.narrow(scalar, CALL_WIDTH.saturating_sub(default.len() + 2));
                    self.arm_statement(def, calls, format!(".read_or({scalar}, {default})"));
                }
                Payload::Block => {
                    calls.push(".block(".into());
                    self.statement_closure(Kind::Scope, "s", calls, Some(def), true);
                }
                Payload::After | Payload::Inline => {
                    let call = match payload {
                        Payload::After => ".after(",
                        _ => ".inline(",
                    };
                    calls.push(call.into());
                    self.open(
                        Kind::Read,
                        "r",
                        Closing {
                            calls,
                            pattern: None,
                            statement: true,
                        },
                    );
                    self.context().chain = Some((vec!["r".into()], Some(def)));
                }
                Payload::Keyed {
                    low,
                    high,
                    payload: inner,
                } => {
                    let low = self.argument(low, Value::Int);
                    let high = self.argument(high, Value::Int);
                    calls.push(format!(".keyed({low}, {high})"));
                    payload = inner;
                    continue;
                }
            }
            break;
        }
    }

    fn arm_statement(&mut self, def: DefId, mut calls: Vec<String>, last: String) {
        let head = if self.names[def].is_empty() {
            String::new()
        } else {
            format!("let {} = ", self.names[def])
        };
        self.fit_chain(&mut calls, &last, head.len());
        self.let_line(format!("{head}{}{last};", calls.concat()));
    }

    /// Close the innermost closure and write it into its parent.
    fn close(&mut self) {
        let context = self.contexts.pop().expect("an open closure");
        match context.kind {
            Kind::Read => self.close_read(context),
            Kind::If(_) => unreachable!("an if closes with its last arm"),
            Kind::Root => unreachable!("the root stays open"),
            Kind::Scope | Kind::Arms | Kind::Choice => self.close_block(context),
        }
    }

    /// A closure of statements: its exports are its last expression.
    fn close_block(&mut self, mut context: Context) {
        let exports = self.exports[context.id].clone();
        let names: Vec<String> = exports.iter().map(|def| self.names[*def].clone()).collect();
        let used = !context.lines.is_empty();
        if !names.is_empty() {
            let indent = context.indent;
            // `let x = ...; x` is the value itself.
            if names.len() > 1 || !returned(&mut context.lines, &names[0], indent) {
                let tuple = if names.len() == 1 {
                    vec![names[0].clone()]
                } else {
                    tuple_lines(&names, indent)
                };
                let count = tuple.len();
                for (at, text) in tuple.into_iter().enumerate() {
                    let deeper = usize::from(count > 1 && at > 0 && at + 1 < count);
                    context.lines.push(Line {
                        indent: indent + deeper,
                        text,
                    });
                }
            }
        }
        let parameter = if used { context.parameter } else { "_" };
        self.write_closure(context.closing, parameter, context.lines);
    }

    /// Write the call that a closure ends, with the closure's body: on one
    /// line where the body is one expression and the call fits, as rustfmt
    /// writes `|s| expr`, and as a block otherwise.
    fn write_closure(&mut self, closing: Closing, parameter: &str, body: Vec<Line>) {
        let Closing {
            mut calls,
            pattern,
            statement,
        } = closing;
        let mut opener = calls.pop().expect("an open call");
        let pattern_text = pattern
            .as_ref()
            .map(|pattern| pattern_text(pattern, &self.names))
            .filter(|text| statement && text != "_");
        let head = pattern_text
            .as_ref()
            .map_or(0, |text| "let  = ".len() + text.len());
        let single = body.len() == 1 && !body[0].text.ends_with(';');
        let indent = self.indent();
        // The receiver is a variable once the chain is bound.
        let receiver = match &calls[..] {
            [] => 0,
            [only] if !only.contains('(') => only.len(),
            _ => 3,
        };
        // A block on a `let` line keeps two columns for its `})`, and the
        // value goes to a temporary, say `t12`, when the pattern is wider.
        let block = !(body.is_empty() || single);
        let taken = match head {
            0 => 0,
            _ if !block => head,
            _ => head.min("let t00 = ".len()) + "})".len(),
        };
        let room = LINE_WIDTH.saturating_sub(indent * TAB + taken + receiver + "|s| {".len());
        opener = self.narrow_leading(&opener, room);
        if !block {
            let inner = body.first().map_or("{}", |line| line.text.as_str());
            let last = format!("{opener}|{parameter}| {inner})");
            self.fit_chain(&mut calls, &last, head);
            let text = format!("{}{last}", calls.concat());
            let one_line = indent * TAB + head + text.len() + ";".len() <= LINE_WIDTH;
            let next_line = (indent + 1) * TAB + text.len() + ";".len() <= LINE_WIDTH;
            let arguments = last.split_once('(').map_or(0, |(_, rest)| rest.len() - 1);
            let narrow = (calls
                .first()
                .is_none_or(|first| calls.len() == 1 && !first.contains('('))
                || text.len() <= CALL_WIDTH)
                // A lone closure may be wider than rustfmt's width of
                // arguments.
                && (arguments <= CALL_WIDTH || opener.ends_with('('));
            if body.is_empty() || narrow && (one_line || next_line && pattern_text.is_some()) {
                let closing = Closing {
                    calls: Vec::new(),
                    pattern,
                    statement,
                };
                self.write_lines(closing, vec![Line { indent, text }]);
                return;
            }
            // rustfmt breaks `variable.method(..)` before the method when
            // only the call fits the next line.
            let receiver = match &calls[..] {
                [only] if !only.contains('(') => Some(only.clone()),
                [] => opener
                    .split_once('.')
                    .map(|(receiver, _)| receiver.to_owned()),
                _ => None,
            };
            if let Some(receiver) = receiver
                && narrow
                && pattern_text.is_some()
                && receiver
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && (indent + 1) * TAB + text.len() - receiver.len() + ";".len() <= LINE_WIDTH
            {
                let lines = vec![
                    Line {
                        indent,
                        text: receiver.clone(),
                    },
                    Line {
                        indent: indent + 1,
                        text: text[receiver.len()..].to_owned(),
                    },
                ];
                let closing = Closing {
                    calls: Vec::new(),
                    pattern,
                    statement,
                };
                self.write_lines(closing, lines);
                return;
            }
        }
        let last = format!("{opener}|{parameter}| {{");
        self.fit_chain(&mut calls, &last, head);
        let mut lines = vec![Line {
            indent,
            text: format!("{}{last}", calls.concat()),
        }];
        lines.extend(body);
        lines.push(Line {
            indent,
            text: "})".into(),
        });
        let closing = Closing {
            calls: Vec::new(),
            pattern,
            statement,
        };
        self.write_lines(closing, lines);
    }

    /// `opener`, a call open for its closure after its leading arguments,
    /// with the widest of them moved into `let`s until it fits `room` and
    /// they leave the closure's head within rustfmt's width of arguments, so
    /// that rustfmt keeps the closure on the call's line.
    fn narrow_leading(&mut self, opener: &str, room: usize) -> String {
        let Some((callee, leading)) = opener.split_once('(') else {
            return opener.to_owned();
        };
        let leading = leading.trim_end_matches([',', ' ']);
        let fits = |opener: &str, leading: usize| {
            opener.len() <= room && leading + ", |s| {".len() <= CALL_WIDTH
        };
        if leading.is_empty() || fits(opener, leading.len()) {
            return opener.to_owned();
        }
        let Some((_, mut arguments)) = split_call(&format!("f({leading});")) else {
            return opener.to_owned();
        };
        let text = |arguments: &[String]| format!("{callee}({}, ", arguments.join(", "));
        while !fits(&text(&arguments), arguments.join(", ").len()) {
            let Some((widest, _)) = arguments
                .iter()
                .enumerate()
                .filter(|(_, argument)| argument.len() > SHORT_ITEM)
                .max_by_key(|(_, argument)| argument.len())
            else {
                break;
            };
            let name = self.temporary("e");
            self.let_line(format!("let {name} = {};", arguments[widest]));
            arguments[widest] = name;
        }
        text(&arguments)
    }

    /// Write the lines of a closure call into the current context: as a
    /// statement taking apart its value, or as the value of a `Read`
    /// closure.
    fn write_lines(&mut self, closing: Closing, mut lines: Vec<Line>) {
        let pattern = closing.pattern.unwrap_or(Bind::Skip);
        if !closing.statement {
            // The value of a `Read` closure or of the arm of an `if_`.
            self.context().tail = Some((lines, pattern));
            return;
        }
        let text = pattern_text(&pattern, &self.names);
        let last = lines.last_mut().expect("a line");
        last.text.push(';');
        if text == "_" {
            self.context().lines.extend(lines);
            return;
        }
        let first = &lines[0];
        let line = format!("let {text} = {}", first.text);
        // rustfmt keeps room for the `;` on the first line of a value of
        // several lines, and for a closure's `}` too.
        let room = match lines.len() {
            1 => 0,
            _ if first.text.ends_with('{') => 2,
            _ => 1,
        };
        if first.indent * TAB + line.len() + room <= LINE_WIDTH {
            lines[0].text = line;
            self.context().lines.extend(lines);
            return;
        }
        if lines.len() == 1 {
            // rustfmt moves a value that fits one line to the next.
            let indent = lines[0].indent;
            self.line(format!("let {text} ="));
            self.context().lines.push(Line {
                indent: indent + 1,
                text: lines[0].text.clone(),
            });
            return;
        }
        // Take the value apart after the statement.
        let name = self.temporary("t");
        lines[0].text = format!("let {name} = {}", lines[0].text);
        self.context().lines.extend(lines);
        for (variable, accessor) in accessors(&pattern, &self.names) {
            self.line(format!("let {variable} = {name}{accessor};"));
        }
    }

    /// A closure whose value is a reader chain: one line when it can be.
    fn close_read(&mut self, context: Context) {
        let (tail, value) = context.tail.unwrap_or_else(|| (Vec::new(), Bind::Skip));
        let parent_is_if = matches!(self.contexts.last().expect("a parent").kind, Kind::If(_));
        if parent_is_if {
            let arm = Arm {
                lines: context.lines,
                tail,
                value,
            };
            let Kind::If(arms) = &mut self.context().kind else {
                unreachable!("checked above");
            };
            arms.arms.push(arm);
            if arms.arms.len() == 2 {
                let context = self.contexts.pop().expect("the if");
                self.close_if(context);
            }
            return;
        }
        let mut closing = context.closing;
        // A type's reader returns its field, the first of its value.
        let accessor = if matches!(closing.pattern, Some(Bind::Var(def)) if self.program.definitions[def].kind == DefKind::Type)
        {
            first(&value)
        } else {
            String::new()
        };
        if closing.pattern.is_none() {
            closing.pattern = Some(value.clone());
        }
        let mut body = context.lines;
        let tail_count = tail.len();
        for (at, mut line) in tail.into_iter().enumerate() {
            if at + 1 == tail_count && !accessor.is_empty() {
                if tail_count > 1 {
                    // `.0` after a call of several lines has a line of its own.
                    body.push(line);
                    line = Line {
                        indent: context.indent,
                        text: accessor.clone(),
                    };
                } else {
                    line.text.push_str(&accessor);
                }
            }
            body.push(line);
        }
        self.write_closure(closing, "r", body);
    }

    /// Write `r.if_(condition, |r| ..., |r| ...)` once both arms are known.
    fn close_if(&mut self, context: Context) {
        let Kind::If(arms) = context.kind else {
            unreachable!("an if context");
        };
        let IfArms {
            mut call,
            condition,
            arms,
        } = *arms;
        let value = Bind::Tuple(arms.iter().map(|arm| arm.value.clone()).collect());
        let indent = context.indent;
        // The `let` before a statement; a closure's value gets the room of a
        // short one.
        let head = if context.closing.statement {
            match pattern_text(&value, &self.names).as_str() {
                "_" => 0,
                pattern => "let  = ".len() + pattern.len(),
            }
        } else {
            30
        };
        let inline: Option<String> = match &arms[..] {
            [first, second]
                if [first, second]
                    .iter()
                    .all(|arm| arm.lines.is_empty() && arm.tail.len() == 1) =>
            {
                Some(format!(
                    "{condition}, |r| {}, |r| {}",
                    first.tail[0].text, second.tail[0].text
                ))
            }
            _ => None,
        };
        let one_line = |call: &str| {
            inline.as_ref().is_some_and(|arguments| {
                let text = format!("{call}({arguments})");
                // rustfmt keeps a chain of two calls or more on one line only
                // when it is narrow.
                let chain = call.contains('(');
                // A statement's value moves to the next line when only
                // there it fits.
                let next_line =
                    head > 0 && (indent + 1) * TAB + text.len() + ";".len() <= LINE_WIDTH;
                arguments.len() <= CALL_WIDTH
                    && (!chain || text.len() <= CALL_WIDTH)
                    && (indent * TAB + head + text.len() + ";".len() <= LINE_WIDTH || next_line)
            })
        };
        if call.contains('(') && !one_line(&call) {
            // Its arguments break, so the receiver must be one variable.
            let receiver = call.strip_suffix(".if_").expect("an if_ call");
            let name = self.temporary("r");
            self.let_line(format!("let {name} = {receiver};"));
            call = format!("{name}.if_");
        }
        let mut lines = Vec::new();
        if one_line(&call) {
            let arguments = inline.as_ref().expect("one line");
            lines.push(Line {
                indent,
                text: format!("{call}({arguments})"),
            });
        }
        if lines.is_empty() {
            lines.push(Line {
                indent,
                text: format!("{call}("),
            });
            lines.push(Line {
                indent: indent + 1,
                text: format!("{condition},"),
            });
            for arm in arms {
                if arm.lines.is_empty() && arm.tail.len() == 1 {
                    lines.push(Line {
                        indent: indent + 1,
                        text: format!("|r| {},", arm.tail[0].text),
                    });
                    continue;
                }
                lines.push(Line {
                    indent: indent + 1,
                    text: "|r| {".into(),
                });
                lines.extend(arm.lines);
                lines.extend(arm.tail);
                lines.push(Line {
                    indent: indent + 1,
                    text: "},".into(),
                });
            }
            lines.push(Line {
                indent,
                text: ")".into(),
            });
        }
        self.write_lines(
            Closing {
                pattern: Some(value),
                statement: context.closing.statement,
                ..Closing::default()
            },
            lines,
        );
    }

    fn finish(self) -> String {
        let mut writer = self;
        let program = writer.program;
        let handle_names = std::mem::take(&mut writer.handle_names);
        let mut fields = Vec::new();
        let mut struct_lines = Vec::new();
        for ((spec, source), name) in program.handles.iter().zip(&handle_names) {
            struct_lines.push(format!("    pub {name}: {},", handle_type(spec)));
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
                HandleSource::Declared => {
                    let path: Vec<String> = spec.path.iter().map(|part| quoted(part)).collect();
                    format!("Field::declared(&[{}])", path.join(", "))
                }
            };
            let field = if &value == name {
                value.clone()
            } else {
                format!("{name}: {value}")
            };
            if 2 * TAB + field.len() + 1 > LINE_WIDTH {
                let temporary = writer.temporary("h");
                match source {
                    HandleSource::Declared => {
                        let head = format!("let {temporary} =");
                        let indent = writer.indent();
                        for (indent, text) in declared(&head, &spec.path, indent) {
                            writer.context().lines.push(Line { indent, text });
                        }
                    }
                    _ => writer.let_line(format!("let {temporary} = {value};")),
                }
                fields.push(format!("{name}: {temporary}"));
            } else {
                fields.push(field);
            }
        }
        let joined = fields.join(", ");
        if joined.len() <= STRUCT_WIDTH && !joined.is_empty() {
            writer.line(format!("let handles = Handles {{ {joined} }};"));
        } else if fields.is_empty() {
            writer.line("let handles = Handles {};".into());
        } else {
            writer.line("let handles = Handles {".into());
            for field in &fields {
                writer.context().lines.push(Line {
                    indent: 2,
                    text: format!("{field},"),
                });
            }
            writer.line("};".into());
        }
        writer.line("(b, handles)".into());
        let root = writer.contexts.pop().expect("the root");
        let mut body = String::new();
        for line in &root.lines {
            body.push_str(&"    ".repeat(line.indent));
            body.push_str(&line.text);
            body.push('\n');
        }
        let mut text = String::new();
        // Each closure of a block nests the type of the next one.
        if writer.deepest > DEEPEST_DEFAULT_RECURSION {
            text.push_str("#![recursion_limit = \"4096\"]\n\n");
        }
        let structure = if struct_lines.is_empty() {
            "pub struct Handles {}\n".to_owned()
        } else {
            format!("pub struct Handles {{\n{}\n}}\n", struct_lines.join("\n"))
        };
        let mut lints = String::new();
        if writer.equal_operands {
            lints.push_str("// The spec compares a value with itself.\n#[allow(clippy::eq_op)]\n");
        }
        if body_has_math_constant(&body) {
            lints.push_str("// A literal of the spec is near a constant of `std::f64::consts`.\n");
            lints.push_str("#[allow(clippy::approx_constant)]\n");
        }
        let code = format!(
            "{structure}\n{lints}pub fn builder() -> (SpecBuilder, Handles) {{\n{body}}}\n\nfn main() {{\n    let (b, _) = builder();\n    print!(\"{{}}\", b.source());\n}}\n"
        );
        text.push_str(&imports(&code, "build"));
        text.push('\n');
        text.push_str(&code);
        text
    }
}

/// Turn the last statement of a body, `let name = value;`, into the value
/// itself, as clippy's `let_and_return` wants, if it is that statement.
fn returned(lines: &mut Vec<Line>, name: &str, indent: usize) -> bool {
    let Some(start) = lines
        .iter()
        .rposition(|line| line.indent == indent && !line.text.starts_with(['}', ')', ']']))
    else {
        return false;
    };
    let binding = format!("let {name} = ");
    let next_line = format!("let {name} =");
    let statement = &lines[start].text;
    if !lines.last().is_some_and(|line| line.text.ends_with(';')) {
        return false;
    }
    if statement == &next_line {
        lines.remove(start);
        for line in &mut lines[start..] {
            line.indent -= 1;
        }
    } else if let Some(value) = statement.strip_prefix(&binding) {
        lines[start].text = value.to_owned();
    } else {
        return false;
    }
    let last = lines.last_mut().expect("a statement");
    last.text.pop();
    rejoin(lines, start, indent);
    true
}

/// Join the value from `start` on into one line where rustfmt would: a
/// `let` statement broke it only for the width of `let NAME = ` and `;`.
fn rejoin(lines: &mut Vec<Line>, start: usize, indent: usize) {
    let value = &lines[start..];
    let deeper = |line: &Line| line.indent == indent + 1;
    let joined = match value {
        // `receiver` then `.method(..)`.
        [receiver, call] if deeper(call) && call.text.starts_with('.') => {
            format!("{}{}", receiver.text, call.text)
        }
        // `call(` then one argument per line, then `)`.
        [open, arguments @ .., close]
            if open.text.ends_with('(')
                && close.text == ")"
                && close.indent == indent
                && !arguments.is_empty()
                && arguments
                    .iter()
                    .all(|line| deeper(line) && line.text.ends_with(',')) =>
        {
            let arguments: Vec<&str> = arguments
                .iter()
                .map(|line| &line.text[..line.text.len() - 1])
                .collect();
            let arguments = arguments.join(", ");
            if arguments.len() > CALL_WIDTH {
                return;
            }
            format!("{}{arguments})", open.text)
        }
        _ => return,
    };
    if indent * TAB + joined.len() <= LINE_WIDTH {
        lines.truncate(start);
        lines.push(Line {
            indent,
            text: joined,
        });
    }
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

/// The lines of a tuple of names, as rustfmt writes it at `indent`.
fn tuple_lines(names: &[String], indent: usize) -> Vec<String> {
    let one_line = format!("({})", names.join(", "));
    // rustfmt's width for a tuple counts its items alone.
    if one_line.len() - 2 <= CALL_WIDTH && indent * TAB + one_line.len() <= LINE_WIDTH {
        return vec![one_line];
    }
    let mut lines = vec!["(".to_owned()];
    if names.iter().all(|name| name.len() <= SHORT_ITEM) {
        let mut line = String::new();
        for name in names {
            if !line.is_empty() && (indent + 1) * TAB + line.len() + name.len() + 2 > LINE_WIDTH {
                lines.push(std::mem::take(&mut line).trim_end().to_owned());
            }
            line.push_str(name);
            line.push_str(", ");
        }
        lines.push(line.trim_end().to_owned());
    } else {
        lines.extend(names.iter().map(|name| format!("{name},")));
    }
    lines.push(")".to_owned());
    lines
}
