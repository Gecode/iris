//! Where a reader spec defines and uses its names, for editors.
//!
//! [`analyze_with_names`](crate::analyze_with_names) records a [`NameIndex`]
//! while it prepares the reader spec, so the index follows the language's own
//! resolution: a named reader sees what was visible at its definition, an
//! inline block or pattern re-exports its fields, binders and indices have
//! scopes of their own, and a spec binding shadows a library namespace. A
//! named reader is resolved again at each use; its names keep one definition,
//! identified by where the reader spec spells them.
//!
//! Preparation stops at the first error, so the index of an invalid reader
//! spec is partial: it holds what was resolved before the error.
use crate::{
    Library, LibraryValue,
    prepare::{INTRINSICS, Schema},
};
use gecode_iris_syntax::{SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange, TextSize};
use std::collections::HashMap;

/// A definition of one [`NameIndex`]. Identifiers of different analyses are
/// unrelated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefinitionId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionKind {
    /// A field of a record, read or computed, including a section arm.
    Field,
    /// A field that a pattern captures.
    Capture,
    /// `let NAME = ...`.
    Local,
    /// `param NAME: ...`.
    Parameter,
    /// `type NAME = ...`.
    Reader,
    /// The index of `[COUNT as NAME]`.
    Index,
    /// The element name of `all`, `any` or a `sum` over a binder.
    Binder,
    /// The tag of a `choice` branch.
    Tag,
    /// A library namespace, or the intrinsic `iris`.
    Namespace,
    /// A constant of a library or of `iris`.
    Constant,
}

/// Where a definition is spelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Site {
    /// In the reader spec.
    Spec(TextRange),
    /// In the declaration of the library at this index of the registered
    /// libraries.
    Library { library: usize, range: TextRange },
    /// Nowhere: the intrinsic `iris` namespace and its constants.
    Intrinsic,
}

#[derive(Debug, Clone)]
pub struct Definition {
    pub name: String,
    pub kind: DefinitionKind,
    pub site: Site,
    /// The declaration, `let`, `param`, `type`, capture or arm that defines
    /// the name, or the branch of a tag.
    pub statement: Option<TextRange>,
    /// The schema of the value, of a named reader's result, or of a tag's
    /// record. Namespaces have none.
    pub schema: Option<Schema>,
    /// The value of a constant.
    pub value: Option<LibraryValue>,
}

/// What a use of a name stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceRole {
    /// A binding in an expression.
    Value,
    /// A named reader.
    Reader,
    /// A record field or variant member selected by `.`.
    Field,
    /// The namespace of a qualified constant.
    Namespace,
    /// The member of a qualified constant.
    Constant,
    /// The tag of an `is` test.
    Tag,
}

#[derive(Debug, Clone)]
pub struct Reference {
    pub range: TextRange,
    pub role: ReferenceRole,
    /// Every definition the use can stand for: a field projected through a
    /// conditional reader, or a member of several variant arms, has more
    /// than one. Empty when preparation cannot tell.
    pub targets: Vec<DefinitionId>,
}

/// Where the name of a definition is visible without qualification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visibility {
    pub definition: DefinitionId,
    pub range: TextRange,
}

/// The definitions and references of one reader spec.
#[derive(Debug, Clone, Default)]
pub struct NameIndex {
    definitions: Vec<Definition>,
    /// Sorted by range, one per range.
    references: Vec<Reference>,
    visibilities: Vec<Visibility>,
}
impl NameIndex {
    pub fn definitions(&self) -> &[Definition] {
        &self.definitions
    }
    pub fn definition(&self, id: DefinitionId) -> &Definition {
        &self.definitions[id.0]
    }
    /// Every reference in source order.
    pub fn references(&self) -> &[Reference] {
        &self.references
    }
    pub fn visibilities(&self) -> &[Visibility] {
        &self.visibilities
    }
    /// The reference whose name contains `offset`, its end included.
    pub fn reference_at(&self, offset: TextSize) -> Option<&Reference> {
        let after = self
            .references
            .partition_point(|reference| reference.range.start() <= offset);
        let reference = &self.references[after.checked_sub(1)?];
        reference
            .range
            .contains_inclusive(offset)
            .then_some(reference)
    }
    /// The definition spelled in the reader spec at `offset`, its end
    /// included.
    pub fn definition_at(&self, offset: TextSize) -> Option<DefinitionId> {
        self.definitions
            .iter()
            .position(|definition| {
                matches!(definition.site, Site::Spec(range) if range.contains_inclusive(offset))
            })
            .map(DefinitionId)
    }
    /// The references that can stand for `id`, in source order.
    pub fn references_to(&self, id: DefinitionId) -> impl Iterator<Item = &Reference> {
        self.references
            .iter()
            .filter(move |reference| reference.targets.contains(&id))
    }
    /// The definitions whose names are visible at `offset`: for each name,
    /// the innermost one, in order of definition.
    pub fn visible_at(&self, offset: TextSize) -> Vec<DefinitionId> {
        let mut innermost: HashMap<&str, Visibility> = HashMap::new();
        for visibility in &self.visibilities {
            if !visibility.range.contains_inclusive(offset) {
                continue;
            }
            let name = self.definitions[visibility.definition.0].name.as_str();
            let inner = innermost.get(name).is_none_or(|current| {
                (visibility.range.start(), current.range.end())
                    > (current.range.start(), visibility.range.end())
            });
            if inner {
                innermost.insert(name, *visibility);
            }
        }
        let mut visible: Vec<DefinitionId> = innermost
            .into_values()
            .map(|visibility| visibility.definition)
            .collect();
        visible.sort_unstable();
        visible
    }
}

/// The readers that can produce the records of a value. Arrays and optional
/// values have the sources of their elements.
#[derive(Debug, Clone, Default)]
pub(crate) struct RecordSources(Vec<Producer>);
#[derive(Debug, Clone)]
pub(crate) enum Producer {
    /// The record with this number.
    Record(usize),
    /// A choice: each arm's tag and the number of its record.
    Variant(Vec<(DefinitionId, usize)>),
}
impl RecordSources {
    pub(crate) fn of(producer: Producer) -> Self {
        Self(vec![producer])
    }
    pub(crate) fn union(mut self, other: RecordSources) -> Self {
        self.0.extend(other.0);
        self
    }
}
/// A field of a record: its definition and the sources of its value.
struct RecordedField {
    definition: DefinitionId,
    value: RecordSources,
}

/// The fields that a field or member selection can select.
pub(crate) struct FieldSelection {
    /// The definitions of the selected fields.
    pub(crate) definitions: Vec<DefinitionId>,
    /// The records that the selected value can come from.
    pub(crate) sources: RecordSources,
}

/// The index preparation records, when the caller asks for one.
pub(crate) struct Recorder {
    index: NameIndex,
    /// The definitions spelled in the reader spec, by name range.
    sites: HashMap<TextRange, DefinitionId>,
    references: HashMap<TextRange, usize>,
    namespaces: HashMap<String, Namespace>,
    /// The definition of each value binding, by scope level and slot.
    bindings: HashMap<(usize, usize), DefinitionId>,
    /// The definition of each named reader, by its index in the scopes.
    readers: HashMap<usize, DefinitionId>,
    values: HashMap<DefinitionId, RecordSources>,
    /// The definition and value sources of each field, by record number and
    /// field index.
    fields: HashMap<(usize, usize), RecordedField>,
    /// The records that a reader with this span produces.
    producers: HashMap<TextRange, RecordSources>,
}
struct Namespace {
    definition: DefinitionId,
    constants: HashMap<String, DefinitionId>,
}

impl Recorder {
    /// A recorder that already defines the intrinsic `iris` namespace and
    /// the namespace and constants of each library.
    pub(crate) fn new(libraries: &[Library]) -> Self {
        let mut recorder = Self {
            index: NameIndex::default(),
            sites: HashMap::new(),
            references: HashMap::new(),
            namespaces: HashMap::new(),
            bindings: HashMap::new(),
            readers: HashMap::new(),
            values: HashMap::new(),
            fields: HashMap::new(),
            producers: HashMap::new(),
        };
        let constants = INTRINSICS
            .iter()
            .map(|(name, value)| (name.to_string(), Site::Intrinsic, value.clone()))
            .collect();
        recorder.namespace("iris", Site::Intrinsic, constants);
        for (index, library) in libraries.iter().enumerate() {
            let site = |range| Site::Library {
                library: index,
                range,
            };
            let constants = library
                .constants()
                .map(|(name, value)| {
                    let range = library.constant_range(name).expect("a declared constant");
                    (name.to_owned(), site(range), value.clone())
                })
                .collect();
            recorder.namespace(
                library.namespace(),
                site(library.namespace_range()),
                constants,
            );
        }
        recorder
    }
    fn namespace(&mut self, name: &str, site: Site, constants: Vec<(String, Site, LibraryValue)>) {
        // A repeated or reserved namespace fails registration; keep the first.
        if self.namespaces.contains_key(name) {
            return;
        }
        let definition = self.push(Definition {
            name: name.into(),
            kind: DefinitionKind::Namespace,
            site,
            statement: None,
            schema: None,
            value: None,
        });
        let constants = constants
            .into_iter()
            .map(|(constant, site, value)| {
                let id = self.push(Definition {
                    name: constant.clone(),
                    kind: DefinitionKind::Constant,
                    site,
                    statement: None,
                    schema: Some(constant_schema(&value)),
                    value: Some(value),
                });
                (constant, id)
            })
            .collect();
        self.namespaces.insert(
            name.into(),
            Namespace {
                definition,
                constants,
            },
        );
    }
    fn push(&mut self, definition: Definition) -> DefinitionId {
        self.index.definitions.push(definition);
        DefinitionId(self.index.definitions.len() - 1)
    }
    /// Define the name `token` spells, or update its definition when a
    /// named reader is resolved again. `visible` overrides the default
    /// visibility: from the end of the defining statement to the end of its
    /// scope.
    pub(crate) fn define(
        &mut self,
        token: &SyntaxToken,
        kind: DefinitionKind,
        schema: Option<&Schema>,
        sources: RecordSources,
        visible: Option<TextRange>,
    ) -> DefinitionId {
        let range = token.text_range();
        let statement = token.parent().expect("a name has a parent");
        let id = match self.sites.get(&range) {
            Some(&id) => {
                self.index.definitions[id.0].schema = schema.cloned();
                id
            }
            None => {
                let id = self.push(Definition {
                    name: token.text().into(),
                    kind,
                    site: Site::Spec(range),
                    statement: Some(statement.text_range()),
                    schema: schema.cloned(),
                    value: None,
                });
                self.sites.insert(range, id);
                let visible = match kind {
                    DefinitionKind::Tag => None,
                    _ => Some(visible.unwrap_or_else(|| statement_visibility(&statement))),
                };
                if let Some(range) = visible {
                    self.index.visibilities.push(Visibility {
                        definition: id,
                        range,
                    });
                }
                id
            }
        };
        self.values.insert(id, sources);
        id
    }
    pub(crate) fn bind(&mut self, level: usize, slot: usize, id: DefinitionId) {
        self.bindings.insert((level, slot), id);
    }
    pub(crate) fn binding(&self, level: usize, slot: usize) -> Option<DefinitionId> {
        self.bindings.get(&(level, slot)).copied()
    }
    pub(crate) fn define_reader(&mut self, index: usize, id: DefinitionId) {
        self.readers.insert(index, id);
    }
    pub(crate) fn reader(&self, index: usize) -> Option<DefinitionId> {
        self.readers.get(&index).copied()
    }
    pub(crate) fn define_field(&mut self, record: usize, field: usize, id: DefinitionId) {
        let value = self.values.get(&id).cloned().unwrap_or_default();
        self.fields.insert(
            (record, field),
            RecordedField {
                definition: id,
                value,
            },
        );
    }
    pub(crate) fn produce(&mut self, span: TextRange, sources: RecordSources) {
        self.producers.insert(span, sources);
    }
    pub(crate) fn produced(&self, span: TextRange) -> RecordSources {
        self.producers.get(&span).cloned().unwrap_or_default()
    }
    pub(crate) fn value(&self, id: DefinitionId) -> RecordSources {
        self.values.get(&id).cloned().unwrap_or_default()
    }
    /// The definitions of field `slot` of the records of `sources`, and the
    /// sources of their values.
    pub(crate) fn field(&self, sources: &RecordSources, slot: usize) -> FieldSelection {
        let records = sources.0.iter().filter_map(|producer| match producer {
            Producer::Record(record) => Some(*record),
            Producer::Variant(_) => None,
        });
        self.fields_of(records.map(|record| (record, slot)))
    }
    /// The definitions of a variant member that arm `i` stores in
    /// `slots[i]`, and the sources of their values.
    pub(crate) fn member(
        &self,
        sources: &RecordSources,
        slots: &[Option<usize>],
    ) -> FieldSelection {
        let fields = sources.0.iter().flat_map(|producer| match producer {
            Producer::Variant(arms) => arms
                .iter()
                .zip(slots)
                .filter_map(|((_, record), slot)| Some((*record, (*slot)?)))
                .collect(),
            Producer::Record(_) => Vec::new(),
        });
        self.fields_of(fields)
    }
    fn fields_of(&self, fields: impl Iterator<Item = (usize, usize)>) -> FieldSelection {
        let mut definitions = Vec::new();
        let mut sources = RecordSources::default();
        for field in fields {
            if let Some(field) = self.fields.get(&field) {
                if !definitions.contains(&field.definition) {
                    definitions.push(field.definition);
                }
                sources = sources.union(field.value.clone());
            }
        }
        FieldSelection {
            definitions,
            sources,
        }
    }
    /// The tags of arm `arm` of the variants of `sources`.
    pub(crate) fn tags(&self, sources: &RecordSources, arm: usize) -> Vec<DefinitionId> {
        let mut tags = Vec::new();
        for producer in &sources.0 {
            if let Producer::Variant(arms) = producer
                && let Some((tag, _)) = arms.get(arm)
                && !tags.contains(tag)
            {
                tags.push(*tag);
            }
        }
        tags
    }
    /// The namespace `name` and, when `member` is given, its constant.
    pub(crate) fn qualified(
        &self,
        name: &str,
        member: &str,
    ) -> Option<(DefinitionId, Option<DefinitionId>)> {
        let namespace = self.namespaces.get(name)?;
        Some((
            namespace.definition,
            namespace.constants.get(member).copied(),
        ))
    }
    /// Record a use of a name. A named reader resolved again records the
    /// same use; its targets join.
    pub(crate) fn refer(
        &mut self,
        range: TextRange,
        role: ReferenceRole,
        targets: Vec<DefinitionId>,
    ) {
        match self.references.get(&range) {
            Some(&index) => {
                let known = &mut self.index.references[index].targets;
                for target in targets {
                    if !known.contains(&target) {
                        known.push(target);
                    }
                }
            }
            None => {
                self.references.insert(range, self.index.references.len());
                self.index.references.push(Reference {
                    range,
                    role,
                    targets,
                });
            }
        }
    }
    pub(crate) fn finish(mut self) -> NameIndex {
        self.index
            .references
            .sort_unstable_by_key(|reference| (reference.range.start(), reference.range.end()));
        self.index
    }
}

fn constant_schema(value: &LibraryValue) -> Schema {
    match value {
        LibraryValue::Int(_) => Schema::Int,
        LibraryValue::BigInt(_) => Schema::BigInt,
        LibraryValue::Float(_) => Schema::Float,
        LibraryValue::String(_) => Schema::String,
        LibraryValue::Bool(_) => Schema::Bool,
    }
}

/// From the end of `statement` to the end of the scope it binds in. Inline
/// blocks and patterns, the body of `instances` and section arms bind in the
/// enclosing scope too, so they do not end the visibility.
fn statement_visibility(statement: &SyntaxNode) -> TextRange {
    let end = statement
        .ancestors()
        .skip(1)
        .find(|node| match node.kind() {
            K::Root | K::Branch | K::LineReader => true,
            K::Block => !node
                .parent()
                .is_some_and(|parent| matches!(parent.kind(), K::Line | K::Instances)),
            _ => false,
        })
        .map_or_else(
            || statement.text_range().end(),
            |scope| scope.text_range().end(),
        );
    TextRange::new(statement.text_range().end(), end)
}
