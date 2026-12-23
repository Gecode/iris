//! Rust expressions of the builder API for postfix Iris expressions.
//!
//! Each operand carries the value type the builder gives it, and an
//! operand that a method or operator refuses goes through `.dynamic()`.
//! An operand that makes an expression wider than the renderer allows
//! moves into a `let` first, unless it uses the binder of a comprehension
//! around it.
use super::quoted;
use crate::program::{Binary, DefId, DefKind, Definition, Expr, Function, Op, Quantifier, Value};

/// rustfmt's `chain_width`.
const CHAIN_WIDTH: usize = 60;

/// Rust's binding strengths, of the forms the renderer writes.
const ATOM: u8 = 10;
const UNARY: u8 = 9;
const PRODUCT: u8 = 8;
const SUM: u8 = 7;
const AND: u8 = 4;
const OR: u8 = 3;

/// A rendered operand.
#[derive(Debug, Clone)]
pub(super) struct Operand {
    pub(super) text: String,
    pub(super) value: Value,
    precedence: u8,
    /// A Rust literal, an index or a function call that has no builder
    /// operators: it needs `lit(..)` before a method or an operator.
    bare: bool,
    /// The binders of enclosing comprehensions the text uses.
    binders: Vec<DefId>,
}

/// Whether the builder coerces a `from` operand where it wants `to`.
fn coerces(from: Value, to: Value) -> bool {
    from == to || from == Value::Dyn || to == Value::Dyn
}

impl Operand {
    pub(super) fn literal(text: String, value: Value) -> Self {
        Self {
            text,
            value,
            precedence: ATOM,
            bare: true,
            binders: Vec::new(),
        }
    }

    /// The text as the receiver of a builder method or operator.
    fn receiver(&self) -> String {
        if self.bare {
            format!("lit({})", self.text)
        } else if self.precedence < ATOM {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }

    /// The text made dynamic, as a receiver.
    fn dynamic(&self) -> String {
        format!("{}.dynamic()", self.receiver())
    }

    /// The text as an argument where the builder wants a `want`.
    pub(super) fn argument(&self, want: Value) -> String {
        if coerces(self.value, want) {
            self.text.clone()
        } else {
            self.dynamic()
        }
    }

    /// The text as one end of a Rust range, whose ends have one type.
    pub(super) fn bound(&self, dynamic: bool) -> String {
        let text = if self.text.starts_with("lit(") {
            self.text.clone()
        } else {
            format!("lit({})", self.text)
        };
        if dynamic {
            format!("{text}.dynamic()")
        } else {
            text
        }
    }

    fn wrapped(&self, below: u8) -> String {
        if self.precedence < below {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }
}

/// An int literal, typed so that inference picks a type that holds it.
pub(super) fn int_literal(value: i64) -> String {
    if i32::try_from(value).is_ok() {
        value.to_string()
    } else {
        format!("{value}_i64")
    }
}

pub(super) fn float_literal(value: f64) -> String {
    format!("{value:?}")
}

/// Renders expressions with the names of the program's definitions.
pub(super) struct Renderer<'a> {
    pub(super) names: &'a [String],
    pub(super) definitions: &'a [Definition],
    /// The widest operand that stays inline when it can move.
    pub(super) width: usize,
    /// Set when an operator has two equal operands, which clippy's
    /// `eq_op` flags.
    pub(super) equal_operands: bool,
}

impl Renderer<'_> {
    fn reference(&self, def: DefId) -> Operand {
        let definition = &self.definitions[def];
        let value = match definition.kind {
            DefKind::Index => Value::Int,
            _ => definition.value.in_expression(),
        };
        Operand {
            text: self.names[def].clone(),
            value,
            precedence: ATOM,
            bare: definition.kind == DefKind::Index,
            binders: if definition.kind == DefKind::Binder {
                vec![def]
            } else {
                Vec::new()
            },
        }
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
                Op::Int(value) => Operand::literal(int_literal(*value), Value::Int),
                Op::BigInt(digits) => Operand {
                    text: format!("big({})", quoted(digits)),
                    value: Value::BigInt,
                    precedence: ATOM,
                    bare: false,
                    binders: Vec::new(),
                },
                Op::Float(value) => Operand::literal(float_literal(*value), Value::Float),
                Op::Str(text) => Operand::literal(quoted(text), Value::Str),
                Op::Bool(value) => Operand::literal(value.to_string(), Value::Bool),
                Op::Ref(def) => self.reference(*def),
                Op::Name(name) => Operand {
                    text: format!("name({})", quoted(name)),
                    value: Value::Dyn,
                    precedence: ATOM,
                    bare: false,
                    binders: Vec::new(),
                },
                Op::Neg | Op::Not => {
                    let operand = stack.pop().expect("an operand");
                    let (sign, typed) = if matches!(op, Op::Neg) {
                        ("-", operand.value.additive())
                    } else {
                        (
                            "!",
                            operand.value == Value::Bool || operand.value == Value::Dyn,
                        )
                    };
                    let inner = if !typed {
                        operand.dynamic()
                    } else if operand.bare && sign == "!" {
                        // Rust would fold `!` on a `bool`, so its operand is
                        // always an expression.
                        format!("lit({})", operand.text)
                    } else if operand.bare && !operand.text.starts_with('-') {
                        operand.text.clone()
                    } else if operand.bare {
                        format!("lit({})", operand.text)
                    } else if operand.precedence < UNARY || operand.text.starts_with(['-', '!']) {
                        format!("({})", operand.text)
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
                Op::Binary(binary) => {
                    let right = stack.pop().expect("an operand");
                    let left = stack.pop().expect("an operand");
                    self.binary(*binary, left, right, hoist)
                }
                Op::Is(tag) => {
                    let left = stack.pop().expect("an operand");
                    let receiver = self.fields(&left);
                    self.method(
                        left,
                        receiver,
                        &format!(".is({})", quoted(tag)),
                        Value::Bool,
                        hoist,
                    )
                }
                Op::MemberOf(def) => {
                    let left = stack.pop().expect("an operand");
                    let receiver = self.fields(&left);
                    let call = format!(".get({})", self.names[*def]);
                    let value = self.definitions[*def].value.in_expression();
                    self.method(left, receiver, &call, value, hoist)
                }
                Op::Member(name) => {
                    let left = stack.pop().expect("an operand");
                    let receiver = self.fields(&left);
                    let call = format!(".member({})", quoted(name));
                    self.method(left, receiver, &call, Value::Dyn, hoist)
                }
                Op::At => {
                    let mut index = stack.pop().expect("an index");
                    let mut left = stack.pop().expect("an operand");
                    let value = left.value;
                    let mut text =
                        format!("{}.at({})", left.receiver(), index.argument(Value::Int));
                    if text.len() > self.width {
                        self.hoist(&mut left, hoist);
                        text = format!("{}.at({})", left.receiver(), index.argument(Value::Int));
                    }
                    if text.len() > self.width {
                        self.hoist(&mut index, hoist);
                        text = format!("{}.at({})", left.receiver(), index.argument(Value::Int));
                    }
                    let mut binders = left.binders;
                    binders.extend(index.binders);
                    Operand {
                        text,
                        value,
                        precedence: ATOM,
                        bare: false,
                        binders,
                    }
                }
                Op::Call(function) => {
                    let mut operand = stack.pop().expect("an operand");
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
                    let argument = if typed {
                        operand.text.clone()
                    } else {
                        operand.dynamic()
                    };
                    Operand {
                        text: format!("{}({argument})", function.name()),
                        value: function.value(if typed { operand.value } else { Value::Dyn }),
                        precedence: ATOM,
                        bare: false,
                        binders: operand.binders,
                    }
                }
                Op::Comprehension {
                    quantifier,
                    binder,
                    filter,
                } => {
                    let body = stack.pop().expect("a body");
                    let filter = filter.then(|| stack.pop().expect("a filter"));
                    let mut domain = stack.pop().expect("a domain");
                    if domain.text.len() > self.width / 2 {
                        self.hoist(&mut domain, hoist);
                    }
                    let parameter = |operand: &Operand| {
                        if operand.binders.contains(binder) {
                            self.names[*binder].clone()
                        } else {
                            "_".to_owned()
                        }
                    };
                    let mut parts = vec![format!("over({})", domain.text)];
                    let mut binders = domain.binders.clone();
                    if let Some(filter) = &filter {
                        parts.push(format!(
                            ".filter(|{}| {})",
                            parameter(filter),
                            filter.argument(Value::Bool)
                        ));
                        binders.extend(filter.binders.iter().copied());
                    }
                    binders.retain(|bound| bound != binder);
                    let (method, argument, value) = match quantifier {
                        Quantifier::All => ("all", body.argument(Value::Bool), Value::Bool),
                        Quantifier::Any => ("any", body.argument(Value::Bool), Value::Bool),
                        Quantifier::Sum if body.value.additive() => {
                            ("sum", body.text.clone(), body.value)
                        }
                        Quantifier::Sum => ("sum", body.dynamic(), Value::Dyn),
                    };
                    // `|x| sum(x)` is the function `sum` itself.
                    let name = &self.names[*binder];
                    let function = argument
                        .strip_suffix(&format!("({name})"))
                        .filter(|f| Function::from_name(f).is_some());
                    parts.push(match function {
                        Some(function) => format!(".{method}({function})"),
                        None => format!(".{method}(|{}| {argument})", parameter(&body)),
                    });
                    // rustfmt breaks a chain wider than its width, so a
                    // prefix that uses no outer binder moves into a `let`.
                    while binders.is_empty()
                        && parts.concat().len() > CHAIN_WIDTH
                        && (parts.len() > 2 || parts[0].contains('('))
                    {
                        let mut take = 1;
                        while take + 1 < parts.len() && parts[..=take].concat().len() <= CHAIN_WIDTH
                        {
                            take += 1;
                        }
                        let name = hoist(parts[..take].concat());
                        parts.splice(..take, [name]);
                    }
                    let text = parts.concat();
                    binders.extend(body.binders.iter().copied());
                    binders.retain(|bound| bound != binder);
                    Operand {
                        text,
                        value,
                        precedence: ATOM,
                        bare: false,
                        binders,
                    }
                }
            };
            stack.push(operand);
        }
        stack.pop().expect("an expression")
    }

    /// Move `operand` into a `let` when it uses no binder.
    fn hoist(&mut self, operand: &mut Operand, hoist: &mut dyn FnMut(String) -> String) {
        if !operand.binders.is_empty() || operand.text.len() <= 8 {
            return;
        }
        let name = hoist(operand.text.clone());
        operand.text = name;
        operand.precedence = ATOM;
        operand.bare = false;
    }

    /// The receiver of `.get`, `.member` and `.is`, which want a record.
    fn fields(&self, operand: &Operand) -> bool {
        matches!(operand.value, Value::Record | Value::Dyn)
    }

    fn method(
        &mut self,
        mut left: Operand,
        typed: bool,
        call: &str,
        value: Value,
        hoist: &mut dyn FnMut(String) -> String,
    ) -> Operand {
        let receiver = |left: &Operand| {
            if typed {
                left.receiver()
            } else {
                left.dynamic()
            }
        };
        if receiver(&left).len() + call.len() > self.width {
            self.hoist(&mut left, hoist);
        }
        Operand {
            text: format!("{}{call}", receiver(&left)),
            value,
            precedence: ATOM,
            bare: false,
            binders: left.binders,
        }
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
        let method = match binary {
            Binary::Eq => Some("eq"),
            Binary::Ne => Some("ne"),
            Binary::Lt => Some("lt"),
            Binary::Le => Some("le"),
            Binary::Gt => Some("gt"),
            Binary::Ge => Some("ge"),
            _ => None,
        };
        let precedence = match binary {
            Binary::Or => OR,
            Binary::And => AND,
            Binary::Add | Binary::Sub => SUM,
            _ => PRODUCT,
        };
        // The text, and whether its two operands are what clippy's `eq_op`
        // takes to be the same.
        let text = |left: &Operand, right: &Operand| -> (String, bool) {
            let receiver = if typed {
                left.receiver()
            } else {
                left.dynamic()
            };
            match method {
                Some(method) => (format!("{receiver}.{method}({})", right.text), false),
                None => {
                    // Arithmetic beside `&` and `|` keeps its parentheses,
                    // as clippy's `precedence` wants.
                    let logical = matches!(binary, Binary::And | Binary::Or);
                    let receiver = if typed && !left.bare && left.precedence < ATOM {
                        let below = if logical { ATOM } else { precedence };
                        left.wrapped(below)
                    } else {
                        receiver
                    };
                    let below = if logical { ATOM } else { precedence + 1 };
                    // clippy's `identity_op`, `erasing_op` and `modulo_one`
                    // look for these literals, but not through `lit`.
                    let right = if right.bare && ["0", "1", "-1"].contains(&right.text.as_str()) {
                        format!("lit({})", right.text)
                    } else if right.bare && right.text.starts_with('-') && !logical {
                        right.text.clone()
                    } else {
                        right.wrapped(below)
                    };
                    let text = format!(
                        "{receiver} {} {right}",
                        binary.spelling().replace("&&", "&").replace("||", "|")
                    );
                    let same = unwrapped(&receiver) == unwrapped(&right);
                    (text, same && !calls(&right))
                }
            }
        };
        let (mut rendered, mut same) = text(&left, &right);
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
            (rendered, same) = text(&left, &right);
        }
        // clippy leaves `+`, `*` and `%` of equal operands alone.
        if same && matches!(binary, Binary::Sub | Binary::Div | Binary::And | Binary::Or) {
            self.equal_operands = true;
        }
        let mut binders = left.binders;
        binders.extend(right.binders);
        Operand {
            text: rendered,
            value,
            precedence: if method.is_some() { ATOM } else { precedence },
            bare: false,
            binders,
        }
    }
}

/// `text` without parentheses around all of it, which clippy's `eq_op` does
/// not see.
fn unwrapped(mut text: &str) -> &str {
    while let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut depth = 0usize;
        let balanced = inner.chars().all(|c| {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return false,
                ')' => depth -= 1,
                _ => {}
            }
            true
        });
        if !balanced {
            break;
        }
        text = inner;
    }
    text
}

/// Whether `text` calls a function, method or macro, which clippy's `eq_op`
/// takes to have side effects, so that two calls are never the same.
fn calls(text: &str) -> bool {
    text.as_bytes().windows(2).any(|pair| {
        pair[1] == b'(' && (pair[0].is_ascii_alphanumeric() || b"_!>".contains(&pair[0]))
    })
}
