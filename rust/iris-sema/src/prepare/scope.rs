//! Lexical scopes with absolute levels, and the visibility of named readers.
//!
//! Values and named readers share one namespace per scope. A named reader
//! sees only what was visible where it was defined: at its use, scopes
//! between the definition and the use are hidden and the defining scopes are
//! cut back to their length at the definition.
use super::{
    LineContext, Reader, Schema,
    facts::{Alias, FactList, Path, Step, tightest},
    readers::LayoutTree,
    sections::BoundArm,
};
use gecode_iris_syntax::SyntaxNode;
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone)]
pub(super) enum Entry {
    Value { slot: usize, schema: Arc<Schema> },
    Type(usize),
}
/// What preparation knows about a value binding besides its schema.
#[derive(Debug, Clone, Default)]
pub(super) struct Known {
    /// The number of the value, which facts name it by. A field keeps it
    /// after its line block.
    pub value: usize,
    /// The record field that stores the value: the record's number and the
    /// field's index.
    pub field: Option<(usize, usize)>,
    /// The direct path or boolean test the name stands for in a fact.
    pub alias: Option<Alias>,
    /// Where the value carries the layout tables of `layouts` readers, which
    /// a matrix `layout` path can select from.
    pub layouts: Option<LayoutTree>,
    /// The section arm that binds the value.
    pub arm: Option<BoundArm>,
}
#[derive(Default)]
struct Scope {
    names: HashMap<String, usize>,
    entries: Vec<Entry>,
    /// The number of entries a lookup sees.
    visible: usize,
    /// One entry per value slot.
    known: Vec<Known>,
    /// The facts that hold wherever reading continues, from where they were
    /// established to the end of the scope.
    always: FactList,
    /// The number of these facts a lookup sees.
    visible_always: usize,
    /// The same with those that the checks of an instance establish, in one
    /// order. A rejected instance is still read and computed, so only later
    /// checks and the public schema rely on them.
    accepted: FactList,
    /// The number of accepted facts a lookup sees.
    visible_accepted: usize,
}
/// How much of a scope a lookup sees: its entries, the facts that always
/// hold and the accepted facts.
type Visible = (usize, usize, usize);
/// The numbers of facts of a scope: those that always hold and the accepted
/// ones.
pub(super) type Assumptions = (usize, usize);
impl Scope {
    fn visible(&self) -> Visible {
        (self.visible, self.visible_always, self.visible_accepted)
    }
    /// The facts of `trust`, and how many of them a lookup sees.
    fn facts(&self, trust: Trust) -> (&FactList, usize) {
        match trust {
            Trust::Always => (&self.always, self.visible_always),
            Trust::Accepted => (&self.accepted, self.visible_accepted),
        }
    }
    fn see(&mut self, visible: Visible) {
        (self.visible, self.visible_always, self.visible_accepted) = visible;
    }
}
/// Which facts a lookup uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trust {
    /// Those that hold wherever reading continues.
    Always,
    /// Also those of the checks of an instance, unless they reject it.
    Accepted,
}
/// The level and line context of a use of a named reader, and whether it is
/// in an instance.
type Use = (usize, LineContext, bool);
/// A named reader: its definition and the expansions made so far, each with
/// its height.
pub(super) struct Definition {
    pub node: SyntaxNode,
    /// What is visible of every scope up to the defining one.
    snapshot: Vec<Visible>,
    expansions: HashMap<Use, (Arc<Reader>, usize)>,
}
#[derive(Default)]
pub(super) struct Scopes {
    scopes: Vec<Scope>,
    definitions: Vec<Definition>,
    /// The declared schema of each value, by its number.
    declared: Vec<Arc<Schema>>,
    /// The schema that a successful read delivers of each value that a reader
    /// binds, by its number.
    delivered: HashMap<usize, Schema>,
    /// What each value computed by a path repeats, by its number: a path
    /// that, unlike an alias, can project an array.
    origins: HashMap<usize, Path>,
    /// Whether the statements belong to an instance.
    pub in_instance: bool,
}
impl Scopes {
    pub fn push(&mut self) {
        self.scopes.push(Scope {
            visible: usize::MAX,
            visible_always: usize::MAX,
            visible_accepted: usize::MAX,
            ..Scope::default()
        });
    }
    pub fn pop(&mut self) {
        self.scopes.pop();
    }
    /// The absolute level of the innermost scope.
    pub fn level(&self) -> usize {
        self.scopes.len() - 1
    }
    /// Whether the innermost scope already binds `name`.
    pub fn declares(&self, name: &str) -> bool {
        self.declares_at(self.level(), name)
    }
    pub fn declares_at(&self, level: usize, name: &str) -> bool {
        self.scopes[level].names.contains_key(name)
    }
    /// Bind a value in the innermost scope and return its slot.
    pub fn bind_value(&mut self, name: &str, schema: impl Into<Arc<Schema>>) -> usize {
        let schema = schema.into();
        let scope = self.scopes.last_mut().expect("a scope");
        let slot = scope.known.len();
        scope.known.push(Known {
            value: self.declared.len(),
            ..Known::default()
        });
        self.declared.push(schema.clone());
        scope.names.insert(name.into(), scope.entries.len());
        scope.entries.push(Entry::Value { slot, schema });
        slot
    }
    /// The slot the next value bound in the innermost scope takes.
    pub fn next_slot(&self) -> usize {
        self.scopes.last().expect("a scope").known.len()
    }
    /// Record what is known about `slot` of the innermost scope besides the
    /// number of its value.
    pub fn know(&mut self, slot: usize, known: Known) {
        let old = &mut self.scopes.last_mut().expect("a scope").known[slot];
        *old = Known {
            value: old.value,
            ..known
        };
    }
    /// Give `slot` of the innermost scope the value of another scope that
    /// `known` describes.
    pub fn keep(&mut self, slot: usize, known: Known) {
        self.scopes.last_mut().expect("a scope").known[slot] = known;
    }
    /// Note that `arm` binds the last value of the innermost scope, and
    /// return the number of that value.
    pub fn bind_arm(&mut self, arm: BoundArm) -> usize {
        let scope = self.scopes.last_mut().expect("a scope");
        let known = scope.known.last_mut().expect("the value of the arm");
        known.arm = Some(arm);
        known.value
    }
    /// The number of the value that was bound last.
    pub fn last_value(&self) -> usize {
        self.declared.len() - 1
    }
    /// The declared schema of the value with number `value`.
    pub fn declared(&self, value: usize) -> &Schema {
        &self.declared[value]
    }
    /// The schema that a successful read delivers of the value with number
    /// `value`, by what its reader guarantees.
    pub fn delivered(&self, value: usize) -> &Schema {
        let declared = &self.declared[value];
        self.delivered.get(&value).unwrap_or(declared)
    }
    /// Note that the reader of the value that was bound last delivers
    /// `schema`.
    pub fn deliver(&mut self, schema: Schema) {
        self.delivered.insert(self.last_value(), schema);
    }
    /// The path that the value with number `value` repeats, if a path
    /// computes it.
    pub fn origin(&self, value: usize) -> Option<&Path> {
        self.origins.get(&value)
    }
    /// Note that the last value of the innermost scope repeats the value at
    /// `path`.
    pub fn repeats(&mut self, path: Path) {
        let known = self.scopes.last().expect("a scope").known.last();
        self.origins.insert(known.expect("a value").value, path);
    }
    /// What is known about `slot` of the scope at `level`, while that scope
    /// is open.
    pub fn known(&self, level: usize, slot: usize) -> Option<&Known> {
        self.scopes.get(level)?.known.get(slot)
    }
    /// Record a fact of `trust` in the innermost scope until it ends or until
    /// [`forget`](Self::forget) drops it.
    pub fn record(&mut self, fact: Path, trust: Trust) {
        let scope = self.scopes.last_mut().expect("a scope");
        match trust {
            Trust::Always => scope.always.push(fact),
            Trust::Accepted => scope.accepted.push(fact),
        }
    }
    /// The number of facts of the innermost scope, to
    /// [`forget`](Self::forget) the later ones.
    pub fn assumptions(&self) -> Assumptions {
        let scope = self.scopes.last().expect("a scope");
        (scope.always.len(), scope.accepted.len())
    }
    /// Drop the facts of the innermost scope after the first `kept`.
    pub fn forget(&mut self, (always, accepted): Assumptions) {
        let scope = self.scopes.last_mut().expect("a scope");
        scope.always.truncate(always);
        scope.accepted.truncate(accepted);
    }
    /// End the innermost scope, whose statements belong to the record of the
    /// scope around it, and keep its facts there.
    pub fn pop_into_enclosing(&mut self) {
        let inner = self.scopes.pop().expect("a scope");
        let scope = self.scopes.last_mut().expect("an enclosing scope");
        scope.always.append(inner.always);
        scope.accepted.append(inner.accepted);
    }
    /// The first visible fact with `key` that is no bound, with its list and
    /// its position there.
    pub fn fact(&self, key: &Path, trust: Trust) -> Option<((usize, usize), &Path)> {
        self.scopes.iter().enumerate().find_map(|(level, scope)| {
            let (facts, visible) = scope.facts(trust);
            let (position, fact) = facts.find(key, visible)?;
            Some(((level, position), fact))
        })
    }
    /// The tightest visible bound with `key`.
    pub fn bound(&self, key: &Path, trust: Trust) -> Option<&Step> {
        tightest(self.scopes.iter().filter_map(|scope| {
            let (facts, visible) = scope.facts(trust);
            facts.bound(key, visible)
        }))
    }
    /// Whether an open scope binds `name` to a field of `record`, whose
    /// fields are all bound while its statements are resolved.
    pub fn names_field(&self, record: usize, name: &str) -> bool {
        self.scopes.iter().any(|scope| {
            scope.names.get(name).is_some_and(|entry| {
                matches!(&scope.entries[*entry], Entry::Value { slot, .. }
                    if scope.known[*slot].field.is_some_and(|field| field.0 == record))
            })
        })
    }
    /// Define a named reader in the innermost scope, seeing what is visible
    /// now and not itself.
    pub fn define(&mut self, name: &str, node: SyntaxNode) {
        let snapshot = self
            .scopes
            .iter()
            .map(|scope| {
                (
                    scope.visible.min(scope.entries.len()),
                    scope.visible_always.min(scope.always.len()),
                    scope.visible_accepted.min(scope.accepted.len()),
                )
            })
            .collect();
        let index = self.definitions.len();
        self.definitions.push(Definition {
            node,
            snapshot,
            expansions: HashMap::new(),
        });
        let scope = self.scopes.last_mut().expect("a scope");
        scope.names.insert(name.into(), scope.entries.len());
        scope.entries.push(Entry::Type(index));
    }
    /// The innermost visible entry for `name`, with its level.
    pub fn lookup(&self, name: &str) -> Option<(usize, &Entry)> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(level, scope)| {
                let &index = scope.names.get(name)?;
                (index < scope.visible).then(|| (level, &scope.entries[index]))
            })
    }
    pub fn definition(&self, index: usize) -> &Definition {
        &self.definitions[index]
    }
    /// The expansion of the named reader `index` for a use in `context`,
    /// and how deeply its readers and expressions nest, if it was made.
    pub fn expansion(&self, index: usize, context: LineContext) -> Option<(Arc<Reader>, usize)> {
        self.definitions[index]
            .expansions
            .get(&(self.level(), context, self.in_instance))
            .cloned()
    }
    pub fn remember(
        &mut self,
        index: usize,
        context: LineContext,
        reader: Arc<Reader>,
        height: usize,
    ) {
        let key = (self.level(), context, self.in_instance);
        self.definitions[index]
            .expansions
            .insert(key, (reader, height));
    }
    /// Restrict visibility to the definition's view and return what to
    /// restore afterwards.
    pub fn enter_definition(&mut self, index: usize) -> Vec<Visible> {
        let saved = self.scopes.iter().map(Scope::visible).collect();
        let snapshot = &self.definitions[index].snapshot;
        for (level, scope) in self.scopes.iter_mut().enumerate() {
            scope.see(snapshot.get(level).copied().unwrap_or_default());
        }
        saved
    }
    pub fn leave_definition(&mut self, saved: Vec<Visible>) {
        for (scope, visible) in self.scopes.iter_mut().zip(saved) {
            scope.see(visible);
        }
    }
}
