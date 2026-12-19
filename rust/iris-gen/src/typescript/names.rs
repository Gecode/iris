//! TypeScript identifiers for the names of a spec.
use std::collections::{HashMap, HashSet};

/// JavaScript's reserved words in strict mode code, the names that strict
/// mode refuses to bind, and the global values that oxlint's
/// `no-shadow-restricted-names` keeps: `undefined`, `NaN`, `Infinity` and
/// `globalThis`. Other globals are free: of them the program uses only
/// `process`, which `PROGRAM_NAMES` holds.
pub(super) const KEYWORDS: &[&str] = &[
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "globalThis",
    "if",
    "implements",
    "import",
    "in",
    "Infinity",
    "instanceof",
    "interface",
    "let",
    "NaN",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// The exports of `gecode-iris/build` and the names a program uses itself.
/// Every export is reserved, used or not, so the identifiers of a spec do
/// not depend on what else it holds. `then` is kept from the objects that
/// functions return, which would look like promises (oxlint's
/// `unicorn/no-thenable`).
const PROGRAM_NAMES: &[&str] = &[
    "Additive",
    "Arm",
    "Arms",
    "BigIntViewOf",
    "Binder",
    "BuildError",
    "BuildErrorKind",
    "BuildOptions",
    "CallSite",
    "Chars",
    "Choice",
    "ComputedShape",
    "Decimal",
    "DiscardArm",
    "Equatable",
    "Expr",
    "ExprOf",
    "ExprType",
    "Expression",
    "Field",
    "Fields",
    "Handle",
    "HandleDepth",
    "HandleValue",
    "Handles",
    "Index",
    "InstanceBlock",
    "Integral",
    "KeyedArm",
    "Literal",
    "Local",
    "Logical",
    "MatrixOf",
    "MatrixReader",
    "Multiplicative",
    "NamedReader",
    "Next",
    "Operable",
    "Operand",
    "Ordered",
    "Out",
    "Over",
    "Packing",
    "Param",
    "Part",
    "Pattern",
    "PatternPart",
    "Presence",
    "Raise",
    "Range",
    "Read",
    "Reader",
    "Scalar",
    "Scope",
    "SectionsOptions",
    "SpecBuilder",
    "Target",
    "Until",
    "ViewOf",
    "b",
    "big",
    "bigint",
    "bigintRange",
    "builder",
    "ceil",
    "chars",
    "charsOf",
    "decimal",
    "discardCapture",
    "distinct",
    "eof",
    "flatten",
    "float",
    "floatLit",
    "floatRange",
    "floor",
    "handles",
    "int",
    "intLit",
    "layouts",
    "library",
    "lit",
    "matrix",
    "max",
    "min",
    "name",
    "oneOf",
    "over",
    "p",
    "pattern",
    "present",
    "process",
    "range",
    "raw",
    "rest",
    "round",
    "size",
    "spec",
    "sum",
    "then",
    "trackCaller",
    "ty",
    "until",
    "word",
];

/// The prefixes of the numbered names that a program makes: the parameters
/// of its functions (`s1` for a scope, `a1` for arms, `c1` for a choice,
/// `i1` for instances and `r1` for a reader), and its constants (`e1` for
/// an expression, `f1` for a filtered domain, `h1` for a handle, `k1` for
/// a reader chain, `o1` for the values a function returns, `p1` for a
/// pattern and `t1` for a value taken apart).
const NUMBERED: &[&str] = &["a", "c", "e", "f", "h", "i", "k", "o", "p", "r", "s", "t"];

/// Whether `name` is one of a program's numbered names, such as `e1`.
fn is_numbered(name: &str) -> bool {
    NUMBERED.iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Whether a builder program may not use `name` for a name of the spec.
fn reserved(name: &str) -> bool {
    KEYWORDS.contains(&name) || PROGRAM_NAMES.contains(&name) || is_numbered(name)
}

/// The widest identifier before any suffix. A longer name stays whole in
/// the string that the builder prints.
const WIDEST_NAME: usize = 24;

/// Gives every name a TypeScript identifier that nothing else has. An Iris
/// name is ASCII `[A-Za-z_][A-Za-z0-9_]*`, which is a JavaScript
/// identifier, so it keeps its spelling unless something else has it.
/// oxlint's `no-shadow` refuses an inner name that hides an outer one, so
/// no two definitions share an identifier, wherever they are.
#[derive(Debug, Default)]
pub(super) struct Identifiers {
    taken: HashSet<String>,
    /// The first suffix of each base that `unused` has not tried.
    next_suffixes: HashMap<String, usize>,
}

impl Identifiers {
    /// An identifier based on `name` that nothing has yet.
    pub(super) fn fresh(&mut self, name: &str) -> String {
        self.unused(shortened(name))
    }

    /// `base`, with the first numeric suffix that leaves it free if
    /// JavaScript or the program reserves it or something has it already.
    /// A numbered name, or a bare prefix of one, takes a `v` first, so no
    /// suffix makes a numbered name and the search ends.
    fn unused(&mut self, base: String) -> String {
        let base = if is_numbered(&base) || NUMBERED.contains(&base.as_str()) {
            format!("{base}v")
        } else {
            base
        };
        if !reserved(&base) && !self.taken.contains(&base) {
            self.taken.insert(base.clone());
            return base;
        }
        let mut number = self.next_suffixes.get(&base).copied().unwrap_or(2);
        let mut candidate = format!("{base}{number}");
        while reserved(&candidate) || self.taken.contains(&candidate) {
            number += 1;
            candidate = format!("{base}{number}");
        }
        self.next_suffixes.insert(base, number + 1);
        self.taken.insert(candidate.clone());
        candidate
    }
}

/// `name` cut to `WIDEST_NAME` characters, which are ASCII, without an
/// underscore at either end.
fn shortened(name: &str) -> String {
    let name = &name[..name.len().min(WIDEST_NAME)];
    match name.trim_matches('_') {
        "" => "u".to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

/// The local name under which a view exports the handle `name`, where it
/// cannot be its own: a reserved word cannot be a `const`, and oxlint's
/// `no-underscore-dangle` refuses one that starts or ends with `_`. A spec's
/// names have no `$`, so the local names stay apart from them and from
/// each other.
pub(super) fn handle_alias(name: &str) -> Option<String> {
    if name.ends_with('_') {
        Some(format!("${name}$"))
    } else if KEYWORDS.contains(&name) || name.starts_with('_') {
        Some(format!("${name}"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_that_cannot_be_constants_take_aliases() {
        assert_eq!(handle_alias("if").as_deref(), Some("$if"));
        assert_eq!(handle_alias("__proto__").as_deref(), Some("$__proto__$"));
        assert_eq!(handle_alias("_n").as_deref(), Some("$_n"));
        assert_eq!(handle_alias("n_").as_deref(), Some("$n_$"));
        assert_eq!(handle_alias("jobs_m"), None);
    }

    #[test]
    fn names_keep_their_spelling() {
        let mut identifiers = Identifiers::default();
        assert_eq!(identifiers.fresh("n_jobs"), "n_jobs");
        assert_eq!(identifiers.fresh("nJobs"), "nJobs");
        assert_eq!(identifiers.fresh("_label"), "label");
        assert_eq!(identifiers.fresh("label"), "label2");
        assert_eq!(identifiers.fresh("__"), "u");
        assert_eq!(identifiers.fresh("N_MAX"), "N_MAX");
    }

    #[test]
    fn reserved_names_get_a_number() {
        let mut identifiers = Identifiers::default();
        assert_eq!(identifiers.fresh("if"), "if2");
        assert_eq!(identifiers.fresh("int"), "int2");
        assert_eq!(identifiers.fresh("intLit"), "intLit2");
        assert_eq!(identifiers.fresh("undefined"), "undefined2");
        assert_eq!(identifiers.fresh("Field"), "Field2");
        assert_eq!(identifiers.fresh("e1"), "e1v");
        assert_eq!(identifiers.fresh("s12"), "s12v");
        assert_eq!(identifiers.fresh("o"), "ov");
        assert_eq!(identifiers.fresh("b"), "b2");
        assert_eq!(identifiers.fresh("x"), "x");
        assert_eq!(identifiers.fresh("x"), "x2");
        assert_eq!(identifiers.fresh(&"v".repeat(40)), "v".repeat(WIDEST_NAME));
    }

    #[test]
    fn suffixes_are_the_first_that_nothing_has() {
        let mut identifiers = Identifiers::default();
        for expected in ["x", "x2", "x3"] {
            assert_eq!(identifiers.fresh("x"), expected);
        }
        assert_eq!(identifiers.fresh("x4"), "x4");
        assert_eq!(identifiers.fresh("x"), "x5");
    }

    #[test]
    fn numbered_names_stay_apart_from_the_spec() {
        for prefix in NUMBERED {
            let mut identifiers = Identifiers::default();
            let own = format!("{prefix}1");
            let names = [
                identifiers.fresh(&format!("{prefix}1")),
                identifiers.fresh(prefix),
                identifiers.fresh(prefix),
            ];
            assert!(!names.contains(&own), "{names:?}");
            assert!(!names.iter().any(|name| reserved(name)), "{names:?}");
        }
    }
}
