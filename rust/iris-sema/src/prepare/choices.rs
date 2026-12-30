//! Choices: ordered branches, each reading the record of one arm of a
//! variant after its pattern matches the next token or line.
use super::{
    Branch, Choice, ChoiceScope, LineContext, Pattern, PatternItem, Prefixes, Reader, ReaderKind,
    Resolver, Schema, Statement, VariantArm, span, statements::NewFields, tokens,
};
use crate::{Error, ErrorCode, names::Producer};
use gecode_iris_syntax::{DiagnosticCode, SyntaxKind as K, SyntaxNode, SyntaxToken};
use std::collections::HashSet;

/// The most branches that execution tests one by one.
const FEW_BRANCHES: usize = 8;

/// The branches of a choice resolved so far.
#[derive(Default)]
struct Resolved {
    /// The scope of the patterns, once a branch has one.
    scope: Option<ChoiceScope>,
    arms: Vec<VariantArm>,
    branches: Vec<Branch>,
    /// The tags of `arms`.
    names: HashSet<String>,
    spellings: HashSet<Vec<Spelling>>,
    /// The name of each tag with its record, for the names recorder.
    tags: Vec<(crate::names::DefinitionId, usize)>,
}
/// The tag, pattern and block of a branch.
struct BranchHead {
    tag: SyntaxToken,
    pattern: Option<SyntaxNode>,
    block: SyntaxNode,
}

/// What a pattern matches, up to whitespace and the names, bounds and
/// limits of its captures: two patterns with equal spellings match the
/// same items.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Spelling {
    /// Literal text with each run of blanks as one space and none beside a
    /// colon.
    Text(String),
    /// A signed run of digits, as int and bigint readers recognize.
    Integer,
    /// The numeric syntax that decimal readers recognize.
    Decimal,
    /// The numeric syntax that float readers recognize.
    Float,
    /// Any nonempty token.
    Word,
    /// One of these words, sorted.
    Words(Vec<String>),
    /// The rest of the line.
    Rest,
}
impl Resolver<'_> {
    /// `choice { BRANCH ... }`: a variant with one arm per branch.
    #[inline(never)]
    pub(super) fn choice(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let branch_nodes = self.branch_nodes(node)?;
        let mut resolved = Box::<Resolved>::default();
        let last = branch_nodes.len() - 1;
        for (index, branch_node) in branch_nodes.iter().enumerate() {
            self.choice_branch(branch_node, index == last, context, &mut resolved)?;
        }
        Ok(self.choice_reader(node, resolved))
    }
    /// The branches of the choice `node`, of which there is at least one.
    #[inline(never)]
    fn branch_nodes(&self, node: &SyntaxNode) -> Result<Vec<SyntaxNode>, Error> {
        let branches: Vec<_> = node
            .children()
            .filter(|child| child.kind() == K::Branch)
            .collect();
        if branches.is_empty() {
            return Err(self.error(
                ErrorCode::Syntax(DiagnosticCode::Syntax),
                tokens(node)[0].text_range(),
                "a choice needs at least one branch",
            ));
        }
        Ok(branches)
    }
    /// Resolve the branch `node` of a choice, the `last` one or not, into
    /// `resolved`. The record of a branch nests in the variant of its
    /// choice, so it counts as one more level.
    fn choice_branch(
        &mut self,
        node: &SyntaxNode,
        last: bool,
        context: LineContext,
        resolved: &mut Resolved,
    ) -> Result<(), Error> {
        self.enter(node)?;
        let branch = self.branch_record(node, last, context, resolved);
        self.leave();
        branch
    }
    /// The record of the branch `node`, resolved into `resolved`. Readers
    /// nest through this function, so its own checks are in functions of
    /// their own.
    fn branch_record(
        &mut self,
        node: &SyntaxNode,
        last: bool,
        context: LineContext,
        resolved: &mut Resolved,
    ) -> Result<(), Error> {
        let head = self.branch_head(node, last, context, resolved)?;
        self.scopes.push();
        let mut fields = self.new_fields();
        let pattern = self.branch_pattern(head.pattern.as_ref(), &mut fields)?;
        self.statements(&head.block, &mut fields.target(), context)
            .and_then(|statements| {
                self.settle(&mut fields);
                self.scopes.pop();
                self.branch_end(&head.tag, pattern, fields, statements, resolved)
            })
    }
    /// The tag, pattern and block of the branch `node`, checked against the
    /// branches before it.
    #[inline(never)]
    fn branch_head(
        &self,
        node: &SyntaxNode,
        last: bool,
        context: LineContext,
        resolved: &mut Resolved,
    ) -> Result<BranchHead, Error> {
        let words = tokens(node);
        let tag = words.last().expect("branch tag").clone();
        if words[0].text() == "otherwise" && !last {
            return Err(self.error(
                ErrorCode::Context,
                words[0].text_range(),
                "only the last branch can be the fallback",
            ));
        }
        if tag.text() == "_" {
            return Err(self.error(
                ErrorCode::Name,
                tag.text_range(),
                "a branch needs a tag, and '_' only discards a read",
            ));
        }
        if resolved.names.contains(tag.text()) {
            return Err(self.error(
                ErrorCode::NameConflict,
                tag.text_range(),
                "this tag already names a branch",
            ));
        }
        let pattern = node.children().find(|child| child.kind() == K::Pattern);
        if let Some(pattern_node) = &pattern {
            let branch_scope = if words[0].text() == "line" {
                self.line_boundary(words[0].text_range(), context)?;
                ChoiceScope::Line
            } else {
                ChoiceScope::Token
            };
            if resolved.scope.is_some_and(|scope| scope != branch_scope) {
                return Err(self.error(
                    ErrorCode::Context,
                    span(pattern_node),
                    "every pattern of a choice needs the same scope",
                ));
            }
            resolved.scope = Some(branch_scope);
        }
        let block = node
            .children()
            .find(|child| child.kind() == K::Block)
            .expect("branch block");
        Ok(BranchHead {
            tag,
            pattern,
            block,
        })
    }
    /// The pattern of a branch, if any, which binds into `fields`.
    #[inline(never)]
    fn branch_pattern(
        &mut self,
        node: Option<&SyntaxNode>,
        fields: &mut NewFields,
    ) -> Result<Option<Box<Pattern>>, Error> {
        node.map(|node| self.pattern(node, &mut fields.target()).map(Box::new))
            .transpose()
    }
    /// Add the branch `tag` with `pattern` and the record of `statements`
    /// and their `fields` to `resolved`.
    #[inline(never)]
    fn branch_end(
        &mut self,
        tag: &SyntaxToken,
        pattern: Option<Box<Pattern>>,
        fields: NewFields,
        statements: Vec<Statement>,
        resolved: &mut Resolved,
    ) -> Result<(), Error> {
        let record = fields.record();
        let block = fields.block(statements);
        if let Some(pattern) = &pattern {
            if resolved.scope == Some(ChoiceScope::Token) {
                self.token_pattern(pattern)?;
            }
            if !resolved.spellings.insert(spelling(pattern)) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    pattern.span,
                    "an earlier pattern matches the same items",
                ));
            }
        }
        let tag_id = self.name_tag(tag, &block.fields);
        resolved.tags.extend(tag_id.map(|id| (id, record)));
        resolved.names.insert(tag.text().into());
        resolved.arms.push(VariantArm {
            tag: tag.text().into(),
            fields: block.fields.clone(),
        });
        resolved.branches.push(Branch {
            pattern: pattern.map(|pattern| *pattern),
            block,
        });
        Ok(())
    }
    /// The choice `node` of the `resolved` branches.
    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "a value would stand in the frame of every level"
    )]
    fn choice_reader(&mut self, node: &SyntaxNode, resolved: Box<Resolved>) -> Box<Reader> {
        let Resolved {
            scope,
            arms,
            branches,
            tags,
            ..
        } = *resolved;
        if !tags.is_empty() {
            self.produce(span(node), || Producer::Variant(tags));
        }
        let leading = (branches.len() > FEW_BRANCHES).then(|| {
            let leading = branches.iter().map(|branch| match &branch.pattern {
                Some(pattern) => pattern.leading_text(),
                None => String::new(),
            });
            Prefixes::new(leading.zip(0..))
        });
        Box::new(Reader {
            kind: ReaderKind::Choice(Box::new(Choice {
                keyword: tokens(node)[0].text_range(),
                scope: scope.unwrap_or(ChoiceScope::Token),
                branches,
                leading,
            })),
            schema: Schema::Variant(arms),
            span: span(node),
        })
    }
    /// Fail unless `pattern` can match a single token: no blanks and no
    /// rest of the line.
    fn token_pattern(&self, pattern: &Pattern) -> Result<(), Error> {
        for item in &pattern.items {
            match item {
                PatternItem::Blank { .. } => {
                    return Err(self.error(
                        ErrorCode::Syntax(DiagnosticCode::Pattern),
                        pattern.span,
                        "a token pattern cannot contain blanks",
                    ));
                }
                PatternItem::Capture { reader, .. }
                    if matches!(reader.base().kind, ReaderKind::Rest) =>
                {
                    return Err(self.error(
                        ErrorCode::Context,
                        reader.base().span,
                        "a token pattern cannot read the rest of the line",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
}
/// The spelling of `pattern`.
fn spelling(pattern: &Pattern) -> Vec<Spelling> {
    let mut spelling = Vec::new();
    let mut text = String::new();
    for item in &pattern.items {
        match item {
            PatternItem::Text(literal) => text.push_str(literal),
            PatternItem::Blank { .. } => text.push(' '),
            PatternItem::Capture { reader, .. } => {
                if !text.is_empty() {
                    spelling.push(Spelling::Text(normalized(&std::mem::take(&mut text))));
                }
                spelling.push(match &reader.base().kind {
                    ReaderKind::Int { .. } | ReaderKind::BigInt { .. } => Spelling::Integer,
                    ReaderKind::OneOf { words, .. } => {
                        let mut words = words.as_slice().to_vec();
                        words.sort();
                        Spelling::Words(words)
                    }
                    ReaderKind::Layouts(table) => {
                        let mut words = table.words().to_vec();
                        words.sort();
                        Spelling::Words(words)
                    }
                    ReaderKind::Decimal { .. } => Spelling::Decimal,
                    ReaderKind::Float { .. } => Spelling::Float,
                    ReaderKind::Rest => Spelling::Rest,
                    _ => Spelling::Word,
                });
            }
        }
    }
    if !text.is_empty() {
        spelling.push(Spelling::Text(normalized(&text)));
    }
    spelling
}
/// `text` with each run of spaces and tabs as one space and none beside a
/// colon, where a match allows any padding.
fn normalized(text: &str) -> String {
    let mut result = String::new();
    for character in text.chars() {
        if matches!(character, ' ' | '\t') {
            if !result.ends_with(' ') {
                result.push(' ');
            }
        } else {
            result.push(character);
        }
    }
    result.replace(" :", ":").replace(": ", ":")
}
