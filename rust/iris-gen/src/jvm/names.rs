//! Java and Kotlin identifiers for the names of a spec.
use crate::ViewError;
use crate::view::HandleSpec;
use std::collections::{HashMap, HashSet};

/// The words of a language that identifiers leave free.
#[derive(Debug)]
pub(crate) struct Words {
    pub(crate) keywords: &'static [&'static str],
    /// Whether a handle may not have the name although it is no keyword.
    pub(crate) handle: fn(&str) -> bool,
    /// Whether a variable may not have the name although it is no keyword.
    pub(crate) variable: fn(&str) -> bool,
    /// The simple names of the types that a view names, which its class may
    /// not take.
    pub(crate) types: &'static [&'static str],
}

/// The methods of a builder program, which its blocks' methods leave free.
const PROGRAM_METHODS: &[&str] = &["body", "main", "specBuilder"];

/// `name` in lower camel case, as both languages want it: other
/// characters separate words, each word after the first starts with a capital,
/// and a name that starts with a digit gets `fallback` first.
pub(crate) fn camel_case(name: &str, fallback: &str) -> String {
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
fn handle_name(name: &str, words: &Words) -> String {
    let identifier = camel_case(name, "field");
    if words.keywords.contains(&identifier.as_str()) || (words.handle)(&identifier) {
        identifier + "Field"
    } else {
        identifier
    }
}

/// The name of each handle. Two paths with one name are an error that names
/// both, rather than a suffix that would depend on the order of declaration.
pub(crate) fn handle_names(specs: &[HandleSpec], words: &Words) -> Result<Vec<String>, ViewError> {
    let mut owners: HashMap<String, &HandleSpec> = HashMap::new();
    let mut names = Vec::with_capacity(specs.len());
    for spec in specs {
        let identifier = handle_name(&spec.name, words);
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
pub(crate) struct Identifiers {
    words: &'static Words,
    /// The constants, and the variables with an identifier of their own.
    variables: HashSet<String>,
    methods: HashSet<String>,
    /// The first suffix of each base that is untried.
    suffixes: HashMap<String, usize>,
}

impl Identifiers {
    /// The identifiers of a program whose handles are `handles`.
    pub(crate) fn new(handles: &[String], words: &'static Words) -> Self {
        Self {
            words,
            variables: handles.iter().cloned().collect(),
            methods: PROGRAM_METHODS.iter().map(|&name| name.into()).collect(),
            suffixes: HashMap::new(),
        }
    }

    fn reserved(&self, name: &str) -> bool {
        self.words.keywords.contains(&name) || (self.words.variable)(name)
    }

    /// An identifier for a variable or a constant named `name`, given the
    /// parameters of the lambdas around it.
    pub(crate) fn variable(&mut self, name: &str, fallback: &str, around: &[String]) -> String {
        let base = camel_case(name, fallback);
        let mut identifier = base.clone();
        while self.reserved(&identifier)
            || self.variables.contains(&identifier)
            || around.contains(&identifier)
        {
            identifier = next(&mut self.suffixes, &base);
        }
        self.variables.insert(identifier.clone());
        identifier
    }

    /// An identifier for the method of a block of the field `name`.
    pub(crate) fn method(&mut self, name: &str) -> String {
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
    pub(crate) fn parameter<'a>(
        &self,
        name: &str,
        around: impl Iterator<Item = &'a String> + Clone,
    ) -> String {
        let base = camel_case(name, "x");
        let mut identifier = base.clone();
        let mut suffix = 2;
        while self.reserved(&identifier)
            || self.variables.contains(&identifier)
            || around.clone().any(|other| *other == identifier)
        {
            identifier = format!("{base}{suffix}");
            suffix += 1;
        }
        identifier
    }
}

fn next(suffixes: &mut HashMap<String, usize>, base: &str) -> String {
    let suffix = suffixes.entry(base.to_owned()).or_insert(2);
    let identifier = format!("{base}{suffix}");
    *suffix += 1;
    identifier
}

/// The class or object of a view of the spec read from `origin`: its file name without
/// the extension, in upper camel case. A name that a view's types take gets a
/// number.
pub(crate) fn view_class(origin: &str, words: &Words) -> String {
    let class = upper_camel_case(&file_stem(origin));
    if !words.types.contains(&class.as_str()) {
        return class;
    }
    let mut number = 2;
    while words.types.contains(&format!("{class}{number}").as_str()) {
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
    fn parameters_avoid_constants_and_the_lambdas_around() {
        const WORDS: Words = Words {
            keywords: &["for"],
            handle: |_| false,
            variable: |name| name == "args",
            types: &[],
        };
        let mut identifiers = Identifiers::new(&["n".into()], &WORDS);
        assert_eq!(identifiers.variable("n", "x", &[]), "n2");
        assert_eq!(identifiers.parameter("n", [].iter()), "n3");
        assert_eq!(identifiers.variable("i", "x", &["i".into()]), "i2");
        assert_eq!(identifiers.parameter("j", ["j".into()].iter()), "j2");
        assert_eq!(identifiers.parameter("args", [].iter()), "args2");
        assert_eq!(identifiers.parameter("for", [].iter()), "for2");
        assert_eq!(identifiers.method("jobs"), "jobsBody");
        assert_eq!(identifiers.method("jobs"), "jobsBody2");
    }
}
