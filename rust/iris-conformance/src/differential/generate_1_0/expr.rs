//! Writes expressions over the names in scope, chosen by type.

use super::build::Builder;
use super::{Fields, Note, Type};

/// The most paths that one expression chooses from.
const MOST_PLACES: usize = 150;

impl Builder<'_> {
    /// The paths of the values in scope with their types, and `flatten` calls
    /// on them.
    pub(super) fn places(&self) -> Vec<(String, Type)> {
        let mut places = Vec::new();
        let visible: Vec<_> = self.visible().collect();
        for binding in visible.into_iter().rev() {
            expand(&mut places, binding.name.clone(), &binding.ty, 3);
        }
        places.truncate(MOST_PLACES);
        let flattened: Vec<(String, Type)> = places
            .iter()
            .filter_map(|(path, ty)| {
                let Type::Array(element) = ty else {
                    return None;
                };
                let flat = match &**element {
                    Type::Array(_) => (**element).clone(),
                    Type::Optional(inner) => inner.clone().array_of(),
                    _ => return None,
                };
                Some((format!("flatten({path})"), flat))
            })
            .collect();
        places.extend(flattened);
        places
    }

    /// One of the places whose type `accepts` takes.
    fn place(&mut self, accepts: impl Fn(&Type) -> bool) -> Option<(String, Type)> {
        let mut places = self.places();
        places.retain(|(_, ty)| accepts(ty));
        (!places.is_empty()).then(|| self.rng.pick(&places).clone())
    }

    /// The expression of a computed field or a `let`, with its type.
    pub(super) fn computed(&mut self) -> (String, Type) {
        match self.rng.below(10) {
            0..=2 => (self.boolean(1), Type::Bool),
            3 => self
                .place(|_| true)
                .filter(|(path, _)| !path.contains('('))
                .unwrap_or_else(|| ("\"text\"".into(), Type::Text)),
            _ => {
                let ty = self.numeric_type();
                (self.numeric(&ty, 2), ty)
            }
        }
    }

    fn numeric_type(&mut self) -> Type {
        self.place(is_numeric).map_or(Type::Int, |(_, ty)| ty)
    }

    fn literal(&mut self, ty: &Type) -> String {
        let texts: &[&str] = match ty {
            Type::Big => &["0n", "1n", "3n", "18446744073709551616n"],
            Type::Float => &["0.0", "1.5", "1e-9", "2.0", "1e308"],
            _ => &["0", "1", "1", "2", "3", "7", "9223372036854775807"],
        };
        (*self.rng.pick(texts)).into()
    }

    /// An expression of the numeric type `ty`.
    fn numeric(&mut self, ty: &Type, depth: u8) -> String {
        let depth = depth.checked_sub(1);
        match (self.rng.below(12), depth) {
            (0, _) | (_, None) => self.literal(ty),
            (1..=2, Some(depth)) => {
                let operators: &[&str] = match ty {
                    Type::Big => &["+", "-"],
                    Type::Float => &["+", "-", "*", "/"],
                    _ => &["+", "-", "*", "/", "%"],
                };
                let operator = *self.rng.pick(operators);
                let (left, right) = (self.numeric(ty, depth), self.numeric(ty, depth));
                format!("({left} {operator} {right})")
            }
            (3, Some(depth)) => format!("-{}", self.numeric(ty, depth)),
            (4..=5, Some(_)) => {
                let numbers =
                    self.place(|place| element(place).is_some_and(|inner| strip(inner) == ty));
                match numbers {
                    Some((path, _)) => {
                        let function = *self.rng.pick(&["sum", "sum", "min", "max"]);
                        format!("{function}({path})")
                    }
                    None => self.literal(ty),
                }
            }
            (6, Some(_)) if *ty == Type::Int => {
                match self.place(|ty| matches!(ty, Type::Array(_) | Type::Matrix(_) | Type::Text)) {
                    Some((path, _)) => format!("size({path})"),
                    None => "size(\"a\u{e9}\")".into(),
                }
            }
            (7, Some(depth)) if *ty == Type::Int => {
                let function = *self.rng.pick(&["floor", "round", "ceil"]);
                format!("{function}({})", self.numeric(&Type::Float, depth))
            }
            (8, Some(depth)) => match self.place(|ty| element(ty).is_some()) {
                Some((path, over)) => self.bound(&over, |builder, name| {
                    let filter = if builder.rng.chance(50) {
                        format!(" where {}", builder.boolean(depth))
                    } else {
                        String::new()
                    };
                    let body = builder.numeric(ty, depth);
                    format!("sum({name} in {path}{filter}: {body})")
                }),
                None => self.literal(ty),
            },
            _ => {
                let absent = self.rng.chance(12);
                self.place(|place| {
                    if absent {
                        strip(place) == ty
                    } else {
                        place == ty
                    }
                })
                .map_or_else(|| self.literal(ty), |(path, _)| path)
            }
        }
    }

    /// Write an expression with a binder over the elements of `over`.
    fn bound(&mut self, over: &Type, write: impl FnOnce(&mut Self, &str) -> String) -> String {
        let name = self.fresh();
        self.bind(&name, element(over).expect("an array").clone(), Note::None);
        let text = write(self, &name);
        self.scope.pop();
        text
    }

    fn comparison(&mut self, ty: &Type, left: &str, depth: u8) -> String {
        match ty {
            Type::Bool => left.into(),
            Type::Text => {
                let literal = *self.rng.pick(&["a", "b", "xy", "\\u{e9}", ""]);
                let operator = *self.rng.pick(&["==", "!=", "<", ">="]);
                format!("{left} {operator} \"{literal}\"")
            }
            _ => {
                let operator = *self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
                format!("{left} {operator} {}", self.numeric(ty, depth))
            }
        }
    }

    /// A condition.
    pub(super) fn boolean(&mut self, depth: u8) -> String {
        let scalar = |ty: &Type| is_numeric(ty) || matches!(ty, Type::Text | Type::Bool);
        let written = match (self.rng.below(16), depth.checked_sub(1)) {
            (0..=1, Some(depth)) => {
                let operator = *self.rng.pick(&["&&", "||"]);
                let (left, right) = (self.boolean(depth), self.boolean(depth));
                Some(format!("({left} {operator} {right})"))
            }
            (2, Some(depth)) => Some(format!("!({})", self.boolean(depth))),
            (3..=6, Some(depth)) => self.place(|ty| element(ty).is_some()).map(|(path, over)| {
                self.bound(&over, |builder, name| {
                    let function = *builder.rng.pick(&["all", "all", "any"]);
                    let filter = if builder.rng.chance(25) {
                        format!(" where {}", builder.boolean(0))
                    } else {
                        String::new()
                    };
                    let body = builder.boolean(depth);
                    format!("{function}({name} in {path}{filter}: {body})")
                })
            }),
            (7..=8, _) => self
                .place(|ty| element(ty).is_some_and(|inner| scalar(strip(inner))))
                .map(|(path, _)| format!("distinct({path})")),
            (9..=11, _) => {
                let optional = self.place(|ty| matches!(ty, Type::Optional(_)));
                optional.map(|(path, ty)| {
                    let inner = strip(&ty);
                    if scalar(inner) && self.rng.chance(60) {
                        let rest = self.comparison(inner, &path, 0);
                        format!("(present({path}) && {rest})")
                    } else {
                        format!("present({path})")
                    }
                })
            }
            (12..=13, _) => {
                let variant = self.place(|ty| matches!(strip(ty), Type::Variant(_)));
                variant.map(|(path, ty)| {
                    let Type::Variant(arms) = strip(&ty) else {
                        unreachable!("the place is a variant");
                    };
                    let (tag, fields) = self.rng.pick(arms).clone();
                    let scalars: Fields = fields.into_iter().filter(|(_, ty)| scalar(ty)).collect();
                    if scalars.is_empty() || self.rng.chance(40) {
                        return format!("{path} is {tag}");
                    }
                    let (field, ty) = self.rng.pick(&scalars).clone();
                    let rest = self.comparison(&ty, &format!("{path}.{field}"), 0);
                    format!("({path} is {tag} && {rest})")
                })
            }
            _ => None,
        };
        written.unwrap_or_else(|| match self.place(scalar) {
            Some((path, ty)) => self.comparison(&ty, &path, depth),
            None => "1 < 2".into(),
        })
    }
}

trait ArrayOf {
    fn array_of(self) -> Type;
}

impl ArrayOf for Box<Type> {
    fn array_of(self) -> Type {
        Type::Array(self)
    }
}

fn is_numeric(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Big | Type::Float)
}

fn strip(ty: &Type) -> &Type {
    match ty {
        Type::Optional(inner) => inner,
        _ => ty,
    }
}

/// The type of the elements that a binder ranges over. Rows of a matrix are
/// reached through a subscript instead.
fn element(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Array(element) => Some(element),
        _ => None,
    }
}

/// Add `path` and the paths below it.
fn expand(places: &mut Vec<(String, Type)>, path: String, ty: &Type, depth: u8) {
    if places.len() >= MOST_PLACES {
        return;
    }
    places.push((path.clone(), ty.clone()));
    let Some(depth) = depth.checked_sub(1) else {
        return;
    };
    match strip(ty) {
        Type::Array(element) => {
            expand(places, format!("{path}[0]"), element, depth);
            if depth > 0 {
                expand(places, format!("{path}[size({path}) - 1]"), element, 0);
            }
        }
        Type::Matrix(cell) => {
            let row = cell.as_ref().clone().array();
            expand(places, format!("{path}[0]"), &row, depth.min(1));
        }
        _ => {}
    }
    for (name, field) in fields(ty) {
        expand(places, format!("{path}.{name}"), &field, depth);
    }
}

/// The fields that a path selects from a value of type `ty`, projected
/// through arrays.
fn fields(ty: &Type) -> Fields {
    match ty {
        Type::Record(fields) => fields.clone(),
        Type::Array(element) => fields(element)
            .into_iter()
            .map(|(name, field)| (name, field.array()))
            .collect(),
        Type::Optional(inner) => fields(inner)
            .into_iter()
            .map(|(name, field)| (name, field.optional()))
            .collect(),
        Type::Variant(arms) => shared_fields(arms),
        _ => Fields::new(),
    }
}

/// The fields of a variant whose type is the same in every arm that has them.
fn shared_fields(arms: &[(String, Fields)]) -> Fields {
    let mut shared = Fields::new();
    for (name, _) in arms.iter().flat_map(|(_, fields)| fields) {
        let found: Vec<&Type> = arms
            .iter()
            .flat_map(|(_, fields)| fields.iter().find(|(known, _)| known == name))
            .map(|(_, ty)| ty)
            .collect();
        let same = found.iter().all(|ty| strip(ty) == strip(found[0]));
        if !same || shared.iter().any(|(known, _)| known == name) {
            continue;
        }
        let everywhere = found.len() == arms.len();
        let ty = if everywhere && found.iter().all(|ty| *ty == found[0]) {
            found[0].clone()
        } else {
            found[0].clone().optional()
        };
        shared.push((name.clone(), ty));
    }
    shared
}
