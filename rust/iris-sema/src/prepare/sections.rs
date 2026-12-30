//! `sections`: arms with labels, occurrences, defaults and prerequisites,
//! and the terminator that closes them.
//!
//! Arms write fields of the enclosing record in declaration order and bind
//! them in the enclosing scope, so a later arm can use an earlier one. Such
//! a use makes the earlier arm a prerequisite of the later arm's header.
use super::{
    Arm, Commit, Constant, DefaultValue, Expression, Label, LineContext, Occurrence, Pattern,
    PatternItem, Prefixes, Reader, ReaderKind, Resolver, Schema, Sections, Statement, Target,
    Terminator, keyword,
    readers::{arm_layouts, public},
    span,
    statements::Fields,
    tokens,
};
use crate::{Error, ErrorCode, decimal_units};
use gecode_iris_syntax::{
    DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
};
use std::collections::BTreeSet;

/// A `sections` statement whose arms are being resolved.
#[derive(Default)]
pub(super) struct OpenSections {
    /// Its number, which the values of its arms name it by.
    number: usize,
    /// The earlier arms that the arm being resolved uses, unless what is
    /// being resolved is its `required when` condition, which is tested only
    /// when the sections close.
    uses: Option<BTreeSet<usize>>,
}
/// The arm that binds a value.
#[derive(Debug, Clone, Copy)]
pub(super) struct BoundArm {
    /// The number of the sections and their place among the open ones.
    sections: (usize, usize),
    index: usize,
    /// Whether the arm occurs exactly once, or has a default.
    once: bool,
}
/// What an arm spells before its reader.
struct ArmHead {
    name: SyntaxToken,
    modifier: Option<SyntaxToken>,
    /// The condition of a `required when` arm.
    condition: Option<Expression>,
    after: bool,
    labels: Vec<Label>,
}
/// The arms of a `sections` statement.
struct Resolved {
    /// The first slot that the arms bind.
    slot: usize,
    arms: Vec<Arm>,
    /// The number of requirements before those of the arms.
    requirements: usize,
}
impl Resolver<'_> {
    /// `sections { ... until TERMINATOR }`. Arms nest through this function
    /// and [`Self::arm`], so the work before and after them is done in
    /// functions of their own.
    #[inline(never)]
    pub(super) fn sections(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        self.line_boundary(tokens(node)[0].text_range(), context)?;
        let slot = self.scopes.next_slot();
        let mut arms = Vec::new();
        let requirements = self.requirements.len();
        self.open_sections();
        for arm in node.children().filter(|child| child.kind() == K::Arm) {
            self.enter(&arm)?;
            let resolved = self.arm(&arm, target, context, &mut arms);
            self.leave();
            resolved?;
        }
        self.sections.pop();
        let sections = Resolved {
            slot,
            arms,
            requirements,
        };
        self.sections_of(node, target, sections, statements)
    }
    /// Add the `sections` statement `node` with the arms of `sections`.
    #[inline(never)]
    fn sections_of(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        sections: Resolved,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        let arms = sections.arms;
        let labels = Prefixes::new(arms.iter().enumerate().flat_map(|(at, arm)| {
            let texts = arm.labels.iter().enumerate();
            texts.map(move |(label, Label { text, .. })| (text.clone(), (at, label)))
        }));
        self.disjoint(&arms, &labels)?;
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
        // condition, which guarantees its arm once the sections close.
        self.require_decided(sections.requirements, target);
        statements.push(Statement::Sections(Box::new(Sections {
            keyword: tokens(node)[0].text_range(),
            terminator,
            skip_other: keyword(node, "skip").is_some(),
            arms,
            labels,
            slot: sections.slot,
        })));
        Ok(())
    }
    /// Start a `sections` statement.
    fn open_sections(&mut self) {
        self.sections_opened += 1;
        self.sections.push(OpenSections {
            number: self.sections_opened,
            uses: None,
        });
    }
    /// Note a use at `span` of the value in `slot` of the scope at `level`.
    /// A use of an earlier arm in a later arm of the same sections makes it a
    /// prerequisite, wherever in that arm the use stands, also in a branch or
    /// a named reader that might not run.
    pub(super) fn use_arm(
        &mut self,
        level: usize,
        slot: usize,
        span: TextRange,
    ) -> Result<(), Error> {
        let Some(arm) = self.scopes.known(level, slot).and_then(|known| known.arm) else {
            return Ok(());
        };
        let (number, place) = arm.sections;
        let open = self.sections.get_mut(place);
        let Some(uses) = open
            .filter(|sections| sections.number == number)
            .and_then(|sections| sections.uses.as_mut())
        else {
            return Ok(());
        };
        uses.insert(arm.index);
        if arm.once {
            return Ok(());
        }
        Err(self.error(
            ErrorCode::Context,
            span,
            "a section arm can only use an earlier arm that occurs exactly once",
        ))
    }
    /// Resolve the arm `node` into `arms`.
    fn arm(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        arms: &mut Vec<Arm>,
    ) -> Result<(), Error> {
        let head = self.arm_head(node, target)?;
        let sections = self.sections.last_mut().expect("the sections of the arm");
        sections.uses = Some(BTreeSet::new());
        // An inline arm reads the rest of its header line.
        let context = if head.after {
            context
        } else {
            LineContext::Bounded
        };
        let mut children = node.children();
        if let Some(keyed) = children.find(|child| child.kind() == K::SparseKeyed) {
            let bounds = self.key_bounds(&keyed, &head)?;
            let payload = keyed
                .children()
                .find(|child| child.kind() == K::Type)
                .expect("keyed payload");
            self.reader(&payload, LineContext::Bounded)
                .and_then(|reader| self.keyed_arm(&keyed, head, bounds, reader, target, arms))
        } else {
            let body = node
                .children()
                .find(|child| child.kind() == K::Type)
                .expect("arm reader");
            self.reader(&body, context)
                .and_then(|reader| self.plain_arm(node, head, reader, target, arms))
        }
    }
    /// What the arm `node` spells before its reader.
    #[inline(never)]
    fn arm_head(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
    ) -> Result<Box<ArmHead>, Error> {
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
        if name.text() != "_" {
            self.declarable(&name, target)?;
        }
        Ok(Box::new(ArmHead {
            name,
            modifier,
            condition,
            after,
            labels,
        }))
    }
    /// Add the arm of `head`, which `reader` reads, to `arms`.
    #[inline(never)]
    fn plain_arm(
        &mut self,
        node: &SyntaxNode,
        mut head: Box<ArmHead>,
        reader: Box<Reader>,
        target: &mut Fields<'_>,
        arms: &mut Vec<Arm>,
    ) -> Result<(), Error> {
        let default = self.arm_default(node, &reader)?;
        let declared = reader.schema.clone();
        let delivered = public(&reader);
        let modifier = head.modifier.as_ref().map(|modifier| modifier.text());
        let (occurrence, schema, public) = match (modifier, default) {
            (None, None) => (Occurrence::Required, declared, delivered),
            (Some("required"), None) => (
                Occurrence::RequiredWhen(head.condition.take().expect("required condition")),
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
        self.push_arm(head, reader, occurrence, (schema, public), target, arms);
        Ok(())
    }
    /// The bounds of the keys of `keyed LOWER..UPPER of PAYLOAD`, the arm of
    /// `head`.
    #[inline(never)]
    fn key_bounds(
        &mut self,
        node: &SyntaxNode,
        head: &ArmHead,
    ) -> Result<Box<[Expression; 2]>, Error> {
        if let Some(modifier) = &head.modifier {
            return Err(self.error(
                ErrorCode::Context,
                modifier.text_range(),
                "a keyed arm occurs once per key and takes no modifier",
            ));
        }
        let mut bounds = node
            .children()
            .filter(|child| !matches!(child.kind(), K::Type | K::Default));
        let mut bound = || -> Result<Expression, Error> {
            let bound = self.expression(&bounds.next().expect("key bound"))?;
            self.require(&bound, &Schema::Int)?;
            Ok(bound)
        };
        Ok(Box::new([bound()?, bound()?]))
    }
    /// Add the arm of `head` to `arms`, which reads
    /// `keyed LOWER..UPPER of PAYLOAD [default VALUE]` with the payload
    /// `reader`.
    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "a value would stand in the frame of every level"
    )]
    fn keyed_arm(
        &mut self,
        node: &SyntaxNode,
        head: Box<ArmHead>,
        bounds: Box<[Expression; 2]>,
        reader: Box<Reader>,
        target: &mut Fields<'_>,
        arms: &mut Vec<Arm>,
    ) -> Result<(), Error> {
        let default = self.arm_default(node, &reader)?;
        let (declared, delivered) = match default {
            Some(_) => (reader.schema.clone(), public(&reader)),
            None => (reader.schema.clone().optional(), public(&reader).optional()),
        };
        let [lower, upper] = *bounds;
        let occurrence = Occurrence::Keyed {
            keyword: tokens(node)[0].text_range(),
            lower,
            upper,
            default,
        };
        let schemas = (
            Schema::Array(Box::new(declared)),
            Schema::Array(Box::new(delivered)),
        );
        self.push_arm(head, reader, occurrence, schemas, target, arms);
        Ok(())
    }
    /// The default that `node` gives the values of `reader`, if any.
    fn arm_default(
        &self,
        node: &SyntaxNode,
        reader: &Reader,
    ) -> Result<Option<DefaultValue>, Error> {
        node.children()
            .find(|child| child.kind() == K::Default)
            .map(|default| self.default_value(&default, reader))
            .transpose()
    }
    /// Add the arm of `head` to `arms`, with its declared and public schemas.
    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "a value would stand in the frame of every level"
    )]
    fn push_arm(
        &mut self,
        head: Box<ArmHead>,
        reader: Box<Reader>,
        occurrence: Occurrence,
        (schema, public): (Schema, Schema),
        target: &mut Fields<'_>,
        arms: &mut Vec<Arm>,
    ) {
        let sections = self.sections.last_mut().expect("the sections of the arm");
        let prerequisites = sections.uses.take().unwrap_or_default();
        let bound = BoundArm {
            sections: (sections.number, self.sections.len() - 1),
            index: arms.len(),
            once: matches!(occurrence, Occurrence::Required | Occurrence::Default(_)),
        };
        let layouts = arm_layouts(&occurrence, &reader);
        let sources = self.reader_sources(&reader);
        let record = target.record;
        let name = &head.name;
        let target = (name.text() != "_").then(|| Target {
            name: name.text().into(),
            field: self.declare_field(name, &schema, public, layouts, sources, target),
        });
        if let Some(arm) = &target {
            let value = self.scopes.bind_arm(bound);
            if let Occurrence::RequiredWhen(condition) = &occurrence {
                self.add_requirement(condition, value, (record, arm.field));
            }
        }
        arms.push(Arm {
            target,
            labels: head.labels,
            after: head.after,
            occurrence,
            prerequisites: prerequisites.into_iter().collect(),
            reader: *reader,
            schema,
        });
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
