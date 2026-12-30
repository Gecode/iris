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
    BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E, Function, LogicalOperator,
    Quantifier, Resolver, Schema, UnaryOperator, VariantArm,
    scope::{Scopes, Trust},
    statements::NewFields,
};
use crate::BigInt;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap},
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
    /// Every element of an array that a projection such as `rows.x` goes
    /// through. A later index selects from the first such array.
    Open,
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
    /// The position of the first array that a projection goes through.
    fn first_open(&self) -> Option<usize> {
        self.steps.iter().position(|step| *step == Step::Open)
    }
    /// Whether a literal index selects an element on this path.
    fn is_indexed(&self) -> bool {
        let mut steps = self.steps.iter();
        steps.any(|step| matches!(step, Step::Index(_)))
    }
    /// This path with every element in place of each that an index selects,
    /// which every fact that can cover this path has in common.
    fn generic(&self) -> Self {
        let mut path = self.clone();
        for step in &mut path.steps {
            if matches!(step, Step::Index(_)) {
                *step = Step::Each;
            }
        }
        path
    }
    /// The path under which [`Requirements`] files the conditions that a fact
    /// with this path covers.
    fn covered(self) -> Self {
        if self.steps.contains(&Step::Each) {
            self.generic()
        } else {
            self
        }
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
    /// The number of its record.
    record: usize,
}
/// The `required when` arms, with the keys of the facts that can decide
/// each condition, so that a check visits only the arms it can decide.
#[derive(Debug, Default)]
pub(super) struct Requirements {
    all: Vec<Requirement>,
    /// The requirements by their record and the key of a fact. A condition
    /// about an element that an index selects is also under its
    /// [generic](Path::generic) key, for the facts about every element.
    decided_by: HashMap<(usize, Path), Vec<usize>>,
    /// The requirements by their record, the path of an integer or a size,
    /// and the integers that their conditions compare it with, with generic
    /// paths as above.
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
    /// Record what a passed check of `condition` in `record` guarantees to the
    /// rest of the scope. A fact that contradicts those before it adds
    /// nothing.
    pub(super) fn establish(&mut self, condition: &Expression, record: usize) {
        let mut guaranteed = FactList::default();
        for fact in self.facts(condition).when_true {
            if !self.known(Trust::Accepted, &guaranteed).contradict(&fact) {
                guaranteed.push(fact);
            }
        }
        self.require_guaranteed(&mut guaranteed, record);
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
        let path = self.path(expression)?;
        let none = FactList::default();
        self.known(trust, &none).tag(&path).map(str::to_owned)
    }
    /// Give each field of the record that ends its public schema: a field that
    /// a path computes has the type of the value there, and the facts at the
    /// end of the record narrow it.
    pub(super) fn settle(&self, fields: &mut NewFields) {
        let none = FactList::default();
        let known = self.known(Trust::Accepted, &none);
        for (public, value) in fields.settled() {
            if let Some(place) = self.scopes.origin(value)
                && !is_scalar(public)
            {
                // A computed value has no decimal scale.
                *public = self.repeated(place, public).unscaled();
            }
            known.narrow(public, &Path::of(value));
        }
    }
    /// The type of a value of the type `computed` that repeats the one at
    /// `place`. An index into an absent array fails, so the element that it
    /// selects is there where the type of that array leaves it open.
    fn repeated(&self, place: &Path, computed: &Schema) -> Schema {
        let mut schema = self.delivered(place);
        let (mut inner, mut computed) = (&mut schema, computed);
        loop {
            if is_required(computed) {
                demand(inner);
            }
            if let Schema::Optional(present) = inner {
                inner = present;
            }
            let (Schema::Array(element), Schema::Array(own)) = (inner, computed.required()) else {
                return schema;
            };
            (inner, computed) = (element, own);
        }
    }
    /// The type of the values at `place` in every result that the checks
    /// accept, by what their readers guarantee and the facts tell.
    fn delivered(&self, place: &Path) -> Schema {
        let Root::Value(value) = place.root else {
            unreachable!("a field is no binder")
        };
        let delivered = self.scopes.delivered(value);
        let delivered = match self.scopes.origin(value) {
            Some(origin) if !is_scalar(delivered) => Cow::Owned(self.repeated(origin, delivered)),
            _ => Cow::Borrowed(delivered),
        };
        let none = FactList::default();
        self.known(Trust::Accepted, &none).reach(
            self.scopes.declared(value),
            &delivered,
            is_required(&delivered),
            Path::of(value),
            &place.steps,
        )
    }
    /// Add the `required when` arm of `record` with `condition` that binds the
    /// value with the number `value`.
    pub(super) fn add_requirement(&mut self, condition: &Expression, value: usize, record: usize) {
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
            record,
        };
        let index = self.requirements.all.len();
        let file = |arms: &mut Vec<usize>| {
            if arms.last() != Some(&index) {
                arms.push(index);
            }
        };
        let requirements = &mut self.requirements;
        let record = requirement.record;
        let generic = |path: &Path| path.is_indexed().then(|| path.generic());
        for key in deciders.keys {
            for key in generic(&key).into_iter().chain([key]) {
                file(requirements.decided_by.entry((record, key)).or_default());
            }
        }
        for (path, value) in deciders.compared {
            for path in generic(&path).into_iter().chain([path]) {
                let values = requirements.compared.entry((record, path)).or_default();
                file(values.entry(value.clone()).or_default());
            }
        }
        self.requirements.all.push(requirement);
    }
    /// Record that each `required when` arm of `record` is present whose
    /// condition the visible facts decide true, of the requirements after
    /// the first `first`. Its presence is a fact for those after it. A later
    /// check visits those that its own facts can decide, so each fact counts
    /// from where it is established.
    pub(super) fn require_decided(&mut self, first: usize, record: usize) {
        let none = FactList::default();
        let mut tests = Tests::default();
        for arm in first..self.requirements.all.len() {
            if self.requirements.all[arm].record != record {
                continue;
            }
            if let Some(present) = self.require_if_decided(arm, &none, &mut tests) {
                if !self.scopes.in_instance {
                    self.scopes.record(present.clone(), Trust::Always);
                }
                self.scopes.record(present, Trust::Accepted);
            }
        }
    }
    /// Add to `guaranteed` the presence of each `required when` arm of
    /// `record` whose condition the visible facts and `guaranteed` decide
    /// true, where it can decide others.
    fn require_guaranteed(&self, guaranteed: &mut FactList, record: usize) {
        if self.requirements.all.is_empty() {
            return;
        }
        let mut tests = Tests::default();
        let mut next = 0;
        while let Some(fact) = guaranteed.facts.get(next) {
            next += 1;
            for arm in self.decided_by(fact, record) {
                if let Some(present) = self.require_if_decided(arm, guaranteed, &mut tests) {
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
        let arms = self.requirements.decided_by.get(&(record, key.covered()));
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
        let Some(values) = self.requirements.compared.get(&(record, path.covered())) else {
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
    /// The fact that the requirement `arm` is present, if the facts decide its
    /// condition true and it is not a fact already. `tests` keeps the named
    /// tests that the facts decide, since a chain of them can be long.
    fn require_if_decided(
        &self,
        arm: usize,
        guaranteed: &FactList,
        tests: &mut Tests,
    ) -> Option<Path> {
        let requirement = &self.requirements.all[arm];
        let known = self.known(Trust::Accepted, guaranteed);
        let present = Path::of(requirement.value);
        if known.present(&present) {
            return None;
        }
        for test in &requirement.tests {
            if !tests.values.contains_key(test) {
                let value = known.decide(&self.tests[*test].decision, tests);
                tests.insert(*test, value);
            }
        }
        if known.decide(&requirement.condition, tests) != Some(true) {
            return None;
        }
        tests.reopen();
        Some(present)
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
        self.place(expression)
            .filter(|path| path.first_open().is_none())
    }
    /// The path that `expression` names, with an [open](Step::Open) step for
    /// each array that a projection goes through. An index after a projection
    /// selects from the first of them, so `rows.x[0]` is `rows[0].x`.
    pub(super) fn place(&self, expression: &Expression) -> Option<Path> {
        let (base, step) = match &expression.kind {
            E::Binding { level, slot } => {
                let known = self.scopes.known(*level, *slot);
                let root = known.map_or(Root::Binder(*level), |known| Root::Value(known.value));
                return Some(match self.known_alias(*level, *slot) {
                    Some(Alias::Path(path)) => path.clone(),
                    _ => Path {
                        root,
                        steps: Vec::new(),
                    },
                });
            }
            E::Field { base, slot } => (base, Step::Field(*slot)),
            E::Member { base, member } => (base, Step::Member(member.name.clone())),
            E::Index { base, index, .. } => {
                let Some(Literal::Int(index)) = Literal::of(index) else {
                    return None;
                };
                let mut path = self.place(base)?;
                match path.first_open() {
                    Some(open) => path.steps[open] = Step::Index(index),
                    None => path.steps.push(Step::Index(index)),
                }
                return Some(path);
            }
            _ => return None,
        };
        let mut path = self.place(base)?;
        // The outer arrays of the base are those that its own projections go
        // through.
        let open = path.steps.iter().filter(|step| **step == Step::Open);
        for _ in open.count()..depth(&base.schema) {
            path.steps.push(Step::Open);
        }
        path.steps.push(step);
        Some(path)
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
    /// both operands, also an array whose size it compares, and one with a
    /// literal tells the value or its bounds on each outcome.
    fn comparison_facts(
        &self,
        operator: ComparisonOperator,
        left: &Expression,
        right: &Expression,
    ) -> Facts {
        let operands: Vec<_> = [left, right]
            .into_iter()
            .filter_map(|operand| self.path(sized(operand)))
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
    /// The paths of the facts that tell of the value at `path`: itself, and
    /// where an index selects an element, also those about every element, as
    /// far as facts have them.
    fn covering(self, path: &Path) -> Vec<Path> {
        if !path.is_indexed() {
            return vec![path.clone()];
        }
        let root = Path {
            root: path.root,
            steps: Vec::new(),
        };
        // The path itself comes first.
        let mut covering = vec![root];
        for step in &path.steps {
            let mut every = Vec::new();
            if matches!(step, Step::Index(_)) {
                every.extend(covering.iter().map(|known| known.with(Step::Each)));
            }
            for known in &mut covering {
                known.steps.push(step.clone());
            }
            covering.append(&mut every);
            // What is known of a value comes with the presence of each value
            // on the way to it, but a size has no presence.
            if *step != Step::Size {
                let mut itself = true;
                covering.retain(|known| std::mem::take(&mut itself) || self.first(known).is_some());
            }
        }
        covering
    }
    /// The first fact about the value at `path` with the key `step`.
    fn about(self, path: &Path, step: &Step) -> Option<((usize, usize), &'f Path)> {
        self.covering(path)
            .iter()
            .filter_map(|path| self.first(&path.with(step.clone())))
            .min_by_key(|(at, _)| *at)
    }
    /// Whether a fact tells that the value at `path` is present.
    fn present(self, path: &Path) -> bool {
        self.first(path).is_some()
            || path.is_indexed()
                && self
                    .covering(path)
                    .iter()
                    .any(|path| self.first(path).is_some())
    }
    /// The tag that a fact gives the variant at `path`.
    fn tag(self, path: &Path) -> Option<&'f str> {
        match self.about(path, &Step::AnyTag)?.1.steps.last() {
            Some(Step::Tag(tag)) => Some(tag),
            _ => unreachable!("a tag fact"),
        }
    }
    /// Narrow `schema`, the type of the value at `path`, to what the facts
    /// tell: required values, and of a variant with a known tag that arm
    /// alone. One about a single element makes its array required, but not
    /// the type that all elements have.
    fn narrow(self, schema: &mut Schema, path: &Path) {
        // Every fact about a value inside comes with the presence of this one.
        if !self.present(path) {
            return;
        }
        demand(schema);
        match schema {
            Schema::Record(fields) => {
                for (slot, field) in fields.iter_mut().enumerate() {
                    self.narrow(&mut field.schema, &path.with(Step::Field(slot)));
                }
            }
            Schema::Variant(arms) => {
                if let Some(tag) = self.tag(path)
                    && arms.iter().any(|arm| arm.tag == tag)
                {
                    arms.retain(|arm| arm.tag == tag);
                }
                for field in arms.iter_mut().flat_map(|arm| &mut arm.fields) {
                    let member = path.with(Step::Member(field.name.clone()));
                    self.narrow(&mut field.schema, &member);
                }
            }
            Schema::Array(element) => self.narrow(element, &path.with(Step::Each)),
            _ => {}
        }
    }
    /// The type of the values that `steps` select from the value at `at`,
    /// whose reader has the schema `declared` and delivers `delivered`, and
    /// which is present by its type if `required`.
    fn reach(
        self,
        declared: &Schema,
        delivered: &Schema,
        required: bool,
        at: Path,
        steps: &[Step],
    ) -> Schema {
        let required = required || self.present(&at);
        let (declared, delivered) = (declared.required(), delivered.required());
        let schema = if let Some((step, rest)) = steps.split_first() {
            let inside = |declared: &Schema, delivered: &Schema, lacking: bool, step: &Step| {
                let required = is_required(delivered) && !lacking;
                self.reach(declared, delivered, required, at.with(step.clone()), rest)
            };
            match (step, declared, delivered) {
                (Step::Field(slot), Schema::Record(declared), Schema::Record(delivered)) => {
                    let (declared, delivered) = (&declared[*slot], &delivered[*slot]);
                    inside(&declared.schema, &delivered.schema, false, step)
                }
                (Step::Member(name), Schema::Variant(declared), Schema::Variant(delivered)) => {
                    let tag = self.tag(&at);
                    let (declared, lacking) = match members(declared, tag, name) {
                        // No result has a value here.
                        (fields, _) if fields.is_empty() => members(declared, None, name),
                        fields => fields,
                    };
                    // A check that contradicts the reader names an arm that it
                    // never delivers, or one that lacks the member.
                    let never = tag.is_some_and(|tag| delivered.iter().all(|arm| arm.tag != tag));
                    let (delivered, lacking) = match members(delivered, tag, name) {
                        (fields, _) if never || fields.is_empty() => (declared.clone(), lacking),
                        fields => fields,
                    };
                    // Where the arms deliver different guarantees, only the
                    // type that they all declare holds.
                    let first = delivered[0].required();
                    let agree = delivered.iter().all(|other| other.required() == first);
                    let schema = if agree { first } else { declared[0].required() };
                    inside(declared[0], schema, lacking, step)
                }
                (Step::Open, Schema::Array(declared), Schema::Array(delivered)) => {
                    Schema::Array(Box::new(inside(declared, delivered, false, &Step::Each)))
                }
                (Step::Index(_), Schema::Array(declared), Schema::Array(delivered)) => {
                    inside(declared, delivered, false, step)
                }
                (Step::Index(_), Schema::Matrix(cell), _) => {
                    let row = Schema::Array(cell.clone());
                    inside(&row, &row, false, step)
                }
                _ => unreachable!("a path through the declared schema"),
            }
        } else {
            let mut schema = delivered.clone();
            self.narrow(&mut schema, &at);
            schema
        };
        if required { schema } else { schema.optional() }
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
            Decision::Present(path) => self.present(path).then_some(true),
            Decision::Tag(path, tag) => self.tag(path).map(|known| known == tag),
            Decision::Equal(path, literal) => {
                let value = self.about(path, &Step::AnyEqual);
                let unequal = Step::Unequal(literal.clone());
                match (value, self.about(path, &unequal)) {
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
        let covering = self.covering(path);
        let side = |any: Step| {
            tightest(covering.iter().flat_map(|path| {
                let key = path.with(any.clone());
                let known = self.scopes.bound(&key, self.trust).into_iter();
                known.chain(self.guaranteed.bound(&key, usize::MAX))
            }))?
            .bound()
        };
        (side(Step::AnyAtLeast), side(Step::AnyAtMost))
    }
}
/// The schemas of the member `name` in the arms that a variant with the known
/// `tag` can have, and whether one of them lacks it or has it optional.
fn members<'s>(arms: &'s [VariantArm], tag: Option<&str>, name: &str) -> (Vec<&'s Schema>, bool) {
    let known = arms.iter().position(|arm| Some(arm.tag.as_str()) == tag);
    let arms = known.map_or(arms, |arm| &arms[arm..=arm]);
    let schemas: Vec<_> = arms
        .iter()
        .flat_map(|arm| arm.fields.iter().find(|field| field.name == name))
        .map(|field| &field.schema)
        .collect();
    let lacking = schemas.len() < arms.len() || !schemas.iter().copied().all(is_required);
    (schemas, lacking)
}
/// Whether a value of `schema` is present by its type.
fn is_required(schema: &Schema) -> bool {
    !matches!(schema, Schema::Optional(_))
}
/// Whether `schema` is that of a scalar that is always present, which no fact
/// can narrow. A long chain of names for one boolean ends at the first.
fn is_scalar(schema: &Schema) -> bool {
    !matches!(
        schema,
        Schema::Optional(_)
            | Schema::Array(_)
            | Schema::Matrix(_)
            | Schema::Record(_)
            | Schema::Variant(_)
    )
}
/// Make `schema` required.
fn demand(schema: &mut Schema) {
    if let Schema::Optional(inner) = schema {
        *schema = std::mem::replace(&mut **inner, Schema::Bool);
    }
}
/// The number of arrays around the records or variants of `schema`.
fn depth(schema: &Schema) -> usize {
    match schema.required() {
        Schema::Array(element) => 1 + depth(element),
        _ => 0,
    }
}
/// The operand of `size`, or `expression` itself.
fn sized(expression: &Expression) -> &Expression {
    match &expression.kind {
        E::Call {
            function: Function::Size,
            argument,
            ..
        } => argument,
        _ => expression,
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
