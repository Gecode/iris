//! Recording where names are defined and used, when the caller asks for a
//! [`NameIndex`](crate::names::NameIndex). Without one every hook does
//! nothing.
use super::{Expression, ExpressionKind, Field, Reader, ReaderKind, Resolver, Schema};
use crate::names::{
    DefinitionId, DefinitionKind, Producer, RecordSources, Recorder, ReferenceRole,
};
use gecode_iris_syntax::{SyntaxNode, SyntaxToken, TextRange};

impl Resolver<'_> {
    /// Define the name `token` spells, with the records of `sources` as its
    /// value. `visible` overrides where the name is visible.
    pub(super) fn define_name(
        &mut self,
        token: &SyntaxToken,
        kind: DefinitionKind,
        schema: &Schema,
        sources: RecordSources,
        visible: Option<TextRange>,
    ) -> Option<DefinitionId> {
        let names = self.names.as_mut()?;
        Some(names.define(token, kind, Some(schema), sources, visible))
    }
    /// Record that `slot` of the innermost scope holds the value of `id`.
    pub(super) fn bind_name(&mut self, slot: usize, id: Option<DefinitionId>) {
        let level = self.scopes.level();
        if let (Some(names), Some(id)) = (self.names.as_mut(), id) {
            names.bind(level, slot, id);
        }
    }
    /// The definition of the value in `slot` of the scope at `level`.
    pub(super) fn named_binding(&self, level: usize, slot: usize) -> Option<DefinitionId> {
        self.names.as_ref()?.binding(level, slot)
    }
    /// Define the field `token` names, which `slot` of the innermost scope
    /// binds and which is field `field.1` of record `field.0`.
    pub(super) fn name_field(
        &mut self,
        token: &SyntaxToken,
        schema: &Schema,
        sources: RecordSources,
        slot: usize,
        field: (usize, usize),
    ) {
        let kind = match token.parent().map(|node| node.kind()) {
            Some(gecode_iris_syntax::SyntaxKind::Capture) => DefinitionKind::Capture,
            _ => DefinitionKind::Field,
        };
        let id = self.define_name(token, kind, schema, sources, None);
        self.bind_name(slot, id);
        if let (Some(names), Some(id)) = (self.names.as_mut(), id) {
            names.define_field(field.0, field.1, id);
        }
    }
    /// Define the tag `token` of a choice arm whose record holds `fields`.
    pub(super) fn name_tag(
        &mut self,
        token: &SyntaxToken,
        fields: &[Field],
    ) -> Option<DefinitionId> {
        // Plain preparation records no names and copies no fields.
        self.names.as_ref()?;
        let schema = Schema::Record(fields.to_vec());
        let sources = RecordSources::default();
        self.define_name(token, DefinitionKind::Tag, &schema, sources, None)
    }
    /// Define the named reader `token` spells, which the scopes hold at
    /// `index`.
    pub(super) fn name_reader(&mut self, token: &SyntaxToken, index: usize, reader: &Reader) {
        let sources = self.reader_sources(reader);
        let id = self.define_name(token, DefinitionKind::Reader, &reader.schema, sources, None);
        if let (Some(names), Some(id)) = (self.names.as_mut(), id) {
            names.define_reader(index, id);
        }
    }
    /// Record that the reader with `span` produces the records of `producer`.
    pub(super) fn produce(&mut self, span: TextRange, producer: impl FnOnce() -> Producer) {
        if let Some(names) = self.names.as_mut() {
            names.produce(span, RecordSources::of(producer()));
        }
    }
    pub(super) fn refer(
        &mut self,
        range: TextRange,
        role: ReferenceRole,
        targets: Vec<DefinitionId>,
    ) {
        if let Some(names) = self.names.as_mut() {
            names.refer(range, role, targets);
        }
    }
    /// Record the use of the named reader at `index` of the scopes.
    pub(super) fn refer_reader(&mut self, range: TextRange, index: usize) {
        let targets = self.names.as_ref().and_then(|names| names.reader(index));
        self.refer(range, ReferenceRole::Reader, targets.into_iter().collect());
    }
    /// Record the use of a name that `expression` resolved to.
    pub(super) fn refer_value(&mut self, range: TextRange, expression: &Expression) {
        if let ExpressionKind::Binding { level, slot } = expression.kind {
            let targets = self.named_binding(level, slot);
            self.refer(range, ReferenceRole::Value, targets.into_iter().collect());
        }
    }
    /// Record the field `name` that `selected`, a field or member
    /// selection, selects.
    pub(super) fn refer_field(&mut self, name: &SyntaxToken, selected: &ExpressionKind) {
        let Some(names) = self.names.as_ref() else {
            return;
        };
        let selection = match selected {
            ExpressionKind::Field { base, slot } => {
                names.field(&expression_sources(names, base), *slot)
            }
            ExpressionKind::Member { base, member } => {
                names.member(&expression_sources(names, base), &member.slots)
            }
            _ => return,
        };
        self.refer(
            name.text_range(),
            ReferenceRole::Field,
            selection.definitions,
        );
    }
    /// Record the tag of arm `arm` of the variant `operand` that `tag` tests.
    pub(super) fn refer_tag(&mut self, tag: &SyntaxToken, operand: &Expression, arm: usize) {
        let Some(names) = self.names.as_ref() else {
            return;
        };
        let targets = names.tags(&expression_sources(names, operand), arm);
        self.refer(tag.text_range(), ReferenceRole::Tag, targets);
    }
    /// Record a qualified constant `namespace.member`, where `namespace` is
    /// the node of the namespace's name.
    pub(super) fn refer_constant(&mut self, namespace: &SyntaxNode, member: &SyntaxToken) {
        let Some(names) = self.names.as_ref() else {
            return;
        };
        let namespace = super::tokens(namespace)[0].clone();
        let Some((space, constant)) = names.qualified(namespace.text(), member.text()) else {
            return;
        };
        self.refer(
            namespace.text_range(),
            ReferenceRole::Namespace,
            vec![space],
        );
        self.refer(
            member.text_range(),
            ReferenceRole::Constant,
            constant.into_iter().collect(),
        );
    }
    /// Record the key name of keyed rows: the first field of the row record
    /// that the reader with `row` as its span produces.
    pub(super) fn refer_row_key(&mut self, key: &SyntaxToken, row: TextRange) {
        let Some(names) = self.names.as_ref() else {
            return;
        };
        let targets = names.field(&names.produced(row), 0).definitions;
        self.refer(key.text_range(), ReferenceRole::Field, targets);
    }
    /// The records that `reader` reads.
    pub(super) fn reader_sources(&self, reader: &Reader) -> RecordSources {
        self.names
            .as_ref()
            .map(|names| reader_sources(names, reader))
            .unwrap_or_default()
    }
    /// The records that `expression` evaluates to.
    pub(super) fn expression_sources(&self, expression: &Expression) -> RecordSources {
        self.names
            .as_ref()
            .map(|names| expression_sources(names, expression))
            .unwrap_or_default()
    }
}

fn reader_sources(names: &Recorder, reader: &Reader) -> RecordSources {
    match &reader.kind {
        ReaderKind::Record(_) | ReaderKind::Pattern { .. } | ReaderKind::Choice(_) => {
            names.produced(reader.span)
        }
        ReaderKind::Repeat { element, .. } | ReaderKind::Line { element, .. } => {
            reader_sources(names, element)
        }
        ReaderKind::Named(inner) => reader_sources(names, inner),
        ReaderKind::Keyed(rows) => reader_sources(names, &rows.row),
        ReaderKind::Conditional {
            then, otherwise, ..
        } => reader_sources(names, then).union(reader_sources(names, otherwise)),
        _ => RecordSources::default(),
    }
}

fn expression_sources(names: &Recorder, expression: &Expression) -> RecordSources {
    match &expression.kind {
        ExpressionKind::Binding { level, slot } => names
            .binding(*level, *slot)
            .map(|id| names.value(id))
            .unwrap_or_default(),
        ExpressionKind::Field { base, slot } => {
            names.field(&expression_sources(names, base), *slot).sources
        }
        ExpressionKind::Member { base, member } => {
            names
                .member(&expression_sources(names, base), &member.slots)
                .sources
        }
        ExpressionKind::Index { base, .. } => expression_sources(names, base),
        ExpressionKind::Flatten { argument, .. } => expression_sources(names, argument),
        _ => RecordSources::default(),
    }
}
