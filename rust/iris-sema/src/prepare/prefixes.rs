//! The leading literal text of the labels of `sections` and of the patterns
//! of a choice, sorted, so that execution finds the ones a line or token
//! starts with by walking the input once, however many a reader spec lists.
use super::{Pattern, PatternItem};

/// Normalized leading texts, each with its place in declaration order,
/// sorted by their bytes. In a text a space stands for one or more spaces
/// and tabs, none are beside a colon, and a colon stands for itself with
/// any padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefixes<T> {
    sorted: Vec<(String, T)>,
}
impl<T: Copy + Ord> Prefixes<T> {
    pub(super) fn new(texts: impl IntoIterator<Item = (String, T)>) -> Self {
        let mut sorted: Vec<_> = texts.into_iter().collect();
        sorted.sort_unstable();
        Self { sorted }
    }
    /// The texts in the order of their bytes, and equal ones in declaration
    /// order.
    pub(super) fn sorted(&self) -> &[(String, T)] {
        &self.sorted
    }
    /// Call `found` with the place of each text that `input` starts with and
    /// the offset where the text ends in it, shorter texts first. Returns
    /// the number of bytes compared.
    pub fn walk(&self, input: &[u8], mut found: impl FnMut(T, usize)) -> usize {
        let mut texts = &self.sorted[..];
        // Every one of `texts` has the same first `depth` bytes, which end
        // at `at` in the input.
        let (mut depth, mut at, mut compared) = (0, 0, 0);
        let mut after_colon = false;
        loop {
            // The texts that end here sort before those that go on.
            while let Some(((text, place), rest)) = texts.split_first()
                && text.len() == depth
            {
                found(*place, at);
                compared += 1;
                texts = rest;
            }
            let (Some(first), Some(last)) = (texts.first(), texts.last()) else {
                break;
            };
            let padding = input[at..]
                .iter()
                .take_while(|byte| matches!(byte, b' ' | b'\t'))
                .count();
            let next = input.get(at + padding).copied();
            let byte = if padding > 0 && !after_colon && next != Some(b':') {
                at += padding;
                b' '
            } else {
                let Some(next) = next else { break };
                at += padding + 1;
                next
            };
            compared += padding + 1;
            after_colon = byte == b':';
            let of = |text: &(String, T)| text.0.as_bytes()[depth];
            if of(first) != byte || of(last) != byte {
                compared += 2 * (texts.len().ilog2() as usize + 1);
                let from = texts.partition_point(|text| of(text) < byte);
                let to = texts.partition_point(|text| of(text) <= byte);
                texts = &texts[from..to];
            }
            depth += 1;
        }
        compared
    }
}
impl Pattern {
    /// The literal text before the first capture, as a [`Prefixes`] text:
    /// every item that matches the pattern starts with it. It leaves out a
    /// final blank, which matches nothing before an empty `rest`, and stops
    /// at an escaped space or tab, which matches only itself.
    pub(super) fn leading_text(&self) -> String {
        let mut leading = String::new();
        let mut blank = false;
        for item in &self.items {
            match item {
                PatternItem::Text(text) => {
                    if std::mem::take(&mut blank) {
                        leading.push(' ');
                    }
                    let literal = text.split([' ', '\t']).next().unwrap_or_default();
                    leading.push_str(literal);
                    if literal.len() < text.len() {
                        break;
                    }
                }
                PatternItem::Blank { optional } => blank = !optional,
                PatternItem::Capture { .. } => break,
            }
        }
        leading
    }
}

#[cfg(test)]
mod tests {
    use super::Prefixes;

    /// The texts of `texts` that `input` starts with, by a walk.
    fn walk(texts: &[&str], input: &str) -> Vec<(usize, usize)> {
        let texts = texts.iter().enumerate();
        let prefixes = Prefixes::new(texts.map(|(place, text)| ((*text).to_owned(), place)));
        let mut found = Vec::new();
        prefixes.walk(input.as_bytes(), |place, end| found.push((place, end)));
        found
    }
    #[test]
    fn a_walk_finds_every_text_that_starts_the_input() {
        let texts = ["ab", "", "a", "abc", "b", "ab"];
        assert_eq!(walk(&texts, "abd"), [(1, 0), (2, 1), (0, 2), (5, 2)]);
        assert_eq!(walk(&texts, ""), [(1, 0)]);
        assert_eq!(walk(&texts, "b"), [(1, 0), (4, 1)]);
        assert_eq!(walk(&[], "b"), []);
    }
    #[test]
    fn a_space_matches_padding_and_a_colon_any() {
        let texts = ["a b", "a:", "a", "a:b", "a::b"];
        assert_eq!(walk(&texts, "a \t b"), [(2, 1), (0, 5)]);
        assert_eq!(walk(&texts, "a  : x"), [(2, 1), (1, 4)]);
        assert_eq!(walk(&texts, "a:\tb"), [(2, 1), (1, 2), (3, 4)]);
        assert_eq!(walk(&texts, "a : : b"), [(2, 1), (1, 3), (4, 7)]);
        assert_eq!(walk(&texts, "ab"), [(2, 1)]);
        assert_eq!(walk(&texts, "a "), [(2, 1)]);
        assert_eq!(walk(&["é", "è"], "è"), [(1, 2)]);
    }
}
