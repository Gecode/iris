//! Java identifiers for the names of a spec.
use crate::ViewError;
use crate::view::HandleSpec;
use std::collections::{HashMap, HashSet};

/// Java's keywords and literals. The contextual keywords, such as `record`
/// and `to`, are free as names of variables.
const KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// The names that a view's handles leave free: `spec` and `reader`, which
/// the annotation processor adds beside them, and `java`, which would hide
/// the package of the qualified names in the processor's class. Views and
/// builder programs give a spec the same identifiers.
const VIEW_NAMES: &[&str] = &["java", "reader", "spec"];

/// The simple names of the types that a view names, which its class may not
/// take.
const VIEW_TYPES: &[&str] = &[
    "BigIntField",
    "BigIntMatrixField",
    "BigInteger",
    "BoolField",
    "Boolean",
    "Double",
    "DynField",
    "FloatField",
    "FloatMatrixField",
    "IntField",
    "IntMatrixField",
    "Iris",
    "List",
    "Long",
    "Nullable",
    "RecordField",
    "String",
    "StringField",
    "Value",
    "Values",
];

/// The methods of a builder program, which its blocks' methods leave free.
const PROGRAM_METHODS: &[&str] = &["body", "main", "specBuilder"];

/// `name` in lower camel case, as the Google Java style wants it: other
/// characters separate words, each word after the first starts with a capital,
/// and a name that starts with a digit gets `fallback` first.
pub(super) fn camel_case(name: &str, fallback: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (index, &character) in characters.iter().enumerate() {
        if !character.is_ascii_alphanumeric() {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        if character.is_ascii_uppercase() && index > 0 && !word.is_empty() {
            let previous = characters[index - 1];
            let next_is_lower = characters
                .get(index + 1)
                .is_some_and(char::is_ascii_lowercase);
            let boundary = previous.is_ascii_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_ascii_uppercase() && next_is_lower);
            if boundary {
                words.push(std::mem::take(&mut word));
            }
        }
        word.push(character.to_ascii_lowercase());
    }
    if !word.is_empty() {
        words.push(word);
    }
    let mut text = String::with_capacity(name.len() + fallback.len());
    for (index, word) in words.iter().enumerate() {
        if index == 0 {
            text.push_str(word);
        } else {
            let mut letters = word.chars();
            if let Some(first) = letters.next() {
                text.push(first.to_ascii_uppercase());
                text.extend(letters);
            }
        }
    }
    match text.chars().next() {
        None => fallback.to_owned(),
        Some(first) if first.is_ascii_digit() => format!("{fallback}{text}"),
        Some(_) => text,
    }
}

/// The identifier of the handle of a path that is `name` when joined with
/// `_`: in lower camel case, with `Field` after a name that is reserved.
pub(super) fn handle_name(name: &str) -> String {
    let identifier = camel_case(name, "field");
    if KEYWORDS.contains(&identifier.as_str()) || VIEW_NAMES.contains(&identifier.as_str()) {
        identifier + "Field"
    } else {
        identifier
    }
}

/// The name of each handle. Two paths with one name are an error that names
/// both, rather than a suffix that would depend on the order of declaration.
pub(crate) fn handle_names(specs: &[HandleSpec]) -> Result<Vec<String>, ViewError> {
    let mut owners: HashMap<String, &HandleSpec> = HashMap::new();
    let mut names = Vec::with_capacity(specs.len());
    for spec in specs {
        let identifier = handle_name(&spec.name);
        if let Some(other) = owners.insert(identifier.clone(), spec) {
            return Err(ViewError::HandleName {
                identifier,
                path: spec.path.join("."),
                other: Some(other.path.join(".")),
            });
        }
        names.push(identifier);
    }
    Ok(names)
}

/// The identifiers of a builder program: its constants, and the variables
/// and methods of its blocks. A variable never hides a constant or another
/// variable, except that indices and binders of separate scopes share names.
#[derive(Debug)]
pub(super) struct Identifiers {
    /// The constants, and the variables with an identifier of their own.
    variables: HashSet<String>,
    methods: HashSet<String>,
    /// The first suffix of each base that is untried.
    suffixes: HashMap<String, usize>,
}

impl Identifiers {
    /// The identifiers of a program whose handles are `handles`.
    pub(super) fn new(handles: &[String]) -> Self {
        Self {
            variables: handles.iter().cloned().collect(),
            methods: PROGRAM_METHODS.iter().map(|&name| name.into()).collect(),
            suffixes: HashMap::new(),
        }
    }

    /// An identifier for a variable or a constant named `name`, given the
    /// parameters of the lambdas around it.
    pub(super) fn variable(&mut self, name: &str, fallback: &str, around: &[String]) -> String {
        let base = camel_case(name, fallback);
        let mut identifier = base.clone();
        while reserved(&identifier)
            || self.variables.contains(&identifier)
            || around.contains(&identifier)
        {
            identifier = next(&mut self.suffixes, &base);
        }
        self.variables.insert(identifier.clone());
        identifier
    }

    /// An identifier for the method of a block of the field `name`.
    pub(super) fn method(&mut self, name: &str) -> String {
        let base = camel_case(name, "block") + "Body";
        let mut identifier = base.clone();
        while self.methods.contains(&identifier) {
            identifier = next(&mut self.suffixes, &base);
        }
        self.methods.insert(identifier.clone());
        identifier
    }

    /// An identifier for a lambda's parameter named `name`, given those of
    /// the lambdas around it.
    pub(super) fn parameter<'a>(
        &self,
        name: &str,
        around: impl Iterator<Item = &'a String> + Clone,
    ) -> String {
        let base = camel_case(name, "x");
        let mut identifier = base.clone();
        let mut suffix = 2;
        while reserved(&identifier)
            || self.variables.contains(&identifier)
            || around.clone().any(|other| *other == identifier)
        {
            identifier = format!("{base}{suffix}");
            suffix += 1;
        }
        identifier
    }
}

fn reserved(name: &str) -> bool {
    // `main` has a parameter of its own.
    KEYWORDS.contains(&name) || name == "args"
}

fn next(suffixes: &mut HashMap<String, usize>, base: &str) -> String {
    let suffix = suffixes.entry(base.to_owned()).or_insert(2);
    let identifier = format!("{base}{suffix}");
    *suffix += 1;
    identifier
}

/// The class of a view of the spec read from `origin`: its file name without
/// the extension, in upper camel case. A name that a view's types take gets a
/// number.
pub(super) fn view_class(origin: &str) -> String {
    let class = upper_camel_case(&file_stem(origin));
    if !VIEW_TYPES.contains(&class.as_str()) {
        return class;
    }
    let mut number = 2;
    while VIEW_TYPES.contains(&format!("{class}{number}").as_str()) {
        number += 1;
    }
    format!("{class}{number}")
}

/// The file name of `origin` without its extension. A Windows path separates
/// with `\`, which `Path` sees only on Windows.
fn file_stem(origin: &str) -> String {
    let file = origin.rsplit(['/', '\\']).next().unwrap_or(origin);
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => file.to_owned(),
    }
}

/// `name` in upper camel case, with `Spec` before a name that would start with
/// a digit or be empty.
fn upper_camel_case(name: &str) -> String {
    let lower = camel_case(name, "spec");
    let mut letters = lower.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + letters.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_become_lower_camel_case() {
        for (name, identifier) in [
            ("n_jobs", "nJobs"),
            ("jobs_steps_machine", "jobsStepsMachine"),
            ("nJobs", "nJobs"),
            ("HTTPServer", "httpServer"),
            ("_x_", "x"),
            ("N", "n"),
            ("x2y", "x2y"),
            ("_2", "field2"),
            ("_", "field"),
        ] {
            assert_eq!(camel_case(name, "field"), identifier, "{name}");
        }
    }

    #[test]
    fn reserved_handles_get_a_suffix() {
        assert_eq!(handle_name("int"), "intField");
        assert_eq!(handle_name("spec"), "specField");
        assert_eq!(handle_name("record"), "record");
    }

    #[test]
    fn a_view_class_is_the_file_name() {
        for (origin, class) in [
            ("formats/jobshop/jobshop.iris", "Jobshop"),
            ("C:\\specs\\dimacs-cnf.iris", "DimacsCnf"),
            ("spec", "Spec"),
            ("3d.iris", "Spec3d"),
            ("list.iris", "List2"),
            ("-", "Spec"),
        ] {
            assert_eq!(view_class(origin), class);
        }
    }

    #[test]
    fn parameters_avoid_constants_and_the_lambdas_around() {
        let mut identifiers = Identifiers::new(&["n".into()]);
        assert_eq!(identifiers.variable("n", "x", &[]), "n2");
        assert_eq!(identifiers.parameter("n", [].iter()), "n3");
        assert_eq!(identifiers.variable("i", "x", &["i".into()]), "i2");
        assert_eq!(identifiers.parameter("j", ["j".into()].iter()), "j2");
        assert_eq!(identifiers.method("jobs"), "jobsBody");
        assert_eq!(identifiers.method("jobs"), "jobsBody2");
    }
}
