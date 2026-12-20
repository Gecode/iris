//! The layouts that clang-format gives a statement with a call.
//!
//! clang-format chooses the layout with the fewest lines among those that
//! fit, and between layouts with as many lines, the first of [`Shape`]'s
//! order. A layout that would split an argument inside is never written: the
//! argument goes into an `auto` instead, and the statement is laid out
//! again. Three splits are written all the same: a trailing lambda's body,
//! a string literal too long for any line, and a braced list too long for
//! any line, as [`Statement::spread`] lays them out.
use super::{CONTINUATION, LINE_WIDTH};

/// One line of output at a column.
#[derive(Debug, Clone)]
pub(super) struct Line {
    pub(super) column: usize,
    pub(super) text: String,
}

pub(super) fn fits(column: usize, text: &str) -> bool {
    column + text.len() <= LINE_WIDTH
}

/// An argument of a call, and what an `auto` before the statement would
/// hold in its place, if one can.
#[derive(Debug, Clone)]
pub(super) struct Arg {
    pub(super) text: String,
    pub(super) hoist: Option<String>,
}

impl Arg {
    /// An argument that an `auto` can hold.
    pub(super) fn movable(text: String) -> Self {
        Self {
            hoist: Some(text.clone()),
            text,
        }
    }

    /// An argument that stays where it is: a name, a string or a braced list.
    pub(super) fn fixed(text: String) -> Self {
        Self { text, hoist: None }
    }

    /// Whether an `auto` would make the argument narrower.
    pub(super) fn can_shrink(&self) -> bool {
        self.hoist.is_some() && self.text.len() > 4
    }

    /// Whether clang-format could break a line inside the argument.
    pub(super) fn splittable(&self) -> bool {
        let mut string = false;
        let mut escaped = false;
        let mut depth = 0usize;
        let bytes = self.text.as_bytes();
        for (at, &byte) in bytes.iter().enumerate() {
            match byte {
                _ if escaped => escaped = false,
                b'\\' if string => escaped = true,
                b'"' => string = !string,
                _ if string => {}
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b'{' => return true,
                b',' if depth > 0 && bytes.get(at + 1) == Some(&b' ') => return true,
                _ => {}
            }
        }
        false
    }
}

/// `texts` separated by `, ` and packed greedily as clang-format bin-packs
/// arguments: the first line has `first` columns taken, the others start at
/// `column`, and the last text is followed by `tail`. None if some text does
/// not fit a line, or the first does not fit the first line.
pub(super) fn pack(
    first: usize,
    column: usize,
    texts: &[String],
    tail: &str,
) -> Option<Vec<String>> {
    if texts.is_empty() {
        return (first + tail.len() <= LINE_WIDTH).then(|| vec![tail.to_owned()]);
    }
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut start = first;
    for (index, text) in texts.iter().enumerate() {
        let end = if index + 1 == texts.len() { tail } else { "," };
        let own = format!("{text}{end}");
        if line.is_empty() {
            if start + own.len() > LINE_WIDTH {
                return None;
            }
            line = own;
        } else if start + line.len() + 1 + own.len() <= LINE_WIDTH {
            line.push(' ');
            line.push_str(&own);
        } else {
            lines.push(std::mem::take(&mut line));
            start = column;
            if start + own.len() > LINE_WIDTH {
                return None;
            }
            line = own;
        }
    }
    lines.push(line);
    Some(lines)
}

/// A call's layouts, in clang-format's order of preference between layouts
/// with as many lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Shape {
    /// Everything on one line.
    OneLine,
    /// `auto x =`, then the call on one line.
    AfterAssignment,
    /// The trailing lambda's body on lines of its own.
    Expanded,
    /// `auto x =`, then the call with its arguments aligned.
    AssignedAligned,
    /// The arguments packed and aligned after the opening bracket.
    Aligned,
    /// A break after the opening bracket, then every argument on one line.
    Continued,
    /// A break after the opening bracket, then the arguments packed.
    Packed,
    /// A break after `=`, then the call with its lambda expanded, which
    /// clang-format takes over packed arguments whatever their lines.
    AssignedExpanded,
}

impl Shape {
    /// Whether clang-format might split an argument inside rather than take
    /// this layout.
    pub(super) fn breaks_after_bracket(self) -> bool {
        matches!(self, Self::Continued | Self::Packed)
    }
}

/// A lambda that ends a call's arguments.
#[derive(Debug, Clone)]
pub(super) struct Lambda {
    /// `[&](auto &s1)`.
    pub(super) introducer: String,
    /// The lambda on one line, if clang-format may join it.
    pub(super) joined: Option<String>,
    /// The body's lines, one indentation level in from the statement.
    pub(super) body: Vec<Line>,
}

impl Lambda {
    /// A lambda with the statements `body`, joined if it has one line.
    pub(super) fn new(parameter: &str, body: Vec<Line>) -> Self {
        let introducer = format!("[&]({parameter})");
        let joined = match body.as_slice() {
            [] => Some(format!("{introducer} {{}}")),
            [only] => Some(format!("{introducer} {{ {} }}", only.text)),
            _ => None,
        };
        Self {
            introducer,
            joined,
            body,
        }
    }
}

/// `head callee(arguments, lambda)suffix`, where `head` is `auto x = `,
/// `return ` or empty.
pub(super) struct Statement<'s> {
    pub(super) head: &'s str,
    pub(super) callee: &'s str,
    pub(super) lambda: Option<&'s Lambda>,
    pub(super) suffix: &'s str,
    pub(super) column: usize,
}

impl Statement<'_> {
    fn open(&self) -> String {
        format!("{}(", self.callee)
    }

    fn tail(&self) -> String {
        format!("){}", self.suffix)
    }

    fn assigns(&self) -> bool {
        self.head.ends_with("= ")
    }

    /// The best layout, if any fits.
    pub(super) fn layout(&self, arguments: &[Arg]) -> Option<(Shape, Vec<Line>)> {
        let mut texts: Vec<String> = arguments.iter().map(|a| a.text.clone()).collect();
        let joined = match self.lambda {
            Some(lambda) => lambda
                .joined
                .clone()
                .inspect(|text| texts.push(text.clone())),
            None => Some(String::new()),
        };
        let mut candidates: Vec<(Shape, Option<Vec<Line>>)> = Vec::new();
        if joined.is_some() {
            candidates.extend([
                (Shape::OneLine, self.one_line(&texts)),
                (Shape::AfterAssignment, self.after_assignment(&texts)),
                (Shape::AssignedAligned, self.assigned_aligned(&texts)),
                (Shape::Aligned, self.aligned(&texts)),
                (Shape::Continued, self.continued(&texts)),
                (Shape::Packed, self.packed(&texts)),
            ]);
        }
        let mut assigned_expanded = None;
        if let Some(lambda) = self.lambda {
            let count = texts.len() - usize::from(joined.is_some());
            candidates.push((Shape::Expanded, self.expanded(&texts[..count], lambda)));
            assigned_expanded = self.assigned_expanded(&texts[..count], lambda);
        }
        let best = candidates
            .into_iter()
            .filter_map(|(shape, lines)| Some((shape, lines?)))
            .min_by_key(|(shape, lines)| (lines.len(), *shape));
        match (best, assigned_expanded) {
            (None | Some((Shape::Packed, _)), Some(lines)) => {
                Some((Shape::AssignedExpanded, lines))
            }
            (best, _) => best,
        }
    }

    /// The layout with the trailing lambda's body on lines of its own, if
    /// it fits.
    pub(super) fn expanded_only(&self, arguments: &[Arg]) -> Option<Vec<Line>> {
        let texts: Vec<String> = arguments.iter().map(|a| a.text.clone()).collect();
        let lines = self.expanded(&texts, self.lambda?)?;
        lines
            .iter()
            .all(|line| fits(line.column, &line.text))
            .then_some(lines)
    }

    fn line(&self, column: usize, text: String) -> Line {
        Line { column, text }
    }

    fn one_line(&self, texts: &[String]) -> Option<Vec<Line>> {
        let text = format!(
            "{}{}{}{}",
            self.head,
            self.open(),
            texts.join(", "),
            self.tail()
        );
        fits(self.column, &text).then(|| vec![self.line(self.column, text)])
    }

    fn after_assignment(&self, texts: &[String]) -> Option<Vec<Line>> {
        if !self.assigns() {
            return None;
        }
        let text = format!("{}{}{}", self.open(), texts.join(", "), self.tail());
        let column = self.column + CONTINUATION;
        fits(column, &text).then(|| {
            vec![
                self.line(self.column, self.head.trim_end().to_owned()),
                self.line(column, text),
            ]
        })
    }

    /// The call at `column` after `first`, with its arguments aligned.
    fn aligned_at(&self, first: String, column: usize, texts: &[String]) -> Option<Vec<Line>> {
        let open = self.open();
        let align = column + first.len() + open.len();
        let packed = pack(align, align, texts, &self.tail())?;
        let mut packed = packed.into_iter();
        let mut lines = vec![self.line(column, format!("{first}{open}{}", packed.next()?))];
        lines.extend(packed.map(|text| self.line(align, text)));
        Some(lines)
    }

    fn aligned(&self, texts: &[String]) -> Option<Vec<Line>> {
        if texts.is_empty() {
            return None;
        }
        self.aligned_at(self.head.to_owned(), self.column, texts)
    }

    fn assigned_aligned(&self, texts: &[String]) -> Option<Vec<Line>> {
        if !self.assigns() || texts.is_empty() {
            return None;
        }
        let mut lines = vec![self.line(self.column, self.head.trim_end().to_owned())];
        lines.extend(self.aligned_at(String::new(), self.column + CONTINUATION, texts)?);
        Some(lines)
    }

    /// The opening line of the layouts that break after the bracket.
    fn opener(&self) -> Option<Line> {
        let text = format!("{}{}", self.head, self.open());
        fits(self.column, &text).then(|| self.line(self.column, text))
    }

    fn continued(&self, texts: &[String]) -> Option<Vec<Line>> {
        let column = self.column + CONTINUATION;
        let text = format!("{}{}", texts.join(", "), self.tail());
        (!texts.is_empty() && fits(column, &text))
            .then(|| {
                self.opener()
                    .map(|opener| vec![opener, self.line(column, text)])
            })
            .flatten()
    }

    fn packed(&self, texts: &[String]) -> Option<Vec<Line>> {
        if texts.is_empty() {
            return None;
        }
        let column = self.column + CONTINUATION;
        let packed = pack(column, column, texts, &self.tail())?;
        let mut lines = vec![self.opener()?];
        lines.extend(packed.into_iter().map(|text| self.line(column, text)));
        Some(lines)
    }

    fn expanded(&self, texts: &[String], lambda: &Lambda) -> Option<Vec<Line>> {
        let mut parts = texts.to_vec();
        parts.push(format!("{} {{", lambda.introducer));
        let open = format!("{}{}{}", self.head, self.open(), parts.join(", "));
        if lambda.body.is_empty() || !fits(self.column, &open) {
            return None;
        }
        let mut lines = vec![self.line(self.column, open)];
        lines.extend(lambda.body.iter().cloned());
        lines.push(self.line(self.column, format!("}}{}", self.tail())));
        Some(lines)
    }

    fn assigned_expanded(&self, texts: &[String], lambda: &Lambda) -> Option<Vec<Line>> {
        if !self.assigns() || lambda.body.is_empty() {
            return None;
        }
        let column = self.column + CONTINUATION;
        let mut parts = texts.to_vec();
        parts.push(format!("{} {{", lambda.introducer));
        let open = format!("{}{}", self.open(), parts.join(", "));
        let body = lambda.body.iter().map(|line| Line {
            column: line.column + CONTINUATION,
            text: line.text.clone(),
        });
        let mut lines = vec![self.line(self.column, self.head.trim_end().to_owned())];
        lines.push(self.line(column, open));
        lines.extend(body);
        lines.push(self.line(column, format!("}}{}", self.tail())));
        lines
            .iter()
            .all(|line| fits(line.column, &line.text))
            .then_some(lines)
    }

    /// The layout clang-format gives a call whose last argument fits no
    /// line, after the other arguments on the first line: a string literal
    /// split greedily after spaces into adjacent literals, or a braced list
    /// aligned inside its brace, with an element a line when they are
    /// braced lists themselves and packed otherwise.
    pub(super) fn spread(&self, arguments: &[Arg]) -> Option<Vec<Line>> {
        let (last, others) = arguments.split_last()?;
        if self.lambda.is_some() {
            return None;
        }
        let mut first = format!("{}{}", self.head, self.open());
        for other in others {
            first.push_str(&other.text);
            first.push_str(", ");
        }
        let text = &last.text;
        let (pieces, align) = if let Some(content) = text
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .filter(|content| one_literal(content))
        {
            let align = self.column + first.len();
            (literal_pieces(content, align, &self.tail())?, align)
        } else {
            let content = text.strip_prefix('{')?.strip_suffix('}')?;
            let elements = super::builder::items(content)?;
            if elements.len() < 2 {
                return None;
            }
            first.push('{');
            let align = self.column + first.len();
            let tail = format!("}}{}", self.tail());
            let pieces = if elements.iter().all(|e| e.starts_with('{')) {
                // Braced elements go one to a line.
                let mut pieces: Vec<String> = elements.iter().map(|e| format!("{e},")).collect();
                let end = pieces.last_mut()?;
                end.pop();
                end.push_str(&tail);
                pieces
            } else {
                let texts: Vec<String> = elements.iter().map(|e| (*e).to_owned()).collect();
                pack(align, align, &texts, &tail)?
            };
            (pieces, align)
        };
        let mut pieces = pieces.into_iter();
        let mut lines = vec![self.line(self.column, format!("{first}{}", pieces.next()?))];
        lines.extend(pieces.map(|piece| self.line(align, piece)));
        lines
            .iter()
            .all(|line| fits(line.column, &line.text))
            .then_some(lines)
    }

    /// The statement on lines that clang-format leaves alone: between
    /// `// clang-format off` and `// clang-format on`.
    pub(super) fn verbatim(&self, arguments: &[Arg]) -> Vec<Line> {
        let mut texts: Vec<String> = arguments.iter().map(|a| a.text.clone()).collect();
        let mut lines = vec![self.line(self.column, "// clang-format off".into())];
        match self.lambda {
            Some(lambda) => {
                texts.push(format!("{} {{", lambda.introducer));
                let open = format!("{}{}{}", self.head, self.open(), texts.join(", "));
                lines.push(self.line(self.column, open));
                lines.extend(lambda.body.iter().cloned());
                lines.push(self.line(self.column, format!("}}{}", self.tail())));
            }
            None => {
                let text = format!(
                    "{}{}{}{}",
                    self.head,
                    self.open(),
                    texts.join(", "),
                    self.tail()
                );
                lines.push(self.line(self.column, text));
            }
        }
        lines.push(self.line(self.column, "// clang-format on".into()));
        lines
    }
}

/// The string `content` as adjacent literals at `column`, broken greedily
/// after spaces, the last followed by `tail`.
fn literal_pieces(content: &str, column: usize, tail: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = content.split_inclusive(' ').collect();
    let mut pieces = Vec::new();
    let mut piece = String::new();
    for (index, word) in words.iter().enumerate() {
        let end = if index + 1 == words.len() { tail } else { "" };
        let longer = format!("\"{piece}{word}\"{end}");
        if piece.is_empty() || fits(column, &longer) {
            piece.push_str(word);
        } else {
            pieces.push(format!("\"{piece}\""));
            piece = (*word).to_owned();
        }
    }
    let last = format!("\"{piece}\"{tail}");
    pieces.push(last);
    (pieces.len() > 1).then_some(pieces)
}

/// Whether `content`, between two quotes, holds no other unescaped quote.
fn one_literal(content: &str) -> bool {
    let mut escaped = false;
    content.chars().all(|character| {
        let quote = character == '"' && !escaped;
        escaped = character == '\\' && !escaped;
        !quote
    })
}
