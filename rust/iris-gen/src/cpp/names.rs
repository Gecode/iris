//! C++ identifiers for the names of a spec.
use crate::ViewError;
use crate::view::HandleSpec;
use std::collections::{HashMap, HashSet};

/// C++ keywords, alternative tokens and the identifiers with a special
/// meaning, as of C++26.
const KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "class",
    "compl",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "contract_assert",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "final",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "import",
    "inline",
    "int",
    "long",
    "module",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "override",
    "post",
    "pre",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
];

/// Macros of the C and POSIX headers and of compilers, which no identifier
/// may spell.
const MACROS: &[&str] = &[
    "assert", "errno", "linux", "major", "makedev", "minor", "offsetof", "setjmp", "stderr",
    "stdin", "stdout", "unix", "va_arg", "va_copy", "va_end", "va_start",
];

/// Namespaces that a view's declarations name after the handles: a handle
/// called `iris` would hide the namespace of the next handle's type.
const NAMESPACES: &[&str] = &["iris", "std"];

/// The functions of `iris::build`, which `using namespace` brings into a
/// builder program, and which no variable may hide.
pub(super) const API: &[&str] = &[
    "at",
    "big",
    "bigint",
    "bigint_range",
    "ceil",
    "chars",
    "chars_of",
    "decimal",
    "discard_capture",
    "distinct",
    "dynamic",
    "dynamic_depth",
    "eof",
    "expr",
    "flatten",
    "float_",
    "float_range",
    "floor",
    "get",
    "int_",
    "is",
    "layouts",
    "library",
    "lit",
    "matrix",
    "max",
    "member",
    "min",
    "name",
    "one_of",
    "over",
    "pattern",
    "present",
    "range",
    "raw",
    "rest",
    "round",
    "size",
    "sum",
    "ty",
    "until",
    "word",
];

/// The names of a builder program itself.
pub(super) const OWN: &[&str] = &["b", "builder", "handles", "main", "error", "detail"];

/// The suffix of a handle whose name C++ or a header keeps.
const KEPT_SUFFIX: &str = "_field";

/// The widest identifier of a handle; a wider one keeps its start and ends
/// in `_` and eight hex digits of a hash of the whole, so that it depends on
/// no other handle.
const WIDEST_HANDLE: usize = 40;
/// The columns of a handle's identifier that the hash replaces.
const HASHED_TAIL: usize = 9;
/// The widest identifier of a local variable before any suffix.
const WIDEST_VARIABLE: usize = 24;

/// `name` in lower snake case, as clang-tidy's `lower_case` wants it: other
/// characters become one `_`, and a name that starts with a digit gets
/// `fallback` first. No identifier has `__` or a leading or trailing `_`.
fn snake_case(name: &str, fallback: &str) -> String {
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

/// The identifier of a handle named `name`: `name` in snake case, with
/// [`KEPT_SUFFIX`] where C++, a macro or a view keeps that name, and with a
/// hashed tail where it is wider than [`WIDEST_HANDLE`]. Two names can have
/// one identifier.
fn handle_identifier(name: &str) -> String {
    let identifier = snake_case(name, "name");
    if identifier.len() > WIDEST_HANDLE {
        // FNV-1a: stable across platforms and releases.
        let hash = identifier.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        let start = identifier[..WIDEST_HANDLE - HASHED_TAIL].trim_end_matches('_');
        format!("{start}_{hash:08x}")
    } else if [KEYWORDS, MACROS, NAMESPACES]
        .iter()
        .any(|kept| kept.contains(&identifier.as_str()))
    {
        format!("{identifier}{KEPT_SUFFIX}")
    } else {
        identifier
    }
}

/// The identifier of each handle, which the builder's `Handles` and a view
/// share. Two paths with one identifier are an error that names both,
/// rather than a suffix that would depend on the order of declaration.
pub(crate) fn handle_names(specs: &[HandleSpec]) -> Result<Vec<String>, ViewError> {
    let mut owners: HashMap<String, &HandleSpec> = HashMap::new();
    let mut identifiers = Vec::with_capacity(specs.len());
    for spec in specs {
        let identifier = handle_identifier(&spec.name);
        if let Some(other) = owners.get(&identifier) {
            return Err(ViewError::HandleName {
                identifier,
                path: spec.path.join("."),
                other: Some(other.path.join(".")),
            });
        }
        owners.insert(identifier.clone(), spec);
        identifiers.push(identifier);
    }
    Ok(identifiers)
}

/// The namespace of a view of a spec read from `origin`: its file name
/// without the extension, as an identifier, or `spec`.
pub(super) fn namespace(origin: &str) -> String {
    // A Windows path separates with `\`, which `Path` sees only on Windows.
    let file = origin.rsplit(['/', '\\']).next().unwrap_or(origin);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let identifier = snake_case(stem, "spec");
    let kept = [KEYWORDS, MACROS, NAMESPACES]
        .iter()
        .any(|kept| kept.contains(&identifier.as_str()));
    if stem.is_empty() || origin == "-" {
        "spec".into()
    } else if kept {
        format!("{identifier}_view")
    } else {
        identifier
    }
}

/// Gives every name of a builder program a C++ identifier that nothing else
/// has.
#[derive(Debug, Default)]
pub(super) struct Identifiers {
    taken: HashSet<String>,
    /// The first suffix of each base that `unused` has not tried. Nothing
    /// leaves `taken`, so a suffix it rejected once stays rejected.
    next_suffixes: HashMap<String, usize>,
}

impl Identifiers {
    /// Identifiers that keep clear of C++, the headers, `iris::build` and
    /// the program's own names.
    pub(super) fn new() -> Self {
        let mut identifiers = Self::default();
        for name in KEYWORDS
            .iter()
            .chain(MACROS)
            .chain(NAMESPACES)
            .chain(API)
            .chain(OWN)
        {
            identifiers.taken.insert((*name).to_owned());
        }
        identifiers
    }

    /// A new identifier for `name`, whatever was given before.
    pub(super) fn fresh(&mut self, name: &str) -> String {
        let mut base = snake_case(name, "name");
        base.truncate(WIDEST_VARIABLE);
        base.truncate(base.trim_end_matches('_').len());
        self.unused(base)
    }

    /// `base`, with the first numeric suffix that leaves it free if
    /// something has it already.
    fn unused(&mut self, base: String) -> String {
        if !self.taken.contains(&base) {
            self.taken.insert(base.clone());
            return base;
        }
        let mut number = self.next_suffixes.get(&base).copied().unwrap_or(2);
        let mut candidate = format!("{base}_{number}");
        while self.taken.contains(&candidate) {
            number += 1;
            candidate = format!("{base}_{number}");
        }
        self.next_suffixes.insert(base, number + 1);
        self.taken.insert(candidate.clone());
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_keep_clear_of_keywords_without_numbers() {
        assert_eq!(handle_identifier("int"), "int_field");
        assert_eq!(handle_identifier("iris"), "iris_field");
        assert_eq!(handle_identifier("assert"), "assert_field");
        assert_eq!(handle_identifier("jobsSteps"), "jobs_steps");
        let long = handle_identifier(&"n".repeat(60));
        assert!(long.len() <= WIDEST_HANDLE, "{long}");
    }

    #[test]
    fn variables_keep_clear_of_the_api() {
        let mut identifiers = Identifiers::new();
        assert_eq!(identifiers.fresh("sum"), "sum_2");
        assert_eq!(identifiers.fresh("sum"), "sum_3");
        assert_eq!(identifiers.fresh("x"), "x");
        assert_eq!(identifiers.fresh("x"), "x_2");
        assert_eq!(identifiers.fresh("int"), "int_2");
    }

    #[test]
    fn a_view_is_named_after_its_file() {
        assert_eq!(namespace("formats/dimacs-cnf.iris"), "dimacs_cnf");
        assert_eq!(namespace(r"C:\specs\JobShop.iris"), "job_shop");
        assert_eq!(namespace("-"), "spec");
        assert_eq!(namespace("int.iris"), "int_view");
    }
}
