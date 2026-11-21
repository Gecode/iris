//! The entries that a successful read leaves in its data.
//!
//! The final flow environment cannot answer this: sections and instances keep
//! its facts uncertain for lookups, whatever their definitions say. A read's
//! final value of a name comes from one of its definitions, so an entry joins
//! the facts of all of them instead. Presence depends on where they are, and
//! on the conditions of the `if` statements around them.
use crate::infer::fallback_facts;
use crate::{model::*, syntax::*};
use gecode_iris_syntax::{SyntaxKind as K, SyntaxNode, WalkEvent};
use std::collections::{HashMap, HashSet};

pub(crate) fn collect(model: &mut SemanticModel, index: &SyntaxIndex) {
    let required = definitions_required_in_output(model, index);
    let mut positions = HashMap::new();
    let mut entries: Vec<OutputEntry> = vec![];
    for (position, definition) in model.definitions.iter().enumerate() {
        crate::work::record();
        if !reaches_output(definition) {
            continue;
        }
        let id = DefinitionId(position);
        let facts = entry_facts(definition);
        let possibly_absent = !required[position];
        match positions.get(&definition.name) {
            Some(&entry) => {
                let entry: &mut OutputEntry = &mut entries[entry];
                entry.definitions.push(id);
                entry.facts = entry.facts.join(&facts);
                entry.possibly_absent &= possibly_absent;
            }
            None => {
                positions.insert(definition.name.clone(), entries.len());
                entries.push(OutputEntry {
                    name: definition.name.clone(),
                    definitions: vec![id],
                    facts,
                    possibly_absent,
                });
            }
        }
    }
    model.output_entries = entries;
}

/// Whether a definition can leave an entry in the data. A `store _` keeps one
/// only outside every repeat: no column collects `_` (Specification §7.5).
fn reaches_output(definition: &Definition) -> bool {
    definition.is_ordinary()
        || (definition.kind == DefinitionKind::Store && definition.repeats.is_empty())
}

/// What the top level sees of one definition. A repeat that runs no iteration
/// leaves an empty column at the fallback depth, so that depth is possible too.
/// Such a column has no leaves, and no leaves match every value type, so the
/// fallback's value type does not count.
fn entry_facts(definition: &Definition) -> ValueFacts {
    let levels = definition.repeats.len() as isize;
    let actual = definition.facts.shifted(levels);
    if levels == 0 {
        return actual;
    }
    let fallback = fallback_facts(definition).shifted(levels);
    ValueFacts {
        value_types: actual.value_types,
        depths: actual.depths.join(&fallback.depths),
    }
}

/// For each definition, whether its entry is in the output of every successful
/// read. That says nothing about whether the definition runs.
///
/// An `if` body and an optional arm may not run, and sections may end without
/// their store. A required arm matches in every successful read, the retained
/// instance runs its whole body, and a repeat publishes a column for every
/// possible field, so `repeat 0 {if 0 {x:int}}` has an empty `x` column though
/// nothing defines it. Nothing inside a repeat that runs can lose its entry. A
/// walk with counters needs no recursion, however deep the spec nests.
///
/// An `if` that runs can still define a name on every path through it, as
/// `if !defined(x) {let x=0}` does. No statement removes an entry, so every
/// definition of such a name is required.
fn definitions_required_in_output(model: &SemanticModel, index: &SyntaxIndex) -> Vec<bool> {
    let mut required = vec![false; model.definitions.len()];
    let mut defined = HashSet::new();
    let paths = EveryPath { model, index };
    let mut repeats = 0_usize;
    let mut conditional_bodies = 0_usize;
    for event in model.scopes[0].node.preorder() {
        crate::work::record();
        match event {
            WalkEvent::Enter(node) => {
                for id in index.definitions_for(&node) {
                    let stored_by_sections = node.kind() == K::Sections && repeats == 0;
                    required[id.0] = conditional_bodies == 0 && !stored_by_sections;
                }
                if node.kind() == K::If && repeats == 0 && conditional_bodies == 0 {
                    defined.extend(paths.after_if(&node));
                }
                if node.kind() == K::Repeat {
                    repeats += 1;
                } else if repeats == 0 && may_not_run(&node) {
                    conditional_bodies += 1;
                }
            }
            WalkEvent::Leave(node) => {
                if node.kind() == K::Repeat {
                    repeats -= 1;
                } else if repeats == 0 && may_not_run(&node) {
                    conditional_bodies -= 1;
                }
            }
        }
    }
    for (position, definition) in model.definitions.iter().enumerate() {
        if defined.contains(&definition.name) {
            required[position] = true;
        }
    }
    required
}

/// The names that a statement defines on every path through it that ends,
/// outside all repeats. The recursion follows statements only, which the
/// parser nests at most 256 deep, and the expressions only of conditions.
struct EveryPath<'a> {
    model: &'a SemanticModel,
    index: &'a SyntaxIndex,
}

impl EveryPath<'_> {
    fn statement(&self, node: &SyntaxNode) -> HashSet<String> {
        crate::work::record();
        match node.kind() {
            K::Repeat => self.anywhere_in(node),
            K::If => self.after_if(node),
            _ if may_not_run(node) => HashSet::new(),
            kind => {
                // Sections can end without storing a token.
                let mut names = if kind == K::Sections {
                    HashSet::new()
                } else {
                    self.own_names(node)
                };
                for child in node.children().filter(|n| !is_expression(n.kind())) {
                    names.extend(self.statement(&child));
                }
                names
            }
        }
    }

    /// A repeat publishes a column for every name it may define (§7.5).
    fn anywhere_in(&self, repeat: &SyntaxNode) -> HashSet<String> {
        let mut names = HashSet::new();
        for event in repeat.preorder() {
            crate::work::record();
            if let WalkEvent::Enter(node) = event {
                names.extend(self.own_names(&node));
            }
        }
        names
    }

    fn own_names(&self, node: &SyntaxNode) -> HashSet<String> {
        self.index
            .definitions_for(node)
            .iter()
            .map(|id| self.model.definition(*id))
            .filter(|definition| reaches_output(definition))
            .map(|definition| definition.name.clone())
            .collect()
    }

    /// When the condition holds, the names it proves defined and those its body
    /// defines are defined; otherwise those that its negation proves defined
    /// and those that the `else` defines. Else-if is an `if` in the `else`.
    fn after_if(&self, node: &SyntaxNode) -> HashSet<String> {
        let mut bodies = node
            .children()
            .filter(|n| matches!(n.kind(), K::Block | K::If | K::Declaration));
        let mut when_true = bodies
            .next()
            .map_or_else(HashSet::new, |n| self.statement(&n));
        let mut when_false = bodies
            .next()
            .map_or_else(HashSet::new, |n| self.statement(&n));
        if let Some(condition) = expressions(node).first() {
            when_true.extend(proven_defined(condition, true));
            when_false.extend(proven_defined(condition, false));
        }
        when_true.retain(|name| when_false.contains(name));
        when_true
    }
}

/// The names `x` for which `defined(x)` holds whenever `condition` has the
/// truth value `truth`. Only `defined`, `!`, `&&`, `||` and parentheses count;
/// any other expression proves nothing. Left operands nest without limit
/// (Specification §5.12), so a loop follows them and recursion takes only the
/// other operands, which nest at most 256 deep.
///
/// A name that is defined has a value binding or names records (§8.8). A valid
/// spec defines no entry with the name of records, and a condition outside
/// comprehensions sees no comprehension binding, so a defined name with an
/// entry has its value in that entry.
fn proven_defined(condition: &SyntaxNode, truth: bool) -> HashSet<String> {
    // `a && b` true or `a || b` false proves what either operand proves;
    // `a && b` false or `a || b` true proves only what both prove.
    let mut operands = vec![];
    let mut innermost = HashSet::new();
    for node in left_spine(condition) {
        crate::work::record();
        match node.kind() {
            K::Parenthesized => {}
            K::Binary => {
                let tokens = tokens(&node);
                let conjunction = if tokens.iter().any(|t| t.text() == "&&") {
                    truth
                } else if tokens.iter().any(|t| t.text() == "||") {
                    !truth
                } else {
                    break;
                };
                let right = expressions(&node)
                    .get(1)
                    .map_or_else(HashSet::new, |r| proven_defined(r, truth));
                operands.push((conjunction, right));
            }
            K::Unary if tokens(&node).first().is_some_and(|t| t.text() == "!") => {
                if let Some(operand) = expressions(&node).first() {
                    innermost = proven_defined(operand, !truth);
                }
                break;
            }
            K::Call if truth => {
                innermost = defined_name(&node).into_iter().collect();
                break;
            }
            _ => break,
        }
    }
    operands
        .into_iter()
        .rev()
        .fold(innermost, |left, (conjunction, mut right)| {
            if conjunction {
                right.extend(left);
            } else {
                right.retain(|name| left.contains(name));
            }
            right
        })
}

/// The name in `defined(name)`.
fn defined_name(call: &SyntaxNode) -> Option<String> {
    if first_ident(call)?.text() != "defined" {
        return None;
    }
    let [argument] = expressions(call).try_into().ok()?;
    let argument = unparenthesized(&argument);
    let name = first_ident(&argument).filter(|_| argument.kind() == K::Name)?;
    (name.text() != "_").then(|| name.text().to_owned())
}

fn may_not_run(node: &SyntaxNode) -> bool {
    match node.kind() {
        K::If => true,
        K::Arm => tokens(node).iter().any(|token| token.text() == "optional"),
        _ => false,
    }
}
