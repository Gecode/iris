//! The words of the Iris 1.0 language, with a summary and the section of the
//! Specification that defines each, for hover and completion.
use gecode_iris_syntax::LanguageVersion;
use lsp_types::{MarkupContent, MarkupKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An item that only the top level of a reader spec holds.
    Setting,
    /// A statement of any block.
    Statement,
    /// A built-in reader.
    Reader,
    /// A word inside a statement or reader.
    Keyword,
    /// A function of expressions.
    Function,
}

pub(crate) struct Documentation {
    pub(crate) name: &'static str,
    pub(crate) kind: Kind,
    pub(crate) summary: &'static str,
    /// A page of the Specification and a section anchor on it.
    pub(crate) section: (&'static str, &'static str),
}

impl Documentation {
    pub(crate) fn url(&self) -> String {
        let (page, anchor) = self.section;
        format!(
            "https://iris.gecode.dev/specification/{}/{page}/#{anchor}",
            LanguageVersion::SUPPORTED.as_str()
        )
    }
    pub(crate) fn markup(&self, markdown: bool) -> MarkupContent {
        let url = self.url();
        if markdown {
            MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!(
                    "`{}`: {}\n\n[Specification]({url})",
                    self.name, self.summary
                ),
            }
        } else {
            MarkupContent {
                kind: MarkupKind::PlainText,
                value: format!("{}: {}\n\nSpecification: {url}", self.name, self.summary),
            }
        }
    }
}

macro_rules! docs {
    ($(($name:literal, $kind:ident, $page:literal, $anchor:literal, $summary:literal)),* $(,)?) => {
        pub(crate) const DOCUMENTATION: &[Documentation] = &[
            $(Documentation {
                name: $name,
                kind: Kind::$kind,
                summary: $summary,
                section: ($page, $anchor),
            }),*
        ];
    };
}

docs! {
    ("format", Setting, "reading", "source", "Names the format the reader spec reads, as metadata."),
    ("comment", Setting, "reading", "cursor", "Adds prefixes of comment lines, which the cursor skips."),
    ("stop", Setting, "reading", "cursor", "Adds a prefix of a line that ends the input."),
    ("ignore", Setting, "reading", "cursor", "With `blank lines`, skips blank lines wherever a line starts."),
    ("separators", Setting, "reading", "cursor", "Adds characters that separate tokens, besides blanks."),
    ("param", Setting, "operations", "prepare-once", "A value the caller supplies, with an optional default."),
    ("instances", Setting, "operations", "one-file-several-instances", "Reads one instance per pass of its block, optionally keyed by a path."),
    ("let", Statement, "values", "the-semantic-model", "Binds a local value, which is not a field of the result."),
    ("type", Statement, "values", "types-and-shapes", "Names a reader, which is resolved again at each use."),
    ("check", Statement, "values", "expressions-and-checks", "Fails the read with its message when the condition is false."),
    ("expect", Statement, "reading", "patterns", "Reads one exact token."),
    ("skip", Statement, "reading", "cursor", "With `blank lines`, skips the blank lines at the cursor."),
    ("line", Statement, "reading", "cursor", "Reads one physical line: a pattern, a block or a reader that must end at the line's end."),
    ("sections", Statement, "reading", "sections", "Reads labelled sections in any order until a terminator."),
    ("int", Reader, "reading", "scalar-readers", "Reads a signed 64-bit integer token."),
    ("bigint", Reader, "reading", "scalar-readers", "Reads an integer token of any size."),
    ("float", Reader, "reading", "scalar-readers", "Reads a finite binary64 number."),
    ("decimal", Reader, "values", "numbers", "Reads an exact decimal as an int in units of its places."),
    ("word", Reader, "reading", "scalar-readers", "Reads one token as a string."),
    ("rest", Reader, "reading", "scalar-readers", "Reads the rest of the line as a string, without trailing blanks."),
    ("raw", Reader, "reading", "cursor", "Reads the rest of the line unchanged."),
    ("chars", Reader, "reading", "scalar-readers", "Reads the characters of a line, optionally as indices into an alphabet."),
    ("one", Reader, "reading", "scalar-readers", "With `of`, reads one of the listed words."),
    ("matrix", Reader, "reading", "keyed-rows-and-matrices", "Reads rows and columns of numbers, in row order or a packed layout."),
    ("keyed", Reader, "reading", "keyed-rows-and-matrices", "Reads rows placed by the int key each row reads first."),
    ("choice", Reader, "reading", "alternatives", "Reads the first branch whose pattern matches, as a variant."),
    ("layouts", Reader, "reading", "keyed-rows-and-matrices", "Reads a word that names a packed matrix layout."),
    ("if", Reader, "reading", "alternatives", "Reads with one of two readers, by a condition known before the read."),
    ("until", Keyword, "reading", "repetition", "Ends a repetition or sections at a terminator."),
    ("as", Keyword, "reading", "repetition", "Names the index of a repetition, or maps words to indices."),
    ("of", Keyword, "reading", "scalar-readers", "Introduces the words of `one of` or the reader of keyed sections."),
    ("by", Keyword, "reading", "keyed-rows-and-matrices", "Names the key of keyed rows, or the order of a packed layout."),
    ("from", Keyword, "reading", "keyed-rows-and-matrices", "Sets the first key or index."),
    ("after", Keyword, "reading", "sections", "Reads a section's value on the lines after its label."),
    ("optional", Keyword, "reading", "sections", "Lets a section be absent; its field is then absent."),
    ("many", Keyword, "reading", "sections", "Lets a section occur any number of times, as an array."),
    ("required", Keyword, "reading", "sections", "With `when`, requires a section under a condition."),
    ("default", Keyword, "reading", "sections", "The value of a section that is absent."),
    ("otherwise", Keyword, "reading", "alternatives", "The branch of a choice that no pattern selects."),
    ("key", Keyword, "operations", "one-file-several-instances", "The path that identifies each instance."),
    ("at", Keyword, "values", "expressions-and-checks", "The path whose input a failed check points at."),
    ("is", Keyword, "values", "types-and-shapes", "Tests the tag of a variant."),
    ("where", Keyword, "values", "expressions-and-checks", "Filters the elements of a binder."),
    ("in", Keyword, "values", "expressions-and-checks", "Introduces the array a binder ranges over, or a bound's interval."),
    ("subtract", Keyword, "values", "numbers", "Subtracts a value from each int read, after its range check."),
    ("places", Keyword, "values", "numbers", "The number of decimal places of a decimal."),
    ("strict", Keyword, "reading", "keyed-rows-and-matrices", "Reads each matrix row on its own line."),
    ("wrapped", Keyword, "reading", "keyed-rows-and-matrices", "Lets matrix rows wrap across lines, each starting on a new line."),
    ("layout", Keyword, "reading", "keyed-rows-and-matrices", "Reads a matrix in the packed layout a field names."),
    ("eof", Keyword, "reading", "repetition", "The end of the input, as a terminator."),
    ("then", Keyword, "reading", "alternatives", "The reader of a conditional reader when its condition holds."),
    ("else", Keyword, "reading", "alternatives", "The reader of a conditional reader when its condition fails."),
    ("size", Function, "values", "expressions-and-checks", "The number of elements of an array."),
    ("sum", Function, "values", "expressions-and-checks", "The exact sum of numbers, or of a body over a binder."),
    ("min", Function, "values", "expressions-and-checks", "The least element of a nonempty array."),
    ("max", Function, "values", "expressions-and-checks", "The greatest element of a nonempty array."),
    ("distinct", Function, "values", "expressions-and-checks", "Whether the elements of an array differ."),
    ("flatten", Function, "values", "projection-and-flattening", "The elements of nested arrays in order, without absent values."),
    ("present", Function, "values", "the-semantic-model", "Whether an optional value is present."),
    ("floor", Function, "values", "numbers", "Rounds a float down to an int."),
    ("ceil", Function, "values", "numbers", "Rounds a float up to an int."),
    ("round", Function, "values", "numbers", "Rounds a float to the nearest int, ties away from zero."),
    ("all", Function, "values", "expressions-and-checks", "Whether the body holds for every element of a binder."),
    ("any", Function, "values", "expressions-and-checks", "Whether the body holds for some element of a binder."),
}

pub(crate) fn documentation(name: &str) -> Option<&'static Documentation> {
    DOCUMENTATION.iter().find(|entry| entry.name == name)
}

/// The words that only start a statement or a reader inside a statement.
pub(crate) fn starts(kind: Kind) -> impl Iterator<Item = &'static Documentation> {
    DOCUMENTATION.iter().filter(move |entry| entry.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_links_a_section_of_the_specification() {
        let headings = [
            ("reading", include_str!("../../../spec/1.0/reading.md")),
            ("values", include_str!("../../../spec/1.0/values.md")),
            (
                "operations",
                include_str!("../../../spec/1.0/operations.md"),
            ),
        ];
        for entry in DOCUMENTATION {
            let (page, anchor) = entry.section;
            let text = headings
                .iter()
                .find(|(name, _)| *name == page)
                .unwrap_or_else(|| panic!("{} links an unknown page", entry.name))
                .1;
            assert!(
                text.lines()
                    .filter(|line| line.starts_with('#'))
                    .any(|line| slug(line.trim_start_matches('#').trim()) == anchor),
                "{} links {page}#{anchor}",
                entry.name
            );
        }
    }

    fn slug(heading: &str) -> String {
        heading
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
            .map(|c| if c == ' ' { '-' } else { c })
            .collect()
    }
}
