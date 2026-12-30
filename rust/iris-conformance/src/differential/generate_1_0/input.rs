//! Walks what a reader spec consumes and writes an input for it. Tokens now
//! and then have a value that the reader rejects or a count far beyond the
//! input.

use super::{
    Action, Amount, Arm, ArmBody, Branch, Condition, Count, Piece, Presence, Reader, Rng, Rows,
    Sample, Settings, Step, Terminator, Test,
};

/// The most tokens and lines of an input, after which repetitions end early.
const MOST_ITEMS: usize = 300;
/// The most elements that one repetition writes.
const MOST_ELEMENTS: i64 = 12;

/// Sizes that no input can follow, which must not make a reader loop.
const HUGE: [&str; 3] = ["3000000000", "9007199254740992", "9223372036854775807"];

/// Numbers in place of one that suits its reader.
const FAULTS: [&str; 10] = [
    "-1",
    "0",
    "1000000",
    "9007199254740992",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "1.5",
    "1n",
    "x",
];

struct Writer<'a> {
    rng: &'a mut Rng,
    settings: Settings,
    text: String,
    /// The values that direct reading, innermost last
    known: Vec<(String, i64)>,
    /// Those inside the value read last, by their paths from it
    inside: Vec<(String, i64)>,
    /// Whether the current line has a token or part of a pattern
    partial: bool,
    /// Whether tokens stay on the current line
    bounded: bool,
    /// Whether integers without an upper bound are now and then huge
    huge: bool,
    items: usize,
}

pub(super) fn write(
    rng: &mut Rng,
    settings: Settings,
    steps: &[Step],
    known: Vec<(String, i64)>,
) -> String {
    let huge = rng.chance(8);
    let mut writer = Writer {
        rng,
        settings,
        text: String::new(),
        known,
        inside: Vec::new(),
        partial: false,
        bounded: false,
        huge,
        items: 0,
    };
    writer.steps(steps);
    if writer.settings.stop && writer.rng.chance(60) {
        writer.start_line();
        writer.text.push_str("$end of input\nnot read");
    }
    if writer.partial && writer.rng.chance(80) {
        writer.end_line();
    }
    let mut text = writer.text;
    if rng.chance(6) {
        text = text.replace('\n', "\r\n");
    }
    if rng.chance(4) {
        text.insert(0, '\u{feff}');
    }
    text
}

impl Writer<'_> {
    fn end_line(&mut self) {
        self.text.push('\n');
        self.partial = false;
    }

    /// Finish a line that a token reader left open.
    fn start_line(&mut self) {
        if self.partial {
            self.end_line();
        }
        if self.settings.comment && self.rng.chance(10) {
            self.text.push_str("%% note\n");
        }
        if self.settings.ignore_blank && self.rng.chance(10) {
            self.text.push_str(" \n");
        }
        self.items += 1;
    }

    fn blank(&mut self) -> &'static str {
        if self.rng.chance(90) {
            " "
        } else {
            self.rng.pick::<&str>(&["  ", "\t", " \t "])
        }
    }

    fn token(&mut self, text: &str) {
        self.items += 1;
        if !self.bounded && self.rng.chance(15) {
            self.end_line();
            if self.settings.comment && self.rng.chance(20) {
                self.text.push_str("# note\n");
            }
        } else if self.partial {
            let blank = self.blank();
            self.text.push_str(blank);
            if let Some(separator) = self.settings.separator
                && self.rng.chance(40)
            {
                self.text.push(separator);
            }
        }
        self.text.push_str(text);
        self.partial = true;
    }

    fn known(&self, name: &str) -> Option<i64> {
        let mut known = self.known.iter().rev();
        known
            .find(|(known, _)| known == name)
            .map(|&(_, value)| value)
    }

    fn value(&self, name: &str) -> i64 {
        self.known(name).unwrap_or(0)
    }

    /// Whether no value on `path` is known to be absent.
    fn present(&self, path: &str) -> bool {
        let ends = path.match_indices(['.', '[']).map(|(end, _)| end);
        ends.chain([path.len()])
            .all(|end| self.known(&format!("{}?", &path[..end])) != Some(0))
    }

    fn amount(&self, amount: &Amount) -> i64 {
        let value = amount.name.as_ref().map_or(0, |name| self.value(name));
        value
            .saturating_mul(amount.times)
            .saturating_add(amount.plus)
    }

    fn holds(&self, condition: &Condition) -> bool {
        let mut tests = condition.tests.iter();
        if condition.any {
            tests.any(|test| self.passes(test))
        } else {
            tests.all(|test| self.passes(test))
        }
    }

    fn passes(&self, test: &Test) -> bool {
        let value = match test.name.strip_suffix('?') {
            Some(path) => i64::from(self.present(path)),
            None => self.value(&test.name),
        };
        match test.operator {
            "==" => value == test.literal,
            "!=" => value != test.literal,
            "<" => value < test.literal,
            "<=" => value <= test.literal,
            ">" => value > test.literal,
            _ => value >= test.literal,
        }
    }

    /// How many elements to write for a count, which can be negative or huge.
    fn elements(&self, count: i64) -> i64 {
        if self.items > MOST_ITEMS {
            0
        } else {
            count.min(MOST_ELEMENTS)
        }
    }

    /// The text of a token for `sample`, and its value if it is known.
    fn sample(&mut self, sample: &Sample) -> (String, Option<i64>) {
        match sample {
            Sample::Any(texts) => (self.rng.pick(texts).clone(), None),
            Sample::Coded(words, codes) => {
                if self.rng.chance(1) {
                    return ("nowhere".into(), None);
                }
                let index = self.rng.below(words.len());
                (words[index].clone(), Some(codes[index]))
            }
            Sample::Int {
                low,
                high,
                subtract,
            } => {
                let huge = self.huge && high.is_none() && self.rng.chance(30);
                if huge || self.rng.chance(2) {
                    let faults: &[&str] = if huge { &HUGE } else { &FAULTS };
                    let fault = *self.rng.pick(faults);
                    return (fault.into(), fault.parse().ok());
                }
                let low = low.as_ref().map(|low| self.amount(low));
                let high = high.as_ref().map(|(high, exclusive)| {
                    self.amount(high).saturating_sub(i64::from(*exclusive))
                });
                let (low, high) = match (low, high) {
                    (Some(low), Some(high)) => (low, high.min(low.saturating_add(4))),
                    (Some(low), None) => (low, low.saturating_add(3)),
                    (None, Some(high)) => (high.saturating_sub(4), high),
                    (None, None) => (-2, 5),
                };
                let value = self.rng.between(low, high.max(low));
                let text = match self.rng.below(40) {
                    0 if value >= 0 => format!("+{value}"),
                    1 if value >= 0 => format!("00{value}"),
                    _ => value.to_string(),
                };
                (text, Some(value.saturating_sub(*subtract)))
            }
        }
    }

    fn bind(&mut self, name: Option<&String>, value: Option<i64>) {
        if let (Some(name), Some(value)) = (name, value) {
            self.known.push((name.clone(), value));
        }
    }

    /// Bind what is known of the value read last.
    fn bind_read(&mut self, name: Option<&String>, value: Option<i64>) {
        let inside = std::mem::take(&mut self.inside);
        self.bind(name, value);
        if let Some(name) = name {
            let paths = inside.into_iter();
            self.known
                .extend(paths.map(|(path, value)| (format!("{name}{path}"), value)));
        }
    }

    /// Write in a scope of its own.
    fn scoped(&mut self, write: impl FnOnce(&mut Self)) {
        let known = self.known.len();
        write(self);
        self.known.truncate(known);
    }

    /// Write a record in a scope of its own, whose names are its fields.
    fn record(&mut self, write: impl FnOnce(&mut Self)) {
        let known = self.known.len();
        write(self);
        let fields = self.known.drain(known..);
        self.inside = fields
            .map(|(name, value)| (format!(".{name}"), value))
            .collect();
    }

    /// Write one line.
    fn line(&mut self, write: impl FnOnce(&mut Self)) {
        self.start_line();
        self.bounded = true;
        write(self);
        self.bounded = false;
        self.end_line();
    }

    fn steps(&mut self, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Read(name, reader) => {
                    let value = self.reader(reader);
                    self.bind_read(name.as_ref(), value);
                }
                Step::Set(name, amount) => {
                    let value = self.amount(amount);
                    self.bind(Some(name), Some(value));
                }
                Step::Expect(word) => self.token(word),
                Step::Rule(scalar) => {
                    let count = self.rng.between(1, 4) as usize;
                    let rule = scalar.to_string().repeat(count);
                    self.line(|writer| writer.token(&rule));
                }
                Step::SkipBlank => {
                    self.start_line();
                    for _ in 0..self.rng.below(3) {
                        self.end_line();
                    }
                }
                Step::Line(steps) => self.line(|writer| writer.steps(steps)),
                Step::Pattern(pieces) => self.line(|writer| writer.pattern(pieces)),
                Step::Sections(arms, terminator) => self.sections(arms, terminator),
                Step::Instances(count, body) => {
                    let count = match count {
                        Some(count) => self.amount(count),
                        None => self.rng.between(0, 4),
                    };
                    for _ in 0..self.elements(count) {
                        self.scoped(|writer| writer.steps(body));
                    }
                }
            }
        }
    }

    /// Write what `reader` takes, and return its value if it is known.
    fn reader(&mut self, reader: &Reader) -> Option<i64> {
        let mut value = None;
        self.inside.clear();
        match &reader.action {
            Action::Token(sample) => {
                let (text, known) = self.sample(sample);
                self.token(&text);
                value = known;
            }
            Action::Suffix(texts) => {
                let text = self.rng.pick(texts).clone();
                if self.partial && !text.is_empty() {
                    self.text.push(' ');
                }
                self.text.push_str(&text);
                self.partial = true;
            }
            Action::Block(steps) => self.record(|writer| writer.steps(steps)),
            Action::Line(inner) => self.line(|writer| value = writer.reader(inner)),
            Action::Pattern(pieces) => {
                self.scoped(|writer| writer.line(|writer| writer.pattern(pieces)));
            }
            Action::Repeat(count, index, element) => {
                self.repeat(count, index.as_ref(), element);
            }
            Action::Keyed(count, base, id, steps) => {
                let count = self.elements(self.amount(count)).max(0);
                let mut keys: Vec<i64> = (0..count).map(|index| index + base).collect();
                self.shuffle(&mut keys);
                for key in keys {
                    let key = if self.rng.chance(3) { *base } else { key };
                    self.scoped(|writer| {
                        writer.line(|writer| {
                            writer.token(&key.to_string());
                            writer.bind(Some(id), Some(key));
                            writer.steps(steps);
                        });
                    });
                }
            }
            Action::Matrix(rows, columns, cell, kind) => {
                let (rows, columns) = (self.amount(rows), self.amount(columns));
                self.matrix(rows, columns, cell, kind);
            }
            Action::Choice(branches) => self.choice(branches),
            Action::If(condition, then, other) => {
                let arm = if self.holds(condition) { then } else { other };
                value = self.reader(arm);
            }
        }
        value
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let other = self.rng.below(index + 1);
            items.swap(index, other);
        }
    }

    fn repeat(&mut self, count: &Count, index: Option<&String>, element: &Reader) {
        let length = match count {
            Count::Amount(amount) => self.amount(amount),
            Count::Read(low, high) => {
                let length = self.rng.between(*low, *high);
                self.token(&length.to_string());
                length
            }
            Count::Open | Count::Blank(_) | Count::Sentinel(_) => self.rng.between(0, 4),
        };
        let mut inside = Vec::new();
        for position in 0..self.elements(length) {
            self.scoped(|writer| {
                writer.bind(index, Some(position));
                writer.reader(element);
            });
            let paths = self.inside.drain(..);
            inside.extend(paths.map(|(path, value)| (format!("[{position}]{path}"), value)));
        }
        self.inside = inside;
        match count {
            Count::Blank(eof) if !*eof || self.rng.chance(50) => {
                self.start_line();
                self.end_line();
            }
            Count::Sentinel(sentinel) => self.token(sentinel),
            _ => {}
        }
    }

    fn matrix(&mut self, rows: i64, columns: i64, cell: &Sample, kind: &Rows) {
        let row = |writer: &mut Self, cells: i64| {
            for _ in 0..writer.elements(cells) {
                let (text, _) = writer.sample(cell);
                writer.token(&text);
            }
        };
        match kind {
            Rows::Layout(packing) => {
                let cells = match self.value(packing) {
                    0 => rows.saturating_mul(columns),
                    1 => rows.saturating_mul(rows.saturating_sub(1)) / 2,
                    _ => rows.saturating_mul(rows.saturating_add(1)) / 2,
                };
                row(self, cells);
            }
            Rows::Strict => {
                for _ in 0..self.elements(rows) {
                    self.line(|writer| row(writer, columns));
                }
            }
            Rows::Free | Rows::Wrapped => {
                for _ in 0..self.elements(rows) {
                    if matches!(kind, Rows::Wrapped) && columns > 0 {
                        self.start_line();
                    }
                    row(self, columns);
                }
                // Nothing may follow the last row on its line.
                if matches!(kind, Rows::Wrapped) && self.partial {
                    self.end_line();
                }
            }
        }
    }

    fn choice(&mut self, branches: &[Branch]) {
        let index = self.rng.below(branches.len());
        let branch = &branches[index];
        self.record(|writer| {
            match &branch.pieces {
                Some(pieces) if branch.line => writer.line(|writer| writer.pattern(pieces)),
                Some(pieces) => {
                    // Write the pieces as one token.
                    writer.token("");
                    writer.pattern(pieces);
                }
                None => {}
            }
            writer.steps(&branch.body);
        });
        self.inside.push(("!".into(), index as i64 + 1));
    }

    fn pattern(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            match piece {
                Piece::Text(text) => self.text.push_str(text),
                Piece::Blank => {
                    let blank = self.blank();
                    self.text.push_str(blank);
                }
                Piece::Colon(padded) => {
                    // Whether a blank matches where the pattern has none is
                    // an open question, so do not ask it in every case.
                    let colon = if *padded || self.rng.chance(2) {
                        *self.rng.pick(&[":", ": ", " : "])
                    } else {
                        *self.rng.pick(&[":", ": "])
                    };
                    self.text.push_str(colon);
                }
                Piece::Capture(name, sample) => {
                    let (text, value) = self.sample(sample);
                    self.text.push_str(&text);
                    self.bind(name.as_ref(), value);
                }
                Piece::Rest => {
                    let rest = *self.rng.pick(&["", "a  b", "x \u{e9}"]);
                    self.text.push_str(rest);
                }
            }
            self.partial = true;
        }
    }

    /// Write the arms in an order that their uses of each other allow.
    fn sections(&mut self, arms: &[Arm], terminator: &Terminator) {
        for arm in arms {
            if let Presence::Default(value) = arm.presence {
                self.bind(arm.name.as_ref(), value);
            }
        }
        let mut waiting: Vec<&Arm> = arms.iter().collect();
        while !waiting.is_empty() {
            let ready: Vec<usize> = (0..waiting.len())
                .filter(|&index| {
                    waiting[..index].iter().all(|earlier| {
                        let name = earlier.name.as_ref();
                        name.is_none_or(|name| !waiting[index].needs.contains(name))
                    })
                })
                .collect();
            let index = *self.rng.pick(&ready);
            let arm = waiting.remove(index);
            let times = match (&arm.body, &arm.presence) {
                (_, _) if self.rng.chance(2) => self.rng.between(0, 2),
                (ArmBody::Keyed(..), _) => 1,
                (_, Presence::Once) => 1,
                (_, Presence::Many) => self.rng.between(0, 3),
                (_, Presence::When(condition)) => i64::from(self.holds(condition)),
                (_, Presence::Default(_)) => self.rng.between(0, 1),
                (_, &Presence::Optional(chance)) => i64::from(self.rng.chance(chance)),
            };
            if let (Some(name), Presence::Optional(_) | Presence::When(_)) =
                (&arm.name, &arm.presence)
            {
                self.known.push((format!("{name}?"), times.min(1)));
            }
            for _ in 0..self.elements(times) {
                self.arm(arm);
            }
        }
        if let Terminator::Pattern(pieces) = terminator {
            self.line(|writer| writer.pattern(pieces));
        }
    }

    fn arm(&mut self, arm: &Arm) {
        let label = self.rng.pick(&arm.labels).clone();
        let mut value = None;
        let header = |writer: &mut Self| {
            writer.text.push_str(&label);
            writer.partial = true;
        };
        match &arm.body {
            ArmBody::Inline(reader) => self.line(|writer| {
                header(writer);
                value = writer.reader(reader);
            }),
            ArmBody::After(reader) => {
                self.line(header);
                value = self.reader(reader);
            }
            ArmBody::Keyed(low, high, payload) => {
                let (low, high) = (self.amount(low), self.amount(high));
                let last = high.min(low.saturating_add(4));
                let mut keys: Vec<i64> = (low..=last).filter(|_| self.rng.chance(60)).collect();
                self.shuffle(&mut keys);
                if self.rng.chance(4) {
                    keys.push(*self.rng.pick(&[low, high.saturating_add(1)]));
                }
                for key in keys {
                    self.line(|writer| {
                        header(writer);
                        writer.token(&key.to_string());
                        writer.reader(payload);
                    });
                }
            }
        }
        self.bind_read(arm.name.as_ref(), value);
    }
}
