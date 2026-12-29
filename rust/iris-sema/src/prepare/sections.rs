//! `sections`: arms with labels, occurrences, defaults and prerequisites,
//! and the terminator that closes them.
//!
//! Arms write fields of the enclosing record in declaration order and bind
//! them in the enclosing scope, so a later arm can use an earlier one. Such
//! a use makes the earlier arm a prerequisite of the later arm's header.
use super::{
    Arm, Commit, Constant, Count, DefaultValue, Expression, ExpressionKind as E, Label,
    LineContext, Occurrence, Pattern, PatternItem, Prefixes, Reader, ReaderKind, Resolver, Schema,
    Sections, Statement, Target, Terminator, keyword,
    readers::{arm_layouts, public},
    span,
    statements::Fields,
    tokens,
};
use crate::{Error, ErrorCode, decimal_units};
use gecode_iris_syntax::{DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode, TextRange};
use std::collections::BTreeSet;

/// A use of the value in `slot` of scope `level`, at `span`.
struct Use {
    level: usize,
    slot: usize,
    span: TextRange,
}
impl Resolver<'_> {
    pub(super) fn sections(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Statement, Error> {
        let sections_keyword = tokens(node)[0].text_range();
        self.line_boundary(sections_keyword, context)?;
        let level = self.scopes.level();
        let slot = self.scopes.next_slot();
        let mut arms = Vec::new();
        // The slots of the bound arms ascend.
        let mut slots = Vec::new();
        let requirements = self.requirements.len();
        for arm in node.children().filter(|child| child.kind() == K::Arm) {
            let bound = self.scopes.next_slot();
            let arm = self.arm(&arm, target, context)?;
            if arm.target.is_some() {
                slots.push((bound, arms.len()));
            }
            arms.push(arm);
        }
        let labels = Prefixes::new(arms.iter().enumerate().flat_map(|(at, arm)| {
            let texts = arm.labels.iter().enumerate();
            texts.map(move |(label, Label { text, .. })| (text.clone(), (at, label)))
        }));
        self.disjoint(&arms, &labels)?;
        for index in 0..arms.len() {
            let mut uses = Vec::new();
            reader_uses(&arms[index].reader, &mut uses);
            if let Occurrence::Keyed { lower, upper, .. } = &arms[index].occurrence {
                expression_uses(lower, &mut uses);
                expression_uses(upper, &mut uses);
            }
            let mut prerequisites = BTreeSet::new();
            for used in uses.iter().filter(|used| used.level == level) {
                let Ok(bound) = slots.binary_search_by_key(&used.slot, |(slot, _)| *slot) else {
                    continue;
                };
                let earlier = slots[bound].1;
                if !matches!(
                    arms[earlier].occurrence,
                    Occurrence::Required | Occurrence::Default(_)
                ) {
                    return Err(self.error(
                        ErrorCode::Context,
                        used.span,
                        "a section arm can only use an earlier arm that occurs exactly once",
                    ));
                }
                prerequisites.insert(earlier);
            }
            arms[index].prerequisites = prerequisites.into_iter().collect();
        }
        let until = keyword(node, "until").expect("until keyword");
        let terminator = match node.children().find(|child| child.kind() == K::Pattern) {
            None => Terminator::Eof {
                keyword: keyword(node, "eof").expect("eof keyword"),
            },
            Some(pattern) => {
                let pattern = self.pattern(&pattern, target)?;
                let commit = self.commit(&pattern)?;
                self.terminator_disjoint(&commit, &arms)?;
                Terminator::Line {
                    keyword: until,
                    pattern,
                    commit,
                }
            }
        };
        // Facts that hold before the sections can decide a `required when`
        // condition, guaranteeing its arm once the sections close.
        self.require_decided(requirements, target);
        Ok(Statement::Sections(Box::new(Sections {
            keyword: sections_keyword,
            terminator,
            skip_other: keyword(node, "skip").is_some(),
            arms,
            labels,
            slot,
        })))
    }
    fn arm(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Arm, Error> {
        let words = tokens(node);
        let colon = words
            .iter()
            .position(|token| token.text() == ":")
            .expect("arm colon");
        let name = words[colon - 1].clone();
        let modifier = (colon >= 2).then(|| words[0].clone());
        // A `required when` condition sees the arms before this one.
        let condition = match modifier.as_ref() {
            Some(modifier) if modifier.text() == "required" => {
                let condition = node.first_child().expect("required condition");
                let condition = self.expression(&condition)?;
                self.require(&condition, &Schema::Bool)?;
                Some(condition)
            }
            _ => None,
        };
        let after = words[colon + 1..]
            .iter()
            .any(|token| token.text() == "after");
        let labels = node
            .children()
            .find(|child| child.kind() == K::Labels)
            .expect("arm labels");
        let labels = tokens(&labels)
            .into_iter()
            .filter(|token| token.kind() == K::String)
            .map(|token| Label {
                text: normalized(&DecodedString::new(token.text()).text),
                span: token.text_range(),
            })
            .collect();
        let discarded = name.text() == "_";
        if !discarded {
            self.declarable(&name, target)?;
        }
        // An inline arm reads the rest of its header line.
        let body_context = if after { context } else { LineContext::Bounded };
        let (reader, occurrence, schema, public) = if let Some(keyed) =
            node.children().find(|child| child.kind() == K::SparseKeyed)
        {
            if let Some(modifier) = &modifier {
                return Err(self.error(
                    ErrorCode::Context,
                    modifier.text_range(),
                    "a keyed arm occurs once per key and takes no modifier",
                ));
            }
            self.keyed(&keyed)?
        } else {
            let body = node
                .children()
                .find(|child| child.kind() == K::Type)
                .expect("arm reader");
            let reader = self.reader(&body, body_context)?;
            let default = node
                .children()
                .find(|child| child.kind() == K::Default)
                .map(|default| self.default_value(&default, &reader))
                .transpose()?;
            let declared = reader.schema.clone();
            let delivered = public(&reader);
            let (occurrence, schema, public) = match (modifier.as_ref().map(|m| m.text()), default)
            {
                (None, None) => (Occurrence::Required, declared, delivered),
                (Some("required"), None) => (
                    Occurrence::RequiredWhen(condition.expect("required condition")),
                    declared.optional(),
                    delivered.optional(),
                ),
                (None, Some(default)) => (Occurrence::Default(default), declared, delivered),
                (Some("optional"), None) => (
                    Occurrence::Optional,
                    declared.optional(),
                    delivered.optional(),
                ),
                (Some(_), None) => (
                    Occurrence::Many,
                    Schema::Array(Box::new(declared)),
                    Schema::Array(Box::new(delivered)),
                ),
                (Some(_), Some(default)) => {
                    return Err(self.error(
                        ErrorCode::Context,
                        default.span,
                        "an arm with a default takes no modifier",
                    ));
                }
            };
            (reader, occurrence, schema, public)
        };
        let layouts = arm_layouts(&occurrence, &reader);
        let sources = self.reader_sources(&reader);
        let record = target.record;
        let target = (!discarded).then(|| Target {
            name: name.text().into(),
            field: self.declare_field(&name, &schema, public, layouts, sources, target),
        });
        if let (Some(arm), Occurrence::RequiredWhen(condition)) = (&target, &occurrence) {
            self.add_requirement(condition, (record, arm.field));
        }
        Ok(Arm {
            target,
            labels,
            after,
            occurrence,
            prerequisites: Vec::new(),
            reader,
            schema,
        })
    }
    /// `keyed LOWER..UPPER of PAYLOAD [default VALUE]`: the payload reader,
    /// the occurrence, and the declared and public schemas of the array.
    fn keyed(&mut self, node: &SyntaxNode) -> Result<(Reader, Occurrence, Schema, Schema), Error> {
        let keyed = tokens(node)[0].text_range();
        let mut bounds = node
            .children()
            .filter(|child| !matches!(child.kind(), K::Type | K::Default));
        let mut bound = |resolver: &mut Self| -> Result<Expression, Error> {
            let bound = resolver.expression(&bounds.next().expect("key bound"))?;
            resolver.require(&bound, &Schema::Int)?;
            Ok(bound)
        };
        let lower = bound(self)?;
        let upper = bound(self)?;
        let payload = node
            .children()
            .find(|child| child.kind() == K::Type)
            .expect("keyed payload");
        let reader = self.reader(&payload, LineContext::Bounded)?;
        let default = node
            .children()
            .find(|child| child.kind() == K::Default)
            .map(|default| self.default_value(&default, &reader))
            .transpose()?;
        let (declared, delivered) = match default {
            Some(_) => (reader.schema.clone(), public(&reader)),
            None => (reader.schema.clone().optional(), public(&reader).optional()),
        };
        Ok((
            reader,
            Occurrence::Keyed {
                keyword: keyed,
                lower,
                upper,
                default,
            },
            Schema::Array(Box::new(declared)),
            Schema::Array(Box::new(delivered)),
        ))
    }
    /// `default VALUE` for a scalar `reader`, of the reader's type. Bounds
    /// are checked when the default is used.
    fn default_value(&self, node: &SyntaxNode, reader: &Reader) -> Result<DefaultValue, Error> {
        let literal = node.first_child().expect("default value");
        let value = match reader.base().kind {
            // The literal converts as the reader would convert its text.
            ReaderKind::Float { .. } => numeric_spelling(&literal)
                .and_then(|text| text.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .map(Constant::Float),
            ReaderKind::Decimal { places, .. } => numeric_spelling(&literal)
                .and_then(|text| decimal_units(&text, places).ok())
                .map(Constant::Int),
            _ => Some(self.constant(&literal)?),
        };
        let fits = match (value.as_ref(), &reader.base().kind) {
            (None, _) => false,
            (Some(Constant::Float(_)), ReaderKind::Float { .. })
            | (Some(Constant::Int(_)), ReaderKind::Decimal { .. }) => true,
            (Some(value), kind) => Self::fits(value, kind),
        };
        if !fits {
            return Err(self.error(
                ErrorCode::Type,
                span(&literal),
                "the default does not fit the arm's scalar reader",
            ));
        }
        Ok(DefaultValue {
            value: value.expect("a fitting default"),
            span: span(&literal),
        })
    }
    /// Whether the literal `value` is a value of the scalar reader `kind`.
    fn fits(value: &Constant, kind: &ReaderKind) -> bool {
        match (value, kind) {
            (Constant::Int(_), ReaderKind::Int { .. })
            | (Constant::BigInt(_), ReaderKind::BigInt { .. }) => true,
            (Constant::String(word), ReaderKind::OneOf { words, base: None }) => {
                words.contains(word)
            }
            (
                Constant::Int(index),
                ReaderKind::OneOf {
                    words,
                    base: Some(base),
                },
            ) => index
                .checked_sub(*base)
                .and_then(|at| usize::try_from(at).ok())
                .is_some_and(|at| at < words.len()),
            (Constant::String(word), ReaderKind::Layouts(table)) => table.order(word).is_some(),
            (Constant::String(_), ReaderKind::Word | ReaderKind::Rest | ReaderKind::Raw) => true,
            _ => false,
        }
    }
    /// Fail at the first label that one line could match besides an earlier
    /// one, except that an `after` label may equal an inline one: it wins on
    /// a bare line.
    fn disjoint(&self, arms: &[Arm], labels: &Prefixes<(usize, usize)>) -> Result<(), Error> {
        let mut first: Option<(usize, usize)> = None;
        // The inline labels that the current one starts with, shortest
        // first, each at its first place. They sort before it.
        let mut starts: Vec<(&str, (usize, usize))> = Vec::new();
        let mut last_after = None;
        for (text, place) in labels.sorted() {
            let (text, after) = (text.as_str(), arms[place.0].after);
            while starts
                .pop_if(|(start, _)| !text.starts_with(*start))
                .is_some()
            {}
            let inline = starts.iter().filter(|(start, _)| {
                if start.len() == text.len() {
                    !after
                } else {
                    start.ends_with(':') || text[start.len()..].starts_with([' ', ':'])
                }
            });
            let mut overlap = inline.map(|(_, start)| *start).min();
            if after {
                if last_after == Some(text) {
                    overlap = Some(*place);
                }
                last_after = Some(text);
            } else if starts.last().is_none_or(|(start, _)| *start != text) {
                starts.push((text, *place));
            }
            if let Some(other) = overlap {
                let later = other.max(*place);
                first = Some(first.map_or(later, |first| first.min(later)));
            }
        }
        match first {
            None => Ok(()),
            Some((arm, label)) => Err(self.error(
                ErrorCode::NameConflict,
                arms[arm].labels[label].span,
                "this label overlaps an earlier label of these sections",
            )),
        }
    }
    /// How a line commits to the terminator `pattern`: its leading literal
    /// word, or a leading int capture.
    fn commit(&self, pattern: &Pattern) -> Result<Commit, Error> {
        let commit = match pattern.items.first() {
            Some(PatternItem::Text(text)) => {
                let word = normalized(text);
                let word = word.split([' ', ':']).next().unwrap_or_default();
                (!word.is_empty()).then(|| Commit::Word(word.into()))
            }
            Some(PatternItem::Capture { reader, .. })
                if matches!(reader.base().kind, ReaderKind::Int { .. }) =>
            {
                Some(Commit::Integer)
            }
            _ => None,
        };
        commit.ok_or_else(|| {
            self.error(
                ErrorCode::Syntax(DiagnosticCode::Pattern),
                pattern.span,
                "a section terminator starts with a literal word or an int capture",
            )
        })
    }
    /// Fail at a label whose lines the terminator would close on.
    fn terminator_disjoint(&self, commit: &Commit, arms: &[Arm]) -> Result<(), Error> {
        for label in arms.iter().flat_map(|arm| &arm.labels) {
            let first = label.text.split([' ', ':']).next().unwrap_or_default();
            let overlap = match commit {
                Commit::Word(word) => first == word,
                Commit::Integer => {
                    let digits = first.strip_prefix(['+', '-']).unwrap_or(first);
                    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                }
            };
            if overlap {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    label.span,
                    "the section terminator closes on this label",
                ));
            }
        }
        Ok(())
    }
}
/// A label with runs of spaces and tabs as one space and none at its ends
/// or beside a colon, the padding a match allows.
fn normalized(label: &str) -> String {
    let words: Vec<_> = label.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
    words.join(" ").replace(" :", ":").replace(": ", ":")
}
/// The value bindings `reader` uses anywhere, including in readers and
/// branches that might not run.
fn reader_uses(reader: &Reader, uses: &mut Vec<Use>) {
    match &reader.kind {
        ReaderKind::Int {
            lower,
            upper,
            adjustment,
            ..
        } => {
            for bound in [lower, upper].into_iter().flatten() {
                expression_uses(bound, uses);
            }
            if let Some(adjustment) = adjustment {
                expression_uses(&adjustment.amount, uses);
            }
        }
        ReaderKind::Float { lower, upper, .. } | ReaderKind::BigInt { lower, upper, .. } => {
            for bound in [lower, upper].into_iter().flatten() {
                expression_uses(bound, uses);
            }
        }
        ReaderKind::Decimal { lower, upper, .. } => {
            for limit in [lower, upper].into_iter().flatten() {
                expression_uses(&limit.value, uses);
            }
        }
        ReaderKind::Word
        | ReaderKind::OneOf { .. }
        | ReaderKind::Layouts(_)
        | ReaderKind::Rest
        | ReaderKind::Raw
        | ReaderKind::Chars { .. } => {}
        ReaderKind::Conditional {
            condition,
            then,
            otherwise,
        } => {
            expression_uses(condition, uses);
            reader_uses(then, uses);
            reader_uses(otherwise, uses);
        }
        ReaderKind::Keyed(rows) => {
            expression_uses(&rows.count, uses);
            reader_uses(&rows.row, uses);
        }
        ReaderKind::Repeat { count, element, .. } => {
            match count {
                Count::Evaluated(expression) => expression_uses(expression, uses),
                Count::Read(reader) => reader_uses(reader, uses),
                Count::Open { .. } | Count::UntilBlank { .. } | Count::Sentinel { .. } => {}
            }
            reader_uses(element, uses);
        }
        ReaderKind::Line { element, .. } => reader_uses(element, uses),
        ReaderKind::Matrix {
            rows,
            columns,
            element,
            layout,
            ..
        } => {
            expression_uses(rows, uses);
            expression_uses(columns, uses);
            reader_uses(element, uses);
            if let Some(layout) = layout {
                expression_uses(&layout.selector, uses);
            }
        }
        ReaderKind::Record(block) => {
            for statement in &block.statements {
                statement_uses(statement, uses);
            }
        }
        ReaderKind::Pattern { pattern, .. } => pattern_uses(pattern, uses),
        ReaderKind::Choice(choice) => {
            for branch in &choice.branches {
                if let Some(pattern) = &branch.pattern {
                    pattern_uses(pattern, uses);
                }
                for statement in &branch.block.statements {
                    statement_uses(statement, uses);
                }
            }
        }
        ReaderKind::Named(inner) => reader_uses(inner, uses),
    }
}
fn pattern_uses(pattern: &Pattern, uses: &mut Vec<Use>) {
    for item in &pattern.items {
        if let PatternItem::Capture { reader, .. } = item {
            reader_uses(reader, uses);
        }
    }
}
fn statement_uses(statement: &Statement, uses: &mut Vec<Use>) {
    match statement {
        Statement::Read { reader, .. } | Statement::Inline { reader, .. } => {
            reader_uses(reader, uses);
        }
        Statement::Compute { expression, .. } => expression_uses(expression, uses),
        Statement::Check { expression, at, .. } => {
            expression_uses(expression, uses);
            if let Some(at) = at {
                expression_uses(at, uses);
            }
        }
        Statement::Sections(sections) => {
            for arm in &sections.arms {
                reader_uses(&arm.reader, uses);
                match &arm.occurrence {
                    Occurrence::Keyed { lower, upper, .. } => {
                        expression_uses(lower, uses);
                        expression_uses(upper, uses);
                    }
                    Occurrence::RequiredWhen(condition) => expression_uses(condition, uses),
                    _ => {}
                }
            }
            if let Terminator::Line { pattern, .. } = &sections.terminator {
                pattern_uses(pattern, uses);
            }
        }
        Statement::Param(parameter) => {
            reader_uses(&parameter.reader, uses);
            if let Some(default) = &parameter.default {
                expression_uses(default, uses);
            }
        }
        Statement::Expect { .. } | Statement::LineOf { .. } | Statement::SkipBlankLines { .. } => {}
    }
}
fn expression_uses(expression: &Expression, uses: &mut Vec<Use>) {
    match &expression.kind {
        E::Int(_) | E::BigInt(_) | E::Float(_) | E::Bool(_) | E::String(_) => {}
        E::Binding { level, slot } => uses.push(Use {
            level: *level,
            slot: *slot,
            span: expression.span,
        }),
        E::Field { base, .. } | E::Member { base, .. } => expression_uses(base, uses),
        E::TagTest { operand, .. } => expression_uses(operand, uses),
        E::Index { base, index, .. } => {
            expression_uses(base, uses);
            expression_uses(index, uses);
        }
        E::Unary { operand, .. } => expression_uses(operand, uses),
        E::Binary { left, right, .. } => {
            expression_uses(left, uses);
            expression_uses(right, uses);
        }
        E::Call { argument, .. }
        | E::Round { argument, .. }
        | E::Present { argument, .. }
        | E::Flatten { argument, .. } => {
            expression_uses(argument, uses);
        }
        E::Comprehension {
            source,
            filter,
            body,
            ..
        }
        | E::Summation {
            source,
            filter,
            body,
            ..
        } => {
            expression_uses(source, uses);
            if let Some(filter) = filter {
                expression_uses(filter, uses);
            }
            expression_uses(body, uses);
        }
    }
}
/// The text of a numeric literal with its optional minus, as a reader would
/// see it in the input, or `None` for any other literal.
fn numeric_spelling(node: &SyntaxNode) -> Option<String> {
    let (sign, literal) = if node.kind() == K::Unary {
        if tokens(node).first()?.text() != "-" {
            return None;
        }
        ("-", node.first_child()?)
    } else {
        ("", node.clone())
    };
    let token = tokens(&literal).into_iter().next()?;
    matches!(token.kind(), K::Integer | K::Float)
        .then(|| format!("{sign}{}", super::spelling(&token)))
}
