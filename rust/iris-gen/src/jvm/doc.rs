//! The layout engine of google-java-format, which ktfmt uses too.
//!
//! A formatted program is a sequence of tokens with levels and breaks. A
//! level that fits what is left of its line stays on it; otherwise its own
//! breaks take effect, all of them or, where a list of short items is filled,
//! those that must. The backends open the levels and make the breaks that
//! their formatter gives each construct.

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

#[derive(Debug)]
struct Break {
    mode: Mode,
    /// The text where the break has no effect.
    flat: &'static str,
}

/// google-java-format's `Doc`.
#[derive(Debug)]
enum Doc {
    Token(String),
    Break(Break),
    Level(Level),
}

#[derive(Debug)]
struct Level {
    indent: isize,
    /// Whether it is indented once more where the level before it broke.
    hangs: bool,
    docs: Vec<Doc>,
    width: usize,
}

impl Level {
    fn new(indent: isize, hangs: bool) -> Self {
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
}

impl Document {
    pub(crate) fn new() -> Self {
        Self {
            levels: vec![Level::new(0, false)],
            append: 0,
            closed: 0,
        }
    }

    pub(crate) fn open(&mut self, indent: isize) {
        self.levels.push(Level::new(indent, false));
    }

    /// Open a level that is indented once more where the level before it
    /// broke.
    pub(crate) fn open_hanging(&mut self, indent: isize) {
        self.levels.push(Level::new(indent, true));
    }

    pub(crate) fn close(&mut self) {
        let level = self.levels.pop().expect("an open level");
        let depth = self.levels.len();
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
        let text = text.into();
        let mut level = &mut self.levels[self.append];
        for _ in 0..self.closed {
            level.width = (level.width + text.len()).min(FORCED);
            let Some(Doc::Level(inner)) = level.docs.last_mut() else {
                unreachable!("a closed level is the last of the one it is in");
            };
            level = inner;
        }
        level.push(Doc::Token(text));
    }

    /// Break the line, or write `flat`.
    pub(crate) fn line_break(&mut self, mode: Mode, flat: &'static str) {
        self.append = self.levels.len() - 1;
        self.closed = 0;
        self.levels[self.append].push(Doc::Break(Break { mode, flat }));
    }

    /// The lines of the document, below `indent` columns.
    pub(crate) fn lines(mut self, indent: usize) -> String {
        while self.levels.len() > 1 {
            self.close();
        }
        let root = self.levels.pop().expect("the root");
        let mut writer = Writer {
            text: " ".repeat(indent),
            column: indent,
        };
        writer.level(&root, indent.cast_signed());
        writer.text.push('\n');
        writer.text
    }
}

/// Writes a document in the layout that fits.
struct Writer {
    text: String,
    column: usize,
}

impl Writer {
    fn level(&mut self, level: &Level, indent: isize) {
        if self.column + level.width <= LINE_WIDTH {
            self.flat(level);
            return;
        }
        let indent = indent + level.indent;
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
                    self.newline(indent);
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
            }
        }
    }

    fn write(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text.len();
    }

    fn newline(&mut self, column: isize) {
        // Outer levels can take back more columns than there are.
        let column = usize::try_from(column).unwrap_or(0);
        self.text.push('\n');
        self.text.extend(std::iter::repeat_n(' ', column));
        self.column = column;
    }
}
