//! Lexical scopes with absolute levels, and the visibility of named readers.
//!
//! Values and named readers share one namespace per scope. A named reader
//! sees only what was visible where it was defined: at its use, scopes
//! between the definition and the use are hidden and the defining scopes are
//! cut back to their length at the definition.
use super::{LayoutTable, LineContext, Reader, Schema, facts::Alias};
use gecode_iris_syntax::SyntaxNode;
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone)]
pub(super) enum Entry {
    Value { slot: usize, schema: Schema },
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
    /// The layout table of a value read by a `layouts` reader, which a
    /// matrix `layout` can select from.
    pub layouts: Option<Arc<LayoutTable>>,
}
#[derive(Default)]
struct Scope {
    names: HashMap<String, usize>,
    entries: Vec<Entry>,
    /// The number of entries a lookup sees.
    visible: usize,
    /// One entry per value slot.
    known: Vec<Known>,
}
/// A named reader: its definition and the expansions made so far, keyed by
/// the level and line context of the use.
pub(super) struct Definition {
    pub node: SyntaxNode,
    /// The visible length of every scope up to the defining one.
    snapshot: Vec<usize>,
    expansions: HashMap<(usize, LineContext), Arc<Reader>>,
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
    pub fn bind_value(&mut self, name: &str, schema: Schema) -> usize {
        let scope = self.scopes.last_mut().expect("a scope");
        let slot = scope.known.len();
        scope.known.push(Known::default());
        scope.names.insert(name.into(), scope.entries.len());
        scope.entries.push(Entry::Value { slot, schema });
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
    /// Define a named reader in the innermost scope, seeing what is visible
    /// now and not itself.
    pub fn define(&mut self, name: &str, node: SyntaxNode) {
        let snapshot = self
            .scopes
            .iter()
            .map(|scope| scope.visible.min(scope.entries.len()))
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
    pub fn expansion(&self, index: usize, context: LineContext) -> Option<Arc<Reader>> {
        self.definitions[index]
            .expansions
            .get(&(self.level(), context))
            .cloned()
    }
    pub fn remember(&mut self, index: usize, context: LineContext, reader: Arc<Reader>) {
        let key = (self.level(), context);
        self.definitions[index].expansions.insert(key, reader);
    }
    /// Restrict visibility to the definition's view and return what to
    /// restore afterwards.
    pub fn enter_definition(&mut self, index: usize) -> Vec<usize> {
        let saved = self.scopes.iter().map(|scope| scope.visible).collect();
        let snapshot = &self.definitions[index].snapshot;
        for (level, scope) in self.scopes.iter_mut().enumerate() {
            scope.visible = snapshot.get(level).copied().unwrap_or(0);
        }
        saved
    }
    pub fn leave_definition(&mut self, saved: Vec<usize>) {
        for (scope, visible) in self.scopes.iter_mut().zip(saved) {
            scope.visible = visible;
        }
    }
}
