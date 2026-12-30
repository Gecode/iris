//! Writes reader specs, one construct at a time, together with the tree of
//! what each construct consumes.

use super::{
    Action, Amount, Arm, ArmBody, Branch, Condition, Count, Fields, Note, Piece, Presence, Program,
    Reader, Rng, Rows, Sample, Settings, Step, Terminator, Test, Type,
};

pub(super) struct Builder<'a> {
    pub(super) rng: &'a mut Rng,
    pub(super) scope: Vec<Binding>,
    /// The named readers in scope; the text of each is its name
    types: Vec<Reader>,
    /// Where the innermost scope starts in `scope`
    frame: usize,
    next: usize,
    settings: Settings,
    /// Whether a false check only rejects an instance
    instance: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Binding {
    pub(super) name: String,
    pub(super) ty: Type,
    note: Note,
}

/// Where a reader stands.
#[derive(Clone, Copy)]
struct Context {
    /// In a bounded line
    line: bool,
    /// At the start of that line
    start: bool,
    /// Before the end of the current input, so that it can read to it
    last: bool,
    depth: u8,
}

impl Context {
    /// The context of a part that other parts can follow.
    fn inner(self) -> Self {
        Self {
            start: false,
            last: false,
            depth: self.depth + 1,
            ..self
        }
    }

    /// The context of the reader of a line.
    fn bounded(self) -> Self {
        Self {
            line: true,
            start: true,
            last: true,
            depth: self.depth + 1,
        }
    }
}

/// The statements of a block.
#[derive(Default)]
struct Body {
    lines: Vec<String>,
    steps: Vec<Step>,
    fields: Fields,
    /// Whether a statement starts a physical line
    starts_lines: bool,
}

impl Body {
    fn text(&self, rng: &mut Rng) -> String {
        let short = self.lines.iter().map(String::len).sum::<usize>() < 50;
        if self.lines.is_empty() {
            "{}".into()
        } else if short && !self.lines.iter().any(|line| line.contains('\n')) && rng.chance(60) {
            format!("{{ {} }}", self.lines.join(", "))
        } else {
            format!("{{\n  {}\n}}", self.lines.join("\n").replace('\n', "\n  "))
        }
    }
}

const WORDS: [&str; 9] = [
    "a",
    "b",
    "xy",
    "7",
    "\u{e9}",
    "x-1",
    "A_b",
    "1.5",
    "\u{1f600}z",
];
const RESTS: [&str; 6] = ["", "a  b", "x", "3 4", " - ", "\"q\" \\ \u{e9}"];
const FLOATS: [&str; 9] = [
    "1.5",
    "-0.0",
    "0",
    "3",
    "0.1",
    "1e-9",
    "2.5E1",
    "5e-324",
    "123456789012345678.5",
];
const BIGS: [&str; 5] = ["3", "0", "18446744073709551616", "007", "-0"];
const PACKINGS: [(&str, &str, i64); 9] = [
    ("FULL", "full", 0),
    ("LR", "lower by rows", 1),
    ("UR", "upper by rows", 1),
    ("LC", "lower by columns", 1),
    ("UC", "upper by columns", 1),
    ("LDR", "lower diagonal by rows", 2),
    ("UDR", "upper diagonal by rows", 2),
    ("LDC", "lower diagonal by columns", 2),
    ("UDC", "upper diagonal by columns", 2),
];

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// A scalar reader.
fn token(text: impl Into<String>, ty: Type, note: Note, sample: Sample) -> Reader {
    Reader {
        text: text.into(),
        ty,
        note,
        action: Action::Token(sample),
        lines: false,
        default: None,
    }
}

fn compound(text: String, ty: Type, lines: bool, action: Action) -> Reader {
    Reader {
        text,
        ty,
        note: Note::None,
        action,
        lines,
        default: None,
    }
}

pub(super) fn program(rng: &mut Rng) -> Program {
    let mut builder = Builder {
        rng,
        scope: Vec::new(),
        types: Vec::new(),
        frame: 0,
        next: 0,
        settings: Settings::default(),
        instance: false,
    };
    let mut lines = builder.settings();
    let (libraries, mut known) = builder.libraries();
    let params = builder.params(&mut lines, &mut known);
    let instances = builder.rng.chance(35);
    let context = Context {
        line: false,
        start: false,
        last: !instances,
        depth: 0,
    };
    let least = if instances { 0 } else { 1 };
    let mut body = builder.body(context, least, false);
    if instances {
        builder.instances(&mut body, context);
    }
    if builder.rng.chance(5) {
        lines.push("# \u{e9} comment".into());
    }
    lines.append(&mut body.lines);
    Program {
        text: lines.join("\n") + "\n",
        steps: body.steps,
        settings: builder.settings,
        params,
        libraries,
        known,
        instances,
    }
}

impl Builder<'_> {
    fn settings(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.rng.chance(3) {
            lines.push("format \"generated\"".into());
        }
        if self.rng.chance(15) {
            self.settings.comment = true;
            lines.push("comment \"#\" \"%%\"".into());
        }
        if self.rng.chance(7) {
            self.settings.stop = true;
            lines.push("stop \"$end\"".into());
        }
        if self.rng.chance(12) {
            self.settings.ignore_blank = true;
            lines.push("ignore blank lines".into());
        }
        if self.rng.chance(10) {
            self.settings.separator = Some(*self.rng.pick(&[',', ';']));
            lines.push("separators \",;\"".into());
        }
        lines
    }

    fn libraries(&mut self) -> (Vec<Vec<u8>>, Vec<(String, i64)>) {
        let mut known = Vec::new();
        if self.rng.chance(20) {
            self.bind("iris.max_int", Type::Int, Note::None);
            self.bind("iris.min_float", Type::Float, Note::None);
        }
        let mut libraries = Vec::new();
        while libraries.len() < 2 && self.rng.chance(20) {
            let name = format!("Lib{}", libraries.len());
            let count = self.rng.between(1, 4);
            libraries.push(
                format!(
                    "library {name}\nlet a = {count}, let b = -5n\nlet x = 1.5\nlet s = \"b\"\n"
                )
                .into_bytes(),
            );
            self.bind(&format!("{name}.a"), Type::Int, Note::Count);
            self.bind(&format!("{name}.b"), Type::Big, Note::None);
            self.bind(&format!("{name}.x"), Type::Float, Note::None);
            self.bind(&format!("{name}.s"), Type::Text, Note::None);
            known.push((format!("{name}.a"), count));
        }
        (libraries, known)
    }

    /// Up to two parameters, and the JSON object of those that get a value.
    fn params(
        &mut self,
        lines: &mut Vec<String>,
        known: &mut Vec<(String, i64)>,
    ) -> Option<String> {
        let mut supplied = serde_json::Map::new();
        for _ in 0..2 {
            if !self.rng.chance(20) {
                continue;
            }
            let reader = self.scalar();
            let excluded = ["subtract", "decimal", "indices", "layouts"];
            let Some((default, mut value)) = reader.default.clone() else {
                continue;
            };
            if excluded.iter().any(|word| reader.text.contains(word)) {
                continue;
            }
            let name = self.fresh();
            let mut line = format!("param {name}: {}", reader.text);
            let has_default = self.rng.chance(60);
            if has_default {
                line += &format!(" = {default}");
            }
            if !has_default || self.rng.chance(50) {
                let mut text = default.trim_matches(['"', 'n']).to_owned();
                if reader.note == Note::Count {
                    value = Some(self.rng.between(1, 3));
                    text = value.unwrap_or_default().to_string();
                }
                supplied.insert(name.clone(), text.into());
            }
            known.extend(value.map(|value| (name.clone(), value)));
            self.bind(&name, reader.ty, reader.note);
            lines.push(line);
        }
        (!supplied.is_empty()).then(|| serde_json::Value::Object(supplied).to_string())
    }

    fn instances(&mut self, body: &mut Body, context: Context) {
        let count = self.rng.chance(40).then(|| self.amount());
        self.instance = true;
        let prefix = self.scope.len();
        let inner = self.body(context.inner(), 1, true);
        // A key is a path of the record: no parameter, constant or `let`.
        let is_field = |path: &str| {
            let root = path.split(['.', '[']).next().unwrap_or_default();
            body.fields
                .iter()
                .chain(&inner.fields)
                .any(|(name, _)| name == root)
        };
        let keys: Vec<String> = self
            .places()
            .into_iter()
            .filter(|(path, ty)| {
                let scalar = match ty {
                    Type::Optional(ty) => ty,
                    ty => ty,
                };
                matches!(scalar, Type::Int | Type::Text) && !path.contains('(') && is_field(path)
            })
            .map(|(path, _)| path)
            .collect();
        self.scope.truncate(prefix);
        let mut line = "instances".to_owned();
        if let Some(count) = &count {
            line += &format!(" {}", count.atom());
        }
        if !keys.is_empty() && self.rng.chance(60) {
            line += &format!(" key {}", self.rng.pick(&keys));
        }
        body.lines.push(format!("{line} {}", inner.text(self.rng)));
        body.steps.push(Step::Instances(count, inner.steps));
    }

    pub(super) fn bind(&mut self, name: &str, ty: Type, note: Note) {
        self.scope.push(Binding {
            name: name.into(),
            ty,
            note,
        });
    }

    /// A name that the innermost scope does not have yet.
    pub(super) fn fresh(&mut self) -> String {
        if self.frame > 0 && self.rng.chance(4) {
            let outer = self.rng.pick(&self.scope[..self.frame]).name.clone();
            if !outer.contains('.') && !self.scope[self.frame..].iter().any(|b| b.name == outer) {
                return outer;
            }
        }
        self.next += 1;
        format!("{}{}", self.rng.pick(&["n", "x", "ys", "rows"]), self.next)
    }

    /// Run `build` in a scope of its own.
    fn framed<T>(&mut self, build: impl FnOnce(&mut Self) -> T) -> T {
        let saved = (self.frame, self.scope.len(), self.types.len());
        self.frame = self.scope.len();
        let built = build(self);
        self.frame = saved.0;
        self.scope.truncate(saved.1);
        self.types.truncate(saved.2);
        built
    }

    /// The bindings that no inner one hides.
    pub(super) fn visible(&self) -> impl Iterator<Item = &Binding> {
        self.scope
            .iter()
            .enumerate()
            .filter_map(|(index, binding)| {
                let hidden = self.scope[index + 1..]
                    .iter()
                    .any(|b| b.name == binding.name);
                (!hidden).then_some(binding)
            })
    }

    fn amount(&mut self) -> Amount {
        let counts: Vec<String> = self
            .visible()
            .filter(|binding| binding.note == Note::Count)
            .map(|binding| binding.name.clone())
            .collect();
        if counts.is_empty() || self.rng.chance(20) {
            return Amount::constant(self.rng.between(0, 3));
        }
        let (times, plus) = match self.rng.below(12) {
            0 => (2, 0),
            1 => (1, 1),
            2 => (1, -1),
            _ => (1, 0),
        };
        Amount {
            name: Some(self.rng.pick(&counts).clone()),
            times,
            plus,
        }
    }

    /// One or two tests of the values in scope and of `late`, which are the
    /// earlier arms of the same sections without a value in every result.
    fn condition(&mut self, late: &[(String, Type)]) -> Option<Condition> {
        let mut tests = Vec::new();
        tests.extend(self.test(late));
        if self.rng.chance(35) {
            tests.extend(self.test(late));
        }
        let any = self.rng.chance(30);
        let texts: Vec<&str> = tests.iter().map(|test| test.text.as_str()).collect();
        let text = texts.join(if any { " || " } else { " && " });
        (!tests.is_empty()).then_some(Condition { text, tests, any })
    }

    fn test(&mut self, late: &[(String, Type)]) -> Option<Test> {
        let mut paths = Vec::new();
        for (name, ty) in late {
            testable(&mut paths, name.clone(), ty, false);
        }
        for binding in self.visible() {
            match binding.note {
                Note::Computed => {}
                Note::Elements(count) => {
                    let Type::Array(element) = &binding.ty else {
                        continue;
                    };
                    for index in 0..count.min(3) {
                        let path = format!("{}[{index}]", binding.name);
                        testable(&mut paths, path, element, false);
                    }
                }
                _ => testable(&mut paths, binding.name.clone(), &binding.ty, false),
            }
        }
        if paths.is_empty() || self.rng.chance(40) {
            return self.scalar_test();
        }
        let same = self.rng.chance(75);
        let (path, tags) = self.rng.pick(&paths).clone();
        Some(if tags == 0 {
            Test::presence(&path, same)
        } else {
            Test::tag(&path, self.rng.between(1, tags), same)
        })
    }

    /// A test of a count or a word in scope.
    fn scalar_test(&mut self) -> Option<Test> {
        let tested: Vec<(String, Note)> = self
            .visible()
            .filter(|binding| matches!(binding.note, Note::Count | Note::Words(_)))
            .map(|binding| (binding.name.clone(), binding.note.clone()))
            .collect();
        if tested.is_empty() {
            return None;
        }
        let (name, note) = self.rng.pick(&tested).clone();
        Some(self.test_of(&name, note))
    }

    /// A test of the count or word `name`.
    fn test_of(&mut self, name: &str, note: Note) -> Test {
        let (operator, literal, text) = if let Note::Words(words) = note {
            let literal = self.rng.below(words.len());
            let operator = *self.rng.pick(&["==", "!="]);
            (operator, literal as i64, format!("\"{}\"", words[literal]))
        } else {
            let literal = self.rng.between(0, 2);
            let operator = *self.rng.pick(&["==", "!=", "<", "<=", ">", ">="]);
            (operator, literal, literal.to_string())
        };
        // The literal can stand on either side.
        let mirrored = match operator {
            "<" => ">",
            "<=" => ">=",
            ">" => "<",
            ">=" => "<=",
            equality => equality,
        };
        Test {
            text: if self.rng.chance(25) {
                format!("{text} {mirrored} {name}")
            } else {
                format!("{name} {operator} {text}")
            },
            name: name.into(),
            operator,
            literal,
        }
    }

    fn int(&mut self) -> Reader {
        let constant = |value| Some(Amount::constant(value));
        let mut default = None;
        let (text, note, low, high, subtract) = match self.rng.below(12) {
            0..=1 => {
                default = Some(("2".to_owned(), Some(2)));
                ("int".to_owned(), Note::None, None, None, 0)
            }
            2..=5 => {
                let low = self.rng.between(0, 1);
                default = Some(("1".to_owned(), Some(1)));
                (format!("{low}.."), Note::Count, constant(low), None, 0)
            }
            6 => {
                let high = self.rng.between(2, 5);
                let exclusive = self.rng.chance(50);
                default = Some(("1".to_owned(), Some(1)));
                let range = if exclusive { "..<" } else { ".." };
                let bound = (Amount::constant(high), exclusive);
                (
                    format!("0{range}{high}"),
                    Note::Count,
                    constant(0),
                    Some(bound),
                    0,
                )
            }
            7..=8 => {
                let mut high = self.amount();
                if high.name.is_none() {
                    high.plus += 2;
                }
                let exclusive = self.rng.chance(50);
                let low = self.rng.between(0, 1);
                let range = if exclusive { "..<" } else { ".." };
                let text = format!("{low}{range}{}", high.text());
                (text, Note::Count, constant(low), Some((high, exclusive)), 0)
            }
            9 => {
                let high = self.amount();
                let low = Amount {
                    times: -high.times,
                    plus: -high.plus,
                    ..high.clone()
                };
                let text = format!("{}..{}", low.text(), high.text());
                (text, Note::None, Some(low), Some((high, false)), 0)
            }
            10 => {
                let text = *self.rng.pick(&["..5", "..iris.max_int", "iris.min_int..5"]);
                (
                    text.to_owned(),
                    Note::None,
                    None,
                    constant(5).map(|high| (high, false)),
                    0,
                )
            }
            _ => {
                if self.rng.chance(50) {
                    ("int subtract 1".to_owned(), Note::None, None, None, 1)
                } else {
                    let high = self.amount();
                    let text = format!("1..{} subtract 1", high.text());
                    (text, Note::Count, constant(1), Some((high, false)), 1)
                }
            }
        };
        let sample = Sample::Int {
            low,
            high,
            subtract,
        };
        Reader {
            default,
            ..token(text, Type::Int, note, sample)
        }
    }

    /// A reader of float, bigint or decimal tokens.
    fn number(&mut self) -> Reader {
        let (text, ty, words, default) = match self.rng.below(8) {
            0..=1 => ("float".to_owned(), Type::Float, owned(&FLOATS), "1.5"),
            2 => {
                let text =
                    *self
                        .rng
                        .pick(&["-0.5..1.5", "0.0..", "-1e9..<1e9", "..iris.max_float"]);
                (
                    text.into(),
                    Type::Float,
                    owned(&["0.5", "0", "1", "1e-1", "0.0"]),
                    "0.5",
                )
            }
            3 => ("bigint".to_owned(), Type::Big, owned(&BIGS), "3n"),
            4 => {
                let text = *self
                    .rng
                    .pick(&["1n..", "1n..<18446744073709551616n", "-3n..99n"]);
                (text.into(), Type::Big, owned(&["3", "1", "+09"]), "3n")
            }
            kind => {
                let places = *self.rng.pick(&[0, 1, 2, 18]);
                let bound = ["", " > 0", " in 0..5000"][kind - 5];
                let words = ["1", "2.0", "1.50", "0.7", "+3"]
                    .into_iter()
                    .map(str::to_owned);
                (
                    format!("decimal places {places}{bound}"),
                    Type::Int,
                    words.collect(),
                    "7",
                )
            }
        };
        Reader {
            default: Some((default.into(), None)),
            ..token(text, ty, Note::None, Sample::Any(words))
        }
    }

    fn vocabulary(&mut self) -> (Vec<String>, String) {
        let count = self.rng.between(1, 4) as usize;
        let first = self.rng.below(WORDS.len());
        let words: Vec<String> = (0..count)
            .map(|index| WORDS[(first + index) % WORDS.len()].to_owned())
            .collect();
        let labels: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
        let text = labels.join(" | ");
        (words, text)
    }

    fn scalar(&mut self) -> Reader {
        let named: Vec<&Reader> = self
            .types
            .iter()
            .filter(|reader| matches!(reader.action, Action::Token(_)))
            .collect();
        if !named.is_empty() && self.rng.chance(20) {
            return (*self.rng.pick(&named)).clone();
        }
        match self.rng.below(20) {
            0..=9 => self.int(),
            10..=13 => self.number(),
            14..=15 => Reader {
                default: Some(("\"w\"".into(), None)),
                ..token("word", Type::Text, Note::None, Sample::Any(owned(&WORDS)))
            },
            16..=17 => {
                let (words, text) = self.vocabulary();
                let codes = (0..words.len() as i64).collect();
                Reader {
                    default: Some((format!("\"{}\"", words[0]), Some(0))),
                    ..token(
                        format!("one of {text}"),
                        Type::Text,
                        Note::Words(words.clone()),
                        Sample::Coded(words, codes),
                    )
                }
            }
            18 => {
                let (words, text) = self.vocabulary();
                let base = self.rng.between(0, 2);
                let codes = (base..base + words.len() as i64).collect();
                let text = format!("one of {text} as indices from {base}");
                token(text, Type::Int, Note::Count, Sample::Coded(words, codes))
            }
            _ => self.packings(),
        }
    }

    /// `layouts { ... }` with one to four of the orders of a packed matrix.
    fn packings(&mut self) -> Reader {
        let first = self.rng.below(PACKINGS.len());
        let chosen: Vec<_> = (0..self.rng.between(1, 4) as usize)
            .map(|index| PACKINGS[(first + 4 * index) % PACKINGS.len()])
            .collect();
        let table: Vec<String> = chosen
            .iter()
            .map(|(word, order, _)| format!("\"{word}\" => {order}"))
            .collect();
        let words = chosen.iter().map(|(word, ..)| (*word).to_owned()).collect();
        let codes = chosen.iter().map(|&(.., code)| code).collect();
        Reader {
            default: Some((format!("\"{}\"", chosen[0].0), Some(chosen[0].2))),
            ..token(
                format!("layouts {{ {} }}", table.join(", ")),
                Type::Text,
                Note::Packing,
                Sample::Coded(words, codes),
            )
        }
    }

    fn reader(&mut self, context: Context) -> Reader {
        if context.line && context.last && self.rng.chance(8) {
            return compound(
                "rest".into(),
                Type::Text,
                false,
                Action::Suffix(owned(&RESTS)),
            );
        }
        if context.line && context.start && self.rng.chance(10) {
            return self.characters();
        }
        if context.depth >= 4 {
            return self.scalar();
        }
        let free = !context.line;
        let inner = context.inner();
        match self.rng.below(100) {
            30..42 => self.counted(inner),
            42..50 if free => self.line(context),
            50..60 if context.last => {
                let element = self.framed(|builder| builder.element(inner));
                Self::repeat("[] ", Count::Open, None, element)
            }
            60..64 if free && !self.settings.ignore_blank => {
                let element = self.framed(|builder| builder.line(inner));
                let (text, eof) = *self
                    .rng
                    .pick(&[("[until blank] ", false), ("[until blank or eof] ", true)]);
                Reader {
                    lines: true,
                    ..Self::repeat(text, Count::Blank(eof), None, element)
                }
            }
            64..68 => self.until_sentinel(),
            68..77 => self.matrix(free),
            77..87 => self.choice(context),
            87..92 => {
                let body = self.framed(|builder| builder.body(inner, 1, false));
                Self::block(body, self.rng)
            }
            92..95 => self.conditional(),
            95..97 if free => self.keyed(inner),
            97..98 if free => {
                let (text, pieces, fields) = self.framed(|builder| builder.pattern(true, false));
                compound(
                    format!("line \"{text}\""),
                    Type::Record(fields),
                    true,
                    Action::Pattern(pieces),
                )
            }
            98.. => {
                let usable = |reader: &&Reader| free || !reader.lines;
                let named: Vec<Reader> = self.types.iter().filter(usable).cloned().collect();
                if named.is_empty() {
                    self.scalar()
                } else {
                    self.rng.pick(&named).clone()
                }
            }
            _ => self.scalar(),
        }
    }

    fn block(body: Body, rng: &mut Rng) -> Reader {
        let text = body.text(rng);
        compound(
            text,
            Type::Record(body.fields),
            body.starts_lines,
            Action::Block(body.steps),
        )
    }

    fn repeat(prefix: &str, count: Count, index: Option<String>, element: Reader) -> Reader {
        compound(
            format!("{prefix}{}", element.text),
            element.ty.clone().array(),
            element.lines,
            Action::Repeat(count, index, Box::new(element)),
        )
    }

    fn line(&mut self, context: Context) -> Reader {
        let inner = self.reader(context.bounded());
        Reader {
            note: inner.note.clone(),
            ..compound(
                format!("line {}", inner.text),
                inner.ty.clone(),
                true,
                Action::Line(Box::new(inner)),
            )
        }
    }

    fn characters(&mut self) -> Reader {
        let rows = owned(&["", "ab", " a.b ", ".", "\u{e9}\t\u{1f600}", "ba.a"]);
        let (text, ty, texts) = match self.rng.below(4) {
            0 => ("raw", Type::Text, rows),
            1 => ("chars", Type::Text.array(), rows),
            2 => (
                "chars \"ab.\"",
                Type::Text.array(),
                owned(&["", "ab", "..b"]),
            ),
            _ => (
                "chars \".ba\" as indices from 1",
                Type::Int.array(),
                owned(&["", "ab", "..b", "b"]),
            ),
        };
        compound(text.into(), ty, false, Action::Suffix(texts))
    }

    fn counted(&mut self, inner: Context) -> Reader {
        if self.rng.chance(30) {
            let low = self.rng.between(0, 1);
            let (text, high) = match self.rng.below(3) {
                0 => (format!("[{low}..] "), 4),
                1 => (format!("[{low}..<4] "), 3),
                _ => (format!("[{low}..3] "), 3),
            };
            let element = self.framed(|builder| builder.reader(inner));
            return Self::repeat(&text, Count::Read(low, high), None, element);
        }
        let amount = self.amount();
        let index = self.rng.chance(20).then(|| self.fresh());
        let prefix = match &index {
            Some(index) => format!("[{} as {index}] ", amount.text()),
            None => format!("[{}] ", amount.text()),
        };
        let element = self.framed(|builder| {
            if let Some(index) = &index {
                builder.bind(index, Type::Int, Note::Count);
            }
            builder.reader(inner)
        });
        let note = match amount.name {
            None => Note::Elements(amount.plus),
            Some(_) => Note::None,
        };
        Reader {
            note,
            ..Self::repeat(&prefix, Count::Amount(amount), index, element)
        }
    }

    /// Two or three records with arms that can be absent, or variants with a
    /// field of two types, and sections whose conditions test them.
    fn elements(&mut self, body: &mut Body, context: Context) {
        let count = self.rng.between(2, 3);
        let element = self.framed(|builder| {
            if builder.rng.chance(50) {
                builder.sparse()
            } else {
                builder.tagged()
            }
        });
        let count_of = Count::Amount(Amount::constant(count));
        let reader = Reader {
            note: Note::Elements(count),
            ..Self::repeat(&format!("[{count}] "), count_of, None, element)
        };
        let ty = reader.ty.clone();
        body.starts_lines |= reader.lines;
        let rows = self.named_field(body, reader);
        let Type::Array(element) = ty else {
            unreachable!("a repetition reads an array");
        };
        for _ in 0..self.rng.below(3) {
            let path = format!("{rows}[{}]", self.rng.between(0, count - 1));
            self.copy(body, path, (*element).clone());
        }
        self.sections(body, context, true);
    }

    /// A computed field that is `path`, or a field of it that every arm has.
    fn copy(&mut self, body: &mut Body, mut path: String, mut ty: Type) {
        if let Type::Record(fields) = &ty
            && !fields.is_empty()
            && self.rng.chance(60)
        {
            let (field, inner) = self.rng.pick(fields).clone();
            path += &format!(".{field}");
            ty = inner;
        }
        let name = self.fresh();
        self.bind(&name, ty.clone(), Note::Computed);
        body.lines.push(format!("{name} = {path}"));
        body.fields.push((name, ty));
    }

    /// A record of one or two optional arms.
    fn sparse(&mut self) -> Reader {
        let mut lines = Vec::new();
        let mut arms = Vec::new();
        let mut fields = Fields::new();
        for _ in 0..self.rng.between(1, 2) {
            self.next += 1;
            let label = format!("s{}", self.next);
            let reader = self.scalar();
            let name = format!("x{}", self.next);
            lines.push(format!("optional {name}: \"{label}\" {}", reader.text));
            fields.push((name.clone(), reader.ty.clone().optional()));
            arms.push(Arm {
                name: Some(name),
                labels: vec![label],
                presence: Presence::Optional(75),
                body: ArmBody::Inline(reader),
                needs: Vec::new(),
            });
        }
        let end = Terminator::Pattern(vec![Piece::Text(".".into())]);
        compound(
            format!(
                "{{\n  sections until \".\" {{\n    {}\n  }}\n}}",
                lines.join("\n    ")
            ),
            Type::Record(fields),
            true,
            Action::Block(vec![Step::Sections(arms, end)]),
        )
    }

    /// A choice between two arms with a field of one name.
    fn tagged(&mut self) -> Reader {
        let name = self.fresh();
        let mut lines = Vec::new();
        let mut arms = Vec::new();
        let mut branches = Vec::new();
        for tag in ["t1", "t2"] {
            let (pattern, pieces, _) = self.pattern(false, true);
            let reader = self.scalar();
            lines.push(format!(
                "  \"{pattern}\" => {tag} {{ {name}: {} }}",
                reader.text
            ));
            arms.push((tag.to_owned(), vec![(name.clone(), reader.ty.clone())]));
            branches.push(Branch {
                pieces: Some(pieces),
                line: false,
                body: vec![Step::Read(Some(name.clone()), Box::new(reader))],
            });
        }
        compound(
            format!("choice {{\n{}\n}}", lines.join("\n")),
            Type::Variant(arms),
            false,
            Action::Choice(branches),
        )
    }

    /// An element of an open repetition or the start of an instance, which
    /// starts with a token or a line whatever the input and consumes some.
    fn element(&mut self, context: Context) -> Reader {
        match self.rng.below(10) {
            0..=2 => self.scalar(),
            3..=5 => {
                let body = self.body(context, 1, true);
                Self::block(body, self.rng)
            }
            6..=7 if !context.line => self.line(context),
            _ => self.choice(context),
        }
    }

    fn until_sentinel(&mut self) -> Reader {
        let (element, sentinel) = match self.rng.below(5) {
            0..=2 => (self.int(), *self.rng.pick(&["0", "-1"])),
            3 => {
                let words = Sample::Any(owned(&WORDS));
                (token("word", Type::Text, Note::None, words), "END")
            }
            _ => {
                let words = Sample::Any(owned(&BIGS));
                (token("bigint", Type::Big, Note::None, words), "-1")
            }
        };
        let literal = match element.ty {
            Type::Text => format!("\"{sentinel}\""),
            Type::Big => format!("{sentinel}n"),
            _ => sentinel.to_owned(),
        };
        let count = Count::Sentinel(sentinel.into());
        Self::repeat(&format!("[until {literal}] "), count, None, element)
    }

    fn matrix(&mut self, free: bool) -> Reader {
        let cell = if self.rng.chance(60) {
            self.int()
        } else {
            self.number()
        };
        let Action::Token(sample) = cell.action else {
            unreachable!("a numeric reader reads a token");
        };
        let packings: Vec<String> = self
            .visible()
            .filter(|binding| binding.note == Note::Packing)
            .map(|binding| binding.name.clone())
            .collect();
        let rows = self.amount();
        let (columns, suffix, kind) = match self.rng.below(8) {
            2..=3 if free => (self.amount(), " strict".to_owned(), Rows::Strict),
            4..=5 if free => (self.amount(), " wrapped".to_owned(), Rows::Wrapped),
            _ if !packings.is_empty() => {
                let packing = self.rng.pick(&packings).clone();
                let suffix = format!(" layout {packing}");
                (rows.clone(), suffix, Rows::Layout(packing))
            }
            _ => (self.amount(), String::new(), Rows::Free),
        };
        let lines = matches!(kind, Rows::Strict | Rows::Wrapped);
        compound(
            format!(
                "matrix[{}, {}] {}{suffix}",
                rows.text(),
                columns.text(),
                cell.text
            ),
            Type::Matrix(Box::new(cell.ty)),
            lines,
            Action::Matrix(rows, columns, sample, kind),
        )
    }

    fn conditional(&mut self) -> Reader {
        let mut arm = self.scalar();
        let Some(condition) = self.condition(&[]) else {
            return arm;
        };
        // An open range runs on into `else`.
        if arm.text.ends_with("..") {
            arm = token("0..9", Type::Int, Note::None, arm_sample(&arm));
        }
        let other = arm.clone();
        let (first, second) = if self.rng.chance(50) {
            (arm, other)
        } else {
            let amount = self.amount();
            let prefix = format!("[{}] ", amount.text());
            (
                Self::repeat("[2] ", Count::Amount(Amount::constant(2)), None, arm),
                Self::repeat(&prefix, Count::Amount(amount), None, other),
            )
        };
        compound(
            format!(
                "if {} then {} else {}",
                condition.text, first.text, second.text
            ),
            first.ty.clone(),
            false,
            Action::If(condition, Box::new(first), Box::new(second)),
        )
    }

    fn keyed(&mut self, inner: Context) -> Reader {
        let amount = self.amount();
        let base = self.rng.between(0, 2);
        self.framed(|builder| {
            let id = builder.fresh();
            builder.bind(&id, Type::Int, Note::Count);
            let context = Context {
                line: true,
                last: true,
                ..inner
            };
            let mut body = builder.body(context, 0, false);
            body.lines.insert(0, format!("{id}: int"));
            body.fields.insert(0, (id.clone(), Type::Int));
            let count = amount.atom();
            let text = format!(
                "keyed {count} by {id} from {base} line {}",
                body.text(builder.rng)
            );
            compound(
                text,
                Type::Record(body.fields).array(),
                true,
                Action::Keyed(amount, base, id, body.steps),
            )
        })
    }

    /// A choice. A scalar field that most arms start with gives the variant
    /// fields that several arms share.
    fn choice(&mut self, context: Context) -> Reader {
        let line = !context.line && self.rng.chance(45);
        let shared = (self.fresh(), self.scalar());
        let count = self.rng.between(1, 4);
        let otherwise = self.rng.chance(40);
        let mut lines = Vec::new();
        let mut branches = Vec::new();
        let mut arms = Vec::new();
        for index in 1..=count {
            let tag = format!("t{index}");
            let last = index == count;
            self.framed(|builder| {
                let mut text = "otherwise".to_owned();
                let mut pieces = None;
                let mut fields = Vec::new();
                if !(last && otherwise) {
                    let (pattern, parts, captures) = builder.pattern(line, !last);
                    text = format!("{}\"{pattern}\"", if line { "line " } else { "" });
                    pieces = Some(parts);
                    fields = captures;
                }
                let mut body = Body::default();
                if builder.rng.chance(60) {
                    let (name, reader) = &shared;
                    builder.bind(name, reader.ty.clone(), reader.note.clone());
                    body.lines.push(format!("{name}: {}", reader.text));
                    body.fields.push((name.clone(), reader.ty.clone()));
                    body.steps
                        .push(Step::Read(Some(name.clone()), Box::new(reader.clone())));
                }
                let least = usize::from(builder.rng.chance(40));
                let inner = Context {
                    last: context.last,
                    ..context.inner()
                };
                // A fallback starts at its item, which it should consume.
                let rest = builder.body(inner, least, pieces.is_none() && body.steps.is_empty());
                body.lines.extend(rest.lines);
                body.steps.extend(rest.steps);
                body.fields.extend(rest.fields);
                lines.push(format!("{text} => {tag} {}", body.text(builder.rng)));
                branches.push(Branch {
                    pieces,
                    line,
                    body: body.steps,
                });
                fields.extend(body.fields);
                arms.push((tag, fields, rest.starts_lines));
            });
        }
        let starts_lines = line || arms.iter().any(|(.., lines)| *lines);
        let arms = arms
            .into_iter()
            .map(|(tag, fields, _)| (tag, fields))
            .collect();
        compound(
            format!(
                "choice {{\n  {}\n}}",
                lines.join("\n").replace('\n', "\n  ")
            ),
            Type::Variant(arms),
            starts_lines,
            Action::Choice(branches),
        )
    }

    /// A pattern of a whole line or of a token, whose captures it binds. With
    /// `literal` it starts with a word that no other pattern has.
    fn pattern(&mut self, line: bool, literal: bool) -> (String, Vec<Piece>, Fields) {
        self.next += 1;
        let word = Piece::Text(format!("w{}", self.next));
        let mut form = self.rng.below(if line { 6 } else { 4 });
        // A terminator needs a literal first word.
        if literal && matches!(form, 3 | 5) {
            form = 1;
        }
        let mut fields = Fields::new();
        let mut capture = |builder: &mut Self| builder.capture(&mut fields);
        let text = |text: &str| Piece::Text(text.into());
        let parts: Vec<(Piece, String)> = match (line, form) {
            (true, 1) => {
                let mut parts = vec![(word, String::new())];
                for _ in 0..self.rng.between(1, 3) {
                    parts.push((Piece::Blank, String::new()));
                    parts.push(capture(self));
                }
                parts
            }
            (true, 2) => vec![
                (word, String::new()),
                (Piece::Colon(self.rng.chance(70)), String::new()),
                capture(self),
            ],
            (true, 3) => vec![capture(self), (Piece::Blank, String::new()), capture(self)],
            (true, 4) => {
                let name = self.fresh();
                self.bind(&name, Type::Text, Note::None);
                let rest = (Piece::Rest, format!("{{{name}:rest}}"));
                fields.push((name, Type::Text));
                vec![(word, String::new()), (Piece::Blank, String::new()), rest]
            }
            (true, 5) => vec![
                (word, String::new()),
                (text("="), String::new()),
                capture(self),
                (text("{"), String::new()),
                capture(self),
            ],
            (false, 1) => vec![
                (word, String::new()),
                (text(":"), String::new()),
                capture(self),
            ],
            (false, 2) if !literal => {
                vec![capture(self), (text("~"), String::new()), capture(self)]
            }
            (false, 3) => vec![capture(self)],
            _ => vec![(word, String::new())],
        };
        let spelled: String = parts
            .iter()
            .map(|(piece, text)| match piece {
                Piece::Text(text) => text.replace('{', "{{"),
                Piece::Blank => " ".into(),
                Piece::Colon(padded) => if *padded { " : " } else { ": " }.into(),
                Piece::Capture(..) | Piece::Rest => text.clone(),
            })
            .collect();
        (
            spelled,
            parts.into_iter().map(|(piece, _)| piece).collect(),
            fields,
        )
    }

    fn capture(&mut self, fields: &mut Fields) -> (Piece, String) {
        let reader = loop {
            let reader = self.scalar();
            let barred = ["\"", "{", "subtract", " > ", " in "];
            if !barred.iter().any(|text| reader.text.contains(text)) {
                break reader;
            }
        };
        let sample = arm_sample(&reader);
        if self.rng.chance(6) {
            return (
                Piece::Capture(None, sample),
                format!("{{_:{}}}", reader.text),
            );
        }
        let name = self.fresh();
        self.bind(&name, reader.ty.clone(), reader.note);
        fields.push((name.clone(), reader.ty));
        let text = format!("{{{name}:{}}}", reader.text);
        (Piece::Capture(Some(name), sample), text)
    }

    /// Statements with at least `least` reads. With `advance` the first reads
    /// a token or a line whatever the input.
    fn body(&mut self, context: Context, least: usize, advance: bool) -> Body {
        let mut body = Body::default();
        let count = least + self.rng.below(if context.depth == 0 { 5 } else { 3 });
        for index in 0..count {
            let context = Context {
                start: context.start && index == 0,
                last: context.last && index + 1 == count,
                ..context
            };
            if advance && index == 0 {
                let reader = if context.line || self.rng.chance(60) {
                    self.scalar()
                } else {
                    self.framed(|builder| builder.line(context))
                };
                self.field(&mut body, reader);
            } else {
                self.reading(&mut body, context);
            }
            while self.rng.chance(30) {
                self.quiet(&mut body, context);
            }
        }
        body
    }

    fn field(&mut self, body: &mut Body, reader: Reader) {
        body.starts_lines |= reader.lines;
        if self.rng.chance(4) {
            body.lines.push(format!("_: {}", reader.text));
            body.steps.push(Step::Read(None, Box::new(reader)));
            return;
        }
        self.named_field(body, reader);
    }

    fn named_field(&mut self, body: &mut Body, reader: Reader) -> String {
        let name = self.fresh();
        self.bind(&name, reader.ty.clone(), reader.note.clone());
        body.lines.push(format!("{name}: {}", reader.text));
        body.fields.push((name.clone(), reader.ty.clone()));
        body.steps
            .push(Step::Read(Some(name.clone()), Box::new(reader)));
        name
    }

    /// A size, a word that names an order, and the packed matrix of both.
    fn packed(&mut self, body: &mut Body) {
        let low = Some(Amount::constant(0));
        let size = Sample::Int {
            low,
            high: None,
            subtract: 0,
        };
        let size = self.named_field(body, token("0..", Type::Int, Note::Count, size));
        let packings = self.packings();
        let packing = self.named_field(body, packings);
        let cell = self.int();
        let Action::Token(sample) = cell.action else {
            unreachable!("a numeric reader reads a token");
        };
        let size = Amount {
            name: Some(size),
            times: 1,
            plus: 0,
        };
        let text = size.text();
        let matrix = compound(
            format!("matrix[{text}, {text}] {} layout {packing}", cell.text),
            Type::Matrix(Box::new(cell.ty)),
            false,
            Action::Matrix(size.clone(), size, sample, Rows::Layout(packing)),
        );
        self.field(body, matrix);
    }

    /// A statement that consumes input.
    fn reading(&mut self, body: &mut Body, context: Context) {
        if self.rng.chance(3) {
            return self.packed(body);
        }
        if !context.line && self.rng.chance(4) {
            return self.elements(body, context);
        }
        let kind = self.rng.below(100);
        if context.line && kind >= 74 || kind < 70 {
            let reader = self.framed(|builder| builder.reader(context));
            return self.field(body, reader);
        }
        if kind < 74 {
            let word = *self.rng.pick(&["p", "cnf", "=", "\u{e9}"]);
            body.lines.push(format!("expect \"{word}\""));
            body.steps.push(Step::Expect(word.into()));
            return;
        }
        body.starts_lines = true;
        match kind {
            74..76 => {
                body.lines.push("line of \"*\"".into());
                body.steps.push(Step::Rule('*'));
            }
            76..79 => {
                body.lines.push("skip blank lines".into());
                body.steps.push(Step::SkipBlank);
            }
            79..84 => {
                let (text, pieces, fields) = self.pattern(true, false);
                body.lines.push(format!("line \"{text}\""));
                body.steps.push(Step::Pattern(pieces));
                body.fields.extend(fields);
            }
            84..89 => {
                let inner = self.body(context.bounded(), 1, false);
                body.lines.push(format!("line {}", inner.text(self.rng)));
                body.steps.push(Step::Line(inner.steps));
                body.fields.extend(inner.fields);
            }
            _ => self.sections(body, context, false),
        }
    }

    /// A statement that consumes nothing.
    fn quiet(&mut self, body: &mut Body, context: Context) {
        match self.rng.below(20) {
            0..=3 => {
                let amount = self.amount();
                let name = self.fresh();
                let known = amount.plus >= 0;
                let note = if known { Note::Count } else { Note::None };
                self.bind(&name, Type::Int, note);
                let field = self.rng.chance(40);
                let prefix = if field { "" } else { "let " };
                body.lines
                    .push(format!("{prefix}{name} = {}", amount.text()));
                body.steps.push(Step::Set(name.clone(), amount));
                if field {
                    body.fields.push((name, Type::Int));
                }
            }
            4..=8 => {
                let (text, ty) = self.computed();
                let name = self.fresh();
                self.bind(&name, ty.clone(), Note::Computed);
                // A record or an array only has aliases.
                let field = self.rng.chance(60);
                let prefix = if field { "" } else { "let " };
                body.lines.push(format!("{prefix}{name} = {text}"));
                if field {
                    body.fields.push((name, ty));
                }
            }
            9..=11 => {
                let reader = if self.rng.chance(60) {
                    self.scalar()
                } else {
                    let inner = Context {
                        line: false,
                        ..context.inner()
                    };
                    self.framed(|builder| builder.reader(inner))
                };
                let name = format!("T{}", self.next);
                self.next += 1;
                body.lines.push(format!("type {name} = {}", reader.text));
                self.types.push(Reader {
                    text: name,
                    ..reader
                });
            }
            _ => {
                let line = self.check();
                body.lines.push(line);
            }
        }
    }

    /// Checks, each of a value that one of `tests` tests, which can decide
    /// conditions one by one or together. What a check demands of an optional
    /// arm makes the input likely to have it or not.
    fn deciding_checks(&mut self, body: &mut Body, tests: &[Test], arms: &mut [Arm]) {
        for test in tests {
            if !self.rng.chance(70) {
                continue;
            }
            let path = test.name.trim_end_matches(['?', '!']);
            let text = if test.name.ends_with('?') {
                let present = self.rng.chance(85);
                for arm in arms.iter_mut() {
                    if let Presence::Optional(chance) = &mut arm.presence
                        && arm.name.as_deref() == Some(path)
                    {
                        *chance = if present { 90 } else { 10 };
                    }
                }
                Test::presence(path, present).text
            } else if test.name.ends_with('!') {
                Test::tag(path, test.literal, true).text
            } else if test.text.contains('"') {
                test.text.clone()
            } else {
                self.count_check(path)
            };
            self.next += 1;
            body.lines.push(format!("check {text} \"c{}\"", self.next));
            if test.name.ends_with('!') {
                self.arm_field(body, path, test.literal);
            }
        }
    }

    /// Now and then a computed field that names a field of the variant at
    /// `path`, whose arm a check has told.
    fn arm_field(&mut self, body: &mut Body, path: &str, number: i64) {
        let root = path.split(['.', '[']).next().unwrap_or_default();
        let mut found = Vec::new();
        for binding in self.visible().filter(|binding| binding.name == root) {
            match &binding.ty {
                Type::Array(element) if path.ends_with(']') => {
                    found.extend(arm_fields(element, number));
                }
                ty if path == root => found.extend(arm_fields(ty, number)),
                _ => {}
            }
        }
        if !found.is_empty() && self.rng.chance(60) {
            let (field, ty) = self.rng.pick(&found).clone();
            self.copy(body, format!("{path}.{field}"), ty);
        }
    }

    /// A test of the count `name`, or two joined.
    fn count_check(&mut self, name: &str) -> String {
        let mut test = self.test_of(name, Note::Count).text;
        if self.rng.chance(20) {
            test = format!("!({test})");
        }
        if self.rng.chance(40) {
            let operator = *self.rng.pick(&["&&", "||"]);
            let other = self.test_of(name, Note::Count).text;
            test = format!("{test} {operator} {other}");
        }
        test
    }

    /// Outside an instance a false check ends the read, so there half of the
    /// checks are only evaluated.
    fn check(&mut self) -> String {
        let mut text = self.boolean(2);
        if !self.instance && self.rng.chance(50) {
            text = format!("{text} || true");
        }
        let paths: Vec<String> = self
            .places()
            .into_iter()
            .map(|(path, _)| path)
            // A check location is no constant of a library.
            .filter(|path| !["(", "iris.", "Lib"].iter().any(|part| path.contains(part)))
            .collect();
        if !paths.is_empty() && self.rng.chance(15) {
            text += &format!(" at {}", self.rng.pick(&paths));
        }
        format!("check {text} \"c{}\"", self.next)
    }

    /// Sections. With `guarded` most arms have a condition.
    fn sections(&mut self, body: &mut Body, context: Context, guarded: bool) {
        let mut lines = Vec::new();
        let mut arms: Vec<Arm> = Vec::new();
        // Later arms can use a field that always has a value; the others
        // come into scope when the sections close.
        let mut late = Fields::new();
        for _ in 0..self.rng.between(1, 5) {
            // Now and then a later arm uses one of the others, which is an
            // error of the first statement with a use.
            if let Some((name, ty)) = late.last().cloned()
                && self.rng.chance(2)
                && self.scope[self.frame..].iter().all(|b| b.name != name)
            {
                self.bind(&name, ty, Note::None);
            }
            self.next += 1;
            let style = *self.rng.pick(&["", ":", " :"]);
            let mut labels = vec![format!("s{}{style}", self.next)];
            if self.rng.chance(12) {
                labels.push(format!("alias {}", self.next));
            }
            let written: Vec<String> = labels.iter().map(|label| format!("\"{label}\"")).collect();
            let written = written.join(" | ");
            let kind = if guarded && self.rng.chance(60) {
                7
            } else {
                self.rng.below(12)
            };
            let bounded = context.bounded();
            let (reader, body) = match kind {
                8..=9 => {
                    let reader = self.framed(|builder| builder.reader(context.inner()));
                    (reader.clone(), ArmBody::After(reader))
                }
                10 => {
                    let (low, high) = (Amount::constant(self.rng.between(0, 1)), self.amount());
                    let payload = self.scalar();
                    (payload.clone(), ArmBody::Keyed(low, high, payload))
                }
                _ if self.rng.chance(25) => {
                    let inner = self.framed(|builder| {
                        let body = builder.body(bounded, 1, false);
                        Self::block(body, builder.rng)
                    });
                    (inner.clone(), ArmBody::Inline(inner))
                }
                _ if self.rng.chance(15) => {
                    let texts = Action::Suffix(owned(&RESTS));
                    let rest = compound("rest".into(), Type::Text, false, texts);
                    (rest.clone(), ArmBody::Inline(rest))
                }
                _ => {
                    let reader = self.scalar();
                    (reader.clone(), ArmBody::Inline(reader))
                }
            };
            let Reader {
                text, ty, default, ..
            } = reader.clone();
            let mut presence = Presence::Once;
            let mut modifier = String::new();
            let mut suffix = String::new();
            let mut ty = ty;
            let condition = (kind == 7 || kind == 9)
                .then(|| self.condition(&late))
                .flatten();
            match (&body, kind) {
                (ArmBody::Keyed(..), _) => {
                    ty = match default {
                        Some((default, _)) if self.rng.chance(50) => {
                            suffix = format!(" default {default}");
                            ty.array()
                        }
                        _ => ty.optional().array(),
                    };
                }
                (_, 3) => {
                    modifier = "optional ".into();
                    presence = Presence::Optional(50);
                    ty = ty.optional();
                }
                (_, 4) => {
                    modifier = "many ".into();
                    presence = Presence::Many;
                    ty = ty.array();
                }
                (_, 5..=6) if default.is_some() => {
                    let (default, value) = default.unwrap_or_default();
                    suffix = format!(" default {default}");
                    presence = Presence::Default(value);
                }
                _ => {
                    if let Some(condition) = condition {
                        modifier = format!("required when {} ", condition.text);
                        presence = Presence::When(condition);
                        ty = ty.optional();
                    }
                }
            }
            let discard = self.rng.chance(3);
            let name = if discard { "_".into() } else { self.fresh() };
            let reads = match &body {
                ArmBody::Inline(_) => format!("{written} {text}"),
                ArmBody::After(_) => format!("after {written}\n  {text}"),
                ArmBody::Keyed(low, high, _) => {
                    format!("{written} keyed {}..{} of {text}", low.text(), high.text())
                }
            };
            let line = format!("{modifier}{name}: {reads}{suffix}");
            let word = |byte: char| !(byte.is_ascii_alphanumeric() || byte == '_');
            let needs = arms
                .iter()
                .filter_map(|arm| arm.name.clone())
                .filter(|name| line.split(word).any(|used| used == name))
                .collect();
            lines.push(line);
            if !discard {
                if matches!(presence, Presence::Once | Presence::Default(_)) {
                    self.bind(&name, ty.clone(), reader.note);
                } else {
                    late.push((name.clone(), ty.clone()));
                }
            }
            arms.push(Arm {
                name: (!discard).then_some(name.clone()),
                labels,
                presence,
                body,
                needs,
            });
            if !discard {
                late.push((name, ty));
            }
        }
        // `late` has each field twice when it is not bound yet.
        let mut fields = Fields::new();
        for (name, ty) in late {
            if fields.iter().all(|(known, _)| *known != name) {
                if self.scope[self.frame..].iter().all(|b| b.name != name) {
                    self.bind(&name, ty.clone(), Note::None);
                }
                fields.push((name, ty));
            }
        }
        body.fields.extend(fields);
        let (until, terminator) = if context.last && self.rng.chance(60) {
            ("eof".to_owned(), Terminator::Eof)
        } else {
            let (text, pieces, captures) = self.pattern(true, true);
            body.fields.extend(captures);
            (format!("\"{text}\""), Terminator::Pattern(pieces))
        };
        let skip = if self.rng.chance(20) {
            " skip other"
        } else {
            ""
        };
        // Most records with a conditional arm check what the conditions test,
        // before or after the sections, which bind the names of the arms.
        let before = self.rng.chance(50);
        let mut tests: Vec<Test> = Vec::new();
        for arm in &arms {
            if let Presence::When(condition) = &arm.presence {
                tests.extend(condition.tests.iter().cloned());
            }
        }
        if before {
            tests.retain(|test| {
                let root = test.name.split(['.', '[', '?', '!']).next();
                arms.iter().all(|arm| arm.name.as_deref() != root)
            });
        }
        tests.truncate(4);
        if !self.rng.chance(80) {
            tests.clear();
        }
        if before {
            self.deciding_checks(body, &tests, &mut arms);
        }
        let arms_text = lines.join("\n").replace('\n', "\n  ");
        body.lines.push(format!(
            "sections until {until}{skip} {{\n  {arms_text}\n}}"
        ));
        if !before {
            self.deciding_checks(body, &tests, &mut arms);
        }
        body.steps.push(Step::Sections(arms, terminator));
    }
}

/// The token that a scalar reader takes.
fn arm_sample(reader: &Reader) -> Sample {
    match &reader.action {
        Action::Token(sample) => sample.clone(),
        _ => unreachable!("a scalar reader reads a token"),
    }
}

/// Add the paths from `path` on whose presence or tag `input` knows, each with
/// the number of its tags, or 0 for a presence. A tag below an `optional`
/// value would demand that value.
fn testable(paths: &mut Vec<(String, i64)>, path: String, ty: &Type, optional: bool) {
    match ty {
        Type::Optional(inner) => {
            paths.push((path.clone(), 0));
            testable(paths, path, inner, true);
        }
        Type::Record(fields) => {
            for (name, field) in fields {
                let path = format!("{path}.{name}");
                if optional && !matches!(field, Type::Optional(_)) {
                    paths.push((path.clone(), 0));
                }
                testable(paths, path, field, optional);
            }
        }
        Type::Variant(arms) if !optional => paths.push((path, arms.len() as i64)),
        _ => {}
    }
}

/// The fields of the arm `number` of the variant `ty`.
fn arm_fields(ty: &Type, number: i64) -> Fields {
    match ty {
        Type::Variant(arms) => arms[number as usize - 1].1.clone(),
        _ => Fields::new(),
    }
}
