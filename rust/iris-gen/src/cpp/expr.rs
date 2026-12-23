//! C++ expressions of `iris::build` for postfix Iris expressions.
//!
//! Each operand carries the value type the builder gives it, and an
//! operand that a function or operator refuses goes through `dynamic(..)`.
//! An operand that makes an expression wider than the renderer allows
//! moves into an `auto` first, unless it uses the binder of a comprehension
//! around it.
use super::quoted;
use crate::program::{Binary, DefId, DefKind, Definition, Expr, Function, Op, Quantifier, Value};

/// C++'s binding strengths, of the forms the renderer writes.
const ATOM: u8 = 10;
const UNARY: u8 = 9;
const PRODUCT: u8 = 8;
const SUM: u8 = 7;
const RELATION: u8 = 6;
const EQUALITY: u8 = 5;
const AND: u8 = 4;
const OR: u8 = 3;

/// A rendered operand.
#[derive(Debug, Clone)]
pub(super) struct Operand {
    pub(super) text: String,
    pub(super) value: Value,
    precedence: u8,
    /// A C++ literal, which has no builder operators: it needs `lit(..)`
    /// before an operator.
    bare: bool,
    /// The binders of enclosing comprehensions the text uses.
    binders: Vec<DefId>,
}

/// Whether the builder coerces a `from` operand where it wants `to`.
fn coerces(from: Value, to: Value) -> bool {
    from == to || from == Value::Dyn || to == Value::Dyn
}

impl Operand {
    fn literal(text: String, value: Value) -> Self {
        let precedence = if text.starts_with('-') { UNARY } else { ATOM };
        Self {
            text,
            value,
            precedence,
            bare: true,
            binders: Vec::new(),
        }
    }

    fn atom(text: String, value: Value, binders: Vec<DefId>) -> Self {
        Self {
            text,
            value,
            precedence: ATOM,
            bare: false,
            binders,
        }
    }

    /// The text as a builder expression: a literal goes through `lit`.
    pub(super) fn builder(&self) -> String {
        if self.bare {
            format!("lit({})", self.text)
        } else {
            self.text.clone()
        }
    }

    /// The text made dynamic.
    fn dynamic(&self) -> String {
        format!("dynamic({})", self.text)
    }

    /// The text as an argument where the builder wants a `want`.
    pub(super) fn argument(&self, want: Value) -> String {
        if coerces(self.value, want) {
            self.text.clone()
        } else {
            self.dynamic()
        }
    }

    /// The text as one end of a range whose ends are `Expr<V>`.
    pub(super) fn bound(&self, dynamic: bool) -> String {
        if dynamic {
            self.dynamic()
        } else {
            self.text.clone()
        }
    }

    fn wrapped(&self) -> String {
        format!("({})", self.text)
    }
}

/// An int literal; the least `i64` has no literal of its own in C++.
pub(super) fn int_literal(value: i64) -> String {
    if value == i64::MIN {
        format!("{} - 1", i64::MIN + 1)
    } else {
        value.to_string()
    }
}

fn float_literal(value: f64) -> String {
    format!("{value:?}")
}

/// Whether clang-tidy's `modernize-use-std-numbers` takes the literal of
/// `value` for a constant of `std::numbers`: a literal within its
/// `DiffThreshold`, 0.001 by default, of one. A minus sign is an operator in
/// C++, so the check sees the magnitude. The tolerance is a little wider than
/// the threshold, so that rounding at its edge cannot leave a literal out.
pub(super) fn near_std_number(value: f64) -> bool {
    use std::f64::consts as c;
    const TOLERANCE: f64 = 0.0011;
    // std::numbers: e, log2e, log10e, pi, inv_pi, inv_sqrtpi, ln2, ln10,
    // sqrt2, sqrt3, inv_sqrt3, egamma and phi.
    const EGAMMA: f64 = 0.577_215_664_901_532_9;
    const PHI: f64 = 1.618_033_988_749_895;
    const SQRT_3: f64 = 1.732_050_807_568_877_2;
    const INV_SQRT_3: f64 = 0.577_350_269_189_625_8;
    const INV_SQRT_PI: f64 = 0.564_189_583_547_756_3;
    [
        c::E,
        c::LOG2_E,
        c::LOG10_E,
        c::PI,
        c::FRAC_1_PI,
        INV_SQRT_PI,
        c::LN_2,
        c::LN_10,
        c::SQRT_2,
        SQRT_3,
        INV_SQRT_3,
        EGAMMA,
        PHI,
    ]
    .iter()
    .any(|constant| (value.abs() - constant).abs() <= TOLERANCE)
}

/// Renders expressions with the names of the program's definitions.
pub(super) struct Renderer<'a> {
    pub(super) names: &'a [String],
    pub(super) definitions: &'a [Definition],
    /// The widest operand that stays inline when it can move.
    pub(super) width: usize,
    /// Set when a float literal is near a constant of `std::numbers`.
    pub(super) near_std_number: bool,
}

/// The most lambdas that one comprehension nests before it moves into a
/// lambda of its own.
const DEEPEST_LAMBDAS: usize = 8;

impl Renderer<'_> {
    fn reference(&self, def: DefId) -> Operand {
        let definition = &self.definitions[def];
        let value = match definition.kind {
            DefKind::Index => Value::Int,
            _ => definition.value.in_expression(),
        };
        let binders = if definition.kind == DefKind::Binder {
            vec![def]
        } else {
            Vec::new()
        };
        Operand::atom(self.names[def].clone(), value, binders)
    }

    /// Render `expr`; `hoist` binds a text to a new variable and returns
    /// its name.
    pub(super) fn render(
        &mut self,
        expr: &Expr,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        let mut stack: Vec<Operand> = Vec::new();
        for op in &expr.ops {
            let operand = match op {
                Op::Int(value) => {
                    let mut operand = Operand::literal(int_literal(*value), Value::Int);
                    if *value == i64::MIN {
                        operand.precedence = SUM;
                    }
                    operand
                }
                Op::BigInt(digits) => Operand::atom(
                    format!("big({})", quoted(digits)),
                    Value::BigInt,
                    Vec::new(),
                ),
                Op::Float(value) => {
                    self.near_std_number |= near_std_number(*value);
                    Operand::literal(float_literal(*value), Value::Float)
                }
                Op::Str(text) => Operand::literal(quoted(text), Value::Str),
                Op::Bool(value) => Operand::literal(value.to_string(), Value::Bool),
                Op::Ref(def) => self.reference(*def),
                Op::Name(name) => {
                    Operand::atom(format!("name({})", quoted(name)), Value::Dyn, Vec::new())
                }
                Op::Neg | Op::Not => {
                    let operand = stack.pop().expect("an operand");
                    self.unary(op, operand)
                }
                Op::Binary(binary) => {
                    let right = stack.pop().expect("an operand");
                    let left = stack.pop().expect("an operand");
                    self.binary(*binary, left, right, hoist)
                }
                Op::Is(tag) => {
                    let left = stack.pop().expect("an operand");
                    self.function(
                        left,
                        "is",
                        &format!(", {}", quoted(tag)),
                        Value::Bool,
                        hoist,
                    )
                }
                Op::MemberOf(def) => {
                    let left = stack.pop().expect("an operand");
                    let field = format!(", {}", self.names[*def]);
                    let value = self.definitions[*def].value.in_expression();
                    self.function(left, "get", &field, value, hoist)
                }
                Op::Member(name) => {
                    let left = stack.pop().expect("an operand");
                    let name = format!(", {}", quoted(name));
                    self.function(left, "member", &name, Value::Dyn, hoist)
                }
                Op::At => {
                    let index = stack.pop().expect("an index");
                    let left = stack.pop().expect("an operand");
                    self.at(left, index, hoist)
                }
                Op::Call(function) => {
                    let operand = stack.pop().expect("an operand");
                    self.call(*function, operand, hoist)
                }
                Op::Comprehension {
                    quantifier,
                    binder,
                    filter,
                } => {
                    let body = stack.pop().expect("a body");
                    let filter = filter.then(|| stack.pop().expect("a filter"));
                    let domain = stack.pop().expect("a domain");
                    self.comprehension(*quantifier, *binder, domain, filter, body, hoist)
                }
            };
            stack.push(operand);
        }
        stack.pop().expect("an expression")
    }

    fn unary(&self, op: &Op, operand: Operand) -> Operand {
        let (sign, typed) = if matches!(op, Op::Neg) {
            ("-", operand.value.additive())
        } else {
            ("!", matches!(operand.value, Value::Bool | Value::Dyn))
        };
        let inner = if !typed {
            operand.dynamic()
        } else if operand.bare && sign == "!" {
            // C++ would fold `!` on a `bool`, so its operand is always an
            // expression.
            format!("lit({})", operand.text)
        } else if operand.precedence < UNARY || operand.text.starts_with(['-', '!']) {
            // `- -x` must not become `--x`.
            if operand.bare {
                format!("lit({})", operand.text)
            } else {
                operand.wrapped()
            }
        } else {
            operand.text.clone()
        };
        Operand {
            text: format!("{sign}{inner}"),
            value: if typed { operand.value } else { Value::Dyn },
            precedence: UNARY,
            bare: operand.bare && typed && inner == operand.text,
            binders: operand.binders,
        }
    }

    /// Move `operand` into an `auto` when it uses no binder.
    fn hoist(&mut self, operand: &mut Operand, hoist: &mut dyn FnMut(String) -> String) {
        if !operand.binders.is_empty() || operand.text.len() <= 8 {
            return;
        }
        let name = hoist(operand.builder());
        operand.text = name;
        operand.precedence = ATOM;
        operand.bare = false;
    }

    /// `function(left, rest)`, where `left` must hold fields.
    fn function(
        &mut self,
        mut left: Operand,
        function: &str,
        rest: &str,
        value: Value,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        let typed = matches!(left.value, Value::Record | Value::Dyn);
        let text = |left: &Operand| {
            let receiver = if typed {
                left.text.clone()
            } else {
                left.dynamic()
            };
            format!("{function}({receiver}{rest})")
        };
        if text(&left).len() > self.width {
            self.hoist(&mut left, hoist);
        }
        Operand::atom(text(&left), value, left.binders)
    }

    fn at(
        &mut self,
        mut left: Operand,
        mut index: Operand,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        let value = left.value;
        let text = |left: &Operand, index: &Operand| {
            format!("at({}, {})", left.text, index.argument(Value::Int))
        };
        if text(&left, &index).len() > self.width {
            self.hoist(&mut left, hoist);
        }
        if text(&left, &index).len() > self.width {
            self.hoist(&mut index, hoist);
        }
        let mut binders = left.binders.clone();
        binders.extend(index.binders.iter().copied());
        Operand::atom(text(&left, &index), value, binders)
    }

    fn call(
        &mut self,
        function: Function,
        mut operand: Operand,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        if format!("{}({})", function.name(), operand.text).len() > self.width {
            self.hoist(&mut operand, hoist);
        }
        let typed = match function {
            Function::Sum => operand.value.additive(),
            Function::Min | Function::Max => operand.value.ordered(),
            Function::Floor | Function::Ceil | Function::Round => {
                coerces(operand.value, Value::Float)
            }
            _ => true,
        };
        // A literal would find the C library's `floor` first.
        let argument = if !typed {
            operand.dynamic()
        } else {
            operand.builder()
        };
        let value = function.value(if typed { operand.value } else { Value::Dyn });
        Operand::atom(
            format!("{}({argument})", function.name()),
            value,
            operand.binders,
        )
    }

    fn comprehension(
        &mut self,
        quantifier: Quantifier,
        binder: DefId,
        mut domain: Operand,
        filter: Option<Operand>,
        body: Operand,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        if domain.text.len() > self.width / 2 {
            self.hoist(&mut domain, hoist);
        }
        let parameter = |operand: &Operand| {
            if operand.binders.contains(&binder) {
                format!("const auto &{}", self.names[binder])
            } else {
                "const auto &".to_owned()
            }
        };
        let mut parts = vec![format!("over({})", domain.text)];
        let mut binders = domain.binders.clone();
        if let Some(filter) = &filter {
            parts.push(format!(
                ".filter([&]({}) {{ return {}; }})",
                parameter(filter),
                filter.argument(Value::Bool)
            ));
            binders.extend(filter.binders.iter().copied());
        }
        binders.retain(|bound| *bound != binder);
        let (method, argument, value) = match quantifier {
            Quantifier::All => ("all", body.argument(Value::Bool), Value::Bool),
            Quantifier::Any => ("any", body.argument(Value::Bool), Value::Bool),
            Quantifier::Sum if body.value.additive() => ("sum", body.builder(), body.value),
            Quantifier::Sum => ("sum", body.dynamic(), Value::Dyn),
        };
        parts.push(format!(
            ".{method}([&]({}) {{ return {argument}; }})",
            parameter(&body)
        ));
        // A prefix that uses no outer binder moves into an `auto` while the
        // whole is wide.
        while binders.is_empty() && parts.concat().len() > self.width && parts.len() > 1 {
            let name = hoist(parts[..parts.len() - 1].concat());
            parts.splice(..parts.len() - 1, [name]);
            if parts.len() == 2 {
                break;
            }
        }
        binders.extend(body.binders.iter().copied());
        binders.retain(|bound| *bound != binder);
        let mut operand = Operand::atom(parts.concat(), value, binders);
        if operand.text.matches("[&](").count() >= DEEPEST_LAMBDAS {
            self.helper(&mut operand, hoist);
        }
        operand
    }

    /// Move a comprehension whose lambdas nest deep into a lambda of its own,
    /// which takes the binders it uses: nested lambdas stay within the
    /// bracket depth of compilers, and a binder of a known type keeps the
    /// lambda from being a template.
    fn helper(&mut self, operand: &mut Operand, hoist: &mut dyn FnMut(String) -> String) {
        let mut binders = operand.binders.clone();
        let mut seen = std::collections::HashSet::new();
        binders.retain(|binder| seen.insert(*binder));
        let parameters: Vec<String> = binders
            .iter()
            .map(|binder| {
                let name = &self.names[*binder];
                match self.definitions[*binder].value.in_expression() {
                    Value::Dyn => format!("const auto &{name}"),
                    value => format!("const Binder<{}> &{name}", super::value_type(value, false)),
                }
            })
            .collect();
        let arguments: Vec<&str> = binders
            .iter()
            .map(|binder| self.names[*binder].as_str())
            .collect();
        let lambda = format!(
            "[&]({}) {{ return {}; }}",
            parameters.join(", "),
            operand.text
        );
        let name = hoist(lambda);
        operand.text = format!("{name}({})", arguments.join(", "));
    }

    fn binary(
        &mut self,
        binary: Binary,
        mut left: Operand,
        mut right: Operand,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        // The right operand coerces to the type of the left one.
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
            Binary::Eq | Binary::Ne => EQUALITY,
            Binary::Lt | Binary::Le | Binary::Gt | Binary::Ge => RELATION,
            Binary::Add | Binary::Sub => SUM,
            Binary::Mul | Binary::Div | Binary::Rem => PRODUCT,
        };
        // The parentheses that C++ needs, and those that GCC's and Clang's
        // `-Wparentheses` want: around a comparison in a comparison, an
        // `&&` in an `||` and a `!` before a comparison.
        let compares = |p: u8| p == EQUALITY || p == RELATION;
        let needs = |operand: &Operand, right: bool| {
            operand.precedence < precedence
                || (right && operand.precedence == precedence)
                || (compares(precedence) && compares(operand.precedence))
                || (precedence == OR && operand.precedence == AND)
                || (compares(precedence) && operand.text.starts_with('!'))
        };
        let text = |left: &Operand, right: &Operand| -> String {
            let receiver = if !typed {
                left.dynamic()
            } else if left.bare {
                format!("lit({})", left.text)
            } else if needs(left, false) {
                left.wrapped()
            } else {
                left.text.clone()
            };
            let right = if needs(right, true) {
                right.wrapped()
            } else {
                right.text.clone()
            };
            format!("{receiver} {} {right}", binary.spelling())
        };
        let mut rendered = text(&left, &right);
        for _ in 0..2 {
            if rendered.len() <= self.width {
                break;
            }
            // The wider operand moves, unless it uses a binder.
            let movable = |operand: &Operand| operand.binders.is_empty();
            if movable(&left) && (left.text.len() >= right.text.len() || !movable(&right)) {
                self.hoist(&mut left, hoist);
            } else {
                self.hoist(&mut right, hoist);
            }
            rendered = text(&left, &right);
        }
        let mut binders = left.binders;
        binders.extend(right.binders);
        Operand {
            text: rendered,
            value,
            precedence,
            bare: false,
            binders,
        }
    }
}
