//! Choices: ordered branches, each reading the record of one arm of a
//! variant after its pattern matches the next token or line.
use super::{
    Branch, Choice, ChoiceScope, LineContext, Pattern, PatternItem, Reader, ReaderKind, Resolver,
    Schema, VariantArm, span, tokens,
};
use crate::{Error, ErrorCode, names::Producer};
use gecode_iris_syntax::{DiagnosticCode, SyntaxKind as K, SyntaxNode};

/// What a pattern matches, up to whitespace and the names, bounds and
/// limits of its captures: two patterns with equal spellings match the
/// same items.
#[derive(Debug, PartialEq, Eq)]
enum Spelling {
    /// Literal text with each run of blanks as one space and none beside a
    /// colon.
    Text(String),
    /// A signed run of digits, as int and bigint readers recognize.
    Integer,
    /// Any nonempty token.
    Word,
    /// One of these words, sorted.
    Words(Vec<String>),
    /// The rest of the line.
    Rest,
}
impl Resolver<'_> {
    /// `choice { BRANCH ... }`: a variant with one arm per branch.
    pub(super) fn choice(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Reader, Error> {
        let keyword = tokens(node)[0].text_range();
        let branch_nodes: Vec<_> = node
            .children()
            .filter(|child| child.kind() == K::Branch)
            .collect();
        if branch_nodes.is_empty() {
            return Err(self.error(
                ErrorCode::Syntax(DiagnosticCode::Syntax),
                keyword,
                "a choice needs at least one branch",
            ));
        }
        let mut scope = None;
        let mut arms: Vec<VariantArm> = Vec::new();
        let mut branches = Vec::new();
        let mut spellings: Vec<Vec<Spelling>> = Vec::new();
        let mut tags = Vec::new();
        for (index, branch_node) in branch_nodes.iter().enumerate() {
            let words = tokens(branch_node);
            let tag = words.last().expect("branch tag");
            if words[0].text() == "otherwise" && index + 1 < branch_nodes.len() {
                return Err(self.error(
                    ErrorCode::Context,
                    words[0].text_range(),
                    "only the last branch can be the fallback",
                ));
            }
            if arms.iter().any(|arm| arm.tag == tag.text()) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    tag.text_range(),
                    "this tag already names a branch",
                ));
            }
            let pattern_node = branch_node
                .children()
                .find(|child| child.kind() == K::Pattern);
            if let Some(pattern_node) = &pattern_node {
                let branch_scope = if words[0].text() == "line" {
                    self.line_boundary(words[0].text_range(), context)?;
                    ChoiceScope::Line
                } else {
                    ChoiceScope::Token
                };
                if scope.is_some_and(|scope| scope != branch_scope) {
                    return Err(self.error(
                        ErrorCode::Context,
                        span(pattern_node),
                        "every pattern of a choice needs the same scope",
                    ));
                }
                scope = Some(branch_scope);
            }
            let block_node = branch_node
                .children()
                .find(|child| child.kind() == K::Block)
                .expect("branch block");
            self.scopes.push();
            let mut fields = self.new_fields();
            let pattern = pattern_node
                .map(|node| self.pattern(&node, &mut fields.target()))
                .transpose()?;
            let statements = self.statements(&block_node, &mut fields.target(), context)?;
            self.scopes.pop();
            if let Some(pattern) = &pattern {
                if scope == Some(ChoiceScope::Token) {
                    self.token_pattern(pattern)?;
                }
                let spelling = spelling(pattern);
                if spellings.contains(&spelling) {
                    return Err(self.error(
                        ErrorCode::NameConflict,
                        pattern.span,
                        "an earlier pattern matches the same items",
                    ));
                }
                spellings.push(spelling);
            }
            let record = fields.record();
            let block = fields.block(statements);
            let tag_id = self.name_tag(tag, &block.fields);
            tags.extend(tag_id.map(|id| (id, record)));
            arms.push(VariantArm {
                tag: tag.text().into(),
                fields: block.fields.clone(),
            });
            branches.push(Branch { pattern, block });
        }
        if !tags.is_empty() {
            self.produce(span(node), || Producer::Variant(tags));
        }
        Ok(Reader {
            kind: ReaderKind::Choice(Box::new(Choice {
                keyword,
                scope: scope.unwrap_or(ChoiceScope::Token),
                branches,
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
                        reader.span,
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
                        let mut words = words.clone();
                        words.sort();
                        Spelling::Words(words)
                    }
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
