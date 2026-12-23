//! TypeScript expressions of the builder API for postfix Iris expressions.
//!
//! Every operator is a method, so an expression is a chain of calls. oxfmt
//! puts each call of a chain on a line of its own when the chain has more
//! than two calls and one of them has an argument that it does not take
//! for simple, so an operand that would make such a chain moves into a
//! `const` first, as does one that makes an expression too wide. An operand
//! that uses the binder of a comprehension moves into the body of the
//! binder's function, which then has statements.
use super::quoted;
use crate::program::{Binary, DefId, DefKind, Definition, Expr, Function, Op, Quantifier, Value};
use std::collections::HashMap;

/// oxfmt's `printWidth`.
pub(super) const LINE_WIDTH: usize = 100;
/// The columns of one level of indentation.
pub(super) const TAB: usize = 2;
/// The widest operand that stays inline.
const WIDEST: usize = 60;
/// The narrowest width an operand gets, however deep its block.
const NARROWEST: usize = 24;
/// The columns of `const e123 = ` and `;` around a value of its own.
const CONST: usize = 14;
/// The longest operand that stays where it is however wide its expression.
const SHORT: usize = 8;

/// A TypeScript expression with what oxfmt sees in it: the calls of its
/// member chain and whether its arguments are simple. oxfmt takes an
/// argument of a call of a chain for simple when it is a literal, a name
/// or a member of one, an array of arguments simple one level in, or a
/// call with at most two arguments simple one level in; one level in, a
/// call is simple without arguments only.
#[derive(Debug, Clone)]
pub(super) struct Js {
    /// The text; a line break is followed by the indentation from the
    /// column of the statement that holds it.
    pub(super) text: String,
    /// The call expressions of its member chain, its head's included.
    pub(super) calls: usize,
    /// Whether a call of its chain has an argument that is not simple.
    pub(super) complex: bool,
    /// Whether it is a simple argument of a call of a chain.
    pub(super) simple: bool,
    /// Whether it is simple one level further in.
    pub(super) inner: bool,
    /// The items of an array literal, which oxfmt puts on lines of their
    /// own when the array is too wide.
    pub(super) items: Option<Vec<String>>,
}

impl Js {
    /// A name, a member of a name or a literal.
    pub(super) fn name(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            calls: 0,
            complex: false,
            simple: true,
            inner: true,
            items: None,
        }
    }

    /// Text that is never simple, such as a tagged template or a function.
    pub(super) fn opaque(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            calls: 0,
            complex: false,
            simple: false,
            inner: false,
            items: None,
        }
    }

    /// `callee(arguments)`.
    pub(super) fn call(callee: &str, arguments: &[Js]) -> Self {
        Self::name(callee).method_text(callee, arguments, false)
    }

    /// `self.method(arguments)`.
    pub(super) fn method(&self, method: &str, arguments: &[Js]) -> Self {
        let callee = format!("{}.{method}", self.text);
        self.method_text(&callee, arguments, true)
    }

    fn method_text(&self, callee: &str, arguments: &[Js], chained: bool) -> Self {
        let texts: Vec<&str> = arguments.iter().map(|a| a.text.as_str()).collect();
        let simple_arguments = arguments.len() <= 2 && arguments.iter().all(|a| a.inner);
        Self {
            text: format!("{callee}({})", texts.join(", ")),
            calls: if chained { self.calls + 1 } else { 1 },
            complex: (chained && self.complex) || arguments.iter().any(|a| !a.simple),
            simple: self.simple && simple_arguments,
            inner: self.inner && arguments.is_empty(),
            items: None,
        }
    }

    /// `[items]`.
    pub(super) fn array(items: &[Js]) -> Self {
        let texts: Vec<&str> = items.iter().map(|a| a.text.as_str()).collect();
        Self {
            text: format!("[{}]", texts.join(", ")),
            calls: 0,
            complex: false,
            simple: items.iter().all(|item| item.inner),
            inner: items.is_empty(),
            items: Some(texts.iter().map(|text| (*text).to_owned()).collect()),
        }
    }

    /// Whether oxfmt keeps the chain on one line when it fits.
    pub(super) fn flat(&self) -> bool {
        self.calls <= 2 || !self.complex
    }

    /// Whether the text is one line.
    pub(super) fn single(&self) -> bool {
        !self.text.contains('\n')
    }
}

/// A rendered operand.
#[derive(Debug, Clone)]
pub(super) struct Operand {
    pub(super) js: Js,
    pub(super) value: Value,
    /// A JavaScript literal: it needs `lit(..)` before a method.
    bare: bool,
    /// The binders of enclosing comprehensions the text uses.
    binders: Vec<DefId>,
    /// The statements moved into binders' functions before the operand's
    /// first part: later ones belong to it.
    start: usize,
    /// A comprehension, whose function oxfmt keeps on one line only as a
    /// statement's value or a function's body.
    pub(super) comprehension: bool,
}

/// Whether the builder coerces a `from` operand where it wants `to`.
fn coerces(from: Value, to: Value) -> bool {
    from == to || from == Value::Dyn || to == Value::Dyn
}

impl Operand {
    /// The operand named `name`, a `const` that holds it.
    pub(super) fn renamed(self, name: String) -> Self {
        Self {
            js: Js::name(name),
            bare: false,
            comprehension: false,
            ..self
        }
    }

    /// The text as the receiver of a builder method.
    fn receiver(&self) -> Js {
        if self.bare {
            Js::call("lit", std::slice::from_ref(&self.js))
        } else {
            self.js.clone()
        }
    }

    /// The text made dynamic, as a receiver.
    fn dynamic(&self) -> Js {
        self.receiver().method("dynamic", &[])
    }

    /// The text as an argument where the builder wants a `want`.
    pub(super) fn argument(&self, want: Value) -> Js {
        if coerces(self.value, want) {
            self.js.clone()
        } else {
            self.dynamic()
        }
    }

    /// The text as an argument where the builder wants an expression of
    /// type `want`, not a literal.
    pub(super) fn operable(&self, want: Value) -> Js {
        if coerces(self.value, want) {
            self.receiver()
        } else {
            self.dynamic()
        }
    }
}

/// An int literal: a number within JavaScript's safe integers, `intLit` of
/// a bigint beyond them.
pub(super) fn int_literal(value: i64) -> Js {
    const SAFE: i64 = (1 << 53) - 1;
    if (-SAFE..=SAFE).contains(&value) {
        Js::name(value.to_string())
    } else {
        Js::call("intLit", &[Js::name(format!("{value}n"))])
    }
}

/// `value` where the builder takes a `number | bigint`: a `bigint`
/// literal beyond the safe integers.
pub(super) fn number_literal(value: i64) -> Js {
    const SAFE: i64 = (1 << 53) - 1;
    if (-SAFE..=SAFE).contains(&value) {
        Js::name(value.to_string())
    } else {
        Js::name(format!("{value}n"))
    }
}

fn float_literal(value: f64) -> Js {
    Js::call("floatLit", &[Js::name(format!("{value:?}"))])
}

/// Whether oxlint's `oxc/approx-constant` takes the literal of `value` for
/// one of the `Math` constants. The rule reads a literal as Rust prints its
/// value, without a sign, and refuses one of five characters or more that is
/// the start of a constant or the constant rounded to as many decimals; see
/// <https://github.com/oxc-project/oxc/blob/main/crates/oxc_linter/src/rules/oxc/approx_constant.rs>.
fn approximates_math_constant(value: f64) -> bool {
    use std::f64::consts as c;
    const SHORTEST: usize = 5;
    const MATH_CONSTANTS: [f64; 8] = [
        c::E,
        c::LN_10,
        c::LN_2,
        c::LOG2_E,
        c::LOG10_E,
        c::PI,
        c::FRAC_1_SQRT_2,
        c::SQRT_2,
    ];
    let text = value.abs().to_string();
    text.len() >= SHORTEST
        && MATH_CONSTANTS.iter().any(|constant| {
            constant.to_string().starts_with(&text)
                || format!("{constant:.*}", text.len() - 2) == text
        })
}

/// The width an operand gets at `column`.
pub(super) fn room(column: usize) -> usize {
    LINE_WIDTH
        .saturating_sub(column + CONST)
        .clamp(NARROWEST, WIDEST)
}

/// The nesting of each comprehension's binder in `expr`: 0 for one that no
/// other comprehension's function holds.
fn binder_depths(expr: &Expr) -> HashMap<DefId, usize> {
    let mut depths = HashMap::new();
    // The binders of the comprehensions in each operand.
    let mut stack: Vec<Vec<DefId>> = Vec::new();
    let pop = |stack: &mut Vec<Vec<DefId>>| stack.pop().unwrap_or_default();
    for op in &expr.ops {
        let popped = match op {
            Op::Neg | Op::Not | Op::Is(_) | Op::MemberOf(_) | Op::Member(_) | Op::Call(_) => 1,
            Op::Binary(_) | Op::At => 2,
            Op::Comprehension { binder, filter, .. } => {
                let mut inside = pop(&mut stack);
                if *filter {
                    inside.extend(pop(&mut stack));
                }
                for nested in &inside {
                    *depths.entry(*nested).or_insert(0) += 1;
                }
                let mut all = pop(&mut stack);
                all.extend(inside);
                all.push(*binder);
                depths.entry(*binder).or_insert(0);
                stack.push(all);
                continue;
            }
            _ => 0,
        };
        let mut all = Vec::new();
        for _ in 0..popped {
            all.extend(pop(&mut stack));
        }
        stack.push(all);
    }
    depths
}

/// A statement moved into the function of a binder.
struct Pending {
    binder: DefId,
    order: usize,
    text: String,
}

/// Renders expressions with the names of the program's definitions.
pub(super) struct Renderer<'a> {
    /// How each definition is named where the expression is.
    pub(super) names: &'a [String],
    pub(super) definitions: &'a [Definition],
    /// The column of the statement that the expression is for.
    pub(super) column: usize,
    /// Statements to write before that statement, which the expression
    /// moved out of itself: `const e1 = ...;`.
    pub(super) hoisted: Vec<String>,
    /// Gives a numbered name of the program, such as `e1` for `e`.
    pub(super) temporary: &'a mut dyn FnMut(&str) -> String,
    pending: Vec<Pending>,
    /// The statements moved into binders' functions so far.
    order: usize,
    depths: HashMap<DefId, usize>,
    /// Whether a float literal is one that oxlint's `oxc/approx-constant`
    /// refuses.
    pub(super) approx_constant: bool,
}

impl<'a> Renderer<'a> {
    pub(super) fn new(
        names: &'a [String],
        definitions: &'a [Definition],
        column: usize,
        temporary: &'a mut dyn FnMut(&str) -> String,
    ) -> Self {
        Self {
            names,
            definitions,
            column,
            hoisted: Vec::new(),
            temporary,
            pending: Vec::new(),
            approx_constant: false,
            order: 0,
            depths: HashMap::new(),
        }
    }

    /// The column of the statements of the innermost function that
    /// `binders` need, or of the statement.
    fn column_of(&self, binders: &[DefId]) -> usize {
        binders
            .iter()
            .filter_map(|binder| self.depths.get(binder))
            .max()
            .map_or(self.column, |depth| self.column + TAB * (depth + 1))
    }

    fn leaf(&self, js: Js, value: Value, bare: bool) -> Operand {
        Operand {
            js,
            value,
            bare,
            binders: Vec::new(),
            start: self.order,
            comprehension: false,
        }
    }

    fn reference(&self, def: DefId) -> Operand {
        let definition = &self.definitions[def];
        let value = match definition.kind {
            DefKind::Index => Value::Int,
            _ => definition.value.in_expression(),
        };
        let mut operand = self.leaf(Js::name(self.names[def].clone()), value, false);
        if definition.kind == DefKind::Binder {
            operand.binders.push(def);
        }
        operand
    }

    /// Render `expr`.
    pub(super) fn render(&mut self, expr: &Expr) -> Operand {
        self.depths = binder_depths(expr);
        let mut stack: Vec<Operand> = Vec::new();
        for op in &expr.ops {
            let operand = match op {
                Op::Int(value) => {
                    let literal = int_literal(*value);
                    let bare = literal.calls == 0;
                    self.leaf(literal, Value::Int, bare)
                }
                Op::BigInt(digits) => {
                    self.leaf(Js::name(format!("{digits}n")), Value::BigInt, true)
                }
                Op::Float(value) => {
                    self.approx_constant |= approximates_math_constant(*value);
                    self.leaf(float_literal(*value), Value::Float, false)
                }
                Op::Str(text) => {
                    let literal = self.leaf(Js::name(quoted(text)), Value::Str, true);
                    if literal.js.text.len() > room(self.column) {
                        self.hoist(literal)
                    } else {
                        literal
                    }
                }
                Op::Bool(value) => self.leaf(Js::name(value.to_string()), Value::Bool, true),
                Op::Ref(def) => self.reference(*def),
                Op::Name(name) => {
                    let js = Js::call("name", &[Js::name(quoted(name))]);
                    self.leaf(js, Value::Dyn, false)
                }
                Op::Neg | Op::Not => {
                    let operand = self.take(&mut stack);
                    let negate = matches!(op, Op::Neg);
                    let typed = if negate {
                        operand.value.additive()
                    } else {
                        coerces(operand.value, Value::Bool)
                    };
                    if negate && typed && operand.bare && !operand.js.text.starts_with('-') {
                        let mut negated = operand;
                        negated.js.text.insert(0, '-');
                        negated
                    } else {
                        let value = if typed { operand.value } else { Value::Dyn };
                        let method = if negate { "neg" } else { "not" };
                        self.method(operand, typed, method, Vec::new(), value)
                    }
                }
                Op::Binary(binary) => {
                    let right = self.take(&mut stack);
                    let left = self.take(&mut stack);
                    self.binary(*binary, left, right)
                }
                Op::Is(tag) => {
                    let left = self.take(&mut stack);
                    let typed = fields(&left);
                    let tag = self.leaf(Js::name(quoted(tag)), Value::Str, true);
                    self.method(left, typed, "is", vec![(tag, Value::Str)], Value::Bool)
                }
                Op::MemberOf(def) => {
                    let left = self.take(&mut stack);
                    let typed = fields(&left);
                    let field = self.reference(*def);
                    let value = self.definitions[*def].value.in_expression();
                    self.method(left, typed, "get", vec![(field, Value::Dyn)], value)
                }
                Op::Member(name) => {
                    let left = self.take(&mut stack);
                    let typed = fields(&left);
                    let name = self.leaf(Js::name(quoted(name)), Value::Str, true);
                    self.method(left, typed, "member", vec![(name, Value::Str)], Value::Dyn)
                }
                Op::At => {
                    let index = self.take(&mut stack);
                    let left = self.take(&mut stack);
                    let value = left.value;
                    self.method(left, true, "at", vec![(index, Value::Int)], value)
                }
                Op::Call(function) => {
                    let operand = self.take(&mut stack);
                    self.function(*function, operand)
                }
                Op::Comprehension {
                    quantifier,
                    binder,
                    filter,
                } => {
                    let body = stack.pop().expect("a body");
                    let filter = filter.then(|| stack.pop().expect("a filter"));
                    let domain = self.take(&mut stack);
                    self.comprehension(*quantifier, *binder, domain, filter, body)
                }
            };
            stack.push(operand);
        }
        let operand = stack.pop().expect("an expression");
        assert!(
            self.pending.is_empty(),
            "every binder's function took its statements"
        );
        operand
    }

    /// The next operand on `stack`, as an operand of an operator: in a
    /// `const` when it is a comprehension.
    fn take(&mut self, stack: &mut Vec<Operand>) -> Operand {
        let operand = stack.pop().expect("an operand");
        if operand.comprehension {
            self.hoist(operand)
        } else {
            operand
        }
    }

    /// Move `operand` into a `const` of the statement, or of the function
    /// of the innermost binder it uses.
    fn hoist(&mut self, operand: Operand) -> Operand {
        self.hoist_as(operand, "e")
    }

    fn hoist_as(&mut self, operand: Operand, prefix: &str) -> Operand {
        let name = (self.temporary)(prefix);
        let statement = format!("const {name} = {};", operand.js.text);
        let innermost = operand
            .binders
            .iter()
            .copied()
            .max_by_key(|binder| self.depths.get(binder).copied().unwrap_or(0));
        match innermost {
            Some(binder) => {
                self.pending.push(Pending {
                    binder,
                    order: self.order,
                    text: statement,
                });
                self.order += 1;
            }
            None => self.hoisted.push(statement),
        }
        // A literal in a `const` is still a JavaScript value.
        Operand {
            js: Js::name(name),
            comprehension: false,
            ..operand
        }
    }

    /// Whether `operand` is worth a `const` of its own.
    fn movable(operand: &Operand) -> bool {
        operand.js.calls > 0 || operand.js.text.len() > SHORT || !operand.js.single()
    }

    /// `receiver.method(arguments)`, each argument wanted as its type,
    /// with operands moved into `const`s until oxfmt keeps the chain on a
    /// line that fits.
    fn method(
        &mut self,
        mut receiver: Operand,
        typed: bool,
        method: &str,
        mut arguments: Vec<(Operand, Value)>,
        value: Value,
    ) -> Operand {
        let text = |receiver: &Operand, arguments: &[(Operand, Value)]| {
            let head = if typed {
                receiver.receiver()
            } else {
                receiver.dynamic()
            };
            let arguments: Vec<Js> = arguments
                .iter()
                .map(|(operand, want)| operand.argument(*want))
                .collect();
            head.method(method, &arguments)
        };
        let mut binders = receiver.binders.clone();
        for (argument, _) in &arguments {
            binders.extend(argument.binders.iter().copied());
        }
        let width = room(self.column_of(&binders));
        let mut js = text(&receiver, &arguments);
        // Arguments that oxfmt does not take for simple move first, then
        // the receiver.
        if !js.flat() {
            for (argument, want) in &mut arguments {
                if !argument.argument(*want).simple {
                    *argument = self.hoist(argument.clone());
                }
            }
            js = text(&receiver, &arguments);
            if !js.flat() {
                receiver = self.hoist(receiver);
                js = text(&receiver, &arguments);
            }
        }
        while js.text.len() > width {
            // The widest operand that a `const` would shorten moves.
            let widest_argument = arguments
                .iter()
                .enumerate()
                .filter(|(_, (operand, _))| Self::movable(operand))
                .max_by_key(|(_, (operand, _))| operand.js.text.len())
                .map(|(index, (operand, _))| (index, operand.js.text.len()));
            let receiver_width = Self::movable(&receiver).then_some(receiver.js.text.len());
            match (widest_argument, receiver_width) {
                (Some((index, wide)), receiver_width)
                    if receiver_width.is_none_or(|r| wide >= r) =>
                {
                    let argument = arguments[index].0.clone();
                    arguments[index].0 = self.hoist(argument);
                }
                (_, Some(_)) => receiver = self.hoist(receiver),
                _ => break,
            }
            js = text(&receiver, &arguments);
        }
        let start = arguments
            .iter()
            .map(|(operand, _)| operand.start)
            .fold(receiver.start, usize::min);
        Operand {
            js,
            value,
            bare: false,
            binders,
            start,
            comprehension: false,
        }
    }

    fn binary(&mut self, binary: Binary, left: Operand, right: Operand) -> Operand {
        // The right operand coerces to the type of the left one.
        let typed = left.value == Value::Dyn
            || ((left.value == right.value || right.value == Value::Dyn)
                && binary.accepts(left.value));
        let value = if typed {
            binary.value(left.value, right.value)
        } else {
            binary.value(Value::Dyn, Value::Dyn)
        };
        let method = match binary {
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
        };
        // The right operand is written as the left one's type wants it.
        let want = if typed { left.value } else { Value::Dyn };
        self.method(left, typed, method, vec![(right, want)], value)
    }

    fn function(&mut self, function: Function, operand: Operand) -> Operand {
        let typed = match function {
            Function::Sum => operand.value.additive(),
            Function::Min | Function::Max => operand.value.ordered(),
            Function::Floor | Function::Ceil | Function::Round => {
                coerces(operand.value, Value::Float)
            }
            _ => true,
        };
        let value = function.value(if typed { operand.value } else { Value::Dyn });
        // `sum`, `min`, `max` and `flatten` take an expression, the others
        // a literal too.
        let operable = matches!(
            function,
            Function::Sum | Function::Min | Function::Max | Function::Flatten
        );
        let mut operand = operand;
        loop {
            let argument = if !typed {
                operand.dynamic()
            } else if operable {
                operand.operable(Value::Dyn)
            } else {
                operand.js.clone()
            };
            let js = Js::call(function.name(), &[argument]);
            let width = room(self.column_of(&operand.binders));
            if js.text.len() > width && Self::movable(&operand) {
                operand = self.hoist(operand);
                continue;
            }
            return Operand {
                js,
                value,
                bare: false,
                comprehension: false,
                ..operand
            };
        }
    }

    fn comprehension(
        &mut self,
        quantifier: Quantifier,
        binder: DefId,
        domain: Operand,
        filter: Option<Operand>,
        body: Operand,
    ) -> Operand {
        let mut binders: Vec<DefId> = domain.binders.clone();
        binders.extend(filter.iter().flat_map(|f| f.binders.iter().copied()));
        binders.extend(body.binders.iter().copied());
        binders.retain(|bound| *bound != binder);
        let start = filter
            .as_ref()
            .map_or(body.start, |filter| filter.start)
            .min(domain.start);
        // The statements moved into the binder's functions: the body's
        // after the filter's.
        let body_statements = self.statements_of(binder, body.start);
        let filter_statements = filter
            .as_ref()
            .map(|filter| self.statements_of(binder, filter.start))
            .unwrap_or_default();
        // A comprehension that does not need the binder moves out of the
        // function, which returns its value.
        let own = |operand: Operand, renderer: &mut Self| {
            if operand.comprehension && !operand.binders.contains(&binder) {
                renderer.hoist(operand)
            } else {
                operand
            }
        };
        let body = own(body, self);
        let filter = filter.map(|filter| own(filter, self));
        let mut domain = domain;
        if domain.js.calls > 0 && domain.js.text.len() > room(self.column) / 2 {
            domain = self.hoist(domain);
        }
        let head = Js::call("over", &[domain.operable(Value::Dyn)]);
        let column = self.column_of(&binders);
        let head = match filter {
            Some(filter) => {
                let condition = filter.argument(Value::Bool);
                let function = self.function_of(
                    binder,
                    filter,
                    condition,
                    filter_statements,
                    column,
                    head.text.len() + ".filter()".len(),
                );
                let mut outer: Vec<DefId> = domain.binders.clone();
                outer.extend(function.1);
                outer.retain(|bound| *bound != binder);
                let filtered = Operand {
                    js: head.method("filter", &[function.0]),
                    value: Value::Dyn,
                    bare: false,
                    binders: outer,
                    start,
                    comprehension: false,
                };
                self.hoist_as(filtered, "f").js
            }
            None => head,
        };
        let (method, value, js) = match quantifier {
            Quantifier::All => ("all", Value::Bool, body.argument(Value::Bool)),
            Quantifier::Any => ("any", Value::Bool, body.argument(Value::Bool)),
            Quantifier::Sum if body.value.additive() => {
                ("sum", body.value, body.operable(body.value))
            }
            Quantifier::Sum => ("sum", Value::Dyn, body.dynamic()),
        };
        let around = head.text.len() + method.len() + "..()".len();
        let (function, _) = self.function_of(binder, body, js, body_statements, column, around);
        Operand {
            js: head.method(method, &[function]),
            value,
            bare: false,
            binders,
            start,
            comprehension: true,
        }
    }

    /// The statements moved into the functions of `binder` since `start`.
    fn statements_of(&mut self, binder: DefId, start: usize) -> Vec<String> {
        let mut statements = Vec::new();
        self.pending.retain(|pending| {
            if pending.binder == binder && pending.order >= start {
                statements.push(pending.text.clone());
                false
            } else {
                true
            }
        });
        statements
    }

    /// `(x) => value` for the binder `binder`, where `value` is `operand`
    /// as the comprehension wants it, with `statements` before it: a block
    /// when there are statements or the function does not fit a
    /// comprehension at `column` whose call around it is `around` wide.
    /// Also the binders it uses.
    fn function_of(
        &self,
        binder: DefId,
        operand: Operand,
        value: Js,
        statements: Vec<String>,
        column: usize,
        around: usize,
    ) -> (Js, Vec<DefId>) {
        let uses = operand.binders.contains(&binder);
        let parameter = if uses {
            format!("({})", self.names[binder])
        } else {
            "()".to_owned()
        };
        let inline = format!("{parameter} => {}", value.text);
        if statements.is_empty()
            && value.single()
            && column + CONST + around + inline.len() <= LINE_WIDTH
        {
            return (Js::opaque(inline), operand.binders);
        }
        let mut text = format!("{parameter} => {{");
        for statement in statements {
            for line in statement.lines() {
                text.push_str("\n  ");
                text.push_str(line);
            }
        }
        text.push_str("\n  ");
        text.push_str(&format!("return {};", value.text).replace('\n', "\n  "));
        text.push_str("\n}");
        (Js::opaque(text), operand.binders)
    }
}

/// The receiver of `.get`, `.member` and `.is`, which want a record.
fn fields(operand: &Operand) -> bool {
    matches!(operand.value, Value::Record | Value::Dyn)
}
