//! Lexical scopes with absolute levels, and the visibility of named readers.
//!
//! Values and named readers share one namespace per scope. A named reader
//! sees only what was visible where it was defined: at its use, scopes
//! between the definition and the use are hidden and the defining scopes are
//! cut back to their length at the definition.
use super::{
    LineContext, Reader, Schema,
    facts::{Alias, FactList, Path},
    readers::LayoutTree,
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
    /// The record field that stores the value: the record's number and the
    /// field's index.
    pub field: Option<(usize, usize)>,
    /// The direct path or boolean test the name stands for in a fact.
    pub alias: Option<Alias>,
    /// Where the value carries the layout tables of `layouts` readers, which
    /// a matrix `layout` path can select from.
    pub layouts: Option<LayoutTree>,
}
#[derive(Default)]
struct Scope {
    names: HashMap<String, usize>,
    entries: Vec<Entry>,
    /// The number of entries a lookup sees.
    visible: usize,
    /// One entry per value slot.
    known: Vec<Known>,
    /// The tag and literal facts that hold from where they were established
    /// to the end of the scope.
    facts: FactList,
    /// The number of facts a lookup sees.
    visible_facts: usize,
}
/// A named reader: its definition and the expansions made so far, keyed by
/// the level and line context of the use, each with its height.
pub(super) struct Definition {
    pub node: SyntaxNode,
    /// The visible length of the entries and of the facts of every
    /// scope up to the defining one.
    snapshot: Vec<(usize, usize)>,
    expansions: HashMap<(usize, LineContext), (Arc<Reader>, usize)>,
}
#[derive(Default)]
pub(super) struct Scopes {
    scopes: Vec<Scope>,
    definitions: Vec<Definition>,
}
impl Scopes {
    pub fn push(&mut self) {
        self.scopes.push(Scope {
            visible: usize::MAX,
            visible_facts: usize::MAX,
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
        let scope = self.scopes.last_mut().expect("a scope");
        let slot = scope.known.len();
        scope.known.push(Known::default());
        scope.names.insert(name.into(), scope.entries.len());
        scope.entries.push(Entry::Value {
            slot,
            schema: schema.into(),
        });
        slot
    }
    /// The slot the next value bound in the innermost scope takes.
    pub fn next_slot(&self) -> usize {
        self.scopes.last().expect("a scope").known.len()
    }
    /// Record what is known about `slot` of the innermost scope.
    pub fn know(&mut self, slot: usize, known: Known) {
        self.scopes.last_mut().expect("a scope").known[slot] = known;
    }
    /// What is known about `slot` of the scope at `level`, while that scope
    /// is open.
    pub fn known(&self, level: usize, slot: usize) -> Option<&Known> {
        self.scopes.get(level)?.known.get(slot)
    }
    /// Establish tag and literal facts in the innermost scope until it ends
    /// or until [`forget`](Self::forget) drops them.
    pub fn assume(&mut self, facts: Vec<Path>) {
        self.scopes.last_mut().expect("a scope").facts.extend(facts);
    }
    /// The number of facts of the innermost scope, to
    /// [`forget`](Self::forget) the later ones.
    pub fn assumptions(&self) -> usize {
        self.scopes.last().expect("a scope").facts.len()
    }
    /// Drop the facts of the innermost scope after the first `kept`.
    pub fn forget(&mut self, kept: usize) {
        self.scopes
            .last_mut()
            .expect("a scope")
            .facts
            .truncate(kept);
    }
    /// The first visible tag or literal fact with `key`, with the level of
    /// its scope and its position there.
    pub fn fact(&self, key: &Path) -> Option<((usize, usize), &Path)> {
        self.scopes.iter().enumerate().find_map(|(level, scope)| {
            let (position, fact) = scope.facts.find(key, scope.visible_facts)?;
            Some(((level, position), fact))
        })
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
                    scope.visible_facts.min(scope.facts.len()),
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
            .get(&(self.level(), context))
            .cloned()
    }
    pub fn remember(
        &mut self,
        index: usize,
        context: LineContext,
        reader: Arc<Reader>,
        height: usize,
    ) {
        let key = (self.level(), context);
        self.definitions[index]
            .expansions
            .insert(key, (reader, height));
    }
    /// Restrict visibility to the definition's view and return what to
    /// restore afterwards.
    pub fn enter_definition(&mut self, index: usize) -> Vec<(usize, usize)> {
        let saved = self
            .scopes
            .iter()
            .map(|scope| (scope.visible, scope.visible_facts))
            .collect();
        let snapshot = &self.definitions[index].snapshot;
        for (level, scope) in self.scopes.iter_mut().enumerate() {
            (scope.visible, scope.visible_facts) = snapshot.get(level).copied().unwrap_or((0, 0));
        }
        saved
    }
    pub fn leave_definition(&mut self, saved: Vec<(usize, usize)>) {
        for (scope, visible) in self.scopes.iter_mut().zip(saved) {
            (scope.visible, scope.visible_facts) = visible;
        }
    }
}
