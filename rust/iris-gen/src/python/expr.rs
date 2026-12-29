//! Iris expressions as `gecode_iris.build` expressions.
//!
//! Operators become Python's, with parentheses where Python's precedence
//! differs from Iris's, and `ib.lit` or `.dynamic()` where an operand's
//! Python type would not take the operator. A comprehension becomes
//! `ib.over(domain).all(lambda v: body)`; a body that holds another
//! comprehension or a long part becomes a function of its own beside the
//! statement, taking the binders it uses, so lambdas never nest.
use super::{Doc, expr_type, quoted};
use crate::program::{Binary, DefId, Definition, Expr, Function, Op, Quantifier, Value};
use std::collections::HashMap;

const ATOM: u8 = 10;
const UNARY: u8 = 9;
const PRODUCT: u8 = 8;
const SUM: u8 = 7;
const AND: u8 = 4;
const OR: u8 = 3;
/// Python chains comparisons, so a comparison operand of another is always
/// in parentheses.
const COMPARE: u8 = 2;

/// The widest body a comprehension keeps in its lambda.
const WIDEST_LAMBDA: usize = 40;

/// A rendered expression.
#[derive(Debug, Clone)]
pub(super) struct Operand {
    pub(super) text: String,
    /// The Python type: [`Value::Dyn`] for a `DynExpr`.
    pub(super) value: Value,
    precedence: u8,
    /// A Python literal rather than an `ib` expression.
    bare: bool,
    /// The names it uses that only a comprehension's function has: binders
    /// and the variables of their functions, innermost last.
    locals: Vec<String>,
}

impl Operand {
    fn atom(text: String, value: Value) -> Self {
        Self {
            text,
            value,
            precedence: ATOM,
            bare: false,
            locals: Vec::new(),
        }
    }

    fn literal(text: String, value: Value) -> Self {
        Self {
            bare: true,
            ..Self::atom(text, value)
        }
    }

    /// The text as the receiver of a method.
    fn receiver(&self) -> String {
        if self.bare {
            format!("ib.lit({})", self.text)
        } else if self.precedence < ATOM {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }

    /// An `ib` expression: a literal through `ib.lit`.
    fn expression(&self) -> String {
        if self.bare {
            format!("ib.lit({})", self.text)
        } else {
            self.text.clone()
        }
    }

    fn dynamic(&self) -> String {
        format!("{}.dynamic()", self.receiver())
    }

    /// The text where a value of type `want` goes.
    pub(super) fn argument(&self, want: Value) -> String {
        if self.value == want || self.value == Value::Dyn || want == Value::Dyn {
            self.text.clone()
        } else if self.bare && want == Value::Float && self.value == Value::Int {
            // Python takes an int where a float goes.
            self.text.clone()
        } else {
            self.dynamic()
        }
    }

    fn wrapped(&self, below: u8) -> String {
        if !self.bare && self.precedence < below {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }

    /// The text as a value that the builder types by its Python type: a
    /// bool literal through `ib.lit`, since Python takes `True` for an int.
    pub(super) fn value_text(&self) -> String {
        if self.bare && self.value == Value::Bool {
            format!("ib.lit({})", self.text)
        } else {
            self.text.clone()
        }
    }
}

/// What the renderer asks of the program around the expression.
pub(super) trait Scope {
    /// The text and Python type of a reference to `def`, or `None` when no
    /// variable of the function holds it.
    fn reference(&mut self, def: DefId) -> Option<(String, Value)>;
    /// The handle of the field `def` for `get`, if a variable holds it.
    fn handle(&mut self, def: DefId) -> Option<String>;
    /// The name of a binder.
    fn binder(&self, def: DefId) -> String;
    /// A new numbered name, such as `e3`.
    fn fresh(&mut self, prefix: &str) -> String;
    /// The line that starts the function `name`, whose signature is laid out
    /// where the function goes.
    fn signature(&mut self, name: &str, parameters: Vec<(String, Doc)>, returns: Doc) -> String;
}

/// A comprehension's body or filter being rendered.
struct Frame {
    /// The binder's name.
    binder: String,
    /// What the function returns: a condition, or a term of a sum.
    want: Value,
    /// The lines of its function before `return`, relative to its body.
    lines: Vec<(usize, String)>,
    /// The variables it defines.
    own: Vec<String>,
    /// The names of enclosing functions it uses.
    captures: Vec<String>,
}

/// Renders expressions of one statement, whose lines before it collect in
/// `preamble`, relative to the statement.
pub(super) struct Renderer<'a> {
    pub(super) definitions: &'a [Definition],
    /// The widest expression that stays in place.
    pub(super) width: usize,
    pub(super) preamble: Vec<(usize, String)>,
    frames: Vec<Frame>,
    /// The Python type of each binder of the expression.
    binders: Vec<(DefId, Value)>,
    /// The Python type of each name that a comprehension's function has.
    locals: HashMap<String, Value>,
}

impl<'a> Renderer<'a> {
    pub(super) fn new(definitions: &'a [Definition], width: usize) -> Self {
        Self {
            definitions,
            width,
            preamble: Vec::new(),
            frames: Vec::new(),
            binders: Vec::new(),
            locals: HashMap::new(),
        }
    }

    /// `text` in a new variable where the statement or the innermost
    /// comprehension function that has its names can hold it.
    pub(super) fn hoist(&mut self, scope: &mut dyn Scope, operand: &mut Operand) {
        if operand.text.len() <= 8 && operand.precedence == ATOM {
            return;
        }
        let name = scope.fresh("e");
        let owner = self
            .frames
            .iter()
            .rposition(|frame| operand.locals.iter().any(|local| frame.owns(local)));
        let text = operand.text.clone();
        match owner {
            None => self.preamble.push((0, format!("{name} = {text}"))),
            Some(index) => {
                let frame = &mut self.frames[index];
                frame.lines.push((0, format!("{name} = {text}")));
                for local in &operand.locals {
                    if !frame.owns(local) && !frame.captures.contains(local) {
                        frame.captures.push(local.clone());
                    }
                }
                frame.own.push(name.clone());
                self.locals.insert(name.clone(), operand.value);
            }
        }
        let locals = if owner.is_some() {
            vec![name.clone()]
        } else {
            Vec::new()
        };
        *operand = Operand {
            locals,
            bare: operand.bare,
            ..Operand::atom(name, operand.value)
        };
    }

    /// The expression as an operand, its wide parts in variables.
    pub(super) fn render(&mut self, scope: &mut dyn Scope, expr: &Expr) -> Operand {
        let (bodies, ends) = comprehension_parts(expr);
        let mut stack: Vec<Operand> = Vec::new();
        for (index, op) in expr.ops.iter().enumerate() {
            if let Some((binder, want)) = bodies[index] {
                let name = scope.binder(binder);
                if !self.binders.iter().any(|(known, _)| *known == binder) {
                    let value = stack.last().map_or(Value::Dyn, |domain| domain.value);
                    self.binders.push((binder, value));
                    self.locals.insert(name.clone(), value);
                }
                self.frames.push(Frame {
                    binder: name,
                    want,
                    lines: Vec::new(),
                    own: Vec::new(),
                    captures: Vec::new(),
                });
            }
            let operand = self.op(scope, op, &mut stack);
            stack.push(operand);
            for _ in 0..ends[index] {
                let body = stack.pop().expect("a body");
                let function = self.function(scope, body);
                stack.push(function);
            }
        }
        stack.pop().expect("an expression")
    }

    fn op(&mut self, scope: &mut dyn Scope, op: &Op, stack: &mut Vec<Operand>) -> Operand {
        match op {
            Op::Int(value) => Operand::literal(value.to_string(), Value::Int),
            Op::BigInt(digits) => {
                Operand::atom(format!("ib.big({})", quoted(digits)), Value::BigInt)
            }
            Op::Float(value) => Operand::literal(format!("{value:?}"), Value::Float),
            Op::Str(text) => Operand::literal(quoted(text), Value::Str),
            Op::Bool(true) => Operand::literal("True".into(), Value::Bool),
            Op::Bool(false) => Operand::literal("False".into(), Value::Bool),
            Op::Ref(def) => self.reference(scope, *def),
            Op::Name(name) => Operand::atom(format!("ib.name({})", quoted(name)), Value::Dyn),
            Op::Neg | Op::Not => {
                let operand = stack.pop().expect("an operand");
                self.unary(scope, matches!(op, Op::Neg), operand)
            }
            Op::Binary(binary) => {
                let right = stack.pop().expect("an operand");
                let left = stack.pop().expect("an operand");
                self.binary(scope, *binary, left, right)
            }
            Op::Is(tag) => {
                let left = stack.pop().expect("an operand");
                self.method(scope, left, &format!(".is_({})", quoted(tag)), Value::Bool)
            }
            Op::MemberOf(def) => {
                let left = stack.pop().expect("an operand");
                match scope.handle(*def) {
                    Some(handle) => {
                        let value = self.value_of(scope, *def);
                        self.method(scope, left, &format!(".get({handle})"), value)
                    }
                    None => {
                        let name = quoted(&self.definitions[*def].name);
                        self.method(scope, left, &format!(".member({name})"), Value::Dyn)
                    }
                }
            }
            Op::Member(name) => {
                let left = stack.pop().expect("an operand");
                self.method(
                    scope,
                    left,
                    &format!(".member({})", quoted(name)),
                    Value::Dyn,
                )
            }
            Op::At => {
                let mut index = stack.pop().expect("an index");
                let mut left = stack.pop().expect("an operand");
                let text = |left: &Operand, index: &Operand| {
                    format!("{}.at({})", left.receiver(), index.argument(Value::Int))
                };
                if text(&left, &index).len() > self.width {
                    self.hoist(scope, &mut left);
                }
                if text(&left, &index).len() > self.width {
                    self.hoist(scope, &mut index);
                }
                let mut locals = left.locals.clone();
                locals.extend(index.locals.clone());
                Operand {
                    locals,
                    ..Operand::atom(text(&left, &index), left.value)
                }
            }
            Op::Call(function) => {
                let mut operand = stack.pop().expect("an operand");
                if operand.text.len() + 12 > self.width {
                    self.hoist(scope, &mut operand);
                }
                self.call(*function, operand)
            }
            Op::Comprehension {
                quantifier, filter, ..
            } => {
                let body = stack.pop().expect("a body");
                let filter = filter.then(|| stack.pop().expect("a filter"));
                let domain = stack.pop().expect("a domain");
                self.comprehension(scope, *quantifier, domain, filter, body)
            }
        }
    }

    fn value_of(&self, scope: &mut dyn Scope, def: DefId) -> Value {
        if let Some((_, value)) = self.binders.iter().find(|(binder, _)| *binder == def) {
            return *value;
        }
        scope.reference(def).map_or(Value::Dyn, |(_, value)| value)
    }

    fn reference(&mut self, scope: &mut dyn Scope, def: DefId) -> Operand {
        if let Some((_, value)) = self.binders.iter().find(|(binder, _)| *binder == def) {
            let name = scope.binder(def);
            return Operand {
                locals: vec![name.clone()],
                ..Operand::atom(name, *value)
            };
        }
        match scope.reference(def) {
            Some((text, value)) => Operand::atom(text, value),
            None => {
                let name = quoted(&self.definitions[def].name);
                Operand::atom(format!("ib.name({name})"), Value::Dyn)
            }
        }
    }

    fn unary(&mut self, scope: &mut dyn Scope, negative: bool, mut operand: Operand) -> Operand {
        let (sign, typed) = if negative {
            ("-", operand.value.additive())
        } else {
            ("~", matches!(operand.value, Value::Bool | Value::Dyn))
        };
        if negative && typed && !operand.bare && operand.text.starts_with('-') {
            // flake8-bugbear's B002 takes `--x` for an increment.
            self.hoist(scope, &mut operand);
        }
        let inner = if !typed {
            operand.dynamic()
        } else if operand.bare && negative && !operand.text.starts_with('-') {
            return Operand {
                precedence: UNARY,
                ..Operand::literal(format!("-{}", operand.text), operand.value)
            };
        } else if operand.bare {
            format!("ib.lit({})", operand.text)
        } else if negative && operand.text.starts_with('-') {
            format!("({}).dynamic()", operand.text)
        } else {
            operand.wrapped(UNARY)
        };
        Operand {
            text: format!("{sign}{inner}"),
            value: if typed { operand.value } else { Value::Dyn },
            precedence: UNARY,
            bare: false,
            locals: operand.locals,
        }
    }

    fn method(
        &mut self,
        scope: &mut dyn Scope,
        mut left: Operand,
        call: &str,
        value: Value,
    ) -> Operand {
        let typed = matches!(left.value, Value::Record | Value::Dyn) && !left.bare;
        let receiver = |left: &Operand| {
            if typed {
                left.receiver()
            } else {
                left.dynamic()
            }
        };
        if receiver(&left).len() + call.len() > self.width {
            self.hoist(scope, &mut left);
        }
        Operand {
            locals: left.locals.clone(),
            ..Operand::atom(format!("{}{call}", receiver(&left)), value)
        }
    }

    fn call(&mut self, function: Function, operand: Operand) -> Operand {
        let (argument, value) = match function {
            Function::Size | Function::Distinct | Function::Present | Function::Flatten => {
                (operand.expression(), operand.value)
            }
            Function::Sum if operand.value.additive() && !operand.bare => {
                (operand.text.clone(), operand.value)
            }
            Function::Min | Function::Max if operand.value.ordered() && !operand.bare => {
                (operand.text.clone(), operand.value)
            }
            Function::Sum | Function::Min | Function::Max => (operand.dynamic(), Value::Dyn),
            Function::Floor | Function::Ceil | Function::Round => {
                (operand.argument(Value::Float), Value::Float)
            }
        };
        Operand {
            locals: operand.locals,
            ..Operand::atom(
                format!("ib.{}({argument})", function.name()),
                function.value(value),
            )
        }
    }

    fn binary(
        &mut self,
        scope: &mut dyn Scope,
        binary: Binary,
        mut left: Operand,
        mut right: Operand,
    ) -> Operand {
        let typed = left.value == Value::Dyn
            || ((left.value == right.value || right.value == Value::Dyn)
                && binary.accepts(left.value));
        let value = if typed {
            binary.value(left.value, right.value)
        } else {
            binary.value(Value::Dyn, Value::Dyn)
        };
        let precedence = match binary {
            Binary::Or => OR,
            Binary::And => AND,
            Binary::Add | Binary::Sub => SUM,
            Binary::Mul => PRODUCT,
            Binary::Div | Binary::Rem => ATOM,
            _ => COMPARE,
        };
        let text = |left: &Operand, right: &Operand| -> String {
            let receiver = if !typed {
                left.dynamic()
            } else if left.bare {
                format!("ib.lit({})", left.text)
            } else if precedence == ATOM {
                left.text.clone()
            } else if precedence == COMPARE {
                left.wrapped(COMPARE + 1)
            } else {
                left.wrapped(precedence)
            };
            let equality = matches!(binary, Binary::Eq | Binary::Ne);
            let right_text = if right.bare && right.value == Value::Bool && equality {
                // pycodestyle's E712 takes `== True` for a test of truth.
                format!("ib.lit({})", right.text)
            } else if precedence == ATOM {
                right.text.clone()
            } else {
                right.wrapped(precedence + 1)
            };
            match binary {
                Binary::Div => format!("ib.div({receiver}, {right_text})"),
                Binary::Rem => format!("ib.rem({receiver}, {right_text})"),
                _ => {
                    let spelling = match binary {
                        Binary::Or => "|",
                        Binary::And => "&",
                        other => other.spelling(),
                    };
                    format!("{receiver} {spelling} {right_text}")
                }
            }
        };
        let mut rendered = text(&left, &right);
        for _ in 0..2 {
            if rendered.len() <= self.width {
                break;
            }
            if left.text.len() >= right.text.len() {
                self.hoist(scope, &mut left);
            } else {
                self.hoist(scope, &mut right);
            }
            rendered = text(&left, &right);
        }
        let mut locals = left.locals;
        locals.extend(right.locals);
        Operand {
            text: rendered,
            value,
            precedence,
            bare: false,
            locals,
        }
    }

    /// The function of a finished body or filter: a lambda, or a function
    /// beside the statement that the lambda calls.
    fn function(&mut self, scope: &mut dyn Scope, body: Operand) -> Operand {
        let frame = self.frames.pop().expect("a frame");
        let (text, value, returns) = match frame.want {
            Value::Bool => {
                let returns = match body.value {
                    Value::Bool if body.bare => Doc::Atom("bool".into()),
                    Value::Bool => expr_type(Value::Bool),
                    _ => expr_type(Value::Dyn),
                };
                (body.argument(Value::Bool), Value::Bool, returns)
            }
            _ if body.value.additive() => (body.expression(), body.value, expr_type(body.value)),
            _ => (body.dynamic(), Value::Dyn, expr_type(Value::Dyn)),
        };
        let body = Operand {
            text,
            value,
            ..body
        };
        let mut captures = frame.captures.clone();
        for local in &body.locals {
            if !frame.owns(local) && !captures.contains(local) {
                captures.push(local.clone());
            }
        }
        let lambda = format!("lambda {}: {}", frame.binder, body.text);
        let nested = body.text.contains("lambda ");
        if frame.lines.is_empty() && !nested && body.text.len() <= WIDEST_LAMBDA {
            return Operand {
                locals: captures,
                ..Operand::atom(lambda, body.value)
            };
        }
        let name = scope.fresh("body_");
        let mut parameters = vec![frame.binder.clone()];
        parameters.extend(captures.iter().cloned());
        let typed = parameters
            .iter()
            .map(|name| {
                let value = self.locals.get(name).copied().unwrap_or(Value::Dyn);
                (name.clone(), expr_type(value))
            })
            .collect();
        let mut lines = vec![(0, scope.signature(&name, typed, returns))];
        lines.extend(
            frame
                .lines
                .iter()
                .map(|(indent, text)| (indent + 1, text.clone())),
        );
        lines.push((1, format!("return {}", body.text)));
        // The function goes where the innermost function it captures from
        // has its lines, or before the statement.
        let owner = self
            .frames
            .iter()
            .rposition(|outer| captures.iter().any(|local| outer.owns(local)));
        match owner {
            Some(index) => self.frames[index].lines.extend(lines),
            None => self.preamble.extend(lines),
        }
        let text = if captures.is_empty() {
            name
        } else {
            format!("lambda {}: {name}({})", frame.binder, parameters.join(", "))
        };
        Operand {
            locals: captures,
            ..Operand::atom(text, body.value)
        }
    }

    fn comprehension(
        &mut self,
        scope: &mut dyn Scope,
        quantifier: Quantifier,
        mut domain: Operand,
        filter: Option<Operand>,
        body: Operand,
    ) -> Operand {
        if domain.text.len() > self.width / 2 {
            self.hoist(scope, &mut domain);
        }
        let mut receiver = Operand {
            locals: domain.locals.clone(),
            ..Operand::atom(format!("ib.over({})", domain.expression()), Value::Dyn)
        };
        let mut parts = Vec::new();
        if let Some(filter) = &filter {
            parts.push((format!(".filter({})", filter.text), filter.locals.clone()));
        }
        let (method, value) = match quantifier {
            Quantifier::All => ("all", Value::Bool),
            Quantifier::Any => ("any", Value::Bool),
            Quantifier::Sum if body.value.additive() => ("sum", body.value),
            Quantifier::Sum => ("sum", Value::Dyn),
        };
        parts.push((format!(".{method}({})", body.text), body.locals.clone()));
        // Each call goes on the receiver so far, which moves into a variable
        // first when the two would be too wide.
        let mut locals = Vec::new();
        for (part, part_locals) in parts {
            if receiver.locals.is_empty() && receiver.text.len() + part.len() > self.width {
                self.hoist(scope, &mut receiver);
            }
            receiver.text.push_str(&part);
            locals.extend(part_locals);
        }
        locals.extend(receiver.locals);
        Operand {
            locals,
            ..Operand::atom(receiver.text, value)
        }
    }
}

impl Frame {
    fn owns(&self, name: &str) -> bool {
        self.binder == name || self.own.iter().any(|own| own == name)
    }
}

/// For each op, the binder of the comprehension whose body or filter starts
/// there with what the part gives, a condition or a term of a sum, and how
/// many bodies and filters end there.
fn comprehension_parts(expr: &Expr) -> (Vec<Option<(DefId, Value)>>, Vec<usize>) {
    let count = expr.ops.len();
    // The first op of the subtree that ends at each op.
    let mut starts: Vec<usize> = Vec::with_capacity(count);
    let mut stack: Vec<usize> = Vec::new();
    let mut bodies = vec![None; count];
    let mut ends = vec![0; count];
    for (index, op) in expr.ops.iter().enumerate() {
        let arity = match op {
            Op::Int(_)
            | Op::BigInt(_)
            | Op::Float(_)
            | Op::Str(_)
            | Op::Bool(_)
            | Op::Ref(_)
            | Op::Name(_) => 0,
            Op::Neg | Op::Not | Op::Is(_) | Op::MemberOf(_) | Op::Member(_) | Op::Call(_) => 1,
            Op::Binary(_) | Op::At => 2,
            Op::Comprehension { filter, .. } => 2 + usize::from(*filter),
        };
        let mut start = index;
        let mut operands = Vec::new();
        for _ in 0..arity {
            let operand = stack.pop().expect("an operand");
            start = start.min(starts[operand]);
            operands.push(operand);
        }
        if let Op::Comprehension {
            binder,
            filter,
            quantifier,
        } = op
        {
            // The operands come off last first: body, then filter.
            let body = match quantifier {
                Quantifier::Sum => Value::Int,
                Quantifier::All | Quantifier::Any => Value::Bool,
            };
            bodies[starts[operands[0]]] = Some((*binder, body));
            ends[operands[0]] += 1;
            if *filter {
                bodies[starts[operands[1]]] = Some((*binder, Value::Bool));
                ends[operands[1]] += 1;
            }
        }
        starts.push(start);
        stack.push(index);
    }
    (bodies, ends)
}
