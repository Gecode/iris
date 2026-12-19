//! The name index of a buffer, kept useful through incomplete edits.
//!
//! Preparation stops at the first error, so the index of a buffer that is
//! being edited holds only the names before the edit. When the buffer has an
//! error, this repairs a copy without moving any offset: it appends the
//! closing brackets the buffer lacks at its end, and blanks the statement
//! that holds the error, turning every byte but line endings into a space.
//! Each round prepares the copy again; the index with the most names wins.
//! Names outside the blanked statements keep their exact offsets, so the
//! index converts through the buffer's own positions. Repair never adds
//! diagnostics: those come from the buffer alone.
use gecode_iris_sema::{
    Analysis, Library, analyze_with_names,
    names::{DefinitionId, DefinitionKind, NameIndex},
};
use gecode_iris_syntax::{
    LanguageVersion, Parse, SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
    TextSize,
};

/// The most repaired copies prepared for one buffer.
const ROUNDS: usize = 8;

/// The best name index for `source`, whose own preparation gave `analysis`
/// and `names`.
pub(crate) fn repaired_names(
    source: &str,
    origin: &str,
    libraries: &[Library],
    analysis: &Analysis,
    names: NameIndex,
) -> NameIndex {
    let Some(error) = analysis.first_error() else {
        return names;
    };
    let mut repair = Repair {
        text: source.as_bytes().to_vec(),
        origin,
        libraries,
        score: score(&names),
        best: names,
    };
    let mut error = Some(error.clone());
    // The buffer may lack only its closing brackets.
    if closers(source.as_bytes()).is_some_and(|closers| !closers.is_empty()) {
        error = repair.prepare();
    }
    let mut previous = None;
    let mut escalation = 0;
    for _ in 0..ROUNDS {
        let Some(found) = error.take() else {
            break;
        };
        // An error of a library cannot be repaired in the buffer.
        if *found.location.origin != *origin {
            break;
        }
        let key = (found.range, found.message.clone());
        escalation = if previous.as_ref() == Some(&key) {
            escalation + 1
        } else {
            0
        };
        previous = Some(key);
        let at = found.owner.unwrap_or(found.range.start());
        let Some(statement) = repair.statement(at, escalation) else {
            break;
        };
        repair.blank(statement);
        error = repair.prepare();
    }
    repair.best
}

struct Repair<'a> {
    /// The repaired copy, without appended closers: as long as the buffer.
    text: Vec<u8>,
    origin: &'a str,
    libraries: &'a [Library],
    best: NameIndex,
    score: usize,
}

impl Repair<'_> {
    /// Prepare the copy with its missing closers appended, keep its index
    /// when it has more names, and return its error.
    fn prepare(&mut self) -> Option<gecode_iris_sema::Error> {
        let mut text = self.text.clone();
        if let Some(closers) = closers(&self.text) {
            for closer in closers {
                text.push(b'\n');
                text.push(closer);
            }
        }
        let parsed = parse(&text, self.origin)?;
        let (analysis, names) = analyze_with_names(&parsed, self.libraries);
        let score = score(&names);
        if score > self.score || analysis.is_valid() {
            self.score = score;
            self.best = names;
        }
        analysis.first_error().cloned()
    }

    /// The statement that holds offset `at` of the copy, `escalation`
    /// statements out from the innermost one.
    fn statement(&self, at: TextSize, escalation: usize) -> Option<TextRange> {
        let parsed = parse(&self.text, self.origin)?;
        let mut at = usize::from(at).min(self.text.len());
        // An error at the end of the buffer, or in the blanks after the last
        // statement, belongs to the statement before it.
        if self.text.get(at).is_none_or(u8::is_ascii_whitespace) {
            while at > 0 && self.text[at - 1].is_ascii_whitespace() {
                at -= 1;
            }
            at = at.checked_sub(1)?;
        }
        let token = token_at(&parsed.syntax(), TextSize::try_from(at).ok()?)?;
        let statements: Vec<_> = token.parent_ancestors().filter(is_statement).collect();
        let statement = statements.get(escalation).or(statements.last())?;
        Some(statement.text_range())
    }

    fn blank(&mut self, range: TextRange) {
        for byte in &mut self.text[usize::from(range.start())..usize::from(range.end())] {
            if !matches!(byte, b'\r' | b'\n') {
                *byte = b' ';
            }
        }
    }
}

fn parse(text: &[u8], origin: &str) -> Option<Parse> {
    gecode_iris_syntax::parse(text, origin, LanguageVersion::SUPPORTED).ok()
}

fn score(names: &NameIndex) -> usize {
    names.definitions().len() + names.references().len()
}

/// A node that stands where statements, section arms or branches do.
fn is_statement(node: &SyntaxNode) -> bool {
    !node.text_range().is_empty()
        && node.parent().is_some_and(|parent| {
            matches!(parent.kind(), K::Root | K::Block | K::Sections | K::Choice)
        })
}

/// The closing brackets that `text` lacks at its end, innermost first, or
/// `None` when it does not parse.
fn closers(text: &[u8]) -> Option<Vec<u8>> {
    let parsed = parse(text, "")?;
    let mut open = Vec::new();
    for token in parsed
        .syntax()
        .descendants_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| token.kind() == K::Punct)
    {
        match token.text() {
            "{" => open.push(b'}'),
            "[" => open.push(b']'),
            "(" => open.push(b')'),
            closer @ ("}" | "]" | ")") if open.last() == Some(&closer.as_bytes()[0]) => {
                open.pop();
            }
            _ => {}
        }
    }
    open.reverse();
    Some(open)
}

/// The definition that the bare name at `offset` stands for, found by its
/// spelling among the names visible there, with the name's range.
///
/// Repair blanks the statement being edited, so the names in it have no
/// references in the index; requests on an invalid buffer fall back to
/// this.
pub(crate) fn visible_name(
    root: &SyntaxNode,
    names: &NameIndex,
    offset: TextSize,
) -> Option<(TextRange, DefinitionId)> {
    let token = token_at(root, offset)?;
    let name = token.parent().filter(|node| node.kind() == K::Name)?;
    let reader = name.parent().is_some_and(|node| node.kind() == K::TypeName);
    let id = names.visible_at(offset).into_iter().find(|id| {
        let definition = names.definition(*id);
        definition.name == token.text()
            && (definition.kind == DefinitionKind::Reader) == reader
            && definition.kind != DefinitionKind::Tag
    })?;
    Some((token.text_range(), id))
}

/// The token that holds byte `at`. Descends in a loop: deep expressions
/// would overflow a recursive search.
pub(crate) fn token_at(root: &SyntaxNode, at: TextSize) -> Option<SyntaxToken> {
    let mut node = root.clone();
    loop {
        let child = node
            .children_with_tokens()
            .find(|child| child.text_range().contains(at))?;
        match child {
            SyntaxElement::Node(child) => node = child,
            SyntaxElement::Token(token) => return Some(token),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gecode_iris_sema::names::{DefinitionKind, Site};

    fn names(source: &str) -> NameIndex {
        let parsed = parse(source.as_bytes(), "spec.iris").unwrap();
        let (analysis, names) = analyze_with_names(&parsed, &[]);
        repaired_names(source, "spec.iris", &[], &analysis, names)
    }

    fn defined(names: &NameIndex, source: &str, name: &str) -> bool {
        let start = source.find(&format!("{name}:")).unwrap();
        names.definitions().iter().any(|definition| {
            definition.name == name
                && definition.site
                    == Site::Spec(TextRange::at(
                        TextSize::new(start as u32),
                        TextSize::of(name),
                    ))
        })
    }

    #[test]
    fn an_unfinished_field_access_keeps_the_names_around_it() {
        let source = "x: int\njobs: [x] line { d: int, é: int }\ncheck jobs.";
        let names = names(source);
        assert!(defined(&names, source, "x"));
        assert!(defined(&names, source, "jobs"));
        assert!(defined(&names, source, "d"));
    }

    #[test]
    fn missing_closers_are_appended_without_blanking() {
        let source = "x: int\nrows: [x] line { d: int";
        let names = names(source);
        assert!(defined(&names, source, "rows"));
        assert!(defined(&names, source, "d"));
    }

    #[test]
    fn an_unterminated_string_blanks_only_its_statement() {
        let source = "x: int\ncheck x > 0 \"abc\ny: int\ncheck y > x \"ok\"\n";
        let names = names(source);
        assert!(defined(&names, source, "x"));
        assert!(defined(&names, source, "y"));
        let x = names
            .references()
            .iter()
            .filter(|reference| reference.range.start() > TextSize::new(30))
            .count();
        assert_eq!(x, 2);
    }

    #[test]
    fn a_resolution_error_blanks_its_statement() {
        let source = "x: int\nbad: Missing\ny: [x] int\n";
        let names = names(source);
        assert!(defined(&names, source, "y"));
        assert!(
            names
                .definitions()
                .iter()
                .all(|definition| definition.kind != DefinitionKind::Field
                    || definition.name != "bad")
        );
    }
}
