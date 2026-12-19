//! Presence and tag facts: the paths a boolean guarantees present, and the
//! variants it guarantees to have a tag, on each outcome, and how a check
//! makes guaranteed fields required and known variants a single arm in the
//! public schema.
//!
//! Presence facts only narrow the schema a successful read delivers.
//! Expressions keep their declared schemas, so `flatten` still removes the
//! declared layer and every use of an optional value still demands it at run
//! time. A known tag also selects the arm whose fields an expression sees.
use super::{
    BinaryOperator, Expression, ExpressionKind as E, LogicalOperator, Quantifier, Resolver, Schema,
    UnaryOperator, statements::Fields,
};

/// A path from a value binding through record fields, variant members and,
/// for a fact lifted from an unfiltered `all`, through every element of an
/// array. A tag fact ends in the tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Path {
    level: usize,
    slot: usize,
    steps: Vec<Step>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Field(usize),
    /// The field of this name in whichever arm of a variant has it.
    Member(String),
    Each,
    /// The variant has the arm with this tag.
    Tag(String),
}
impl Path {
    /// Whether this is a tag fact.
    pub(super) fn is_tag(&self) -> bool {
        matches!(self.steps.last(), Some(Step::Tag(_)))
    }
}
/// The paths that a boolean guarantees present when it is true and when it
/// is false.
#[derive(Debug, Clone, Default)]
pub(super) struct Facts {
    when_true: Vec<Path>,
    when_false: Vec<Path>,
}
/// What a name bound to an expression stands for in later facts.
#[derive(Debug, Clone)]
pub(super) enum Alias {
    /// A direct path, such as `let copy = x`.
    Path(Path),
    /// A named boolean test, such as `let complete = present(x)`.
    Test(Facts),
}
impl Facts {
    fn swapped(self) -> Self {
        Self {
            when_true: self.when_false,
            when_false: self.when_true,
        }
    }
}
impl Resolver<'_> {
    /// What a binding of `expression` stands for in later facts.
    pub(super) fn alias(&self, expression: &Expression) -> Option<Alias> {
        if expression.schema == Schema::Bool {
            Some(Alias::Test(self.facts(expression)))
        } else {
            self.path(expression).map(Alias::Path)
        }
    }
    /// The tag facts `condition` guarantees when it has the value `holds`.
    pub(super) fn tags(&self, condition: &Expression, holds: bool) -> Vec<Path> {
        let facts = self.facts(condition);
        let paths = if holds {
            facts.when_true
        } else {
            facts.when_false
        };
        paths.into_iter().filter(Path::is_tag).collect()
    }
    /// The tag that a known fact gives the variant `expression` names.
    pub(super) fn known_tag(&self, expression: &Expression) -> Option<String> {
        let path = self.path(expression)?;
        self.scopes.tags().find_map(|fact| {
            let (last, steps) = fact.steps.split_last()?;
            match last {
                Step::Tag(tag)
                    if fact.level == path.level
                        && fact.slot == path.slot
                        && steps == path.steps =>
                {
                    Some(tag.clone())
                }
                _ => None,
            }
        })
    }
    /// Make the fields of `target`'s record that a passed check guarantees
    /// present required in their public schemas, and the variants it gives
    /// a tag that arm alone. Facts about other records, including enclosing
    /// ones, stay local to the check.
    pub(super) fn narrow(&self, condition: &Expression, target: &mut Fields<'_>) {
        for path in self.facts(condition).when_true {
            let field = self
                .scopes
                .known(path.level, path.slot)
                .and_then(|known| known.field);
            if let Some((record, field)) = field
                && record == target.record
            {
                require(&mut target.public[field], &path.steps);
            }
        }
    }
    /// The direct path `expression` names, following aliases. Indexed
    /// paths name one element and have none.
    fn path(&self, expression: &Expression) -> Option<Path> {
        match &expression.kind {
            E::Binding { level, slot } => {
                let alias = self
                    .scopes
                    .known(*level, *slot)
                    .and_then(|known| known.alias.as_ref());
                Some(match alias {
                    Some(Alias::Path(path)) => path.clone(),
                    _ => Path {
                        level: *level,
                        slot: *slot,
                        steps: Vec::new(),
                    },
                })
            }
            E::Field { base, slot } if matches!(base.schema.required(), Schema::Record(_)) => {
                let mut path = self.path(base)?;
                path.steps.push(Step::Field(*slot));
                Some(path)
            }
            E::Member { base, member } if matches!(base.schema.required(), Schema::Variant(_)) => {
                let mut path = self.path(base)?;
                path.steps.push(Step::Member(member.name.clone()));
                Some(path)
            }
            _ => None,
        }
    }
    fn facts(&self, expression: &Expression) -> Facts {
        match &expression.kind {
            E::Present { argument, .. } => Facts {
                when_true: self.path(argument).into_iter().collect(),
                when_false: Vec::new(),
            },
            E::Binding { level, slot } => match self
                .scopes
                .known(*level, *slot)
                .and_then(|known| known.alias.as_ref())
            {
                Some(Alias::Test(facts)) => facts.clone(),
                _ => Facts::default(),
            },
            E::Unary {
                operator: UnaryOperator::Not,
                operand,
                ..
            } => self.facts(operand).swapped(),
            E::Binary {
                operator: BinaryOperator::Logical(logical),
                left,
                right,
                ..
            } => {
                let (left, right) = (self.facts(left), self.facts(right));
                match logical {
                    // b is tested only when a holds.
                    LogicalOperator::And => Facts {
                        when_false: common(
                            &left.when_false,
                            &union(&left.when_true, &right.when_false),
                        ),
                        when_true: union(&left.when_true, &right.when_true),
                    },
                    // b is tested only when a fails.
                    LogicalOperator::Or => Facts {
                        when_true: common(
                            &left.when_true,
                            &union(&left.when_false, &right.when_true),
                        ),
                        when_false: union(&left.when_false, &right.when_false),
                    },
                }
            }
            // A completed tag test demanded its operand.
            E::TagTest { operand, arm } => {
                let Some(path) = self.path(operand) else {
                    return Facts::default();
                };
                let Schema::Variant(arms) = operand.schema.required() else {
                    unreachable!("a tag test of a variant")
                };
                let mut tagged = path.clone();
                tagged.steps.push(Step::Tag(arms[*arm].tag.clone()));
                Facts {
                    when_true: vec![path.clone(), tagged],
                    when_false: vec![path],
                }
            }
            // A completed comparison demanded both operands.
            E::Binary {
                operator: BinaryOperator::Comparison(_),
                left,
                right,
                ..
            } => {
                let operands: Vec<_> = [left, right]
                    .into_iter()
                    .filter_map(|operand| self.path(operand))
                    .collect();
                Facts {
                    when_true: operands.clone(),
                    when_false: operands,
                }
            }
            // A direct, unfiltered `all` covers every element, even of an
            // empty array.
            E::Comprehension {
                quantifier: Quantifier::All,
                level,
                source,
                filter: None,
                body,
                ..
            } => {
                let Some(source) = self.path(source) else {
                    return Facts::default();
                };
                let when_true = self
                    .facts(body)
                    .when_true
                    .into_iter()
                    .filter(|path| path.level == *level && path.slot == 0)
                    .map(|path| {
                        let mut lifted = source.clone();
                        lifted.steps.push(Step::Each);
                        lifted.steps.extend(path.steps);
                        lifted
                    })
                    .collect();
                Facts {
                    when_true,
                    when_false: Vec::new(),
                }
            }
            _ => Facts::default(),
        }
    }
}
/// Make the value at `steps` below `schema` required, with every optional
/// layer on the way, and a variant with a known tag that arm alone.
fn require(schema: &mut Schema, steps: &[Step]) {
    if let Schema::Optional(inner) = schema {
        *schema = std::mem::replace(&mut **inner, Schema::Bool);
    }
    match (steps.split_first(), schema) {
        (Some((Step::Field(slot), rest)), Schema::Record(fields)) => {
            require(&mut fields[*slot].schema, rest);
        }
        (Some((Step::Member(name), rest)), Schema::Variant(arms)) => {
            for field in arms
                .iter_mut()
                .flat_map(|arm| &mut arm.fields)
                .filter(|field| field.name == *name)
            {
                require(&mut field.schema, rest);
            }
        }
        (Some((Step::Each, rest)), Schema::Array(element)) => require(element, rest),
        (Some((Step::Tag(tag), _)), Schema::Variant(arms)) => arms.retain(|arm| arm.tag == *tag),
        _ => {}
    }
}
fn union(a: &[Path], b: &[Path]) -> Vec<Path> {
    let mut paths = a.to_vec();
    paths.extend(b.iter().filter(|path| !a.contains(path)).cloned());
    paths
}
fn common(a: &[Path], b: &[Path]) -> Vec<Path> {
    a.iter().filter(|path| b.contains(path)).cloned().collect()
}
