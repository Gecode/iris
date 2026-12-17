//! Tree-sitter languages for Iris 1.0. These recognize syntax, not reader semantics.
use tree_sitter_language::LanguageFn;

extern "C" {
    fn tree_sitter_iris() -> *const ();
    fn tree_sitter_iris_pattern() -> *const ();
}

/// The outer reader spec language.
// SAFETY: the generated function returns a static Tree-sitter language table.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_iris) };
/// Patterns in original source-string bytes, without the enclosing quotes.
// SAFETY: the generated function returns a static Tree-sitter language table.
pub const PATTERN_LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_iris_pattern) };

pub const NODE_TYPES: &str = include_str!("../../src/node-types.json");
pub const PATTERN_NODE_TYPES: &str = include_str!("../../pattern/src/node-types.json");
pub const HIGHLIGHTS_QUERY: &str = include_str!("../../queries/highlights.scm");
pub const LOCALS_QUERY: &str = include_str!("../../queries/locals.scm");
pub const FOLDS_QUERY: &str = include_str!("../../queries/folds.scm");
pub const INDENTS_QUERY: &str = include_str!("../../queries/indents.scm");
pub const TAGS_QUERY: &str = include_str!("../../queries/tags.scm");
pub const INJECTIONS_QUERY: &str = include_str!("../../queries/injections.scm");
pub const PATTERN_HIGHLIGHTS_QUERY: &str = include_str!("../../pattern/queries/highlights.scm");
