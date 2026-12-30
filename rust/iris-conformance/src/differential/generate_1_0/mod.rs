//! The generator of Iris 1.0: a valid reader spec and an input that it reads.
//!
//! `build` writes the text of each construct and at the same time a tree of
//! what the construct consumes; `input` walks the tree to write the input.
//! `expr` writes computed fields and checks over the names in scope, by type
//! alone. It does not evaluate them, so a check can fail and an absent value
//! can be demanded; both are outcomes to compare. The values that direct
//! reading (counts, bounds, conditions and layouts) are kept simple enough
//! for `input` to know them.
//!
//! The generator aims for specs that every reader accepts, and most are. An
//! invalid one is another case to compare, not a failure, so rare
//! interactions of the static rules are left to chance.

mod build;
mod expr;
mod input;

use super::rng::Rng;
use super::{GeneratedCase, Strategy};
use crate::case::Selector;

/// The schema of a value, as far as expressions need it.
#[derive(Clone, Debug, PartialEq)]
enum Type {
    Int,
    Big,
    Float,
    Bool,
    Text,
    Array(Box<Type>),
    Matrix(Box<Type>),
    Record(Fields),
    Variant(Vec<(String, Fields)>),
    Optional(Box<Type>),
}

type Fields = Vec<(String, Type)>;

impl Type {
    fn array(self) -> Self {
        Self::Array(Box::new(self))
    }

    fn optional(self) -> Self {
        match self {
            Self::Optional(_) => self,
            _ => Self::Optional(Box::new(self)),
        }
    }
}

/// What the generator knows about a value beside its type.
#[derive(Clone, Debug, PartialEq)]
enum Note {
    None,
    /// A small int that is not negative, which can count and bound
    Count,
    /// One of these words, which a condition can name
    Words(Vec<String>),
    /// The word of a type declared with `layouts`
    Packing,
    /// An array of this many elements, so that a literal can index it
    Elements(i64),
    /// A computed value, which `input` does not know
    Computed,
}

/// `times * name + plus`, or `plus` alone: an int that `input` can evaluate.
#[derive(Clone, Debug)]
struct Amount {
    name: Option<String>,
    times: i64,
    plus: i64,
}

impl Amount {
    fn constant(plus: i64) -> Self {
        Self {
            name: None,
            times: 0,
            plus,
        }
    }

    fn text(&self) -> String {
        let Some(name) = &self.name else {
            return self.plus.to_string();
        };
        let product = match self.times {
            1 => name.clone(),
            -1 => format!("-{name}"),
            times => format!("{times} * {name}"),
        };
        match self.plus {
            0 => product,
            plus if plus > 0 => format!("{product} + {plus}"),
            plus => format!("{product} - {}", -plus),
        }
    }

    /// The text where the grammar takes an atom.
    fn atom(&self) -> String {
        let text = self.text();
        if text.contains([' ', '-']) {
            format!("({text})")
        } else {
            text
        }
    }
}

/// A test that `input` can evaluate.
#[derive(Clone, Debug)]
struct Condition {
    text: String,
    /// The tests that it joins, one or two
    tests: Vec<Test>,
    /// Whether one true test makes it true
    any: bool,
}

/// A value against a literal: a count, a word, which stands for its position
/// in the vocabulary, the presence of a value or the tag of a variant.
#[derive(Clone, Debug)]
struct Test {
    text: String,
    /// The name that `input` knows the value by. A path before `?` names its
    /// presence, as 0 or 1, and one before `!` the number of its tag.
    name: String,
    operator: &'static str,
    literal: i64,
}

impl Test {
    fn presence(path: &str, present: bool) -> Self {
        let not = if present { "" } else { "!" };
        Self {
            text: format!("{not}present({path})"),
            name: format!("{path}?"),
            operator: "==",
            literal: present.into(),
        }
    }

    fn tag(path: &str, number: i64, same: bool) -> Self {
        let test = format!("{path} is t{number}");
        Self {
            text: if same { test } else { format!("!({test})") },
            name: format!("{path}!"),
            operator: if same { "==" } else { "!=" },
            literal: number,
        }
    }
}

/// The token of a scalar reader.
#[derive(Clone, Debug)]
enum Sample {
    Int {
        low: Option<Amount>,
        /// The bound, and whether it is exclusive
        high: Option<(Amount, bool)>,
        subtract: i64,
    },
    /// One of these words; its position, or its code, is the value
    Coded(Vec<String>, Vec<i64>),
    Any(Vec<String>),
}

/// A reader: its text, its type and what it consumes.
#[derive(Clone, Debug)]
struct Reader {
    text: String,
    ty: Type,
    note: Note,
    action: Action,
    /// Whether it starts a physical line, which a bounded line forbids
    lines: bool,
    /// A literal that it accepts whatever the input, for `default`, with its
    /// value where it directs reading
    default: Option<(String, Option<i64>)>,
}

#[derive(Clone, Debug)]
enum Action {
    Token(Sample),
    /// The rest of the bounded line, or all of it, as one of these texts
    Suffix(Vec<String>),
    Block(Vec<Step>),
    Line(Box<Reader>),
    Pattern(Vec<Piece>),
    Repeat(Count, Option<String>, Box<Reader>),
    Keyed(Amount, i64, String, Vec<Step>),
    Matrix(Amount, Amount, Sample, Rows),
    Choice(Vec<Branch>),
    If(Condition, Box<Reader>, Box<Reader>),
}

#[derive(Clone, Debug)]
enum Count {
    Amount(Amount),
    /// A count token in this range before the elements
    Read(i64, i64),
    /// To the end of the current input
    Open,
    /// Up to a blank line, or also to the end of the file
    Blank(bool),
    Sentinel(String),
}

#[derive(Clone, Debug)]
enum Rows {
    Free,
    Strict,
    Wrapped,
    Layout(String),
}

/// A statement that consumes input or binds a value that directs reading.
#[derive(Clone, Debug)]
enum Step {
    Read(Option<String>, Box<Reader>),
    Set(String, Amount),
    Expect(String),
    Rule(char),
    SkipBlank,
    /// A bare `line { ... }`, whose fields join the enclosing record
    Line(Vec<Step>),
    Pattern(Vec<Piece>),
    Sections(Vec<Arm>, Terminator),
    Instances(Option<Amount>, Vec<Step>),
}

/// A part of a pattern.
#[derive(Clone, Debug)]
enum Piece {
    Text(String),
    Blank,
    /// A colon with a blank after it and, if true, before it
    Colon(bool),
    Capture(Option<String>, Sample),
    /// A final `rest`
    Rest,
}

#[derive(Clone, Debug)]
struct Branch {
    /// The pattern, or nothing for `otherwise`
    pieces: Option<Vec<Piece>>,
    /// Whether the pattern matches a whole line
    line: bool,
    body: Vec<Step>,
}

#[derive(Clone, Debug)]
struct Arm {
    name: Option<String>,
    labels: Vec<String>,
    presence: Presence,
    body: ArmBody,
    /// The names of earlier arms that its text uses
    needs: Vec<String>,
}

#[derive(Clone, Debug)]
enum Presence {
    Once,
    /// The chance in percent that the input has it
    Optional(u64),
    Many,
    Default(Option<i64>),
    When(Condition),
}

#[derive(Clone, Debug)]
enum ArmBody {
    Inline(Reader),
    After(Reader),
    Keyed(Amount, Amount, Reader),
}

#[derive(Clone, Debug)]
enum Terminator {
    Eof,
    Pattern(Vec<Piece>),
}

/// The settings that the input depends on.
#[derive(Clone, Copy, Debug, Default)]
struct Settings {
    comment: bool,
    stop: bool,
    ignore_blank: bool,
    separator: Option<char>,
}

/// A valid case with an input that suits it.
pub(super) fn generate(rng: &mut Rng) -> GeneratedCase {
    let program = build::program(rng);
    let known = program.known;
    let input = input::write(rng, program.settings, &program.steps, known);
    let selector = (program.instances || rng.chance(3))
        .then(|| match rng.below(5) {
            0..=1 => None,
            2..=3 => Some(Selector::Index(rng.between(0, 2))),
            _ => Some(Selector::KeyInt(rng.between(0, 3))),
        })
        .flatten();
    GeneratedCase {
        strategy: Strategy::Generate,
        spec: program.text.into_bytes(),
        input: input.into_bytes(),
        params: program.params,
        libraries: program.libraries,
        selector,
    }
}

/// A reader spec, what it consumes and its arguments.
struct Program {
    text: String,
    steps: Vec<Step>,
    settings: Settings,
    params: Option<String>,
    libraries: Vec<Vec<u8>>,
    /// The values of parameters and library constants
    known: Vec<(String, i64)>,
    instances: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_case_depends_on_the_seed_and_the_index_alone() {
        let case = |index| generate(&mut Rng::for_case(7, index));
        let distinct: BTreeSet<_> = (0..200)
            .map(|index| {
                assert_eq!(case(index), case(index));
                format!("{:?}", case(index))
            })
            .collect();
        assert!(distinct.len() > 190, "{}", distinct.len());
    }

    /// Each construct of the language in at least some of 3000 cases.
    #[test]
    fn generated_specs_cover_the_language() {
        let specs: Vec<String> = (0..3000)
            .map(|index| String::from_utf8(generate(&mut Rng::for_case(1, index)).spec).unwrap())
            .collect();
        for construct in [
            "format ",
            "comment ",
            "stop ",
            "ignore blank lines",
            "separators ",
            "param ",
            "let ",
            "type ",
            "check ",
            " at ",
            "expect ",
            "skip blank lines",
            "line of ",
            "line {",
            "line \"",
            "sections until eof",
            "sections until \"",
            "skip other",
            "optional ",
            "many ",
            "required when ",
            " default ",
            ": after ",
            "\" | \"",
            " keyed ",
            " by ",
            " from ",
            "[until blank]",
            "[until blank or eof]",
            "[until -1]",
            "[until \"",
            "[] ",
            " as i",
            "[0..",
            "matrix[",
            " strict",
            " wrapped",
            " layout ",
            "layouts {",
            "diagonal by rows",
            "upper by columns",
            "choice {",
            "otherwise =>",
            " => ",
            "if ",
            " then ",
            " else ",
            "int subtract ",
            "float",
            "bigint",
            "decimal places ",
            "word",
            "rest",
            "raw",
            "chars",
            "one of ",
            " as indices from ",
            "..<",
            "n..",
            "instances {",
            "instances (",
            " key ",
            "present(",
            "size(",
            "distinct(",
            "sum(",
            "min(",
            "max(",
            "all(",
            "any(",
            " where ",
            "flatten(",
            "floor(",
            "round(",
            "ceil(",
            " is ",
            "&&",
            "||",
            "!(",
            "Lib",
            "iris.max_int",
            "_: ",
            "[0]",
            " % ",
            "\": ",
            ":rest}",
            "required when present(",
            "required when !present(",
            " && present(",
            " || present(",
            "check present(",
            "check !present(",
            "[0].x",
            "check present(rows",
            "[1] is t",
            "= rows",
        ] {
            let count = specs.iter().filter(|spec| spec.contains(construct)).count();
            assert!(count >= 5, "{construct:?} occurs in {count} specs");
        }
    }
}
