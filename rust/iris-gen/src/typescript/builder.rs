//! The TypeScript builder backend: a program that calls `gecode-iris/build`.
//!
//! The output is what oxfmt writes, without oxfmt. A statement is one line
//! where it fits and oxfmt keeps it there. Otherwise a reader chain goes
//! into a `const` first, an argument moves into one, or the arguments of a
//! call that ends a chain of at most two calls go one to a line. A function
//! is always the last argument of a call whose head stays on one line, as
//! oxfmt hugs it, except for the two arms of an `if`, which go one to a
//! line. The events are walked with a loop and a stack of open functions,
//! so nothing recurses with the spec.
use super::expr::{Js, LINE_WIDTH, Operand, Renderer, TAB, number_literal};
use super::names::Identifiers;
use super::view::path_lines;
use super::{handle_parts, quoted, type_argument_lines};
use crate::program::{
    Bound, BranchKind, DefId, DefKind, Event, Expr, Finish, HandleSource, Leaf, MatrixLayout,
    Modifier, Packing, Pattern, Payload, Piece, Prefix, Program, Range, Scalar, Value,
};
use std::collections::{BTreeSet, HashMap};

/// The longest argument that stays where it is however wide its call.
const SHORT: usize = 8;

/// The values of `gecode-iris/build` that a program can use.
const VALUES: &[&str] = &[
    "big",
    "bigint",
    "bigintRange",
    "ceil",
    "chars",
    "charsOf",
    "decimal",
    "discardCapture",
    "distinct",
    "eof",
    "Field",
    "flatten",
    "float",
    "floatLit",
    "floatRange",
    "floor",
    "int",
    "intLit",
    "layouts",
    "library",
    "lit",
    "matrix",
    "max",
    "min",
    "name",
    "oneOf",
    "over",
    "p",
    "present",
    "range",
    "raw",
    "rest",
    "round",
    "size",
    "SpecBuilder",
    "sum",
    "ty",
    "until",
    "word",
];

/// What an event does to the stack of open functions.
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

/// The deepest function whose definitions a program returns to `builder`
/// only to make handles of them. Deeper ones are declared by path, so
/// nested blocks do not return ever more of them.
const DEEPEST_RETURNED: usize = 8;

/// For each function, in the order they open, the definitions it returns:
/// those defined in it and used after it closes. A function whose value
/// is a reader chain returns that, and is left out. Also, for each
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
/// function that defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declared {
    No,
    /// And the function uses the variable.
    Used,
    /// And nothing uses the variable, which therefore has no name.
    Unused,
}

/// How a call's value is taken apart.
#[derive(Debug, Clone)]
enum Bind {
    Var(DefId),
    Skip,
    /// An array of values: a field's handle with a function's value, or
    /// the values of the arms of an `if`.
    Tuple(Vec<Bind>),
    /// The object of the definitions that a function returns, named.
    Out(String, Vec<DefId>),
}

#[derive(Debug, Clone)]
struct Line {
    indent: usize,
    text: String,
}

/// A reader chain in progress: a variable and calls on it.
#[derive(Debug, Clone)]
struct Chain {
    receiver: String,
    calls: Vec<(String, Vec<Js>)>,
}

impl Chain {
    fn new(receiver: impl Into<String>) -> Self {
        Self {
            receiver: receiver.into(),
            calls: Vec::new(),
        }
    }

    fn push(&mut self, method: &str, arguments: Vec<Js>) {
        self.calls.push((method.to_owned(), arguments));
    }

    fn js(&self) -> Js {
        let mut js = Js::name(self.receiver.clone());
        for (method, arguments) in &self.calls {
            js = js.method(method, arguments);
        }
        js
    }
}

/// A function being written.
enum Kind {
    Root,
    Scope,
    Arms,
    Choice,
    /// A function whose value is a reader chain.
    Read,
    /// The two arms of an `if`, written when both are known.
    If(Box<IfArms>),
}

struct IfArms {
    /// The receiver and the call, `k1.if(`.
    call: String,
    condition: String,
    arms: Vec<Arm>,
}

struct Arm {
    parameter: String,
    lines: Vec<Line>,
    tail: Vec<Line>,
    value: Bind,
}

/// What surrounds a function, written when it closes.
#[derive(Default)]
struct Closing {
    /// The call up to the function, `k1.block(`.
    call: String,
    /// The variables of the call's value; `None` takes them from the value
    /// of a `Read` function's chain.
    pattern: Option<Bind>,
    /// Whether the call is a statement of the parent, rather than the value
    /// of a `Read` function.
    statement: bool,
}

struct Context {
    kind: Kind,
    id: usize,
    /// The indentation of the body's lines.
    indent: usize,
    lines: Vec<Line>,
    parameter: String,
    closing: Closing,
    /// The reader chain in progress and the definition it finishes.
    chain: Option<(Chain, Option<DefId>)>,
    /// The value of a `Read` function: its expression and what it is.
    tail: Option<(Vec<Line>, Bind)>,
}

/// The body of a function.
enum Body {
    Block(Vec<Line>),
    /// One expression.
    Concise(String),
}

struct Writer<'a> {
    program: &'a Program,
    /// The identifier of each definition; empty for one without.
    names: Vec<String>,
    /// How each definition is reached where the program is: its name, or
    /// a member of the object a function returned it in.
    access: Vec<String>,
    handle_names: Vec<String>,
    exports: Vec<Vec<DefId>>,
    declared: Vec<Declared>,
    contexts: Vec<Context>,
    next_closure: usize,
    /// The last number of each prefix of the program's own names.
    numbers: HashMap<String, usize>,
    /// Whether a float literal is one that oxlint's `oxc/approx-constant`
    /// refuses, which the program then disables.
    approx_constant: bool,
}

/// The builder program of `program`, whose handles have the names
/// `handle_names`.
pub(crate) fn builder_program(program: &Program, handle_names: Vec<String>) -> String {
    let mut identifiers = Identifiers::default();
    let (exports, declared) = exports(program);
    let names: Vec<String> = program
        .definitions
        .iter()
        .zip(&declared)
        .map(|(definition, declared)| {
            if definition.used && *declared != Declared::Unused {
                let name = match definition.kind {
                    DefKind::Binder | DefKind::Index if definition.name.is_empty() => "x",
                    _ => &definition.name,
                };
                identifiers.fresh(name)
            } else {
                String::new()
            }
        })
        .collect();
    let mut writer = Writer {
        program,
        access: names.clone(),
        names,
        handle_names,
        exports,
        declared,
        contexts: vec![Context {
            kind: Kind::Root,
            id: usize::MAX,
            indent: 1,
            lines: vec![Line {
                indent: 1,
                text: "const b = new SpecBuilder();".into(),
            }],
            parameter: "b".into(),
            closing: Closing::default(),
            chain: None,
            tail: None,
        }],
        next_closure: 0,
        numbers: HashMap::new(),
        approx_constant: false,
    };
    for event in &program.events {
        writer.event(event);
    }
    writer.finish()
}

/// The text of a pattern of variables, or `None` if it binds none.
fn pattern_text(bind: &Bind, names: &[String]) -> Option<String> {
    match bind {
        Bind::Var(def) if !names[*def].is_empty() => Some(names[*def].clone()),
        Bind::Var(_) | Bind::Skip => None,
        Bind::Out(name, defs) => (!defs.is_empty()).then(|| name.clone()),
        Bind::Tuple(items) => {
            let mut items: Vec<Option<String>> =
                items.iter().map(|item| pattern_text(item, names)).collect();
            while items.last().is_some_and(Option::is_none) {
                items.pop();
            }
            if items.is_empty() {
                return None;
            }
            let items: Vec<String> = items.into_iter().map(Option::unwrap_or_default).collect();
            Some(format!("[{}]", items.join(", ")))
        }
    }
}

/// The pattern that takes the first value out of `bind` into `name`:
/// `[[name]]` for a pair whose first item is a pair.
fn first_pattern(bind: &Bind, name: &str) -> String {
    match bind {
        Bind::Tuple(items) => format!("[{}]", first_pattern(&items[0], name)),
        _ => name.to_owned(),
    }
}

/// Whether `lines` use `parameter`.
fn mentions(lines: &[Line], parameter: &str) -> bool {
    lines.iter().any(|line| {
        line.text.match_indices(parameter).any(|(at, _)| {
            let before = line.text[..at].chars().next_back();
            let after = line.text[at + parameter.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric() || "_$.".contains(c))
                && !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    })
}

/// Whether oxfmt would hug `argument` as the last argument of a call that
/// does not fit: an array or an object with items.
fn huggable(argument: &Js) -> bool {
    argument
        .items
        .as_ref()
        .is_some_and(|items| !items.is_empty())
        || argument.text.ends_with('}')
}

/// Whether a `const` would shorten `argument`: an object stays, as its
/// type comes from the call.
fn movable(argument: &Js) -> bool {
    (argument.calls > 0 || argument.text.len() > SHORT || argument.items.is_some())
        && !argument.text.starts_with('{')
}

/// The identifiers that `text` uses as values: outside strings, the text
/// of templates and members.
fn values_in(text: &str, found: &mut BTreeSet<String>) {
    let bytes = text.as_bytes();
    let mut at = 0;
    // The depths of `${` in templates, and whether the innermost text is
    // a template's.
    let mut templates: Vec<usize> = Vec::new();
    let mut braces = 0_usize;
    let mut in_template = false;
    while at < bytes.len() {
        let byte = bytes[at];
        if in_template {
            match byte {
                b'\\' => at += 1,
                b'`' => in_template = false,
                b'$' if bytes.get(at + 1) == Some(&b'{') => {
                    templates.push(braces);
                    in_template = false;
                    at += 1;
                }
                _ => {}
            }
            at += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => {
                at += 1;
                while at < bytes.len() && bytes[at] != byte {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'`' => in_template = true,
            b'{' => braces += 1,
            b'}' if templates.last() == Some(&braces) => {
                templates.pop();
                in_template = true;
            }
            b'}' => braces = braces.saturating_sub(1),
            b if b.is_ascii_alphabetic() || b == b'_' || b == b'$' => {
                let start = at;
                while at < bytes.len()
                    && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || bytes[at] == b'$')
                {
                    at += 1;
                }
                if start == 0 || bytes[start - 1] != b'.' {
                    found.insert(text[start..at].to_owned());
                }
                continue;
            }
            _ => {}
        }
        at += 1;
    }
}

/// The `import` of the `values` of `gecode-iris/build` that `body` uses,
/// and of `Field` as a type when `typed` and no value uses it.
fn import_line(body: &str, typed: bool) -> String {
    let mut found = BTreeSet::new();
    values_in(body, &mut found);
    let mut names: Vec<String> = VALUES
        .iter()
        .filter(|name| found.contains(**name))
        .map(|name| (*name).to_owned())
        .collect();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    if typed && !found.contains("Field") {
        names.push("type Field".into());
    }
    let one_line = format!(
        "import {{ {} }} from \"gecode-iris/build\";\n",
        names.join(", ")
    );
    if one_line.len() <= LINE_WIDTH + 1 {
        return one_line;
    }
    let mut text = "import {\n".to_owned();
    for name in &names {
        text.push_str(&format!("  {name},\n"));
    }
    text.push_str("} from \"gecode-iris/build\";\n");
    text
}

impl Writer<'_> {
    fn context(&mut self) -> &mut Context {
        self.contexts.last_mut().expect("the root stays")
    }

    fn indent(&self) -> usize {
        self.contexts.last().expect("the root stays").indent
    }

    fn parameter(&self) -> String {
        self.contexts
            .last()
            .expect("the root stays")
            .parameter
            .clone()
    }

    fn line(&mut self, text: String) {
        let indent = self.indent();
        self.context().lines.push(Line { indent, text });
    }

    fn fits(&self, width: usize) -> bool {
        self.indent() * TAB + width <= LINE_WIDTH
    }

    /// The next of the program's names with `prefix`, such as `e3`.
    fn temporary(&mut self, prefix: &str) -> String {
        next_name(&mut self.numbers, prefix)
    }

    fn render(&mut self, expr: &Expr) -> Operand {
        let column = self.indent() * TAB;
        let numbers = &mut self.numbers;
        let mut temporary = |prefix: &str| next_name(numbers, prefix);
        let mut renderer = Renderer::new(
            &self.access,
            &self.program.definitions,
            column,
            &mut temporary,
        );
        let operand = renderer.render(expr);
        self.approx_constant |= renderer.approx_constant;
        let hoisted = std::mem::take(&mut renderer.hoisted);
        for statement in hoisted {
            self.let_line(statement);
        }
        operand
    }

    /// `expr` as an operand of a statement: in a `const` when it is a
    /// comprehension, whose function would break the statement's other
    /// arguments onto lines of their own.
    fn operand(&mut self, expr: &Expr) -> Operand {
        let operand = self.render(expr);
        if operand.comprehension {
            let name = self.temporary("e");
            self.let_line(format!("const {name} = {};", operand.js.text));
            operand.renamed(name)
        } else {
            operand
        }
    }

    fn argument(&mut self, expr: &Expr, want: Value) -> Js {
        self.operand(expr).argument(want)
    }

    fn operable(&mut self, expr: &Expr, want: Value) -> Js {
        self.operand(expr).operable(want)
    }

    /// A statement `const name = value;`, whose value may hold lines: a
    /// string goes to the next line when only there it fits.
    fn let_line(&mut self, statement: String) {
        let indent = self.indent();
        if statement.contains('\n') {
            for text in statement.split('\n') {
                self.context().lines.push(Line {
                    indent,
                    text: text.to_owned(),
                });
            }
            return;
        }
        if !self.fits(statement.len())
            && let Some((head, value)) = statement.split_once(" = ")
            && value.starts_with(['"', '\''])
        {
            self.line(format!("{head} ="));
            self.context().lines.push(Line {
                indent: indent + 1,
                text: value.to_owned(),
            });
            return;
        }
        self.line(statement);
    }

    /// `js` in a `const` of its own, by its name.
    fn hoist(&mut self, js: &Js) -> Js {
        let name = self.temporary("e");
        let statement = format!("const {name} = {};", js.text);
        match &js.items {
            Some(items) if !self.fits(statement.len()) => {
                self.line(format!("const {name} = ["));
                let indent = self.indent() + 1;
                for item in items {
                    self.context().lines.push(Line {
                        indent,
                        text: format!("{item},"),
                    });
                }
                self.line("];".into());
            }
            _ => self.let_line(statement),
        }
        Js::name(name)
    }

    /// `chain` in a `const` of its own, as a chain on its name.
    fn bind_chain(&mut self, chain: Chain) -> Chain {
        let name = self.temporary("k");
        let mut chain = chain;
        let Some((method, arguments)) = chain.calls.pop() else {
            return chain;
        };
        let head = format!("const {name} = ");
        let lines = self.chain_lines(head.len(), chain, &method, arguments);
        self.statement(&head, lines);
        Chain::new(name)
    }

    /// Write `lines` as a statement after `head`.
    fn statement(&mut self, head: &str, mut lines: Vec<Line>) {
        lines[0].text.insert_str(0, head);
        lines.last_mut().expect("a line").text.push(';');
        self.context().lines.extend(lines);
    }

    /// The lines of `chain.method(arguments)` at the current indentation,
    /// after `head` columns and before a `;`: one line where oxfmt keeps
    /// it, or the arguments one to a line for a call on a name, with the
    /// chain or arguments in `const`s first as they need.
    fn chain_lines(
        &mut self,
        head: usize,
        mut chain: Chain,
        method: &str,
        mut arguments: Vec<Js>,
    ) -> Vec<Line> {
        let indent = self.indent();
        loop {
            let receiver = chain.js();
            let js = receiver.method(method, &arguments);
            if js.flat() && js.single() && self.fits(head + js.text.len() + 1) {
                return vec![Line {
                    indent,
                    text: js.text,
                }];
            }
            // oxfmt puts each call of a chain that does not fit on a line
            // of its own, unless the chain is one call on a name.
            if receiver.calls >= 1 {
                chain = self.bind_chain(chain);
                continue;
            }
            let opener = format!("{}.{method}(", receiver.text);
            if let Some(lines) = self.hugged(head, &opener, &arguments) {
                return lines;
            }
            let breaks = !arguments.is_empty()
                && self.fits(head + opener.len())
                && !arguments.last().is_some_and(huggable)
                && arguments.iter().all(|argument| {
                    argument.single()
                        && argument.flat()
                        && (indent + 1) * TAB + argument.text.len() + ",".len() <= LINE_WIDTH
                });
            if breaks {
                let mut lines = vec![Line {
                    indent,
                    text: opener,
                }];
                for argument in &arguments {
                    lines.push(Line {
                        indent: indent + 1,
                        text: format!("{},", argument.text),
                    });
                }
                lines.push(Line {
                    indent,
                    text: ")".into(),
                });
                return lines;
            }
            let widest = arguments
                .iter()
                .enumerate()
                .filter(|(_, argument)| movable(argument))
                .max_by_key(|(_, argument)| argument.text.len())
                .map(|(index, _)| index);
            if let Some(index) = widest {
                arguments[index] = self.hoist(&arguments[index]);
                continue;
            }
            return vec![Line {
                indent,
                text: js.text,
            }];
        }
    }

    /// The lines of a call whose last argument, an object, oxfmt breaks
    /// after the others on the call's line, if that line fits.
    fn hugged(&self, head: usize, opener: &str, arguments: &[Js]) -> Option<Vec<Line>> {
        let (last, leading) = arguments.split_last()?;
        let properties = last.text.strip_prefix("{ ")?.strip_suffix(" }")?;
        let mut first = opener.to_owned();
        for argument in leading {
            first.push_str(&argument.text);
            first.push_str(", ");
        }
        first.push('{');
        if !leading.iter().all(|argument| argument.single()) || !self.fits(head + first.len()) {
            return None;
        }
        let indent = self.indent();
        let mut lines = vec![Line {
            indent,
            text: first,
        }];
        for property in properties.split(", ") {
            lines.push(Line {
                indent: indent + 1,
                text: format!("{property},"),
            });
        }
        lines.push(Line {
            indent,
            text: "})".into(),
        });
        Some(lines)
    }

    /// A statement on the current receiver.
    fn simple(&mut self, method: &str, arguments: Vec<Js>) {
        let chain = Chain::new(self.parameter());
        let lines = self.chain_lines(0, chain, method, arguments);
        self.statement("", lines);
    }

    /// A statement on the current receiver that binds `def` if it is used.
    fn binding(&mut self, def: DefId, method: &str, arguments: Vec<Js>) {
        let head = match self.names[def].as_str() {
            "" => String::new(),
            name => format!("const {name} = "),
        };
        let chain = Chain::new(self.parameter());
        let lines = self.chain_lines(head.len(), chain, method, arguments);
        self.statement(&head, lines);
    }

    /// An array of strings.
    fn strings(strings: &[String]) -> Js {
        let items: Vec<Js> = strings.iter().map(|text| Js::name(quoted(text))).collect();
        Js::array(&items)
    }

    /// The reader of `range` by the type of its ends: `range(low).to(high)`.
    fn range_reader(&mut self, range: &Range) -> Js {
        let (function, value) = match range.value(&self.program.definitions) {
            Value::Float => ("floatRange", Value::Float),
            Value::BigInt => ("bigintRange", Value::BigInt),
            _ => ("range", Value::Int),
        };
        self.range(range, function, value)
    }

    fn range(&mut self, range: &Range, function: &str, value: Value) -> Js {
        let low: Vec<Js> = range
            .low
            .iter()
            .map(|low| self.argument(low, value))
            .collect();
        let reader = Js::call(function, &low);
        match &range.high {
            None => reader,
            Some(high) => {
                let high = self.argument(high, value);
                let method = if range.exclusive { "below" } else { "to" };
                reader.method(method, &[high])
            }
        }
    }

    /// A scalar reader; `wanted` where a `Scalar` is wanted rather than any
    /// reader.
    fn scalar(&mut self, scalar: &Scalar, wanted: bool) -> Js {
        match scalar {
            Scalar::Int => Js::call("int", &[]),
            Scalar::Range(range) => self.range_reader(range),
            Scalar::Subtract(inner, amount) => {
                let inner = self.scalar(inner, true);
                let amount = self.argument(amount, Value::Int);
                inner.method("subtract", &[amount])
            }
            Scalar::Float => Js::call("float", &[]),
            Scalar::BigInt => Js::call("bigint", &[]),
            Scalar::Decimal { places, bound } => {
                let decimal = Js::call("decimal", &[Js::name(places.to_string())]);
                match bound {
                    None => decimal,
                    Some(Bound::Compare(op, limit)) => {
                        let method = match *op {
                            "<" => "lt",
                            "<=" => "le",
                            ">" => "gt",
                            _ => "ge",
                        };
                        let limit = self.argument(limit, Value::Int);
                        decimal.method(method, &[limit])
                    }
                    Some(Bound::Within(range)) => {
                        let range = self.range(range, "range", Value::Int);
                        decimal.method("within", &[range])
                    }
                }
            }
            Scalar::Word => Js::call("word", &[]),
            Scalar::Rest => Js::call("rest", &[]),
            Scalar::OneOf { labels, base } => {
                let mut labels = Self::strings(labels);
                if !self.fits(labels.text.len() + "oneOf()".len() + 20) {
                    labels = self.hoist(&labels);
                }
                let reader = Js::call("oneOf", &[labels]);
                match base {
                    Some(base) => reader.method("asIndicesFrom", &[number_literal(*base)]),
                    None => reader,
                }
            }
            Scalar::Layouts(packings) => self.layouts(packings),
            Scalar::Named(def) => {
                let named = Js::call("ty", &[Js::name(self.access[*def].clone())]);
                if wanted {
                    named.method("scalar", &[])
                } else {
                    named
                }
            }
        }
    }

    /// `layouts([...])`, in a `const` with an entry to a line when there is
    /// more than one, as oxfmt breaks an array of arrays.
    fn layouts(&mut self, packings: &[(String, Packing)]) -> Js {
        let entries: Vec<String> = packings
            .iter()
            .map(|(name, packing)| format!("[{}, \"{}\"]", quoted(name), packing_text(*packing)))
            .collect();
        if let [entry] = &entries[..] {
            let js = Js::opaque(format!("layouts([{entry}])"));
            if self.fits(js.text.len() + 20) {
                return js;
            }
        }
        let name = self.temporary("e");
        self.line(format!("const {name} = layouts(["));
        let indent = self.indent() + 1;
        for entry in entries {
            self.context().lines.push(Line {
                indent,
                text: format!("{entry},"),
            });
        }
        self.line("]);".into());
        Js::name(name)
    }

    fn leaf(&mut self, leaf: &Leaf) -> Js {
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
                let mut cell = self.scalar(cell, true);
                if cell.calls > 1 || !cell.inner {
                    cell = self.hoist(&cell);
                }
                let matrix = Js::call("matrix", &[rows, columns, cell]);
                match layout {
                    MatrixLayout::Rows => matrix,
                    MatrixLayout::Strict => matrix.method("strict", &[]),
                    MatrixLayout::Wrapped => matrix.method("wrapped", &[]),
                    MatrixLayout::Layout(path) => {
                        let path = self.operable(path, Value::Dyn);
                        matrix.method("layout", &[path])
                    }
                }
            }
            Leaf::Raw => Js::call("raw", &[]),
            Leaf::Chars { alphabet, base } => {
                let reader = match alphabet {
                    Some(alphabet) => Js::call("charsOf", &[Js::name(quoted(alphabet))]),
                    None => Js::call("chars", &[]),
                };
                match base {
                    Some(base) => reader.method("asIndicesFrom", &[number_literal(*base)]),
                    None => reader,
                }
            }
            Leaf::Named(def) => Js::call("ty", &[Js::name(self.access[*def].clone())]),
        }
    }

    /// A ``p`...` `` template for a pattern, or a string for plain text
    /// where `plain`; in a `const` when it is wide.
    fn pattern(&mut self, pattern: &Pattern, plain: bool) -> Js {
        let literal = pattern.pieces.iter().all(|p| matches!(p, Piece::Text(_)));
        if plain && literal {
            let text: String = pattern
                .pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.as_str(),
                    _ => "",
                })
                .collect();
            return Js::name(quoted(&text));
        }
        let mut text = "p`".to_owned();
        for piece in &pattern.pieces {
            match piece {
                Piece::Text(literal) => push_template(&mut text, literal),
                Piece::Capture(def) => text.push_str(&format!("${{{}}}", self.access[*def])),
                Piece::Discard(scalar) => {
                    let mut scalar = self.scalar(scalar, true);
                    if !scalar.inner {
                        scalar = self.hoist(&scalar);
                    }
                    text.push_str(&format!("${{discardCapture({})}}", scalar.text));
                }
            }
        }
        text.push('`');
        if self.fits(text.len() + 24) {
            Js::opaque(text)
        } else {
            let name = self.temporary("p");
            self.line(format!("const {name} = {text};"));
            Js::name(name)
        }
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Format(name) => self.simple("format", vec![Js::name(quoted(name))]),
            Event::Comment(prefixes) => {
                let prefixes = prefixes.iter().map(|p| Js::name(quoted(p))).collect();
                self.simple("comment", prefixes);
            }
            Event::Stop(text) => self.simple("stop", vec![Js::name(quoted(text))]),
            Event::IgnoreBlankLines => self.simple("ignoreBlankLines", Vec::new()),
            Event::Separators(text) => self.simple("separators", vec![Js::name(quoted(text))]),
            Event::Param {
                def,
                scalar,
                default,
            } => {
                let name = Js::name(quoted(&self.program.definitions[*def].name));
                let value = self.program.definitions[*def].value;
                let scalar = self.scalar(scalar, true);
                match default {
                    Some(default) => {
                        let default = self.argument(default, value);
                        self.binding(*def, "paramOr", vec![name, scalar, default]);
                    }
                    None => self.binding(*def, "param", vec![name, scalar]),
                }
            }
            Event::Field(target) => {
                let mut chain = Chain::new(self.parameter());
                match target {
                    Some(def) => {
                        let name = quoted(&self.program.definitions[*def].name);
                        chain.push("field", vec![Js::name(name)]);
                    }
                    None => chain.push("discard", Vec::new()),
                }
                self.context().chain = Some((chain, *target));
            }
            Event::Type(def) => {
                let mut name = Js::name(quoted(&self.program.definitions[*def].name));
                let head = format!("const {} = ", self.names[*def]);
                let opener = format!("{}.defineType({}, (r1) => {{", self.parameter(), name.text);
                if !self.fits(head.len() + opener.len()) {
                    name = self.hoist(&name);
                }
                let call = format!("{}.defineType({}, ", self.parameter(), name.text);
                self.open(
                    Kind::Read,
                    'r',
                    Closing {
                        call,
                        pattern: Some(Bind::Var(*def)),
                        statement: true,
                    },
                );
                let parameter = self.parameter();
                self.context().chain = Some((Chain::new(parameter), Some(*def)));
            }
            Event::Prefix(prefix) => self.prefix(prefix),
            Event::Finish(finish) => self.finish_chain(finish),
            Event::Else(def) => {
                self.close();
                // The second arm finishes its own handle of the field.
                self.open(Kind::Read, 'r', Closing::default());
                let parameter = self.parameter();
                self.context().chain = Some((Chain::new(parameter), *def));
            }
            Event::Compute { def, expr, typed } => {
                let name = Js::name(quoted(&self.program.definitions[*def].name));
                let value = self.operable(expr, Value::Dyn);
                let mut arguments = vec![name, value];
                if let Some((depth, maybe)) = typed {
                    let depth = depth.map_or_else(|| "null".to_owned(), |d| d.to_string());
                    let presence = if *maybe { "maybe" } else { "required" };
                    arguments.push(Js::opaque(format!(
                        "{{ depth: {depth}, presence: \"{presence}\" }}"
                    )));
                }
                self.binding(*def, "compute", arguments);
            }
            Event::Let { def, expr } => {
                let name = Js::name(quoted(&self.program.definitions[*def].name));
                let value = self.operable(expr, Value::Dyn);
                self.binding(*def, "let", vec![name, value]);
            }
            Event::Check {
                condition,
                at,
                message,
            } => {
                let condition = self.argument(condition, Value::Bool);
                let message = Js::name(quoted(message));
                match at {
                    Some(at) => {
                        let at = self.operable(at, Value::Dyn);
                        self.simple("checkAt", vec![condition, at, message]);
                    }
                    None => self.simple("check", vec![condition, message]),
                }
            }
            Event::Expect(text) => self.simple("expect", vec![Js::name(quoted(text))]),
            Event::SkipBlankLines => self.simple("skipBlankLines", Vec::new()),
            Event::Capture { def, scalar } => {
                let name = Js::name(quoted(&self.program.definitions[*def].name));
                let scalar = self.scalar(scalar, true);
                self.binding(*def, "capture", vec![name, scalar]);
            }
            Event::Line(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple("line", vec![pattern]);
            }
            Event::LineOf(text) => self.simple("lineOf", vec![Js::name(quoted(text))]),
            Event::SetPattern(pattern) => {
                let pattern = self.pattern(pattern, false);
                self.simple("pattern", vec![pattern]);
            }
            Event::LineBlock => {
                let chain = Chain::new(self.parameter());
                self.statement_closure(Kind::Scope, 's', chain, "lineBlock", Vec::new(), None);
            }
            Event::Sections { until, skip_other } => {
                let end = match until {
                    Some(pattern) => {
                        let mut pattern = self.pattern(pattern, true);
                        // A hoisted `until(..)` keeps its pattern on its line.
                        if !self.fits("const e1 = until();".len() + pattern.text.len()) {
                            pattern = self.hoist(&pattern);
                        }
                        Js::call("until", &[pattern])
                    }
                    None => Js::call("eof", &[]),
                };
                let mut leading = vec![end];
                if *skip_other {
                    leading.push(Js::opaque("{ skipOther: true }"));
                }
                let chain = Chain::new(self.parameter());
                self.statement_closure(Kind::Arms, 'a', chain, "sections", leading, None);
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
                let chain = Chain::new(self.parameter());
                let tag = vec![Js::name(quoted(tag))];
                self.statement_closure(Kind::Scope, 's', chain, method, tag, None);
            }
            Event::Instances(count) => {
                let count = count.as_ref().map(|count| self.argument(count, Value::Int));
                let chain = Chain::new(self.parameter());
                self.statement_closure(Kind::Scope, 'i', chain, "instances", Vec::new(), None);
                if let Some(count) = count {
                    self.simple("count", vec![count]);
                }
            }
            Event::Key(path) => {
                let path = self.operable(path, Value::Dyn);
                self.simple("key", vec![path]);
            }
            Event::End => self.close(),
        }
    }

    fn take_chain(&mut self) -> (Chain, Option<DefId>) {
        self.context().chain.take().expect("a chain")
    }

    fn prefix(&mut self, prefix: &Prefix) {
        let (method, arguments) = match prefix {
            Prefix::Each(count) => ("each", vec![self.argument(count, Value::Int)]),
            Prefix::EachAs(count, index) => {
                let count = self.argument(count, Value::Int);
                let (chain, target) = self.take_chain();
                let name = self.temporary("k");
                let head = match self.names[*index].as_str() {
                    "" => format!("const [{name}] = "),
                    index => format!("const [{name}, {index}] = "),
                };
                let lines = self.chain_lines(head.len(), chain, "eachAs", vec![count]);
                self.statement(&head, lines);
                self.context().chain = Some((Chain::new(name), target));
                return;
            }
            Prefix::Count(range) => ("count", vec![self.range(range, "range", Value::Int)]),
            Prefix::Open => ("open", Vec::new()),
            Prefix::UntilBlank => ("untilBlank", Vec::new()),
            Prefix::UntilBlankOrEof => ("untilBlankOrEof", Vec::new()),
            Prefix::UntilString(text) => ("until", vec![Js::name(quoted(text))]),
            Prefix::UntilNumber(value) => ("untilNumber", vec![number_literal(*value)]),
            Prefix::UntilBigInt(digits) => ("untilBigint", vec![Js::name(quoted(digits))]),
            Prefix::Line => ("line", Vec::new()),
        };
        if let Some((chain, _)) = &mut self.context().chain {
            chain.push(method, arguments);
        }
    }

    fn in_read(&self) -> bool {
        matches!(self.contexts.last().expect("a context").kind, Kind::Read)
    }

    /// The value of a reader chain that finishes in the current context.
    fn finish_chain(&mut self, finish: &Finish) {
        let (mut chain, target) = self.take_chain();
        let in_read = self.in_read();
        match finish {
            Finish::Read(leaf) => {
                let leaf = self.leaf(leaf);
                let head = match target {
                    Some(def) if !in_read && !self.names[def].is_empty() => {
                        format!("const {} = ", self.names[def])
                    }
                    _ if in_read => "return ".to_owned(),
                    _ => String::new(),
                };
                let lines = self.chain_lines(head.len(), chain, "read", vec![leaf]);
                if in_read {
                    let value = target.map_or(Bind::Skip, Bind::Var);
                    self.context().tail = Some((lines, value));
                } else {
                    self.statement(&head, lines);
                }
            }
            Finish::If(condition) => {
                let condition = self.argument(condition, Value::Bool);
                if chain.calls.len() >= 2 {
                    chain = self.bind_chain(chain);
                }
                let indent = self.indent();
                self.contexts.push(Context {
                    kind: Kind::If(Box::new(IfArms {
                        call: format!("{}.if(", chain.js().text),
                        condition: condition.text,
                        arms: Vec::new(),
                    })),
                    id: usize::MAX,
                    indent,
                    lines: Vec::new(),
                    parameter: String::new(),
                    closing: Closing {
                        statement: !in_read,
                        ..Closing::default()
                    },
                    chain: None,
                    tail: None,
                });
                self.open(Kind::Read, 'r', Closing::default());
                let parameter = self.parameter();
                self.context().chain = Some((Chain::new(parameter), target));
            }
            _ => {
                let (kind, letter, method, leading) = match finish {
                    Finish::Block => (Kind::Scope, 's', "block", Vec::new()),
                    Finish::Pattern => (Kind::Scope, 's', "pattern", Vec::new()),
                    Finish::Choice => (Kind::Choice, 'c', "choice", Vec::new()),
                    Finish::Keyed { count, by, base } => {
                        let count = self.argument(count, Value::Int);
                        let leading = vec![count, Js::name(quoted(by)), number_literal(*base)];
                        (Kind::Scope, 's', "keyed", leading)
                    }
                    Finish::Read(_) | Finish::If(_) => unreachable!("handled above"),
                };
                let target = Some(target.map_or(Bind::Skip, Bind::Var));
                self.statement_closure(kind, letter, chain, method, leading, target);
            }
        }
    }

    /// Open a function that a call ends: `chain.method(leading, (s1) => {`,
    /// as a statement of the current context or the value of a `Read`
    /// function. The call's value is `target` and the function's, as a
    /// pair, where `target` is given, and the function's otherwise.
    fn statement_closure(
        &mut self,
        kind: Kind,
        letter: char,
        mut chain: Chain,
        method: &str,
        mut leading: Vec<Js>,
        target: Option<Bind>,
    ) {
        let id = self.next_closure;
        let exports = self.exports_bind(id);
        let pattern = match target {
            Some(target) => Bind::Tuple(vec![target, exports]),
            None => exports,
        };
        let statement = !self.in_read();
        let head = if statement {
            pattern_text(&pattern, &self.names).map_or(0, |text| "const  = ".len() + text.len())
        } else {
            "return ".len()
        };
        // A function makes a chain of more than two calls one call to a
        // line.
        if chain.calls.len() >= 2 {
            chain = self.bind_chain(chain);
        }
        // The call's head stays on one line with the function's.
        let call = |chain: &Chain, leading: &[Js]| {
            let texts: Vec<&str> = leading.iter().map(|a| a.text.as_str()).collect();
            let mut call = format!("{}.{method}(", chain.js().text);
            for text in texts {
                call.push_str(text);
                call.push_str(", ");
            }
            call
        };
        while !self.fits(head + call(&chain, &leading).len() + "(s1) => {".len()) {
            let widest = leading
                .iter()
                .enumerate()
                .filter(|(_, argument)| movable(argument))
                .max_by_key(|(_, argument)| argument.text.len())
                .map(|(index, _)| index);
            if let Some(index) = widest {
                leading[index] = self.hoist(&leading[index]);
            } else if !chain.calls.is_empty() {
                chain = self.bind_chain(chain);
            } else {
                break;
            }
        }
        let call = call(&chain, &leading);
        self.open(
            kind,
            letter,
            Closing {
                call,
                pattern: Some(pattern),
                statement,
            },
        );
    }

    /// The object of the definitions that function `id` returns.
    fn exports_bind(&mut self, id: usize) -> Bind {
        let exports = self.exports[id].clone();
        if exports.is_empty() {
            Bind::Skip
        } else {
            Bind::Out(self.temporary("o"), exports)
        }
    }

    fn open(&mut self, kind: Kind, letter: char, closing: Closing) {
        let id = self.next_closure;
        self.next_closure += 1;
        let parent = self.contexts.last().expect("the root stays");
        // The arms of an `if` are its arguments, one level further in.
        let indent = match parent.kind {
            Kind::If(_) => parent.indent + 2,
            _ => parent.indent + 1,
        };
        let parameter = format!("{letter}{}", self.contexts.len());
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
    }

    fn arm(&mut self, def: DefId, labels: &[String], modifier: &Modifier, payload: &Payload) {
        let discard = self.program.definitions[def].name == "_";
        let mut labels = Self::strings(labels);
        if !self.fits(labels.text.len() + 40) {
            labels = self.hoist(&labels);
        }
        let mut chain = Chain::new(self.parameter());
        if discard {
            chain.push("discard", vec![labels]);
        } else {
            let name = Js::name(quoted(&self.program.definitions[def].name));
            chain.push("arm", vec![name, labels]);
        }
        match modifier {
            Modifier::None => {}
            Modifier::Optional => chain.push("optional", Vec::new()),
            Modifier::Many => chain.push("many", Vec::new()),
            Modifier::RequiredWhen(condition) => {
                let condition = self.argument(condition, Value::Bool);
                chain.push("requiredWhen", vec![condition]);
            }
        }
        let value = self.program.definitions[def].value;
        let mut payload = payload;
        loop {
            match payload {
                Payload::Read(leaf) => {
                    let leaf = self.leaf(leaf);
                    self.arm_statement(def, chain, "read", vec![leaf]);
                }
                Payload::ReadOr(scalar, default) => {
                    let scalar = self.scalar(scalar, true);
                    let default = self.argument(default, value);
                    self.arm_statement(def, chain, "readOr", vec![scalar, default]);
                }
                Payload::Block => {
                    // A discarded arm's block returns the function's value
                    // alone.
                    let target = (!discard).then_some(Bind::Var(def));
                    self.statement_closure(Kind::Scope, 's', chain, "block", Vec::new(), target);
                }
                Payload::After | Payload::Inline => {
                    if chain.calls.len() >= 2 {
                        chain = self.bind_chain(chain);
                    }
                    let method = match payload {
                        Payload::After => "after",
                        _ => "inline",
                    };
                    // The function's end decides whether the call gives the
                    // field alone or with the block's names, so leave room
                    // for both.
                    let head = match self.names[def].as_str() {
                        name if !discard && !name.is_empty() => {
                            format!("const [{name}, o1234] = ").len()
                        }
                        _ => 0,
                    };
                    let call = |chain: &Chain| format!("{}.{method}(", chain.js().text);
                    if !chain.calls.is_empty()
                        && !self.fits(head + call(&chain).len() + "(r1) => {".len())
                    {
                        chain = self.bind_chain(chain);
                    }
                    let call = call(&chain);
                    self.open(
                        Kind::Read,
                        'r',
                        Closing {
                            call,
                            pattern: None,
                            statement: true,
                        },
                    );
                    let parameter = self.parameter();
                    self.context().chain = Some((Chain::new(parameter), Some(def)));
                }
                Payload::Keyed {
                    low,
                    high,
                    payload: inner,
                } => {
                    let low = self.argument(low, Value::Int);
                    let high = self.argument(high, Value::Int);
                    chain.push("keyed", vec![low, high]);
                    payload = inner;
                    continue;
                }
            }
            break;
        }
    }

    fn arm_statement(&mut self, def: DefId, chain: Chain, method: &str, arguments: Vec<Js>) {
        let discard = self.program.definitions[def].name == "_";
        let head = match self.names[def].as_str() {
            name if !discard && !name.is_empty() => format!("const {name} = "),
            _ => String::new(),
        };
        let lines = self.chain_lines(head.len(), chain, method, arguments);
        self.statement(&head, lines);
    }

    /// Close the innermost function and write it into its parent.
    fn close(&mut self) {
        let context = self.contexts.pop().expect("an open function");
        match context.kind {
            Kind::Read => self.close_read(context),
            Kind::If(_) => unreachable!("an if closes with its last arm"),
            Kind::Root => unreachable!("the root stays open"),
            Kind::Scope | Kind::Arms | Kind::Choice => self.close_block(context),
        }
    }

    /// The `return` of the object of `defs`, at `indent`.
    fn return_lines(&self, defs: &[DefId], indent: usize) -> Vec<Line> {
        let entries: Vec<String> = defs
            .iter()
            .map(|def| {
                let (name, access) = (&self.names[*def], &self.access[*def]);
                if name == access {
                    name.clone()
                } else {
                    format!("{name}: {access}")
                }
            })
            .collect();
        let one_line = format!("return {{ {} }};", entries.join(", "));
        if indent * TAB + one_line.len() <= LINE_WIDTH {
            return vec![Line {
                indent,
                text: one_line,
            }];
        }
        let mut lines = vec![Line {
            indent,
            text: "return {".into(),
        }];
        for entry in entries {
            lines.push(Line {
                indent: indent + 1,
                text: format!("{entry},"),
            });
        }
        lines.push(Line {
            indent,
            text: "};".into(),
        });
        lines
    }

    /// A function of statements, which returns the object of its exports.
    fn close_block(&mut self, mut context: Context) {
        let exports = self.exports[context.id].clone();
        if !exports.is_empty() {
            let lines = self.return_lines(&exports, context.indent);
            context.lines.extend(lines);
        }
        let parameter = if mentions(&context.lines, &context.parameter) {
            format!("({})", context.parameter)
        } else {
            "()".into()
        };
        self.write_closure(context.closing, &parameter, Body::Block(context.lines));
    }

    /// Write the call that a function ends, with the function: on one line
    /// for a function of one expression where it fits, and as a block
    /// otherwise.
    fn write_closure(&mut self, closing: Closing, parameter: &str, body: Body) {
        let Closing {
            call,
            pattern,
            statement,
        } = closing;
        let indent = self.indent();
        let head = if statement {
            pattern
                .as_ref()
                .and_then(|pattern| pattern_text(pattern, &self.names))
                .map_or(0, |text| "const  = ".len() + text.len())
        } else {
            "return ".len()
        };
        let lines = match body {
            Body::Concise(text) => {
                let line = format!("{call}{parameter} => {text})");
                if self.fits(head + line.len() + 1) {
                    vec![Line { indent, text: line }]
                } else {
                    vec![
                        Line {
                            indent,
                            text: format!("{call}{parameter} => {{"),
                        },
                        Line {
                            indent: indent + 1,
                            text: format!("return {text};"),
                        },
                        Line {
                            indent,
                            text: "})".into(),
                        },
                    ]
                }
            }
            Body::Block(lines) if lines.is_empty() => vec![Line {
                indent,
                text: format!("{call}{parameter} => {{}})"),
            }],
            Body::Block(body) => {
                let mut lines = vec![Line {
                    indent,
                    text: format!("{call}{parameter} => {{"),
                }];
                lines.extend(body);
                lines.push(Line {
                    indent,
                    text: "})".into(),
                });
                lines
            }
        };
        self.write_lines(pattern.unwrap_or(Bind::Skip), statement, lines);
    }

    /// Write the lines of a call into the current context: as a statement
    /// taking apart its value, or as the value of a `Read` function.
    fn write_lines(&mut self, pattern: Bind, statement: bool, mut lines: Vec<Line>) {
        if !statement {
            self.context().tail = Some((lines, pattern));
            return;
        }
        let Some(text) = pattern_text(&pattern, &self.names) else {
            self.statement("", lines);
            return;
        };
        let head = format!("const {text} = ");
        let semicolon = usize::from(lines.len() == 1);
        if lines[0].indent * TAB + head.len() + lines[0].text.len() + semicolon <= LINE_WIDTH {
            self.statement(&head, lines);
        } else {
            // Take the value apart after the statement.
            let name = self.temporary("t");
            lines[0].text.insert_str(0, &format!("const {name} = "));
            lines.last_mut().expect("a line").text.push(';');
            self.context().lines.extend(lines);
            self.line(format!("{head}{name};"));
        }
        self.bind(&pattern);
    }

    /// Reach the definitions that `pattern` binds in objects through them.
    fn bind(&mut self, pattern: &Bind) {
        match pattern {
            Bind::Out(name, defs) => {
                for def in defs {
                    self.access[*def] = format!("{name}.{}", self.names[*def]);
                }
            }
            Bind::Tuple(items) => {
                for item in items {
                    self.bind(item);
                }
            }
            Bind::Var(_) | Bind::Skip => {}
        }
    }

    /// A function whose value is a reader chain.
    fn close_read(&mut self, context: Context) {
        let (tail, value) = context.tail.unwrap_or_else(|| (Vec::new(), Bind::Skip));
        let parent_is_if = matches!(self.contexts.last().expect("a parent").kind, Kind::If(_));
        if parent_is_if {
            let arm = Arm {
                parameter: context.parameter,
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
        let is_type = matches!(closing.pattern, Some(Bind::Var(def)) if self.program.definitions[def].kind == DefKind::Type);
        if closing.pattern.is_none() {
            closing.pattern = Some(value.clone());
        }
        let mut body = context.lines;
        let mut tail = tail;
        if is_type && matches!(value, Bind::Tuple(_)) {
            let name = self.temporary("t");
            let head = format!("const {} = ", first_pattern(&value, &name));
            tail[0].text.insert_str(0, &head);
            tail.last_mut().expect("a line").text.push(';');
            body.append(&mut tail);
            tail = vec![Line {
                indent: context.indent,
                text: name,
            }];
        }
        let parameter =
            if mentions(&body, &context.parameter) || mentions(&tail, &context.parameter) {
                format!("({})", context.parameter)
            } else {
                "()".into()
            };
        let body = match &tail[..] {
            [only] if body.is_empty() => Body::Concise(only.text.clone()),
            _ => {
                body.extend(return_lines(tail));
                Body::Block(body)
            }
        };
        self.write_closure(closing, &parameter, body);
    }

    /// Write `k1.if(condition, (r2) => ..., (r2) => ...)` once both arms
    /// are known, with its arguments one to a line.
    fn close_if(&mut self, context: Context) {
        let Kind::If(arms) = context.kind else {
            unreachable!("an if context");
        };
        let IfArms {
            call,
            condition,
            arms,
        } = *arms;
        let value = Bind::Tuple(arms.iter().map(|arm| arm.value.clone()).collect());
        let indent = context.indent;
        let mut lines = vec![
            Line { indent, text: call },
            Line {
                indent: indent + 1,
                text: format!("{condition},"),
            },
        ];
        for arm in arms {
            let parameter =
                if mentions(&arm.lines, &arm.parameter) || mentions(&arm.tail, &arm.parameter) {
                    format!("({})", arm.parameter)
                } else {
                    "()".into()
                };
            if let [only] = &arm.tail[..]
                && arm.lines.is_empty()
            {
                let text = format!("{parameter} => {},", only.text);
                if (indent + 1) * TAB + text.len() <= LINE_WIDTH {
                    lines.push(Line {
                        indent: indent + 1,
                        text,
                    });
                    continue;
                }
            }
            lines.push(Line {
                indent: indent + 1,
                text: format!("{parameter} => {{"),
            });
            lines.extend(arm.lines);
            lines.extend(return_lines(arm.tail));
            lines.push(Line {
                indent: indent + 1,
                text: "},".into(),
            });
        }
        lines.push(Line {
            indent,
            text: ")".into(),
        });
        self.write_lines(value, context.closing.statement, lines);
    }

    fn finish(mut self) -> String {
        let program = self.program;
        let handle_names = std::mem::take(&mut self.handle_names);
        let mut interface = Vec::new();
        let mut entries = Vec::new();
        for ((spec, source), name) in program.handles.iter().zip(&handle_names) {
            let (value, depth, presence) = handle_parts(spec);
            let arguments = [quoted(value), depth.clone(), quoted(presence)];
            let field = format!("  readonly {name}: Field<{}>;", arguments.join(", "));
            if field.len() <= LINE_WIDTH {
                interface.push(field);
            } else {
                let lines = type_argument_lines(spec, "    ");
                interface.push(format!("  readonly {name}: Field<\n{lines}\n  >;"));
            }
            let source = match source {
                HandleSource::Same(def)
                | HandleSource::Required(def)
                | HandleSource::Maybe(def)
                    if self.declared[*def] != Declared::No =>
                {
                    &HandleSource::Declared
                }
                source => source,
            };
            let mut value = match source {
                HandleSource::Same(def) => self.access[*def].clone(),
                HandleSource::Required(def) => format!("b.required({})", self.access[*def]),
                HandleSource::Maybe(def) => format!("{}.maybe()", self.access[*def]),
                HandleSource::Declared => {
                    let temporary = self.temporary("h");
                    self.line(format!("const {temporary} = Field.declared({{"));
                    let indent = self.indent() + 1;
                    let pad = "  ".repeat(indent);
                    for line in path_lines(&spec.path, indent).lines() {
                        let text = line.strip_prefix(&pad).unwrap_or(line).to_owned();
                        self.context().lines.push(Line { indent, text });
                    }
                    for (key, text) in [
                        ("valueType", quoted(value)),
                        ("depth", depth),
                        ("presence", quoted(presence)),
                    ] {
                        self.context().lines.push(Line {
                            indent,
                            text: format!("{key}: {text},"),
                        });
                    }
                    self.line("});".into());
                    temporary
                }
            };
            let key = if name == "__proto__" {
                "[\"__proto__\"]".to_owned()
            } else {
                name.clone()
            };
            if 2 * TAB + key.len() + ": ".len() + value.len() + 1 > LINE_WIDTH
                && value.contains(['.', '('])
            {
                let temporary = self.temporary("h");
                self.line(format!("const {temporary} = {value};"));
                value = temporary;
            }
            entries.push(if key == value {
                key
            } else {
                format!("{key}: {value}")
            });
        }
        let mut handles = Vec::new();
        if entries.is_empty() {
            handles.push("const handles: Handles = {};".to_owned());
        } else {
            handles.push("const handles: Handles = {".to_owned());
            for entry in &entries {
                if 2 * TAB + entry.len() + ",".len() <= LINE_WIDTH {
                    handles.push(format!("  {entry},"));
                } else {
                    let (key, value) = entry.split_once(": ").expect("an entry");
                    handles.push(format!("  {key}:"));
                    handles.push(format!("    {value},"));
                }
            }
            handles.push("};".to_owned());
        }
        let root = self.contexts.pop().expect("the root");
        let mut body = String::new();
        for line in &root.lines {
            if !line.text.is_empty() {
                body.push_str(&"  ".repeat(line.indent));
                body.push_str(&line.text);
            }
            body.push('\n');
        }
        // The values of the handles object use names of the program alone.
        let mut uses = body.clone();
        for entry in &entries {
            uses.push_str(
                entry
                    .split_once(": ")
                    .map_or(entry.as_str(), |(_, value)| value),
            );
            uses.push('\n');
        }
        for line in handles {
            body.push_str("  ");
            body.push_str(&line);
            body.push('\n');
        }
        let structure = if interface.is_empty() {
            "export interface Handles {}\n".to_owned()
        } else {
            format!(
                "export interface Handles {{\n{}\n}}\n",
                interface.join("\n")
            )
        };
        let mut text = if self.approx_constant {
            String::from("// oxlint-disable oxc/approx-constant\n")
        } else {
            String::new()
        };
        text.push_str(&import_line(&uses, !interface.is_empty()));
        text.push('\n');
        text.push_str(&structure);
        text.push_str("\nexport function builder(): [SpecBuilder, Handles] {\n");
        text.push_str(&body);
        text.push_str("  return [b, handles];\n}\n");
        text.push_str(
            "\nif (import.meta.main) {\n  const [b] = builder();\n  process.stdout.write(b.source());\n}\n",
        );
        text
    }
}

/// The lines of `return value;`.
fn return_lines(mut tail: Vec<Line>) -> Vec<Line> {
    tail[0].text.insert_str(0, "return ");
    tail.last_mut().expect("a line").text.push(';');
    tail
}

/// The next name with `prefix` in `numbers`.
fn next_name(numbers: &mut HashMap<String, usize>, prefix: &str) -> String {
    let number = numbers.entry(prefix.to_owned()).or_insert(0);
    *number += 1;
    format!("{prefix}{number}")
}

/// Append `text` to a template's text, escaped so that it reads as `text`:
/// a backslash, a backtick and `${` are escaped, and everything outside
/// printable ASCII is a `\u` escape.
fn push_template(template: &mut String, text: &str) {
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => template.push_str("\\\\"),
            '`' => template.push_str("\\`"),
            '$' if characters.peek() == Some(&'{') => template.push_str("\\$"),
            ' '..='~' => template.push(character),
            _ => {
                let mut units = [0; 2];
                for unit in character.encode_utf16(&mut units) {
                    template.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
}

fn packing_text(packing: Packing) -> &'static str {
    match packing {
        Packing::Full => "full",
        Packing::Lower { diagonal, by_rows } => match (diagonal, by_rows) {
            (false, true) => "lower by rows",
            (false, false) => "lower by columns",
            (true, true) => "lower diagonal by rows",
            (true, false) => "lower diagonal by columns",
        },
        Packing::Upper { diagonal, by_rows } => match (diagonal, by_rows) {
            (false, true) => "upper by rows",
            (false, false) => "upper by columns",
            (true, true) => "upper diagonal by rows",
            (true, false) => "upper diagonal by columns",
        },
    }
}
