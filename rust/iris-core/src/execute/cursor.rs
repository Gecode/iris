//! The input cursor: physical lines, comment and stop lines, blank lines,
//! tokens, bounded lines and the logical end of input.
//!
//! Every physical line is checked for UTF-8 when the cursor first reaches
//! it, so later scans can step by scalar.
use crate::{Error, Failure, InputSpan, Location, ReadOptions, cancellation::Work};
use gecode_iris_sema::prepare::Settings;
use std::{cell::Cell, ops::Range};

const BOM: &[u8] = b"\xef\xbb\xbf";

/// The physical line the cursor is in.
#[derive(Clone, Copy)]
struct Line {
    start: usize,
    /// The end of the content, before a line break.
    content_end: usize,
    /// The start of the next line, or the end of input.
    next: usize,
}
/// A byte offset with the number of line feeds before it.
#[derive(Clone, Copy, Default)]
struct Counted {
    offset: usize,
    line_feeds: usize,
}
pub(super) struct Cursor<'a> {
    pub bytes: &'a [u8],
    pub origin: &'a str,
    pub offset: usize,
    /// Where the first line's content starts, after a byte order mark.
    first: usize,
    /// The content end of the bounded line being read.
    bound: Option<usize>,
    /// The logical end: the start of a stop line, or the end of input.
    end: usize,
    line: Line,
    /// The last token found, which `next_token` finds again without a scan
    /// while the cursor stays at its start.
    token: Range<usize>,
    /// Lines starting before this offset are valid UTF-8.
    validated: usize,
    /// The last offset whose line was asked for, from which the next one is
    /// counted: the errors of rejected instances come in input order.
    counted: Cell<Counted>,
    pub(super) settings: &'a Settings,
    pub work: Work,
}
impl<'a> Cursor<'a> {
    pub fn new(
        bytes: &'a [u8],
        origin: &'a str,
        settings: &'a Settings,
        options: &ReadOptions,
    ) -> Self {
        let first = if bytes.starts_with(BOM) { BOM.len() } else { 0 };
        Self {
            bytes,
            origin,
            offset: first,
            first,
            bound: None,
            end: bytes.len(),
            line: Line {
                start: 0,
                content_end: 0,
                next: 0,
            },
            token: 0..0,
            validated: 0,
            counted: Cell::default(),
            settings,
            work: Work::new(options),
        }
    }
    pub fn charge(&mut self) -> Result<(), Failure> {
        self.work.charge()
    }
    /// Whether the cursor is at the start of a physical line.
    pub fn at_line_start(&self) -> bool {
        self.offset == self.first || self.bytes[self.offset - 1] == b'\n'
    }
    /// Whether the cursor is at the logical end of input.
    pub fn at_end(&self) -> bool {
        self.offset >= self.end
    }
    /// The physical line containing `at`, checked for UTF-8.
    fn line_at(&mut self, at: usize) -> Result<Line, Failure> {
        if !(self.line.start <= at && at < self.line.next) {
            let start = self.bytes[..at]
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |lf| lf + 1);
            let (length, ascii) = first_line(&self.bytes[at..]);
            let next = at + length;
            let break_start = if next > start && self.bytes[next - 1] == b'\n' {
                next - 1
            } else {
                next
            };
            let content_end = if break_start < next
                && break_start > start
                && self.bytes[break_start - 1] == b'\r'
            {
                break_start - 1
            } else {
                break_start
            };
            if start >= self.validated {
                if !(ascii && start == at) {
                    self.validate(start..break_start)?;
                }
                self.validated = next.max(start + 1);
            }
            self.line = Line {
                start,
                content_end,
                next,
            };
        }
        Ok(self.line)
    }
    fn validate(&mut self, line: Range<usize>) -> Result<(), Failure> {
        if let Err(invalid) = std::str::from_utf8(&self.bytes[line.clone()]) {
            let start = line.start + invalid.valid_up_to();
            let end = invalid.error_len().map_or(line.end, |len| start + len);
            let mut error = Error::new("E-INPUT-UTF8", "invalid UTF-8 in the input");
            self.locate(&mut error, start..end);
            return Err(error.into());
        }
        Ok(())
    }
    /// Check every line from the cursor to the physical end, including the
    /// tail after a stop line.
    pub fn validate_rest(&mut self) -> Result<(), Failure> {
        let mut at = self.validated.max(self.offset);
        while at < self.bytes.len() {
            self.charge()?;
            at = self.line_at(at)?.next;
        }
        Ok(())
    }
    /// Set the input span and location of `error` to `bytes`.
    pub fn locate(&self, error: &mut Error, bytes: Range<usize>) {
        let line_start = self.line_start(bytes.start);
        error.details.input_location = Some(self.location(bytes.start));
        error.details.excerpt = Some(gecode_iris_syntax::Excerpt::new(
            &self.bytes[line_start..],
            bytes.start - line_start,
        ));
        error.details.input_span = Some(InputSpan { bytes });
    }
    /// The input location of the byte offset `at`.
    pub fn location(&self, at: usize) -> Location {
        Location {
            origin: Some(self.origin.into()),
            line: Some(self.line_number(at)),
            column: Some(at - self.line_start(at) + 1),
        }
    }
    /// The one-based number of the line containing `at`, counted over the
    /// bytes between `at` and the last offset asked for.
    fn line_number(&self, at: usize) -> usize {
        let last = self.counted.get();
        let between = &self.bytes[last.offset.min(at)..last.offset.max(at)];
        #[cfg(test)]
        tests::EXAMINED.with(|examined| examined.set(examined.get() + between.len()));
        let line_feeds = between.iter().filter(|b| **b == b'\n').count();
        let line_feeds = if at < last.offset {
            last.line_feeds - line_feeds
        } else {
            last.line_feeds + line_feeds
        };
        self.counted.set(Counted {
            offset: at,
            line_feeds,
        });
        line_feeds + 1
    }
    /// The offset of the line containing `at`.
    fn line_start(&self, at: usize) -> usize {
        self.bytes[..at]
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |lf| lf + 1)
    }
    /// The length of the separator at `at`: a space, tab or listed scalar.
    fn separator(&self, at: usize) -> usize {
        match self.bytes[at] {
            b' ' | b'\t' => 1,
            byte if self.settings.separators.is_empty() || byte == b'\r' => 0,
            byte => {
                let len = scalar_len(byte);
                std::str::from_utf8(&self.bytes[at..at + len])
                    .ok()
                    .and_then(|text| text.chars().next())
                    .filter(|c| self.settings.separators.contains(c))
                    .map_or(0, |_| len)
            }
        }
    }
    /// The end of the scalars at the start of `bytes` that are separators,
    /// or that are not, and their number.
    #[inline(always)]
    fn run(&self, bytes: Range<usize>, separators: bool) -> (usize, u64) {
        let Range { start: mut at, end } = bytes;
        let mut scalars = 0;
        if self.settings.separators.is_empty() {
            let bytes = &self.bytes[at..end];
            let mut seen = 0;
            let length = bytes
                .iter()
                .position(|byte| {
                    let ended = matches!(byte, b' ' | b'\t') != separators;
                    seen |= byte;
                    ended
                })
                .unwrap_or(bytes.len());
            let scalars = if seen.is_ascii() {
                length
            } else {
                // Continuation bytes belong to the scalar before them.
                let continues = |byte: &&u8| **byte & 0xC0 == 0x80;
                length - bytes[..length].iter().filter(continues).count()
            };
            return (at + length, scalars as u64);
        }
        while at < end {
            let len = self.separator(at);
            if (len > 0) != separators {
                break;
            }
            at += scalar_len(self.bytes[at]);
            scalars += 1;
        }
        (at, scalars)
    }
    /// The first offset from `at` before `limit` that is not a space or tab.
    fn skip_padding(&self, mut at: usize, limit: usize) -> usize {
        while at < limit && matches!(self.bytes[at], b' ' | b'\t') {
            at += 1;
        }
        at
    }
    /// At the start of a line outside a bounded line, skip comment lines
    /// and, when ignored, blank lines, and recognize a stop line.
    pub fn settle(&mut self) -> Result<(), Failure> {
        while self.bound.is_none() && self.offset < self.end && self.at_line_start() {
            self.charge()?;
            let line = self.line_at(self.offset)?;
            let first = self.skip_padding(self.offset, line.content_end);
            let text = &self.bytes[first..line.content_end];
            let settings = self.settings;
            if settings
                .stop
                .as_ref()
                .is_some_and(|stop| text.starts_with(stop.as_bytes()))
            {
                self.end = self.offset;
                break;
            }
            let comment = settings
                .comments
                .iter()
                .any(|comment| text.starts_with(comment.as_bytes()));
            if !(comment || settings.ignore_blank_lines && text.is_empty()) {
                break;
            }
            self.offset = line.next;
        }
        Ok(())
    }
    /// Move to the next token and return its bytes, passing through lines
    /// outside a bounded line. At the bounded line end or the logical end
    /// return `None`, with the cursor at that end.
    pub fn next_token(&mut self) -> Result<Option<Range<usize>>, Failure> {
        if self.offset == self.token.start && !self.token.is_empty() {
            return Ok(Some(self.token.clone()));
        }
        loop {
            self.settle()?;
            let limit = match self.bound {
                Some(bound) => bound,
                None if self.at_end() => return Ok(None),
                None => self.line_at(self.offset)?.content_end,
            };
            let (start, separators) = self.run(self.offset..limit, true);
            let (end, scalars) = self.run(start..limit, false);
            self.offset = start;
            if separators + scalars > 0 {
                self.work.charge_units(separators + scalars)?;
            }
            if start < end {
                self.token = start..end;
                return Ok(Some(start..end));
            }
            if self.bound.is_some() {
                return Ok(None);
            }
            let next = self.line.next;
            if next == self.offset {
                return Ok(None);
            }
            self.offset = next;
        }
    }
    /// Finish a partly used line: skip its separators and break, or return
    /// its first extra token.
    pub fn finish_line(&mut self) -> Result<Option<Range<usize>>, Failure> {
        if self.at_line_start() || self.offset >= self.bytes.len() {
            return Ok(None);
        }
        let line = self.line_at(self.offset)?;
        let outer = self.bound.replace(line.content_end);
        let extra = self.next_token()?;
        self.bound = outer;
        if extra.is_none() {
            self.offset = line.next;
        }
        Ok(extra)
    }
    /// At a line start, enter the next line as a bounded line, or return
    /// false at the logical end.
    pub fn enter_line(&mut self) -> Result<bool, Failure> {
        self.settle()?;
        if self.at_end() {
            return Ok(false);
        }
        self.bound = Some(self.line_at(self.offset)?.content_end);
        Ok(true)
    }
    /// Leave the bounded line, consuming its break, or return its first
    /// extra token.
    pub fn leave_line(&mut self) -> Result<Option<Range<usize>>, Failure> {
        let extra = self.next_token()?;
        if extra.is_none() {
            self.offset = self.line_at(self.offset)?.next;
            self.bound = None;
        }
        Ok(extra)
    }
    /// Leave the bounded line just entered without consuming it.
    pub fn release_line(&mut self) {
        self.bound = None;
    }
    /// The rest of the bounded line.
    pub fn rest_of_line(&self) -> Range<usize> {
        self.offset..self.bound.expect("a bounded line")
    }
    /// The rest of the bounded line without its outer spaces and tabs.
    pub fn trimmed_rest(&self) -> Range<usize> {
        let Range { start, mut end } = self.rest_of_line();
        let start = self.skip_padding(start, end);
        while end > start && matches!(self.bytes[end - 1], b' ' | b'\t') {
            end -= 1;
        }
        start..end
    }
    /// The line at the cursor, at a line start, without its outer spaces
    /// and tabs.
    pub fn trimmed_line(&mut self) -> Result<Range<usize>, Failure> {
        let line = self.line_at(self.offset)?;
        let start = self.skip_padding(self.offset, line.content_end);
        let mut end = line.content_end;
        while end > start && matches!(self.bytes[end - 1], b' ' | b'\t') {
            end -= 1;
        }
        Ok(start..end)
    }
    /// Whether a token ends at `at` in a line whose content ends at
    /// `limit`: there, or before a space, tab or listed separator.
    pub fn boundary(&self, at: usize, limit: usize) -> bool {
        at >= limit || self.separator(at) > 0
    }
    /// The end of the token that starts at `at` in a line whose content
    /// ends at `limit`.
    pub fn token_end(&self, mut at: usize, limit: usize) -> usize {
        while !self.boundary(at, limit) {
            at += scalar_len(self.bytes[at]);
        }
        at
    }
    /// Whether the line at the cursor, at a line start, is blank.
    pub fn blank_line(&mut self) -> Result<bool, Failure> {
        let line = self.line_at(self.offset)?;
        Ok(self.skip_padding(self.offset, line.content_end) == line.content_end)
    }
    /// Move past the line at the cursor.
    pub fn skip_line(&mut self) -> Result<(), Failure> {
        self.offset = self.line_at(self.offset)?.next;
        Ok(())
    }
    /// At a line start, consume blank lines up to the first other line.
    pub fn skip_blank_lines(&mut self) -> Result<(), Failure> {
        loop {
            self.settle()?;
            if self.at_end() || !self.blank_line()? {
                return Ok(());
            }
            self.skip_line()?;
        }
    }
}
/// The length of the first line of `bytes` with its line feed, and whether
/// the line is ASCII. It looks at eight bytes at a time.
fn first_line(bytes: &[u8]) -> (usize, bool) {
    const ONES: u64 = u64::from_ne_bytes([1; 8]);
    const HIGH: u64 = ONES << 7;
    let (words, rest) = bytes.as_chunks::<8>();
    let mut seen = 0;
    for (at, word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(*word);
        let differs = word ^ (ONES * u64::from(b'\n'));
        // The lowest high bit set is that of the first line feed.
        let found = differs.wrapping_sub(ONES) & !differs & HIGH;
        if found != 0 {
            seen |= word & (found ^ (found - 1));
            let length = 8 * at + found.trailing_zeros() as usize / 8 + 1;
            return (length, seen & HIGH == 0);
        }
        seen |= word;
    }
    let length = rest
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(rest.len(), |at| at + 1);
    let ascii = seen & HIGH == 0 && rest[..length].is_ascii();
    (bytes.len() - rest.len() + length, ascii)
}
/// The length of the UTF-8 sequence a valid leading byte starts.
fn scalar_len(byte: u8) -> usize {
    match byte {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    }
}
#[cfg(test)]
mod tests {
    use crate::{Params, ReadOptions, Spec};
    use gecode_iris_sema::prepare::Settings;
    use std::cell::Cell;

    thread_local! {
        /// The input bytes examined to number the lines of errors.
        pub(super) static EXAMINED: Cell<usize> = const { Cell::new(0) };
    }

    #[test]
    fn numbers_lines_in_any_order() {
        let input = b"a\n\nbc\nd";
        let settings = Settings::default();
        let cursor = super::Cursor::new(input, "input", &settings, &ReadOptions::default());
        for (at, line) in [(5, 3), (0, 1), (7, 4), (2, 2), (2, 2), (1, 1), (6, 4)] {
            assert_eq!(cursor.location(at).line, Some(line), "offset {at}");
        }
    }

    /// Lines that end anywhere in a word, with and without other bytes.
    #[test]
    fn finds_the_first_line_and_whether_it_is_ascii() {
        for length in 0..20 {
            for tail in ["", "\n", "\n\n", "\né", "\n123456789\n"] {
                let line = "x".repeat(length);
                let found = super::first_line(format!("{line}{tail}").as_bytes());
                let end = length + usize::from(!tail.is_empty());
                assert_eq!(found, (end, true), "{length} {tail:?}");
                for at in 0..length {
                    let mut bytes = format!("{line}{tail}").into_bytes();
                    bytes[at] = 0x8a;
                    assert_eq!(super::first_line(&bytes), (end, false), "{length} {at}");
                }
            }
        }
    }

    /// A token found before is not scanned again, in a bounded line or not.
    #[test]
    fn finds_the_token_at_the_cursor_again() {
        let settings = Settings::default();
        let options = ReadOptions::default();
        let mut cursor = super::Cursor::new(b" 12 3\n4", "input", &settings, &options);
        assert!(cursor.enter_line().unwrap());
        for (token, end) in [(1..3, 3), (4..5, 5)] {
            assert_eq!(cursor.next_token().unwrap(), Some(token.clone()));
            let used = cursor.work.used();
            assert_eq!(cursor.next_token().unwrap(), Some(token));
            assert_eq!(cursor.work.used(), used);
            cursor.offset = end;
        }
        assert_eq!(cursor.leave_line().unwrap(), None);
        assert_eq!(cursor.next_token().unwrap(), Some(6..7));
        assert_eq!(cursor.next_token().unwrap(), Some(6..7));
    }

    /// A token costs a unit for each scalar and separator, charged at once.
    #[test]
    fn charges_a_token_at_once() {
        let listed = Settings {
            separators: vec![',', 'é'],
            ..Settings::default()
        };
        for (settings, input) in [
            (Settings::default(), "123456789  -12 åäö€"),
            (listed, "123456789,é-12 åäö€"),
        ] {
            let options = ReadOptions::default();
            let mut cursor = super::Cursor::new(input.as_bytes(), "input", &settings, &options);
            let mut seen = Vec::new();
            while let Some(token) = cursor.next_token().unwrap() {
                cursor.offset = token.end;
                seen.push((&input[token], cursor.work.used(), cursor.work.charges));
            }
            // The line start costs the first unit.
            assert_eq!(
                seen,
                [("123456789", 10, 2), ("-12", 15, 3), ("åäö€", 20, 4)]
            );
        }
    }

    /// The rejections of a catalog are numbered in one pass over its input.
    #[test]
    fn numbers_the_lines_of_rejections_once() {
        let source = b"instances { a: int, b: int, check a < b \"order\" }";
        let spec = Spec::parse(source, "reader").unwrap();
        let input = "2\n1\n".repeat(500);
        EXAMINED.set(0);
        let catalog = spec
            .catalog(input.as_bytes(), "input", &Params::new())
            .unwrap();
        let lines: Vec<_> = catalog
            .entries()
            .iter()
            .map(|entry| {
                entry
                    .rejection()
                    .unwrap()
                    .details
                    .input_location
                    .as_ref()
                    .unwrap()
                    .line
            })
            .collect();
        assert_eq!(lines, (0..500).map(|i| Some(2 * i + 1)).collect::<Vec<_>>());
        assert!(
            EXAMINED.get() <= 2 * input.len(),
            "{} bytes",
            EXAMINED.get()
        );
    }
}
