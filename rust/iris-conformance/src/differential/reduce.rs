//! Greedy reduction of a failing case: drop its libraries, parameters and
//! selector, then delete lines and then tokens of its spec, libraries and
//! input, while the case still fails.

use super::GeneratedCase;
use super::mutate::token_spans;

/// Reduce `case`, keeping each deletion after which `fails` still holds.
/// Whole parts go first, then runs of lines and runs of tokens, which halve
/// from half the lines or tokens of a text down to single ones. `fails` is
/// called at most `budget` times.
pub(super) fn reduce(
    case: &GeneratedCase,
    budget: usize,
    fails: impl FnMut(&GeneratedCase) -> bool,
) -> GeneratedCase {
    let mut search = Search {
        reduced: case.clone(),
        remaining: budget,
        fails,
    };
    search.drop_parts();
    for split in [split_lines, split_tokens] {
        search.shorten(Part::Spec, split);
        for index in 0..search.reduced.libraries.len() {
            search.shorten(Part::Library(index), split);
        }
        search.shorten(Part::Input, split);
    }
    search.reduced
}

struct Search<F> {
    reduced: GeneratedCase,
    remaining: usize,
    fails: F,
}

impl<F: FnMut(&GeneratedCase) -> bool> Search<F> {
    /// Keep `candidate` if it still fails.
    fn accept(&mut self, candidate: GeneratedCase) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        let fails = (self.fails)(&candidate);
        if fails {
            self.reduced = candidate;
        }
        fails
    }

    fn drop_parts(&mut self) {
        for index in (0..self.reduced.libraries.len()).rev() {
            let mut candidate = self.reduced.clone();
            candidate.libraries.remove(index);
            self.accept(candidate);
        }
        if self.reduced.params.is_some() {
            let mut candidate = self.reduced.clone();
            candidate.params = None;
            self.accept(candidate);
        }
        if self.reduced.selector.is_some() {
            let mut candidate = self.reduced.clone();
            candidate.selector = None;
            self.accept(candidate);
        }
    }

    /// Delete runs of the pieces that `split` cuts `part` into.
    fn shorten(&mut self, part: Part, split: fn(&[u8]) -> Vec<Vec<u8>>) {
        let mut pieces = split(part.bytes(&self.reduced));
        let mut run = pieces.len().div_ceil(2).max(1);
        loop {
            let mut start = 0;
            while start < pieces.len() {
                if self.remaining == 0 {
                    return;
                }
                let end = (start + run).min(pieces.len());
                let mut candidate = self.reduced.clone();
                *part.bytes_mut(&mut candidate) =
                    [&pieces[..start], &pieces[end..]].concat().concat();
                if self.accept(candidate) {
                    pieces.drain(start..end);
                } else {
                    start = end;
                }
            }
            if run == 1 {
                break;
            }
            run = run.div_ceil(2);
        }
    }
}

#[derive(Clone, Copy)]
enum Part {
    Spec,
    Library(usize),
    Input,
}

impl Part {
    fn bytes(self, case: &GeneratedCase) -> &[u8] {
        match self {
            Self::Spec => &case.spec,
            Self::Library(index) => &case.libraries[index],
            Self::Input => &case.input,
        }
    }

    fn bytes_mut(self, case: &mut GeneratedCase) -> &mut Vec<u8> {
        match self {
            Self::Spec => &mut case.spec,
            Self::Library(index) => &mut case.libraries[index],
            Self::Input => &mut case.input,
        }
    }
}

/// The lines of `bytes`, each with its LF if it has one.
fn split_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .split_inclusive(|&byte| byte == b'\n')
        .map(<[u8]>::to_vec)
        .collect()
}

/// The names, numbers and operators of `bytes`, each with the spaces after
/// it, and every other character on its own, so that a deletion never cuts a
/// UTF-8 sequence that was whole.
fn split_tokens(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut pieces = Vec::new();
    let mut tokens = token_spans(bytes).into_iter().peekable();
    let mut start = 0;
    while start < bytes.len() {
        let mut end = match tokens.next_if(|&(token, _)| token == start) {
            Some((_, end)) => end,
            None => start + 1,
        };
        while end < bytes.len() && bytes[end] & 0xc0 == 0x80 {
            end += 1;
        }
        while bytes.get(end) == Some(&b' ') {
            end += 1;
        }
        pieces.push(bytes[start..end].to_vec());
        start = end;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::Selector;
    use crate::differential::Strategy;

    fn case(spec: &str, input: &str) -> GeneratedCase {
        GeneratedCase {
            strategy: Strategy::Generate,
            spec: spec.into(),
            input: input.into(),
            params: None,
            libraries: Vec::new(),
            selector: None,
        }
    }

    fn contains(bytes: &[u8], text: &str) -> bool {
        bytes
            .windows(text.len())
            .any(|window| window == text.as_bytes())
    }

    #[test]
    fn keeps_only_what_the_failure_needs() {
        let reduced = reduce(
            &case("a\nb\nx: bad (c)\nc\nd\n", "1\n2\n3\n"),
            500,
            |candidate| contains(&candidate.spec, "bad"),
        );
        assert_eq!(reduced.spec, b"bad ");
        assert!(reduced.input.is_empty());
    }

    #[test]
    fn reduces_libraries_parameters_and_the_selector() {
        let full = GeneratedCase {
            params: Some("{}".into()),
            libraries: vec![b"one\n".to_vec(), b"two\nlet x = 3\n".to_vec()],
            selector: Some(Selector::Index(1)),
            ..case("a\n", "1 2 3\n")
        };
        let reduced = reduce(&full, 500, |candidate| {
            candidate.selector.is_some()
                && candidate
                    .libraries
                    .iter()
                    .any(|library| contains(library, "x"))
                && contains(&candidate.input, "2")
        });
        assert_eq!(reduced.libraries, [b"x ".to_vec()]);
        assert_eq!(reduced.params, None);
        assert_eq!(reduced.selector, full.selector);
        assert_eq!(reduced.input, b"2 ");
        assert!(reduced.spec.is_empty());
    }

    #[test]
    fn tokens_rebuild_the_text_and_keep_characters_whole() {
        for text in ["x: -3..<n  +1e-3\r\n é\u{3000}\"é1\"\n", "", " 9é"] {
            let pieces = split_tokens(text.as_bytes());
            assert_eq!(pieces.concat(), text.as_bytes());
            for piece in pieces {
                assert!(std::str::from_utf8(&piece).is_ok(), "{piece:?}");
            }
        }
        assert_eq!(split_tokens(b"\xff\x80\x801").concat(), b"\xff\x80\x801");
    }

    #[test]
    fn stops_at_the_budget() {
        let mut calls = 0;
        reduce(&case("a\nb\nc\nd\n", ""), 3, |_| {
            calls += 1;
            false
        });
        assert_eq!(calls, 3);
    }
}
