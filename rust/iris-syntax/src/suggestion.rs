//! The "did you mean" suggestion for a name that a reader spec misspelled.
//!
//! A suggestion costs little whatever the spec: [`closest_name`] reads at most
//! [`SUGGESTION_CANDIDATES`] + 1 candidates, and names longer than
//! [`SUGGESTED_BYTES`] get none, so it does at most a constant amount of work.

/// The longest name, in bytes, that gets a suggestion, and the longest
/// candidate suggested.
const SUGGESTED_BYTES: usize = 64;
/// The most candidates [`closest_name`] chooses among. With more, it suggests
/// nothing.
pub const SUGGESTION_CANDIDATES: usize = 1024;

/// The candidate closest to `name`, when one is close enough to be a likely
/// misspelling of it and none is `name` itself.
///
/// Close enough means at most one edit for every three bytes of `name`, and at
/// least one edit, where an edit inserts, deletes or replaces a byte or swaps
/// two adjacent bytes. Among equally close candidates the one that sorts first
/// wins.
///
/// When `candidates` holds more than [`SUGGESTION_CANDIDATES`] names, there is
/// no suggestion, and the function stops reading `candidates` at the first
/// candidate past that limit. Together with the tie rule this makes the result
/// independent of the order of `candidates`.
pub fn closest_name<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    if name.is_empty() || name.len() > SUGGESTED_BYTES {
        return None;
    }
    let allowed = (name.len() / 3).max(1);
    let mut best: Option<(usize, &str)> = None;
    for (read, candidate) in candidates.into_iter().enumerate() {
        if read == SUGGESTION_CANDIDATES || candidate == name {
            return None;
        }
        if candidate.len() > SUGGESTED_BYTES || candidate.len().abs_diff(name.len()) > allowed {
            continue;
        }
        let distance = edit_distance(name.as_bytes(), candidate.as_bytes());
        if distance <= allowed && best.is_none_or(|best| (distance, candidate) < best) {
            best = Some((distance, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

/// The optimal string alignment distance between `a` and `b`: the fewest
/// insertions, deletions, replacements and swaps of adjacent bytes that turn
/// `a` into `b`, editing no substring twice.
fn edit_distance(a: &[u8], b: &[u8]) -> usize {
    // Three rows of the distance table: before the previous, previous, current.
    let mut before: Vec<usize> = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let replace = usize::from(a[i - 1] != b[j - 1]);
            current[j] = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + replace);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                current[j] = current[j].min(before[j - 2] + 1);
            }
        }
        std::mem::swap(&mut before, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::{SUGGESTION_CANDIDATES, closest_name, edit_distance};

    #[test]
    fn distance_counts_swaps_as_one_edit() {
        assert_eq!(edit_distance(b"cuont", b"count"), 1);
        assert_eq!(edit_distance(b"wrd", b"word"), 1);
        assert_eq!(edit_distance(b"", b"abc"), 3);
        assert_eq!(edit_distance(b"kitten", b"sitting"), 3);
    }

    #[test]
    fn suggests_the_closest_candidate_within_reach() {
        let types = ["int", "float", "num", "word", "rest"];
        assert_eq!(closest_name("wrd", types), Some("word"));
        assert_eq!(closest_name("flaot", types), Some("float"));
        assert_eq!(closest_name("integer", types), None);
        assert_eq!(closest_name("int", types), None);
        assert_eq!(closest_name("", types), None);
    }

    #[test]
    fn ties_go_to_the_first_in_sorted_order() {
        assert_eq!(closest_name("ab", ["ac", "aa"]), Some("aa"));
        assert_eq!(closest_name("ab", ["aa", "ac"]), Some("aa"));
    }

    #[test]
    fn the_answer_does_not_depend_on_candidate_order() {
        let mut candidates: Vec<String> = (3..SUGGESTION_CANDIDATES)
            .map(|i| format!("{i:04}"))
            .collect();
        candidates.extend(["aaabd", "aaabc", "aaacb"].map(String::from));
        // A fixed linear congruential sequence gives a reproducible shuffle.
        let mut state: u64 = 1;
        for _ in 0..20 {
            for i in (1..candidates.len()).rev() {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                candidates.swap(i, (state >> 33) as usize % (i + 1));
            }
            let suggestion = closest_name("aaab", candidates.iter().map(String::as_str));
            assert_eq!(suggestion, Some("aaabc"));
        }
    }

    #[test]
    fn more_candidates_than_the_limit_give_no_suggestion() {
        let mut candidates = vec!["abd"; SUGGESTION_CANDIDATES];
        assert_eq!(closest_name("abc", candidates.iter().copied()), Some("abd"));
        candidates.push("abd");
        assert_eq!(closest_name("abc", candidates.iter().copied()), None);
    }

    #[test]
    fn reading_stops_at_the_first_candidate_past_the_limit() {
        let mut read = 0;
        let candidates = std::iter::repeat_n("abd", 1_000_000).inspect(|_| read += 1);
        assert_eq!(closest_name("abc", candidates), None);
        assert_eq!(read, SUGGESTION_CANDIDATES + 1);
    }

    #[test]
    fn the_name_itself_rules_out_a_suggestion() {
        assert_eq!(closest_name("abc", ["abd", "abc"]), None);
    }

    #[test]
    fn long_names_get_no_suggestion() {
        let long = "x".repeat(65);
        let close = format!("{long}y");
        assert_eq!(closest_name(&long, [close.as_str()]), None);
    }
}
