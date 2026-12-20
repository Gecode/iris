//! Settings: their placement before the first executable statement, and
//! their prefixes and separators.
use super::{Resolver, Settings, tokens};
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{DecodedString, SyntaxKind as K, SyntaxNode, TextRange};

/// The settings seen so far, whether anything came before, and whether an
/// executable statement did.
#[derive(Default)]
pub(super) struct Placement {
    seen: Vec<String>,
    preceded: bool,
    started: bool,
}
impl Placement {
    /// Note a top-level statement that is not a setting. Named readers and
    /// parameters may come before settings; everything else executes.
    pub fn statement(&mut self, node: &SyntaxNode) {
        if !matches!(node.kind(), K::TypeDefinition | K::Param) {
            self.started = true;
        }
        self.preceded = true;
    }
    /// Whether an executable statement came before.
    pub fn started(&self) -> bool {
        self.started
    }
}
impl Resolver<'_> {
    /// Resolve a `format` or setting statement at the top level.
    pub(super) fn setting(
        &mut self,
        node: &SyntaxNode,
        placement: &mut Placement,
    ) -> Result<(), Error> {
        let words = tokens(node);
        let name = words[0].text().to_owned();
        let keyword_span = words[0].text_range();
        if placement.seen.contains(&name) {
            return Err(self.error(
                ErrorCode::NameConflict,
                keyword_span,
                "each setting occurs at most once",
            ));
        }
        let misplaced = if node.kind() == K::Format {
            placement.preceded
        } else {
            placement.started
        };
        if misplaced {
            return Err(self.error(
                ErrorCode::Context,
                keyword_span,
                if node.kind() == K::Format {
                    "'format' comes first"
                } else {
                    "settings come before the first executable statement"
                },
            ));
        }
        placement.seen.push(name.clone());
        placement.preceded = true;
        let strings = words
            .iter()
            .filter(|token| token.kind() == K::String)
            .map(|token| (DecodedString::new(token.text()).text, token.text_range()))
            .collect::<Vec<_>>();
        match name.as_str() {
            "comment" => {
                for (prefix, span) in strings {
                    self.prefix(&prefix, span)?;
                    self.settings.comments.push(prefix);
                }
            }
            "stop" => {
                let (prefix, span) = strings.into_iter().next().expect("stop prefix");
                self.prefix(&prefix, span)?;
                self.settings.stop = Some(prefix);
            }
            "separators" => {
                let (symbols, span) = strings.into_iter().next().expect("separators");
                if symbols.is_empty() {
                    return Err(self.error(ErrorCode::Context, span, "no separators"));
                }
                for symbol in symbols.chars() {
                    if self.settings.separators.contains(&symbol) {
                        return Err(self.error(
                            ErrorCode::NameConflict,
                            span,
                            "repeated separator",
                        ));
                    }
                    self.settings.separators.push(symbol);
                }
            }
            "ignore" => self.settings.ignore_blank_lines = true,
            _ => {}
        }
        Ok(())
    }
    /// Check a comment or stop prefix against the prefixes before it.
    fn prefix(&self, prefix: &str, span: TextRange) -> Result<(), Error> {
        if prefix.is_empty() {
            return Err(self.error(
                ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Pattern),
                span,
                "empty line prefix",
            ));
        }
        let Settings { comments, stop, .. } = &self.settings;
        if comments
            .iter()
            .chain(stop)
            .any(|earlier| earlier.starts_with(prefix) || prefix.starts_with(earlier.as_str()))
        {
            return Err(self.error(
                ErrorCode::NameConflict,
                span,
                "line prefix overlaps an earlier prefix",
            ));
        }
        Ok(())
    }
}
/// Whether a top-level node is `format` or a setting.
pub(super) fn is_setting(node: &SyntaxNode) -> bool {
    matches!(node.kind(), K::Format | K::Setting)
}
