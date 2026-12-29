//! Presence, tag and literal facts: the paths a boolean guarantees present,
//! the variants it guarantees to have a tag and the scalars it guarantees to
//! equal or differ from a literal, on each outcome, and how a check makes
//! guaranteed fields required and known variants a single arm in the public
//! schema. A `required when` arm is guaranteed where the facts decide its
//! condition true.
//!
//! Presence facts only narrow the schema a successful read delivers.
//! Expressions keep their declared schemas, so `flatten` still removes the
//! declared layer and every use of an optional value still demands it at run
//! time. A known tag also selects the arm whose fields an expression sees.
use super::{
    BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E, LogicalOperator,
    Quantifier, Resolver, Schema, UnaryOperator, statements::Fields,
};
use crate::BigInt;
use std::collections::{BTreeSet, HashMap};

/// A path from a value binding through record fields, variant members and,
/// for a fact lifted from an unfiltered `all`, through every element of an
/// array. A tag fact ends in the tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Path {
    level: usize,
    slot: usize,
    steps: Vec<Step>,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Step {
    Field(usize),
    /// The field of this name in whichever arm of a variant has it.
    Member(String),
    Each,
    /// The variant has the arm with this tag.
    Tag(String),
    /// The scalar equals this literal.
    Equal(Literal),
    /// The scalar differs from this literal.
    Unequal(Literal),
    /// Any [`Tag`](Self::Tag), in the [key](Path::key) of a fact.
    AnyTag,
    /// Any [`Equal`](Self::Equal), in the [key](Path::key) of a fact.
    AnyEqual,
}
/// A literal that a scalar is compared with for equality.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    Int(i64),
    BigInt(BigInt),
    String(String),
    Bool(bool),
}
impl Literal {
    fn of(expression: &Expression) -> Option<Self> {
        Some(match &expression.kind {
            E::Int(value) => Self::Int(*value),
            E::BigInt(value) => Self::BigInt(value.clone()),
            E::String(text) => Self::String(text.clone()),
            E::Bool(value) => Self::Bool(*value),
            _ => return None,
        })
    }
}
impl Path {
    /// Whether this is a tag or literal fact, which later expressions in
    /// its scope assume, rather than a presence fact.
    pub(super) fn is_assumed(&self) -> bool {
        matches!(
            self.steps.last(),
            Some(Step::Tag(_) | Step::Equal(_) | Step::Unequal(_))
        )
    }
    fn with(&self, step: Step) -> Self {
        let mut path = self.clone();
        path.steps.push(step);
        path
    }
    /// What an index files this fact under: a tag or an equality under its
    /// value's path alone, since the first of either decides every test of
    /// that value, and any other fact under itself.
    fn key(&self) -> Self {
        let mut key = self.clone();
        match key.steps.last_mut() {
            Some(last @ Step::Tag(_)) => *last = Step::AnyTag,
            Some(last @ Step::Equal(_)) => *last = Step::AnyEqual,
            _ => {}
        }
        key
    }
}
/// Facts in the order they were established, with the first of each
/// [key](Path::key), so that a lookup does not scan them.
#[derive(Debug, Default)]
pub(super) struct FactList {
    facts: Vec<Path>,
    first: HashMap<Path, usize>,
}
impl FactList {
    pub(super) fn len(&self) -> usize {
        self.facts.len()
    }
    pub(super) fn extend(&mut self, facts: impl IntoIterator<Item = Path>) {
        for fact in facts {
            self.first.entry(fact.key()).or_insert(self.facts.len());
            self.facts.push(fact);
        }
    }
    /// Drop the facts after the first `kept`.
    pub(super) fn truncate(&mut self, kept: usize) {
        while self.facts.len() > kept {
            let fact = self.facts.pop().expect("a fact to drop");
            let key = fact.key();
            if self.first.get(&key) == Some(&self.facts.len()) {
                self.first.remove(&key);
            }
        }
    }
    /// The first fact with `key` among the first `visible`, and its
    /// position.
    pub(super) fn find(&self, key: &Path, visible: usize) -> Option<(usize, &Path)> {
        let position = *self.first.get(key)?;
        (position < visible).then(|| (position, &self.facts[position]))
    }
}
/// A `required when` arm: its condition and the record field it fills.
#[derive(Debug, Clone)]
pub(super) struct Requirement {
    pub condition: Expression,
    /// The named tests that the condition uses, also through others, by
    /// level and slot: each after those it uses.
    tests: Vec<(usize, usize)>,
    /// The record's number and the field's index.
    pub field: (usize, usize),
}
/// The `required when` arms, with the keys of the facts that can decide
/// each condition, so that a check visits only the arms it can decide.
#[derive(Debug, Default)]
pub(super) struct Requirements {
    all: Vec<Requirement>,
    /// The requirements by their record and the key of a fact.
    decided_by: HashMap<(usize, Path), Vec<usize>>,
}
impl Requirements {
    pub(super) fn len(&self) -> usize {
        self.all.len()
    }
}
/// The values of the named tests decided so far, by level and slot.
type Tests = HashMap<(usize, usize), Option<bool>>;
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
    /// A named boolean test, such as `let complete = present(x)`, and the
    /// condition it names.
    Test(Facts, Box<Expression>),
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
        if *expression.schema == Schema::Bool {
            Some(Alias::Test(
                self.facts(expression),
                Box::new(expression.clone()),
            ))
        } else {
            self.path(expression).map(Alias::Path)
        }
    }
    /// The tag and literal facts `condition` guarantees when it has the
    /// value `holds`, which later expressions can assume.
    pub(super) fn established(&self, condition: &Expression, holds: bool) -> Vec<Path> {
        let facts = self.facts(condition);
        let paths = if holds {
            facts.when_true
        } else {
            facts.when_false
        };
        paths.into_iter().filter(Path::is_assumed).collect()
    }
    /// The tag that a known fact gives the variant `expression` names.
    pub(super) fn known_tag(&self, expression: &Expression) -> Option<String> {
        let key = self.path(expression)?.with(Step::AnyTag);
        match self.scopes.fact(&key)?.1.steps.last() {
            Some(Step::Tag(tag)) => Some(tag.clone()),
            _ => unreachable!("a tag fact"),
        }
    }
    /// Make the fields of `target`'s record that a passed check guarantees
    /// present required in their public schemas, and the variants it gives
    /// a tag that arm alone. Facts about other records, including enclosing
    /// ones, stay local to the check.
    pub(super) fn narrow(&mut self, condition: &Expression, target: &mut Fields<'_>) {
        let guaranteed = self.facts(condition).when_true;
        for path in &guaranteed {
            // A fact that a literal test gives comes with its value's
            // presence.
            if matches!(path.steps.last(), Some(Step::Equal(_) | Step::Unequal(_))) {
                continue;
            }
            let field = self
                .scopes
                .known(path.level, path.slot)
                .and_then(|known| known.field);
            if let Some((record, field)) = field
                && record == target.record
                && self.narrowed.insert((record, field, path.steps.clone()))
            {
                require(&mut target.public[field], &path.steps);
            }
        }
        self.require_guaranteed(guaranteed, target);
    }
    /// Add the `required when` arm with `condition` that fills `field`.
    pub(super) fn add_requirement(&mut self, condition: Expression, field: (usize, usize)) {
        let mut keys = Vec::new();
        let mut pending = Vec::new();
        self.deciding(&condition, &mut keys, &mut pending);
        let mut tests = BTreeSet::new();
        while let Some(test) = pending.pop() {
            if tests.insert(test)
                && let Some(condition) = self.named_test(test)
            {
                self.deciding(condition, &mut keys, &mut pending);
            }
        }
        let requirement = Requirement {
            condition,
            tests: tests.into_iter().collect(),
            field,
        };
        let index = self.requirements.all.len();
        for key in keys {
            let arms = self
                .requirements
                .decided_by
                .entry((requirement.field.0, key))
                .or_default();
            if arms.last() != Some(&index) {
                arms.push(index);
            }
        }
        self.requirements.all.push(requirement);
    }
    /// Make each `required when` field of `target`'s record required whose
    /// condition the visible facts decide true, of the requirements after
    /// the first `first`. A later check visits those that its own facts can
    /// decide, so each fact counts from where it is established.
    pub(super) fn require_decided(&self, first: usize, target: &mut Fields<'_>) {
        let none = FactList::default();
        let mut tests = Tests::new();
        for requirement in &self.requirements.all[first..] {
            if requirement.field.0 == target.record {
                self.require_if_decided(requirement, &none, &mut tests, target);
            }
        }
    }
    /// Make each `required when` field of `target`'s record required whose
    /// condition the visible facts and `guaranteed` decide true.
    fn require_guaranteed(&self, guaranteed: Vec<Path>, target: &mut Fields<'_>) {
        if self.requirements.all.is_empty() {
            return;
        }
        let mut facts = FactList::default();
        facts.extend(guaranteed);
        let mut tests = Tests::new();
        for fact in &facts.facts {
            let key = fact.key();
            // An earlier tag or value of the same path decides already.
            if self.scopes.fact(&key).is_some() {
                continue;
            }
            let Some(arms) = self.requirements.decided_by.get(&(target.record, key)) else {
                continue;
            };
            for arm in arms {
                self.require_if_decided(&self.requirements.all[*arm], &facts, &mut tests, target);
            }
        }
    }
    /// Require the field of `requirement` if the facts decide its condition
    /// true. `tests` keeps the named tests that they decide, since a chain of
    /// them can be long.
    fn require_if_decided(
        &self,
        requirement: &Requirement,
        guaranteed: &FactList,
        tests: &mut Tests,
        target: &mut Fields<'_>,
    ) {
        let public = &mut target.public[requirement.field.1];
        if !matches!(public, Schema::Optional(_)) {
            return;
        }
        for test in &requirement.tests {
            if !tests.contains_key(test) {
                let condition = self.named_test(*test);
                let value =
                    condition.and_then(|condition| self.decided(condition, guaranteed, tests));
                tests.insert(*test, value);
            }
        }
        if self.decided(&requirement.condition, guaranteed, tests) == Some(true) {
            require(public, &[]);
        }
    }
    /// The condition that the binding in `slot` of `level` names, if it is a
    /// named test.
    fn named_test(&self, (level, slot): (usize, usize)) -> Option<&Expression> {
        match &self.scopes.known(level, slot)?.alias {
            Some(Alias::Test(_, test)) => Some(test),
            _ => None,
        }
    }
    /// The first fact with `key`, visible or else `guaranteed`, with its
    /// place in their order.
    fn first_fact<'f>(
        &'f self,
        key: &Path,
        guaranteed: &'f FactList,
    ) -> Option<((usize, usize), &'f Path)> {
        self.scopes.fact(key).or_else(|| {
            guaranteed
                .find(key, usize::MAX)
                .map(|(position, fact)| ((usize::MAX, position), fact))
        })
    }
    /// Add to `keys` the keys of the facts that [`decided`](Self::decided)
    /// looks up for `condition` itself, and to `tests` the bindings it uses.
    fn deciding(
        &self,
        condition: &Expression,
        keys: &mut Vec<Path>,
        tests: &mut Vec<(usize, usize)>,
    ) {
        match &condition.kind {
            E::Binding { level, slot } => tests.push((*level, *slot)),
            E::Unary { operand, .. } => self.deciding(operand, keys, tests),
            E::Binary {
                operator: BinaryOperator::Logical(_),
                left,
                right,
                ..
            } => {
                self.deciding(left, keys, tests);
                self.deciding(right, keys, tests);
            }
            E::Present { argument, .. } => keys.extend(self.path(argument)),
            E::TagTest { operand, .. } => {
                keys.extend(self.path(operand).map(|path| path.with(Step::AnyTag)));
            }
            E::Binary { left, right, .. } => {
                if let Some((path, literal)) = self.literal_comparison(left, right) {
                    keys.push(path.with(Step::AnyEqual));
                    keys.push(path.with(Step::Unequal(literal)));
                }
            }
            _ => {}
        }
    }
    /// The value `condition` has wherever the visible facts and
    /// `guaranteed` hold, when they decide it: through presence, tags,
    /// literal equality, negation, conjunction, disjunction and the named
    /// `tests` it uses.
    fn decided(
        &self,
        condition: &Expression,
        guaranteed: &FactList,
        tests: &Tests,
    ) -> Option<bool> {
        match &condition.kind {
            E::Bool(value) => Some(*value),
            E::Binding { level, slot } => tests.get(&(*level, *slot)).copied().flatten(),
            E::Unary {
                operator: UnaryOperator::Not,
                operand,
                ..
            } => self.decided(operand, guaranteed, tests).map(|value| !value),
            E::Binary {
                operator: BinaryOperator::Logical(logical),
                left,
                right,
                ..
            } => {
                let (left, right) = (
                    self.decided(left, guaranteed, tests),
                    self.decided(right, guaranteed, tests),
                );
                let decisive = *logical == LogicalOperator::Or;
                if left == Some(decisive) || right == Some(decisive) {
                    Some(decisive)
                } else if left.is_some() && right.is_some() {
                    Some(!decisive)
                } else {
                    None
                }
            }
            E::Present { argument, .. } => {
                let path = self.path(argument)?;
                self.first_fact(&path, guaranteed).map(|_| true)
            }
            E::TagTest { operand, arm } => {
                let key = self.path(operand)?.with(Step::AnyTag);
                let Schema::Variant(arms) = operand.schema.required() else {
                    unreachable!("a tag test of a variant")
                };
                let (_, fact) = self.first_fact(&key, guaranteed)?;
                Some(fact.steps.last() == Some(&Step::Tag(arms[*arm].tag.clone())))
            }
            E::Binary {
                operator:
                    BinaryOperator::Comparison(
                        operator @ (ComparisonOperator::Equal | ComparisonOperator::NotEqual),
                    ),
                left,
                right,
                ..
            } => {
                let (path, literal) = self.literal_comparison(left, right)?;
                let value = self.first_fact(&path.with(Step::AnyEqual), guaranteed);
                let unequal = path.with(Step::Unequal(literal.clone()));
                let equal = match (value, self.first_fact(&unequal, guaranteed)) {
                    (None, None) => return None,
                    // The earlier of the two decides.
                    (Some((at, fact)), other) if other.is_none_or(|(other, _)| at < other) => {
                        fact.steps.last() == Some(&Step::Equal(literal))
                    }
                    _ => false,
                };
                Some(equal == (*operator == ComparisonOperator::Equal))
            }
            _ => None,
        }
    }
    /// The direct path and the literal that `left` and `right` compare, in
    /// either order.
    fn literal_comparison(&self, left: &Expression, right: &Expression) -> Option<(Path, Literal)> {
        match (Literal::of(left), Literal::of(right)) {
            (None, Some(literal)) => Some((self.path(left)?, literal)),
            (Some(literal), None) => Some((self.path(right)?, literal)),
            _ => None,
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
                Some(Alias::Test(facts, _)) => facts.clone(),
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
            // A completed comparison demanded both operands, and equality
            // with a literal tells the value on each outcome.
            E::Binary {
                operator: BinaryOperator::Comparison(operator),
                left,
                right,
                ..
            } => self.comparison_facts(*operator, left, right),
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
    /// The facts of `left operator right`: a completed comparison demanded
    /// both operands, and equality with a literal tells the value on each
    /// outcome.
    fn comparison_facts(
        &self,
        operator: ComparisonOperator,
        left: &Expression,
        right: &Expression,
    ) -> Facts {
        let operands: Vec<_> = [left, right]
            .into_iter()
            .filter_map(|operand| self.path(operand))
            .collect();
        let mut facts = Facts {
            when_true: operands.clone(),
            when_false: operands,
        };
        if let Some((path, literal)) = self.literal_comparison(left, right) {
            let (equal, unequal) = (
                path.with(Step::Equal(literal.clone())),
                path.with(Step::Unequal(literal)),
            );
            match operator {
                ComparisonOperator::Equal => {
                    facts.when_true.push(equal);
                    facts.when_false.push(unequal);
                }
                ComparisonOperator::NotEqual => {
                    facts.when_true.push(unequal);
                    facts.when_false.push(equal);
                }
                _ => {}
            }
        }
        facts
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
        // A literal fact guarantees the scalar is present, nothing more.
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
