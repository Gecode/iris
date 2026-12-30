//! The layout engine of google-java-format, which ktfmt uses too.
//!
//! A formatted program is a sequence of tokens with levels and breaks. A
//! level that fits what is left of its line stays on it; otherwise its own
//! breaks take effect, all of them or, where a list of short items is filled,
//! those that must. The backends open the levels and make the breaks that
//! their formatter gives each construct.
use std::collections::{HashMap, HashSet};

/// The line width of both formatters.
pub(crate) const LINE_WIDTH: usize = 100;
/// The indentation of a continued line, in both.
pub(crate) const CONTINUATION: isize = 4;
/// The width of a forced break: more than any line has.
pub(crate) const FORCED: usize = 1 << 20;

/// How a break behaves in a level that is broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// All of a level's breaks take effect.
    Unified,
    /// The breaks that must take effect.
    Fill,
    Forced,
}

/// A break whose effect decides later indentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Tag(usize);

/// Columns to the right of the enclosing level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Indent {
    By(isize),
    /// The first where the break with the tag took effect, else the second.
    If(Tag, isize, isize),
}

impl From<isize> for Indent {
    fn from(columns: isize) -> Self {
        Self::By(columns)
    }
}

#[derive(Debug)]
struct Break {
    mode: Mode,
    /// The text where the break has no effect.
    flat: &'static str,
    indent: Indent,
    tag: Option<Tag>,
}

/// google-java-format's `Doc`.
#[derive(Debug)]
enum Doc {
    Token(String),
    Break(Break),
    Level(Level),
    /// A place whose line the layout tells.
    Mark(usize),
}

#[derive(Debug)]
struct Level {
    indent: Indent,
    /// Whether it is indented once more where the level before it broke.
    hangs: bool,
    docs: Vec<Doc>,
    width: usize,
}

impl Level {
    fn new(indent: Indent, hangs: bool) -> Self {
        Self {
            indent,
            hangs,
            docs: Vec::new(),
            width: 0,
        }
    }

    fn push(&mut self, doc: Doc) {
        self.width = (self.width + doc.width()).min(FORCED);
        self.docs.push(doc);
    }
}

impl Doc {
    fn width(&self) -> usize {
        match self {
            Self::Token(text) => text.len(),
            Self::Break(line_break) if line_break.mode == Mode::Forced => FORCED,
            Self::Break(line_break) => line_break.flat.len(),
            Self::Level(level) => level.width,
            Self::Mark(_) => 0,
        }
    }
}

/// Builds a document and writes it.
pub(crate) struct Document {
    /// The open levels.
    levels: Vec<Level>,
    /// The level that tokens go to: the open one that the last break is in,
    /// so that what follows a level counts towards the width around it.
    /// A level that closed since is the last document of the one it is in.
    append: usize,
    /// How many of the levels at `append` and below have closed since.
    closed: usize,
    tags: usize,
}

impl Document {
    pub(crate) fn new() -> Self {
        Self {
            levels: vec![Level::new(Indent::By(0), false)],
            append: 0,
            closed: 0,
            tags: 0,
        }
    }

    /// A tag for a break.
    pub(crate) fn tag(&mut self) -> Tag {
        self.tags += 1;
        Tag(self.tags)
    }

    pub(crate) fn open(&mut self, indent: impl Into<Indent>) {
        self.levels.push(Level::new(indent.into(), false));
    }

    /// Open a level that is indented once more where the level before it
    /// broke.
    pub(crate) fn open_hanging(&mut self, indent: isize) {
        self.levels.push(Level::new(indent.into(), true));
    }

    pub(crate) fn close(&mut self) {
        let level = self.levels.pop().expect("an open level");
        let depth = self.levels.len();
        if level.docs.is_empty() {
            // Its tokens went to the level of the last break.
            return;
        }
        if self.append == depth {
            // The level that tokens go to stays that one inside its parent.
            self.append = depth - 1;
            self.closed += 1;
        }
        self.last_level().push(Doc::Level(level));
    }

    /// The innermost open level.
    fn last_level(&mut self) -> &mut Level {
        self.levels.last_mut().expect("the root stays open")
    }

    /// Add a token to the level of the last break, which may be closed.
    pub(crate) fn token(&mut self, text: impl Into<String>) {
        self.append(Doc::Token(text.into()));
    }

    /// Note the line of the next token as that of `mark`.
    pub(crate) fn mark(&mut self, mark: usize) {
        self.append(Doc::Mark(mark));
    }

    fn append(&mut self, doc: Doc) {
        let mut level = &mut self.levels[self.append];
        for _ in 0..self.closed {
            level.width = (level.width + doc.width()).min(FORCED);
            let Some(Doc::Level(inner)) = level.docs.last_mut() else {
                unreachable!("a closed level is the last of the one it is in");
            };
            level = inner;
        }
        level.push(doc);
    }

    /// Break the line, or write `flat`.
    pub(crate) fn line_break(&mut self, mode: Mode, flat: &'static str) {
        self.line_break_with(mode, flat, Indent::By(0), None);
    }

    /// Break the line with an indentation of its own, or write `flat`, and
    /// note which under `tag`.
    pub(crate) fn line_break_with(
        &mut self,
        mode: Mode,
        flat: &'static str,
        indent: Indent,
        tag: Option<Tag>,
    ) {
        self.append = self.levels.len() - 1;
        self.closed = 0;
        self.levels[self.append].push(Doc::Break(Break {
            mode,
            flat,
            indent,
            tag,
        }));
    }

    /// The lines of the document, below `indent` columns.
    pub(crate) fn lines(self, indent: usize) -> String {
        self.marked_lines(indent).0
    }

    /// The lines of the document, and the number of the line that each mark
    /// is on.
    pub(crate) fn marked_lines(mut self, indent: usize) -> (String, HashMap<usize, usize>) {
        while self.levels.len() > 1 {
            self.close();
        }
        let root = self.levels.pop().expect("the root");
        let mut writer = Writer {
            text: " ".repeat(indent),
            column: indent,
            broken: HashSet::new(),
            line: 0,
            marks: HashMap::new(),
        };
        writer.level(&root, indent.cast_signed());
        writer.text.push('\n');
        (writer.text, writer.marks)
    }
}

/// Writes a document in the layout that fits.
struct Writer {
    text: String,
    column: usize,
    /// The tags of the breaks that took effect.
    broken: HashSet<Tag>,
    line: usize,
    marks: HashMap<usize, usize>,
}

impl Writer {
    fn columns(&self, indent: Indent) -> isize {
        match indent {
            Indent::By(columns) => columns,
            Indent::If(tag, broken, _) if self.broken.contains(&tag) => broken,
            Indent::If(_, _, flat) => flat,
        }
    }

    fn level(&mut self, level: &Level, indent: isize) {
        if self.column + level.width <= LINE_WIDTH {
            self.flat(level);
            return;
        }
        let indent = indent + self.columns(level.indent);
        let docs = &level.docs;
        let mut start = 0;
        let mut must_break = false;
        // Whether the last inner level took more than one line.
        let mut broke = false;
        let mut pending: Option<&Break> = None;
        loop {
            let end = (start..docs.len())
                .find(|&at| matches!(docs[at], Doc::Break(_)))
                .unwrap_or(docs.len());
            let split = &docs[start..end];
            let width = split.iter().map(Doc::width).sum::<usize>();
            if let Some(line_break) = pending {
                let flat = line_break.flat;
                let breaks = match line_break.mode {
                    Mode::Unified | Mode::Forced => true,
                    Mode::Fill => must_break || self.column + flat.len() + width > LINE_WIDTH,
                };
                if breaks {
                    self.broken.extend(line_break.tag);
                    self.newline(indent + self.columns(line_break.indent));
                } else {
                    self.write(flat);
                }
            }
            let enough = self.column + width <= LINE_WIDTH;
            for doc in split {
                match doc {
                    Doc::Token(text) => self.write(text),
                    Doc::Level(inner) => {
                        let written = self.text.len();
                        let more = if inner.hangs && broke {
                            CONTINUATION
                        } else {
                            0
                        };
                        self.level(inner, indent + more);
                        broke = self.text[written..].contains('\n');
                    }
                    Doc::Mark(mark) => self.mark(*mark),
                    Doc::Break(_) => unreachable!("splits have no breaks"),
                }
            }
            must_break = !enough;
            if end == docs.len() {
                return;
            }
            let Doc::Break(line_break) = &docs[end] else {
                unreachable!("a split ends at a break");
            };
            pending = Some(line_break);
            start = end + 1;
        }
    }

    fn flat(&mut self, level: &Level) {
        for doc in &level.docs {
            match doc {
                Doc::Token(text) => self.write(text),
                Doc::Break(line_break) => self.write(line_break.flat),
                Doc::Level(inner) => self.flat(inner),
                Doc::Mark(mark) => self.mark(*mark),
            }
        }
    }

    fn write(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text.len();
    }

    fn mark(&mut self, mark: usize) {
        self.marks.insert(mark, self.line);
    }

    /// Start a line at `column`. Breaks without a token between them start
    /// one line.
    fn newline(&mut self, column: isize) {
        // Outer levels can take back more columns than there are.
        let column = usize::try_from(column).unwrap_or(0);
        self.text.truncate(self.text.trim_end_matches(' ').len());
        if !self.text.ends_with('\n') {
            self.text.push('\n');
            self.line += 1;
        }
        self.text.extend(std::iter::repeat_n(' ', column));
        self.column = column;
    }
}
