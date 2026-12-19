//! Python identifiers for the names of a spec.
use std::collections::{HashMap, HashSet};

/// Python keywords in every version from 3.10 on.
const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Python's soft keywords from 3.10 to 3.15. A name may be one, but it reads
/// as the statement, and `_` is the parameter a function ignores.
const SOFT_KEYWORDS: &[&str] = &["_", "case", "lazy", "match", "type"];

/// The names in `builtins` of Python 3.10 and of Python 3.15, which has every
/// name of 3.10, without the dunder names. A name with one of them hides the
/// builtin, and the program uses `print`, `tuple` and `int` itself.
const BUILTINS: &[&str] = &[
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "BaseException",
    "BaseExceptionGroup",
    "BlockingIOError",
    "BrokenPipeError",
    "BufferError",
    "BytesWarning",
    "ChildProcessError",
    "ConnectionAbortedError",
    "ConnectionError",
    "ConnectionRefusedError",
    "ConnectionResetError",
    "DeprecationWarning",
    "EOFError",
    "Ellipsis",
    "EncodingWarning",
    "EnvironmentError",
    "Exception",
    "ExceptionGroup",
    "False",
    "FileExistsError",
    "FileNotFoundError",
    "FloatingPointError",
    "FutureWarning",
    "GeneratorExit",
    "IOError",
    "ImportCycleError",
    "ImportError",
    "ImportWarning",
    "IndentationError",
    "IndexError",
    "InterruptedError",
    "IsADirectoryError",
    "KeyError",
    "KeyboardInterrupt",
    "LookupError",
    "MemoryError",
    "ModuleNotFoundError",
    "NameError",
    "None",
    "NotADirectoryError",
    "NotImplemented",
    "NotImplementedError",
    "OSError",
    "OverflowError",
    "PendingDeprecationWarning",
    "PermissionError",
    "ProcessLookupError",
    "PythonFinalizationError",
    "RecursionError",
    "ReferenceError",
    "ResourceWarning",
    "RuntimeError",
    "RuntimeWarning",
    "StopAsyncIteration",
    "StopIteration",
    "SyntaxError",
    "SyntaxWarning",
    "SystemError",
    "SystemExit",
    "TabError",
    "TimeoutError",
    "True",
    "TypeError",
    "UnboundLocalError",
    "UnicodeDecodeError",
    "UnicodeEncodeError",
    "UnicodeError",
    "UnicodeTranslateError",
    "UnicodeWarning",
    "UserWarning",
    "ValueError",
    "Warning",
    "ZeroDivisionError",
    "_IncompleteInputError",
    "abs",
    "aiter",
    "all",
    "anext",
    "any",
    "ascii",
    "bin",
    "bool",
    "breakpoint",
    "bytearray",
    "bytes",
    "callable",
    "chr",
    "classmethod",
    "compile",
    "complex",
    "copyright",
    "credits",
    "delattr",
    "dict",
    "dir",
    "divmod",
    "enumerate",
    "eval",
    "exec",
    "exit",
    "filter",
    "float",
    "format",
    "frozendict",
    "frozenset",
    "getattr",
    "globals",
    "hasattr",
    "hash",
    "help",
    "hex",
    "id",
    "input",
    "int",
    "isinstance",
    "issubclass",
    "iter",
    "len",
    "license",
    "list",
    "locals",
    "map",
    "max",
    "memoryview",
    "min",
    "next",
    "object",
    "oct",
    "open",
    "ord",
    "pow",
    "print",
    "property",
    "quit",
    "range",
    "repr",
    "reversed",
    "round",
    "sentinel",
    "set",
    "setattr",
    "slice",
    "sorted",
    "staticmethod",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "vars",
    "zip",
];

/// The names that ruff's E741 refuses for a variable, as easily misread.
const AMBIGUOUS: &[&str] = &["I", "O", "l"];

/// The identifier of a handle named `name`: `name` in snake case, with a `_`
/// after a keyword, a soft keyword, a builtin or an ambiguous name, so that
/// the builder's `Handles` and a view module, whose handles are module
/// variables, give it one name. Two names can have one identifier.
pub(super) fn handle_identifier(name: &str) -> String {
    let identifier = snake_case(name, "name");
    if needs_underscore(&identifier) {
        format!("{identifier}_")
    } else {
        identifier
    }
}

fn needs_underscore(name: &str) -> bool {
    KEYWORDS.contains(&name)
        || SOFT_KEYWORDS.contains(&name)
        || BUILTINS.contains(&name)
        || AMBIGUOUS.contains(&name)
        || (name.len() > 4 && name.starts_with("__") && name.ends_with("__"))
}

/// `name` in snake case, as PEP 8 names variables, with no leading digit and
/// only ASCII letters, digits and `_`.
pub(super) fn snake_case(name: &str, fallback: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let mut text = String::with_capacity(name.len() + 2);
    for (index, &character) in characters.iter().enumerate() {
        if !character.is_ascii_alphanumeric() {
            if !text.is_empty() && !text.ends_with('_') {
                text.push('_');
            }
            continue;
        }
        if character.is_ascii_uppercase() && index > 0 {
            let previous = characters[index - 1];
            let next_is_lower = characters
                .get(index + 1)
                .is_some_and(char::is_ascii_lowercase);
            let boundary = previous.is_ascii_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_ascii_uppercase() && next_is_lower);
            if boundary && !text.ends_with('_') {
                text.push('_');
            }
        }
        text.push(character.to_ascii_lowercase());
    }
    let text = text.trim_end_matches('_');
    match text.chars().next() {
        None => fallback.to_owned(),
        Some(first) if first.is_ascii_digit() => format!("{fallback}_{text}"),
        Some(_) => text.to_owned(),
    }
}

/// The widest variable before any suffix. A longer name stays whole in the
/// strings that the builder prints.
const WIDEST_NAME: usize = 24;

/// The prefixes of numbered names that a program makes: temporaries and its
/// functions.
pub(super) const NUMBERED: &[&str] = &["e", "r", "h", "body_", "block_", "read_"];

/// Whether `name` is a numbered program name, such as `e1` or `block_2`.
fn is_numbered(name: &str) -> bool {
    NUMBERED.iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Gives every variable of a program an identifier that nothing else has.
#[derive(Debug, Default)]
pub(super) struct Identifiers {
    taken: HashSet<String>,
    /// The first suffix of each base that `unused` has not tried.
    next_suffixes: HashMap<String, usize>,
}

impl Identifiers {
    /// Keep `name` from every identifier given later.
    pub(super) fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_owned());
    }

    /// A new identifier for `name`, at most [`WIDEST_NAME`] columns before a
    /// suffix: in snake case, with a `_` where Python or the program has the
    /// name, and with a numeric suffix where another variable has it.
    pub(super) fn fresh(&mut self, name: &str) -> String {
        let mut base = snake_case(name, "name");
        if base.len() > WIDEST_NAME {
            base.truncate(WIDEST_NAME);
            let kept = base.trim_end_matches('_').len().max(1);
            base.truncate(kept);
        }
        if needs_underscore(&base) || is_numbered(&base) {
            base.push('_');
        }
        self.unused(base)
    }

    /// The next numbered name with `prefix`, such as `e3`.
    pub(super) fn numbered(&mut self, prefix: &str, number: usize) -> String {
        let name = format!("{prefix}{number}");
        self.taken.insert(name.clone());
        name
    }

    /// `base`, with a numeric suffix if something has it already.
    fn unused(&mut self, base: String) -> String {
        let mut candidate = base.clone();
        let mut number = self.next_suffixes.get(&base).copied().unwrap_or(2);
        while self.taken.contains(&candidate) {
            candidate = format!("{base}_{number}");
            number += 1;
        }
        self.next_suffixes.insert(base, number);
        self.taken.insert(candidate.clone());
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_identifiers_escape_what_python_has() {
        assert_eq!(handle_identifier("jobCount"), "job_count");
        assert_eq!(handle_identifier("if"), "if_");
        assert_eq!(handle_identifier("match"), "match_");
        assert_eq!(handle_identifier("lazy"), "lazy_");
        assert_eq!(handle_identifier("int"), "int_");
        assert_eq!(handle_identifier("l"), "l_");
        assert_eq!(handle_identifier("9a"), "name_9a");
        assert_eq!(handle_identifier("a_b"), "a_b");
    }

    #[test]
    fn fresh_names_are_short_escaped_and_distinct() {
        let mut identifiers = Identifiers::default();
        identifiers.reserve("b");
        assert_eq!(identifiers.fresh("b"), "b_2");
        assert_eq!(identifiers.fresh("x"), "x");
        assert_eq!(identifiers.fresh("x"), "x_2");
        assert_eq!(identifiers.fresh("x_2"), "x_2_2");
        assert_eq!(identifiers.fresh("e1"), "e1_");
        assert_eq!(identifiers.fresh("body_3"), "body_3_");
        assert_eq!(identifiers.fresh("for"), "for_");
        assert_eq!(identifiers.fresh(&"v".repeat(40)), "v".repeat(24));
        assert_eq!(identifiers.numbered("e", 1), "e1");
    }
}
