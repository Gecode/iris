//! Printing: tokens to text with call sites, and expressions with the
//! fewest parentheses their precedence needs.
use crate::error::{BuildErrorKind, Issue};
use crate::expr::{Op, Quantifier, UnaryOp};
use crate::state::{Level, State, Token};
use crate::text::{float_magnitude, name_problem, quoted};
use gecode_iris_core::CallSites;
use std::collections::{HashMap, HashSet};

pub(crate) struct Rendered {
    pub text: String,
    pub sites: CallSites,
    pub issues: Vec<Issue>,
}

const INDENT: &str = "  ";

/// Fresh names for binders and indices: deterministic, and distinct from
/// every name the spec uses.
struct Names {
    taken: HashSet<String>,
    binders: HashMap<u32, String>,
    indices: HashMap<u32, String>,
}

impl Names {
    fn new(state: &State, tokens: &[Token]) -> Self {
        let mut taken: HashSet<String> = state
            .definitions
            .iter()
            .filter_map(|definition| definition.name.map(String::from))
            .collect();
        let mut binders = HashMap::new();
        for token in tokens {
            if let Token::Expr(ops, _) = token {
                for op in ops {
                    match op {
                        Op::Path(path) => {
                            taken.extend(path.split('.').map(String::from));
                        }
                        Op::Member(path) => {
                            taken.extend(path.split('.').map(String::from));
                        }
                        Op::Name(name) => {
                            taken.insert((*name).into());
                        }
                        Op::Comprehension {
                            binder,
                            name: Some(name),
                            ..
                        } => {
                            taken.insert((*name).into());
                            binders.insert(*binder, (*name).into());
                        }
                        _ => {}
                    }
                }
            }
        }
        Self {
            taken,
            binders,
            indices: HashMap::new(),
        }
    }

    fn fresh(taken: &mut HashSet<String>, base: &str) -> String {
        let mut name = base.to_string();
        let mut count = 1;
        while taken.contains(&name) {
            count += 1;
            name = format!("{base}{count}");
        }
        taken.insert(name.clone());
        name
    }

    fn binder(&mut self, id: u32) -> String {
        if let Some(name) = self.binders.get(&id) {
            return name.clone();
        }
        let name = Self::fresh(&mut self.taken, "x");
        self.binders.insert(id, name.clone());
        name
    }

    fn index(&mut self, definition: u32) -> String {
        if let Some(name) = self.indices.get(&definition) {
            return name.clone();
        }
        let name = Self::fresh(&mut self.taken, "i");
        self.indices.insert(definition, name.clone());
        name
    }
}

/// The tokens with every slot replaced by its contents.
fn flatten(state: &State) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(state.tokens.len());
    for token in &state.tokens {
        match token {
            Token::Slot(slot) => {
                if let Some(Some(filled)) = state.slots.get(*slot) {
                    tokens.extend(filled.iter().cloned());
                }
            }
            other => tokens.push(other.clone()),
        }
    }
    tokens
}

pub(crate) fn render(state: &State) -> Rendered {
    let tokens = flatten(state);
    let mut names = Names::new(state, &tokens);
    let mut text = String::new();
    let mut sites = CallSites::new();
    let mut issues = Vec::new();
    let mut depth = 0usize;
    let mut site = None;
    let mut in_string = false;
    let mut index = 0;
    while index < tokens.len() {
        match &tokens[index] {
            Token::Statement(at) => {
                if !text.is_empty() {
                    text.push('\n');
                    text.push_str(&INDENT.repeat(depth));
                }
                sites.push(text.len(), at);
                site = Some(*at);
            }
            Token::Text(piece) if in_string => text.push_str(&escaped(piece)),
            Token::Text(piece) => text.push_str(piece),
            Token::Expr(ops, level) => {
                let printed = expression(ops, *level, &mut names);
                for message in printed.problems {
                    if let Some(site) = site {
                        issues.push(Issue::new(BuildErrorKind::Printable, message, site));
                    }
                }
                if in_string {
                    text.push_str(&escaped(&printed.text));
                } else {
                    text.push_str(&printed.text);
                }
            }
            Token::Open => {
                if !text.ends_with(' ') {
                    text.push(' ');
                }
                if matches!(tokens.get(index + 1), Some(Token::Close)) {
                    text.push_str("{}");
                    index += 1;
                } else {
                    text.push('{');
                    depth += 1;
                }
            }
            Token::Close => {
                depth = depth.saturating_sub(1);
                text.push('\n');
                text.push_str(&INDENT.repeat(depth));
                text.push('}');
            }
            Token::Slot(_) => {}
            Token::InString(inside) => in_string = *inside,
        }
        index += 1;
    }
    if !text.is_empty() {
        text.push('\n');
    }
    Rendered {
        text,
        sites,
        issues,
    }
}

/// `source` as it is written inside a string literal.
fn escaped(source: &str) -> String {
    let literal = quoted(source);
    literal[1..literal.len() - 1].to_owned()
}

const OR: u8 = 1;
const COMPARISON: u8 = 3;
const SUM: u8 = 4;
const UNARY: u8 = 6;
const ATOM: u8 = 7;

fn minimum(level: Level) -> u8 {
    match level {
        Level::Expr => OR,
        Level::Sum => SUM,
        Level::Atom | Level::Count => ATOM,
    }
}

struct Printed {
    text: String,
    problems: Vec<String>,
}

fn wrap((text, precedence): (String, u8), minimum: u8) -> String {
    if precedence < minimum {
        format!("({text})")
    } else {
        text
    }
}

fn signed(negative: bool, magnitude: String) -> (String, u8) {
    if negative {
        (format!("-{magnitude}"), UNARY)
    } else {
        (magnitude, ATOM)
    }
}

/// Whether `text` is a path whose first name is `key`.
fn starts_with_key(text: &str) -> bool {
    text.strip_prefix("key")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

/// Print postfix `ops` at `level`, without recursion.
fn expression(ops: &[Op], level: Level, names: &mut Names) -> Printed {
    let mut stack: Vec<(String, u8)> = Vec::new();
    let mut problems = Vec::new();
    for op in ops {
        let item = match op {
            Op::Int(value) => signed(*value < 0, value.unsigned_abs().to_string()),
            Op::BigInt(digits) => {
                let (negative, magnitude) = match digits.strip_prefix('-') {
                    Some(magnitude) => (true, magnitude),
                    None => (false, digits.as_str()),
                };
                if magnitude.is_empty() || !magnitude.bytes().all(|byte| byte.is_ascii_digit()) {
                    problems.push(format!("{digits:?} is not a bigint; give decimal digits"));
                }
                signed(negative, format!("{magnitude}n"))
            }
            Op::Float(value) => match float_magnitude(*value) {
                Some(magnitude) => signed(value.is_sign_negative(), magnitude),
                None => {
                    problems.push(format!("{value} has no spelling; floats must be finite"));
                    ("0.0".into(), ATOM)
                }
            },
            Op::Str(text) => (quoted(text), ATOM),
            Op::Bool(value) => (value.to_string(), ATOM),
            Op::Ref(_) => ("_".into(), ATOM),
            Op::Binder(id, _) => (names.binder(*id), ATOM),
            Op::Name(name) => {
                problems.extend(name_problem(name));
                ((*name).into(), ATOM)
            }
            Op::Library(namespace, name) => {
                problems.extend(name_problem(namespace));
                problems.extend(name_problem(name));
                (format!("{namespace}.{name}"), ATOM)
            }
            Op::Path(path) => (path.clone(), ATOM),
            Op::Index(definition) => (names.index(*definition), ATOM),
            Op::Unary(operator) => {
                let operand = wrap(stack.pop().expect("an operand"), UNARY);
                let symbol = match operator {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                };
                (format!("{symbol}{operand}"), UNARY)
            }
            Op::Binary(operator) => {
                let right = stack.pop().expect("a right operand");
                let left = stack.pop().expect("a left operand");
                let precedence = operator.precedence();
                let (left_min, right_min) = if precedence == COMPARISON {
                    (SUM, SUM)
                } else {
                    (precedence, precedence + 1)
                };
                (
                    format!(
                        "{} {} {}",
                        wrap(left, left_min),
                        operator.spelling(),
                        wrap(right, right_min)
                    ),
                    precedence,
                )
            }
            Op::Is(tag) => {
                problems.extend(name_problem(tag));
                let operand = wrap(stack.pop().expect("an operand"), SUM);
                (format!("{operand} is {tag}"), COMPARISON)
            }
            Op::Member(path) => {
                // A path of names, such as the one from a handle's member.
                problems.extend(path.split('.').find_map(name_problem));
                let operand = wrap(stack.pop().expect("an operand"), ATOM);
                (format!("{operand}.{path}"), ATOM)
            }
            Op::MemberOf(_) => {
                let operand = wrap(stack.pop().expect("an operand"), ATOM);
                (format!("{operand}._"), ATOM)
            }
            Op::At => {
                let index = wrap(stack.pop().expect("an index"), OR);
                let operand = wrap(stack.pop().expect("an operand"), ATOM);
                (format!("{operand}[{index}]"), ATOM)
            }
            Op::Call(function) => {
                let argument = wrap(stack.pop().expect("an argument"), OR);
                (format!("{}({argument})", function.name()), ATOM)
            }
            Op::Comprehension {
                quantifier,
                binder,
                filter,
                ..
            } => {
                let body = wrap(stack.pop().expect("a body"), OR);
                let condition = filter.then(|| wrap(stack.pop().expect("a filter"), OR));
                let domain = wrap(stack.pop().expect("a domain"), OR);
                let function = match quantifier {
                    Quantifier::All => "all",
                    Quantifier::Any => "any",
                    Quantifier::Sum => "sum",
                };
                let name = names.binder(*binder);
                problems.extend(name_problem(&name));
                let condition = condition.map_or(String::new(), |c| format!(" where {c}"));
                (
                    format!("{function}({name} in {domain}{condition}: {body})"),
                    ATOM,
                )
            }
        };
        stack.push(item);
    }
    let mut text = stack
        .pop()
        .map_or_else(String::new, |item| wrap(item, minimum(level)));
    if level == Level::Count && starts_with_key(&text) {
        text = format!("({text})");
    }
    Printed { text, problems }
}
