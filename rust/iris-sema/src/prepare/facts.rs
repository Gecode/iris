//! Presence, tag, literal and bound facts: the paths a boolean guarantees
//! present, the variants it guarantees to have a tag, the scalars it
//! guarantees to equal or differ from a literal and the integers and sizes
//! it guarantees within bounds, on each outcome, and how a check makes
//! guaranteed fields required and known variants a single arm in the public
//! schema. A `required when` arm is guaranteed where the facts decide its
//! condition true.
//!
//! Presence facts decide later conditions and narrow the schema a successful
//! read delivers. Expressions keep their declared schemas, so `flatten` still
//! removes the declared layer and every use of an optional value still demands
//! it at run time. A known tag also selects the arm whose fields an expression
//! sees.
use super::{
    BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E, Field, Function,
    LogicalOperator, Quantifier, Resolver, Schema, UnaryOperator,
    scope::{Scopes, Trust},
    statements::Fields,
};
use crate::BigInt;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::Bound,
};

/// A path from a value binding through record fields, variant members,
/// elements that a literal index selects and, for a fact lifted from an
/// unfiltered `all`, every element of an array. A tag fact ends in the tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Path {
    root: Root,
    steps: Vec<Step>,
}
/// What a path starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Root {
    /// The value with this number.
    Value(usize),
    /// The binder of a comprehension whose scope, at this level, is closed.
    Binder(usize),
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Step {
    Field(usize),
    /// The field of this name in whichever arm of a variant has it.
    Member(String),
    /// The element that this literal index selects.
    Index(i64),
    Each,
    /// The variant has the arm with this tag.
    Tag(String),
    /// The scalar equals this literal.
    Equal(Literal),
    /// The scalar differs from this literal.
    Unequal(Literal),
    /// The size of the array, matrix or string, about which only literal and
    /// bound facts tell.
    Size,
    /// The integer is this one or greater.
    AtLeast(BigInt),
    /// The integer is this one or less.
    AtMost(BigInt),
    /// Any [`Tag`](Self::Tag), in the [key](Path::key) of a fact.
    AnyTag,
    /// Any [`Equal`](Self::Equal), in the [key](Path::key) of a fact.
    AnyEqual,
    /// Any [`AtLeast`](Self::AtLeast), in the [key](Path::key) of a fact.
    AnyAtLeast,
    /// Any [`AtMost`](Self::AtMost), in the [key](Path::key) of a fact.
    AnyAtMost,
}
impl Step {
    /// The integer that this bound names.
    fn bound(&self) -> Option<&BigInt> {
        match self {
            Self::AtLeast(bound) | Self::AtMost(bound) => Some(bound),
            _ => None,
        }
    }
    /// Whether this bound excludes more than `other`, a bound on the same
    /// side.
    fn tighter(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::AtLeast(bound), Self::AtLeast(other)) => bound > other,
            (Self::AtMost(bound), Self::AtMost(other)) => bound < other,
            _ => unreachable!("two bounds on one side"),
        }
    }
}
/// A literal that a scalar is compared with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    Int(i64),
    BigInt(BigInt),
    String(String),
    Bool(bool),
}
impl Literal {
    /// The literal that `expression` is, also an integer after any unary
    /// minus.
    fn of(expression: &Expression) -> Option<Self> {
        let mut literal = expression;
        let mut negations = 0;
        while let E::Unary {
            operator: UnaryOperator::Negate,
            operand,
            ..
        } = &literal.kind
        {
            literal = operand;
            negations += 1;
        }
        (0..negations).try_fold(Self::written(literal)?, |value, _| match value {
            Self::Int(value) => value.checked_neg().map(Self::Int),
            Self::BigInt(value) => Some(Self::BigInt(-value)),
            Self::String(_) | Self::Bool(_) => None,
        })
    }
    fn written(expression: &Expression) -> Option<Self> {
        Some(match &expression.kind {
            E::Int(value) => Self::Int(*value),
            E::BigInt(value) => Self::BigInt(value.clone()),
            E::String(text) => Self::String(text.clone()),
            E::Bool(value) => Self::Bool(*value),
            _ => return None,
        })
    }
    /// The integer that this literal is, if it is one.
    fn integer(&self) -> Option<Cow<'_, BigInt>> {
        match self {
            Self::Int(value) => Some(Cow::Owned(BigInt::from(*value))),
            Self::BigInt(value) => Some(Cow::Borrowed(value)),
            Self::String(_) | Self::Bool(_) => None,
        }
    }
}
/// The integer after `value`.
fn after(value: &BigInt) -> BigInt {
    value + &BigInt::from(1_i64)
}
/// The integer before `value`.
fn before(value: &BigInt) -> BigInt {
    value - &BigInt::from(1_i64)
}
impl Path {
    /// The value with the number `value`.
    fn of(value: usize) -> Self {
        Self {
            root: Root::Value(value),
            steps: Vec::new(),
        }
    }
    /// Whether this path goes through one element of an array.
    pub(super) fn is_indexed(&self) -> bool {
        self.first_index().is_some()
    }
    /// The position of the first step that is a literal index.
    fn first_index(&self) -> Option<usize> {
        let mut steps = self.steps.iter();
        steps.position(|step| matches!(step, Step::Index(_)))
    }
    /// The path of the first `kept` steps.
    fn prefix(&self, kept: usize) -> Self {
        Self {
            root: self.root,
            steps: self.steps[..kept].to_vec(),
        }
    }
    /// The facts that the value here is present, and so is each value on the
    /// way to it.
    fn presence(&self) -> impl Iterator<Item = Self> + '_ {
        (0..=self.steps.len()).map(|kept| self.prefix(kept))
    }
    /// Whether this is a literal or bound fact, about the value of a scalar
    /// or a size.
    fn tells_value(&self) -> bool {
        matches!(
            self.steps.last(),
            Some(Step::Equal(_) | Step::Unequal(_) | Step::AtLeast(_) | Step::AtMost(_))
        )
    }
    /// The bound that this fact gives, if it is a bound fact.
    fn bound(&self) -> Option<&Step> {
        self.steps.last().filter(|step| step.bound().is_some())
    }
    fn with(&self, step: Step) -> Self {
        let mut path = self.clone();
        path.steps.push(step);
        path
    }
    /// What an index files this fact under: a tag or an equality under its
    /// value's path alone, since the first of either decides every test of
    /// that value, a bound under its side of that path, since the tightest
    /// decides, and any other fact under itself.
    fn key(&self) -> Self {
        let mut key = self.clone();
        match key.steps.last_mut() {
            Some(last @ Step::Tag(_)) => *last = Step::AnyTag,
            Some(last @ Step::Equal(_)) => *last = Step::AnyEqual,
            Some(last @ Step::AtLeast(_)) => *last = Step::AnyAtLeast,
            Some(last @ Step::AtMost(_)) => *last = Step::AnyAtMost,
            _ => {}
        }
        key
    }
    /// Whether `other` is a bound on the same side of the same value.
    fn bounds_like(&self, other: &Self) -> bool {
        let (Some((last, path)), Some((other_last, other_path))) =
            (self.steps.split_last(), other.steps.split_last())
        else {
            return false;
        };
        matches!(
            (last, other_last),
            (Step::AtLeast(_), Step::AtLeast(_)) | (Step::AtMost(_), Step::AtMost(_))
        ) && self.root == other.root
            && path == other_path
    }
}
/// Facts in the order they were established, with the first of each
/// [key](Path::key), so that a lookup does not scan them.
#[derive(Debug, Default)]
pub(super) struct FactList {
    facts: Vec<Path>,
    first: HashMap<Path, usize>,
    /// The positions of the bounds with each key that are tighter than all
    /// before them.
    bounds: HashMap<Path, Vec<usize>>,
}
impl FactList {
    pub(super) fn len(&self) -> usize {
        self.facts.len()
    }
    pub(super) fn push(&mut self, fact: Path) {
        if let Some(bound) = fact.bound() {
            let tightest = self.bounds.entry(fact.key()).or_default();
            let known = tightest.last().and_then(|at| self.facts[*at].bound());
            if known.is_none_or(|known| bound.tighter(known)) {
                tightest.push(self.facts.len());
            }
        } else {
            self.first.entry(fact.key()).or_insert(self.facts.len());
        }
        self.facts.push(fact);
    }
    /// Add the facts of `later` after these.
    pub(super) fn append(&mut self, later: Self) {
        for fact in later.facts {
            self.push(fact);
        }
    }
    /// Drop the facts after the first `kept`.
    pub(super) fn truncate(&mut self, kept: usize) {
        while self.facts.len() > kept {
            let fact = self.facts.pop().expect("a fact to drop");
            let key = fact.key();
            if fact.bound().is_some() {
                let tightest = self.bounds.get_mut(&key).expect("a filed bound");
                tightest.pop_if(|at| *at == self.facts.len());
            } else if self.first.get(&key) == Some(&self.facts.len()) {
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
    /// The tightest bound with `key` among the first `visible` facts.
    pub(super) fn bound(&self, key: &Path, visible: usize) -> Option<&Step> {
        let tightest = self.bounds.get(key)?;
        let seen = tightest.partition_point(|at| *at < visible);
        self.facts[tightest[seen.checked_sub(1)?]].bound()
    }
}
/// The tightest of `bounds`, all on one side.
pub(super) fn tightest<'f>(bounds: impl Iterator<Item = &'f Step>) -> Option<&'f Step> {
    bounds.reduce(|known, bound| if bound.tighter(known) { bound } else { known })
}
/// How facts decide a condition: through presence, tags, literal equality,
/// bounds, negation, conjunction, disjunction and named tests.
#[derive(Debug, Clone)]
enum Decision {
    /// No fact decides it.
    Open,
    Constant(bool),
    Not(Box<Decision>),
    Logical(LogicalOperator, Box<(Decision, Decision)>),
    Present(Path),
    Tag(Path, String),
    Equal(Path, Literal),
    /// Whether the integer or size at the path is this one or greater, to
    /// which every order comparison with a literal reduces.
    AtLeast(Path, BigInt),
    /// The test with this number.
    Named(usize),
}
/// A `required when` arm: its condition and the record field it fills.
#[derive(Debug)]
pub(super) struct Requirement {
    condition: Decision,
    /// The numbers of the named tests that the condition uses, also through
    /// others: each after those it uses.
    tests: Vec<usize>,
    /// The number of the value that the arm binds.
    value: usize,
    /// The record's number and the field's index.
    pub field: (usize, usize),
}
/// What the checks have narrowed so far, so that none does it again.
#[derive(Debug, Default)]
pub(super) struct Narrowed {
    /// The steps of a presence or tag fact below a field of a record.
    fields: HashSet<(usize, usize, Vec<Step>)>,
    /// The computed fields of each record that repeat the value at a path
    /// through a literal index. The array has one type for all elements, so
    /// what a fact tells of one element shows in these fields alone.
    copies: HashMap<(usize, Path), Vec<usize>>,
    /// How many of the copies of its first steps a fact has narrowed.
    copied: HashMap<(usize, Path, usize), usize>,
}
impl Narrowed {
    /// Note that `field` of `record` repeats the value at `path`.
    pub(super) fn add_copy(&mut self, path: Path, (record, field): (usize, usize)) {
        self.copies.entry((record, path)).or_default().push(field);
    }
}
/// The `required when` arms, with the keys of the facts that can decide
/// each condition, so that a check visits only the arms it can decide.
#[derive(Debug, Default)]
pub(super) struct Requirements {
    all: Vec<Requirement>,
    /// The requirements by their record and the key of a fact.
    decided_by: HashMap<(usize, Path), Vec<usize>>,
    /// The requirements by their record, the path of an integer or a size,
    /// and the integers that their conditions compare it with.
    compared: HashMap<(usize, Path), BTreeMap<BigInt, Vec<usize>>>,
}
/// What can decide a condition.
#[derive(Default)]
struct Deciders {
    /// The keys of facts.
    keys: Vec<Path>,
    /// The paths of integers and sizes, each with an integer that the
    /// condition compares it with.
    compared: Vec<(Path, BigInt)>,
    /// The named tests that the condition uses.
    tests: Vec<usize>,
}
impl Requirements {
    pub(super) fn len(&self) -> usize {
        self.all.len()
    }
}
/// The values of the named tests decided so far, by number.
#[derive(Default)]
struct Tests {
    values: HashMap<usize, Option<bool>>,
    /// Those that the facts leave open.
    open: Vec<usize>,
}
impl Tests {
    fn insert(&mut self, test: usize, value: Option<bool>) {
        self.values.insert(test, value);
        if value.is_none() {
            self.open.push(test);
        }
    }
    /// Forget the open tests, which a new fact can decide.
    fn reopen(&mut self) {
        for test in self.open.drain(..) {
            self.values.remove(&test);
        }
    }
}
/// The facts that a boolean guarantees when it is true and when it is false.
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
    /// The number of a named boolean test, such as
    /// `let complete = present(x)`.
    Test(usize),
}
/// What a named boolean test establishes, and how facts decide it.
#[derive(Debug)]
pub(super) struct NamedTest {
    facts: Facts,
    decision: Decision,
}
impl Facts {
    fn swapped(self) -> Self {
        Self {
            when_true: self.when_false,
            when_false: self.when_true,
        }
    }
}
impl Decision {
    /// Add to `deciders` what decides it itself.
    fn deciders(&self, deciders: &mut Deciders) {
        match self {
            Self::Open | Self::Constant(_) => {}
            Self::Named(test) => deciders.tests.push(*test),
            Self::Not(operand) => operand.deciders(deciders),
            Self::Logical(_, operands) => {
                operands.0.deciders(deciders);
                operands.1.deciders(deciders);
            }
            Self::Present(path) => deciders.keys.push(path.clone()),
            Self::Tag(path, _) => deciders.keys.push(path.with(Step::AnyTag)),
            Self::Equal(path, literal) => {
                deciders.keys.push(path.with(Step::AnyEqual));
                deciders
                    .keys
                    .push(path.with(Step::Unequal(literal.clone())));
                if let Some(value) = literal.integer() {
                    deciders.compared.push((path.clone(), value.into_owned()));
                }
            }
            Self::AtLeast(path, value) => deciders.compared.push((path.clone(), value.clone())),
        }
    }
}
impl Resolver<'_> {
    /// What a binding of `expression` stands for in later facts.
    pub(super) fn alias(&mut self, expression: &Expression) -> Option<Alias> {
        if *expression.schema == Schema::Bool {
            let test = NamedTest {
                facts: self.facts(expression),
                decision: self.decision(expression),
            };
            self.tests.push(test);
            Some(Alias::Test(self.tests.len() - 1))
        } else {
            self.path(expression).map(Alias::Path)
        }
    }
    /// Assume the facts that `condition` guarantees when it has the value
    /// `holds`, until the scopes forget them. One that contradicts the facts
    /// before it adds nothing.
    pub(super) fn assume(&mut self, condition: &Expression, holds: bool) {
        let facts = self.facts(condition);
        let paths = if holds {
            facts.when_true
        } else {
            facts.when_false
        };
        let none = FactList::default();
        for fact in paths {
            for trust in [Trust::Always, Trust::Accepted] {
                if !self.known(trust, &none).contradict(&fact) {
                    self.scopes.record(fact.clone(), trust);
                }
            }
        }
    }
    /// The visible facts of `trust`, followed by `guaranteed`.
    fn known<'f>(&'f self, trust: Trust, guaranteed: &'f FactList) -> KnownFacts<'f> {
        KnownFacts {
            scopes: &self.scopes,
            trust,
            guaranteed,
        }
    }
    /// Apply what a passed check of `condition` guarantees to the public
    /// schema and to the rest of the scope. A fact that contradicts those
    /// before it adds nothing.
    pub(super) fn establish(&mut self, condition: &Expression, target: &mut Fields<'_>) {
        let mut guaranteed = FactList::default();
        for fact in self.facts(condition).when_true {
            if !self.known(Trust::Accepted, &guaranteed).contradict(&fact) {
                guaranteed.push(fact);
            }
        }
        for fact in &guaranteed.facts {
            self.narrow(fact, target);
        }
        self.require_guaranteed(&mut guaranteed, target);
        // Outside an instance both lists hold the same facts.
        for fact in guaranteed.facts {
            if !self.scopes.in_instance {
                self.scopes.record(fact.clone(), Trust::Always);
            }
            self.scopes.record(fact, Trust::Accepted);
        }
    }
    /// The tag that a known fact gives the variant `expression` names.
    pub(super) fn known_tag(&self, expression: &Expression, trust: Trust) -> Option<String> {
        let key = self.path(expression)?.with(Step::AnyTag);
        match self.scopes.fact(&key, trust)?.1.steps.last() {
            Some(Step::Tag(tag)) => Some(tag.clone()),
            _ => unreachable!("a tag fact"),
        }
    }
    /// Whether the value of `expression`, a path, is present in every
    /// instance that the checks before it accept, by its type and the facts
    /// they give.
    pub(super) fn certain(&self, expression: &Expression) -> bool {
        if !matches!(*expression.schema, Schema::Optional(_)) {
            return true;
        }
        let path = self.path(expression);
        if path.is_some_and(|path| self.scopes.fact(&path, Trust::Accepted).is_some()) {
            return true;
        }
        let required =
            |fields: &[Field], slot: usize| !matches!(fields[slot].schema, Schema::Optional(_));
        match &expression.kind {
            E::Binding { level, slot } => self
                .scopes
                .known(*level, *slot)
                .is_some_and(|known| known.certain),
            E::Field { base, slot } => {
                self.certain(base)
                    && match base.schema.required() {
                        Schema::Record(fields) => required(fields, *slot),
                        // A projection is present where its array is.
                        _ => true,
                    }
            }
            E::Member { base, member } => {
                self.certain(base)
                    && match base.schema.required() {
                        Schema::Variant(arms) => {
                            let tag = self.known_tag(base, Trust::Accepted);
                            arms.iter().enumerate().all(|(index, arm)| {
                                tag.as_ref().is_some_and(|tag| *tag != arm.tag)
                                    || member
                                        .slot(index)
                                        .is_some_and(|slot| required(&arm.fields, slot))
                            })
                        }
                        _ => true,
                    }
            }
            _ => false,
        }
    }
    /// Make the field of `target`'s record that `fact`, which a passed check
    /// guarantees, tells present required in its public schema, and a
    /// variant that it gives a tag that arm alone. A fact about another
    /// record, also an enclosing one, narrows nothing.
    fn narrow(&mut self, fact: &Path, target: &mut Fields<'_>) {
        // A fact about a value tells nothing of presence. The presence of a
        // compared scalar is a fact of its own.
        if fact.tells_value() {
            return;
        }
        let field = match fact.root {
            Root::Value(value) => self.scopes.owner(value),
            Root::Binder(_) => None,
        };
        if let Some((record, field)) = field
            && record == target.record
            && self
                .narrowed
                .fields
                .insert((record, field, fact.steps.clone()))
        {
            require(&mut target.public[field], &fact.steps);
        }
        let Some(index) = fact.first_index() else {
            return;
        };
        for kept in index + 1..=fact.steps.len() {
            let path = (target.record, fact.prefix(kept));
            let Some(fields) = self.narrowed.copies.get(&path) else {
                continue;
            };
            let key = (target.record, fact.clone(), kept);
            let copied = self.narrowed.copied.entry(key).or_default();
            for field in &fields[*copied..] {
                require(&mut target.public[*field], &fact.steps[kept..]);
            }
            *copied = fields.len();
        }
    }
    /// Add the `required when` arm with `condition` that binds the value with
    /// the number `value` and fills `field`.
    pub(super) fn add_requirement(
        &mut self,
        condition: &Expression,
        value: usize,
        field: (usize, usize),
    ) {
        let condition = self.decision(condition);
        let mut deciders = Deciders::default();
        condition.deciders(&mut deciders);
        let mut tests = BTreeSet::new();
        while let Some(test) = deciders.tests.pop() {
            if tests.insert(test) {
                self.tests[test].decision.deciders(&mut deciders);
            }
        }
        let requirement = Requirement {
            condition,
            tests: tests.into_iter().collect(),
            value,
            field,
        };
        let index = self.requirements.all.len();
        let file = |arms: &mut Vec<usize>| {
            if arms.last() != Some(&index) {
                arms.push(index);
            }
        };
        let requirements = &mut self.requirements;
        for key in deciders.keys {
            let key = (requirement.field.0, key);
            file(requirements.decided_by.entry(key).or_default());
        }
        for (path, value) in deciders.compared {
            let values = requirements
                .compared
                .entry((requirement.field.0, path))
                .or_default();
            file(values.entry(value).or_default());
        }
        self.requirements.all.push(requirement);
    }
    /// Make each `required when` field of `target`'s record required whose
    /// condition the visible facts decide true, of the requirements after
    /// the first `first`. Its presence is a fact for those after it. A later
    /// check visits those that its own facts can decide, so each fact counts
    /// from where it is established.
    pub(super) fn require_decided(&mut self, first: usize, target: &mut Fields<'_>) {
        let none = FactList::default();
        let mut tests = Tests::default();
        for arm in first..self.requirements.all.len() {
            if self.requirements.all[arm].field.0 != target.record {
                continue;
            }
            if let Some(present) = self.require_if_decided(arm, &none, &mut tests, target) {
                if !self.scopes.in_instance {
                    self.scopes.record(present.clone(), Trust::Always);
                }
                self.scopes.record(present, Trust::Accepted);
            }
        }
    }
    /// Make each `required when` field of `target`'s record required whose
    /// condition the visible facts and `guaranteed` decide true, and add its
    /// presence to `guaranteed`, where it can decide others.
    fn require_guaranteed(&self, guaranteed: &mut FactList, target: &mut Fields<'_>) {
        if self.requirements.all.is_empty() {
            return;
        }
        let mut tests = Tests::default();
        let mut next = 0;
        while let Some(fact) = guaranteed.facts.get(next) {
            next += 1;
            for arm in self.decided_by(fact, target.record) {
                if let Some(present) = self.require_if_decided(arm, guaranteed, &mut tests, target)
                {
                    guaranteed.push(present);
                }
            }
        }
    }
    /// The requirements of `record` whose conditions `fact` can help to
    /// decide, in ascending order.
    fn decided_by(&self, fact: &Path, record: usize) -> Vec<usize> {
        if let Some(bound) = fact.bound() {
            return self
                .newly_compared(fact, bound, record)
                .into_iter()
                .collect();
        }
        let key = fact.key();
        // An earlier fact of the same path decides already.
        if self.scopes.fact(&key, Trust::Accepted).is_some() {
            return Vec::new();
        }
        let arms = self.requirements.decided_by.get(&(record, key));
        arms.cloned().unwrap_or_default()
    }
    /// The requirements of `record` whose conditions `fact`, which gives
    /// `bound`, can help to decide: those that compare its value with an
    /// integer between the bound known before and this one. The earlier bound
    /// decides an order comparison with any integer it excludes, and equality
    /// too. Each requirement thus counts once for each bound that passes it,
    /// however many checks tighten the bounds.
    fn newly_compared(&self, fact: &Path, bound: &Step, record: usize) -> BTreeSet<usize> {
        let known = self.scopes.bound(&fact.key(), Trust::Accepted);
        if known.is_some_and(|known| !bound.tighter(known)) {
            return BTreeSet::new();
        }
        let mut path = fact.clone();
        path.steps.pop();
        let Some(values) = self.requirements.compared.get(&(record, path)) else {
            return BTreeSet::new();
        };
        let value = Bound::Included(bound.bound().expect("a bound"));
        let known = known
            .and_then(Step::bound)
            .map_or(Bound::Unbounded, Bound::Included);
        let between = match bound {
            Step::AtLeast(_) => (known, value),
            _ => (value, known),
        };
        values
            .range::<BigInt, _>(between)
            .flat_map(|(_, arms)| arms.iter().copied())
            .collect()
    }
    /// Require the field of the requirement `arm` if the facts decide its
    /// condition true, and return the fact that the field is present, unless
    /// it is required already. `tests` keeps the named tests that the facts
    /// decide, since a chain of them can be long.
    fn require_if_decided(
        &self,
        arm: usize,
        guaranteed: &FactList,
        tests: &mut Tests,
        target: &mut Fields<'_>,
    ) -> Option<Path> {
        let requirement = &self.requirements.all[arm];
        let public = &mut target.public[requirement.field.1];
        if !matches!(public, Schema::Optional(_)) {
            return None;
        }
        let known = self.known(Trust::Accepted, guaranteed);
        for test in &requirement.tests {
            if !tests.values.contains_key(test) {
                let value = known.decide(&self.tests[*test].decision, tests);
                tests.insert(*test, value);
            }
        }
        if known.decide(&requirement.condition, tests) != Some(true) {
            return None;
        }
        require(public, &[]);
        tests.reopen();
        Some(Path::of(requirement.value))
    }
    /// How facts decide `condition`.
    fn decision(&self, condition: &Expression) -> Decision {
        match &condition.kind {
            E::Bool(value) => Decision::Constant(*value),
            E::Binding { level, slot } => match self.known_alias(*level, *slot) {
                Some(Alias::Test(test)) => Decision::Named(*test),
                _ => Decision::Open,
            },
            E::Unary {
                operator: UnaryOperator::Not,
                operand,
                ..
            } => Decision::Not(Box::new(self.decision(operand))),
            E::Binary {
                operator: BinaryOperator::Logical(logical),
                left,
                right,
                ..
            } => {
                let operands = (self.decision(left), self.decision(right));
                Decision::Logical(*logical, Box::new(operands))
            }
            E::Present { argument, .. } => self
                .path(argument)
                .map_or(Decision::Open, Decision::Present),
            E::TagTest { operand, arm } => {
                let Schema::Variant(arms) = operand.schema.required() else {
                    unreachable!("a tag test of a variant")
                };
                self.path(operand).map_or(Decision::Open, |path| {
                    Decision::Tag(path, arms[*arm].tag.clone())
                })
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
                let Some((path, literal)) = self.literal_comparison(left, right) else {
                    return Decision::Open;
                };
                let equal = Decision::Equal(path, literal);
                if *operator == ComparisonOperator::Equal {
                    equal
                } else {
                    Decision::Not(Box::new(equal))
                }
            }
            E::Binary {
                operator: BinaryOperator::Comparison(operator),
                left,
                right,
                ..
            } => match self.order_comparison(*operator, left, right) {
                Some((path, least, true)) => Decision::AtLeast(path, least),
                Some((path, least, false)) => {
                    Decision::Not(Box::new(Decision::AtLeast(path, least)))
                }
                None => Decision::Open,
            },
            _ => Decision::Open,
        }
    }
    /// What the binding in `slot` of the open scope at `level` stands for.
    fn known_alias(&self, level: usize, slot: usize) -> Option<&Alias> {
        self.scopes.known(level, slot)?.alias.as_ref()
    }
    /// The direct path, or the size of one, and the literal that `left` and
    /// `right` compare, in either order.
    fn literal_comparison(&self, left: &Expression, right: &Expression) -> Option<(Path, Literal)> {
        match (Literal::of(left), Literal::of(right)) {
            (None, Some(literal)) => Some((self.measured(left)?, literal)),
            (Some(literal), None) => Some((self.measured(right)?, literal)),
            _ => None,
        }
    }
    /// The direct path that `expression` names, or whose size it is.
    fn measured(&self, expression: &Expression) -> Option<Path> {
        match &expression.kind {
            E::Call {
                function: Function::Size,
                argument,
                ..
            } => Some(self.path(argument)?.with(Step::Size)),
            _ => self.path(expression),
        }
    }
    /// The order comparison `left operator right` of a direct path, or of
    /// the size of one, with an integer literal, in either order: the path,
    /// an integer, and whether the comparison holds where the value is at
    /// least that integer, rather than where it is less.
    fn order_comparison(
        &self,
        operator: ComparisonOperator,
        left: &Expression,
        right: &Expression,
    ) -> Option<(Path, BigInt, bool)> {
        use ComparisonOperator as O;
        if matches!(operator, O::Equal | O::NotEqual) {
            return None;
        }
        let (path, literal) = self.literal_comparison(left, right)?;
        let value = literal.integer()?;
        // What the comparison says with the literal on the right.
        let operator = match operator {
            _ if Literal::of(left).is_none() => operator,
            O::Less => O::Greater,
            O::LessOrEqual => O::GreaterOrEqual,
            O::Greater => O::Less,
            O::GreaterOrEqual => O::LessOrEqual,
            O::Equal | O::NotEqual => operator,
        };
        let least = match operator {
            O::Greater | O::LessOrEqual => after(&value),
            _ => value.into_owned(),
        };
        let holds = matches!(operator, O::Greater | O::GreaterOrEqual);
        Some((path, least, holds))
    }
    /// The direct path `expression` names, following aliases. An index has
    /// one where it is a literal.
    fn path(&self, expression: &Expression) -> Option<Path> {
        match &expression.kind {
            E::Binding { level, slot } => {
                let known = self.scopes.known(*level, *slot);
                let root = known.map_or(Root::Binder(*level), |known| Root::Value(known.value));
                Some(match self.known_alias(*level, *slot) {
                    Some(Alias::Path(path)) => path.clone(),
                    _ => Path {
                        root,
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
            E::Index { base, index, .. } => {
                let Some(Literal::Int(index)) = Literal::of(index) else {
                    return None;
                };
                Some(self.path(base)?.with(Step::Index(index)))
            }
            _ => None,
        }
    }
    fn facts(&self, expression: &Expression) -> Facts {
        match &expression.kind {
            E::Present { argument, .. } => Facts {
                when_true: self
                    .path(argument)
                    .map_or_else(Vec::new, |path| path.presence().collect()),
                when_false: Vec::new(),
            },
            E::Binding { level, slot } => match self.known_alias(*level, *slot) {
                Some(Alias::Test(test)) => self.tests[*test].facts.clone(),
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
                let when_false: Vec<_> = path.presence().collect();
                let mut when_true = when_false.clone();
                when_true.push(path.with(Step::Tag(arms[*arm].tag.clone())));
                Facts {
                    when_true,
                    when_false,
                }
            }
            // A completed comparison demanded both operands, and one with a
            // literal tells the value or its bounds on each outcome.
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
                let mut lifted = self
                    .facts(body)
                    .when_true
                    .into_iter()
                    .filter(|path| path.root == Root::Binder(*level))
                    .map(|path| {
                        let mut lifted = source.with(Step::Each);
                        lifted.steps.extend(path.steps);
                        lifted
                    })
                    .peekable();
                let when_true = if lifted.peek().is_some() {
                    source.presence().chain(lifted).collect()
                } else {
                    Vec::new()
                };
                Facts {
                    when_true,
                    when_false: Vec::new(),
                }
            }
            _ => Facts::default(),
        }
    }
    /// The facts of `left operator right`: a completed comparison demanded
    /// both operands, and one with a literal tells the value or its bounds
    /// on each outcome.
    fn comparison_facts(
        &self,
        operator: ComparisonOperator,
        left: &Expression,
        right: &Expression,
    ) -> Facts {
        let operands: Vec<_> = [left, right]
            .into_iter()
            .filter_map(|operand| self.path(operand))
            .flat_map(|path| path.presence().collect::<Vec<_>>())
            .collect();
        let mut facts = Facts {
            when_true: operands.clone(),
            when_false: operands,
        };
        if let Some((path, least, holds)) = self.order_comparison(operator, left, right) {
            let below = path.with(Step::AtMost(before(&least)));
            facts.when_true.push(path.with(Step::AtLeast(least)));
            facts.when_false.push(below);
            return if holds { facts } else { facts.swapped() };
        }
        let holds = match operator {
            ComparisonOperator::Equal => true,
            ComparisonOperator::NotEqual => false,
            _ => return facts,
        };
        if let Some((path, literal)) = self.literal_comparison(left, right) {
            if let Some(value) = literal.integer() {
                let value = value.into_owned();
                facts
                    .when_true
                    .push(path.with(Step::AtLeast(value.clone())));
                facts.when_true.push(path.with(Step::AtMost(value)));
            }
            let unequal = path.with(Step::Unequal(literal.clone()));
            facts.when_true.push(path.with(Step::Equal(literal)));
            facts.when_false.push(unequal);
            if !holds {
                return facts.swapped();
            }
        }
        facts
    }
}
/// Facts in the order they were recorded: the visible ones of `trust`, then
/// those of the check at hand.
#[derive(Clone, Copy)]
struct KnownFacts<'f> {
    scopes: &'f Scopes,
    trust: Trust,
    guaranteed: &'f FactList,
}
impl<'f> KnownFacts<'f> {
    /// Whether these facts decide what `fact` tells about a value to be
    /// false. A presence fact contradicts none.
    fn contradict(self, fact: &Path) -> bool {
        let Some((last, steps)) = fact.steps.split_last() else {
            return false;
        };
        let path = Path {
            root: fact.root,
            steps: steps.to_vec(),
        };
        let (told, holds) = match last {
            Step::Tag(tag) => (Decision::Tag(path, tag.clone()), true),
            Step::Equal(literal) => (Decision::Equal(path, literal.clone()), true),
            Step::Unequal(literal) => (Decision::Equal(path, literal.clone()), false),
            Step::AtLeast(bound) => (Decision::AtLeast(path, bound.clone()), true),
            Step::AtMost(bound) => (Decision::AtLeast(path, after(bound)), false),
            _ => return false,
        };
        self.decide(&told, &Tests::default()) == Some(!holds)
    }
    /// The first fact with `key`, visible or else `guaranteed`, with its
    /// place in their order.
    fn first(self, key: &Path) -> Option<((usize, usize), &'f Path)> {
        self.scopes.fact(key, self.trust).or_else(|| {
            self.guaranteed
                .find(key, usize::MAX)
                .map(|(position, fact)| ((usize::MAX, position), fact))
        })
    }
    /// The value `condition` has wherever the facts hold, when they and the
    /// named `tests` decide it.
    fn decide(self, condition: &Decision, tests: &Tests) -> Option<bool> {
        match condition {
            Decision::Open => None,
            Decision::Constant(value) => Some(*value),
            Decision::Named(test) => tests.values.get(test).copied().flatten(),
            Decision::Not(operand) => self.decide(operand, tests).map(|value| !value),
            Decision::Logical(logical, operands) => {
                let (left, right) = (
                    self.decide(&operands.0, tests),
                    self.decide(&operands.1, tests),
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
            Decision::Present(path) => self.first(path).map(|_| true),
            Decision::Tag(path, tag) => {
                let (_, fact) = self.first(&path.with(Step::AnyTag))?;
                Some(matches!(fact.steps.last(), Some(Step::Tag(known)) if known == tag))
            }
            Decision::Equal(path, literal) => {
                let value = self.first(&path.with(Step::AnyEqual));
                let unequal = path.with(Step::Unequal(literal.clone()));
                match (value, self.first(&unequal)) {
                    (None, None) => {
                        let value = literal.integer()?;
                        let (least, greatest) = self.bounds(path);
                        if least.is_some_and(|least| *value < *least)
                            || greatest.is_some_and(|greatest| *value > *greatest)
                        {
                            Some(false)
                        } else {
                            // Both bounds are the literal.
                            (least.is_some() && least == greatest).then_some(true)
                        }
                    }
                    // The earlier of the two decides.
                    (Some((at, fact)), other) if other.is_none_or(|(other, _)| at < other) => {
                        Some(matches!(
                            fact.steps.last(),
                            Some(Step::Equal(known)) if known == literal
                        ))
                    }
                    _ => Some(false),
                }
            }
            Decision::AtLeast(path, value) => {
                let (least, greatest) = self.bounds(path);
                if least.is_some_and(|least| least >= value) {
                    Some(true)
                } else {
                    greatest
                        .is_some_and(|greatest| greatest < value)
                        .then_some(false)
                }
            }
        }
    }
    /// The tightest lower and upper bound of the integer or size at `path`.
    fn bounds(self, path: &Path) -> (Option<&'f BigInt>, Option<&'f BigInt>) {
        let side = |any| {
            let key = path.with(any);
            let known = self.scopes.bound(&key, self.trust).into_iter();
            tightest(known.chain(self.guaranteed.bound(&key, usize::MAX)))?.bound()
        };
        (side(Step::AnyAtLeast), side(Step::AnyAtMost))
    }
}
/// Make the value at `steps` below `schema` required, with every optional
/// layer on the way up to an element that a literal index selects, and a
/// variant with a known tag that arm alone.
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
        // The first of two tags stays.
        (Some((Step::Tag(tag), _)), Schema::Variant(arms))
            if arms.iter().any(|arm| arm.tag == *tag) =>
        {
            arms.retain(|arm| arm.tag == *tag);
        }
        // No other fact narrows a schema. One about a single element makes
        // its array required, but not the type that all elements have.
        _ => {}
    }
}
/// The last of `facts` that is a bound on the same side of the same value as
/// `bound`, which is the tightest one in a list of [`union`].
fn last_like<'f>(facts: &'f [Path], bound: &Path) -> Option<&'f Path> {
    facts.iter().rfind(|fact| fact.bounds_like(bound))
}
/// The facts of `a`, then those of `b` that add something to them, which
/// hold together. A bound stays beside a tighter one after it, since that one
/// can contradict a fact recorded earlier.
fn union(a: &[Path], b: &[Path]) -> Vec<Path> {
    let mut paths = a.to_vec();
    for path in b {
        let adds = match path.bound() {
            Some(bound) => last_like(&paths, path)
                .and_then(Path::bound)
                .is_none_or(|known| bound.tighter(known)),
            None => !a.contains(path),
        };
        if adds {
            paths.push(path.clone());
        }
    }
    paths
}
/// The facts of `a` that hold where those of `b` do too: of the tightest
/// bounds on one side the weaker one.
fn common(a: &[Path], b: &[Path]) -> Vec<Path> {
    let mut paths: Vec<Path> = Vec::new();
    for path in a {
        if path.bound().is_none() {
            if b.contains(path) {
                paths.push(path.clone());
            }
        } else if last_like(&paths, path).is_none()
            && let (Some(one), Some(other)) = (last_like(a, path), last_like(b, path))
        {
            let tighter = one
                .bound()
                .zip(other.bound())
                .is_some_and(|(one, other)| one.tighter(other));
            paths.push(if tighter { other } else { one }.clone());
        }
    }
    paths
}
