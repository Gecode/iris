//! `sections`: header lines dispatched by label to arms until a terminator
//! line or the logical end.
//!
//! The arms write fields of the enclosing record and bind them in its
//! scope. A single arm binds its value when it is read or its default
//! settles, so a later arm can use it. Optional, conditionally required,
//! repeated and keyed arms bind their values when the sections close.
use super::{Evaluated, Execution, Origin, PathPart, Selection, copy::Mode, scalar::Scalar};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{
    Arm, Commit, DefaultValue, Expression, Label, Occurrence, Sections, Terminator,
};
use gecode_iris_syntax::TextRange;
use std::{collections::HashMap, ops::Range};

/// What one arm has read so far.
#[derive(Default)]
struct Progress {
    /// The headers read.
    count: usize,
    /// Whether a defaulted arm has its value, read or settled.
    settled: bool,
    /// The keys of a sparse keyed arm, from its first header or the close.
    keys: Option<Keys>,
}
/// The legal keys of a sparse keyed arm and the payloads supplied so far.
struct Keys {
    lower: i64,
    len: usize,
    /// The temporary column tree of the payloads.
    temporary: usize,
    /// The temporary row of the payload at each supplied slot.
    rows: HashMap<usize, usize>,
}
/// A header line matched to an arm.
struct Header<'s> {
    arm: usize,
    label: &'s Label,
    /// The matched label in the line.
    bytes: Range<usize>,
}
/// The sections being read.
struct Reading<'s> {
    sections: &'s Sections,
    /// The record whose fields the arms write.
    column: usize,
    /// The bindings index of each bound arm's value.
    bindings: Vec<Option<usize>>,
    progress: Vec<Progress>,
}
impl<'a> Execution<'a> {
    pub(super) fn sections(
        &mut self,
        sections: &'a Sections,
        column: usize,
    ) -> Result<(), Failure> {
        let frame = *self.frames.last().expect("a scope level");
        debug_assert_eq!(self.bindings.len(), frame + sections.slot);
        let mut bindings = Vec::new();
        for arm in &sections.arms {
            bindings.push(arm.target.as_ref().map(|_| self.bindings.len()));
            if arm.target.is_some() {
                // A value is bound before any arm that uses it is read.
                self.bindings.push(Evaluated::Int(0));
            }
        }
        let mut reading = Reading {
            sections,
            column,
            bindings,
            progress: sections.arms.iter().map(|_| Progress::default()).collect(),
        };
        let entry = self.cursor.offset;
        let terminator = loop {
            self.charge()?;
            self.finish_line(sections.keyword)?;
            self.cursor.settle()?;
            if self.cursor.at_end() {
                match &sections.terminator {
                    Terminator::Eof { .. } => break None,
                    Terminator::Line { keyword, .. } => {
                        return Err(self.cursor_error(
                            "E-STRUCTURE-TERMINATOR",
                            "the input ends before the sections' terminator",
                            *keyword,
                        ));
                    }
                }
            }
            let line = self.cursor.trimmed_line()?;
            if let Terminator::Line { commit, .. } = &sections.terminator
                && self.commits(commit, line.clone())
            {
                break Some(line);
            }
            match self.header(sections, line.clone())? {
                Some(header) => self.arm(&mut reading, &header)?,
                None if sections.skip_other => self.cursor.skip_line()?,
                None => {
                    let token = line.start..self.cursor.token_end(line.start, line.end);
                    return Err(self.input_error(
                        "E-STRUCTURE-UNKNOWN",
                        "the line matches no section label",
                        sections.keyword,
                        token,
                    ));
                }
            }
        };
        let at = self.cursor.offset;
        self.close(&mut reading, terminator.unwrap_or(at..at), entry)?;
        if let Terminator::Line {
            keyword, pattern, ..
        } = &sections.terminator
        {
            self.pattern(*keyword, pattern, column)?;
        }
        Ok(())
    }
    /// Whether the trimmed `line` commits to a terminator line.
    fn commits(&self, commit: &Commit, line: Range<usize>) -> bool {
        let end = self.cursor.token_end(line.start, line.end);
        let token = &self.cursor.bytes[line.start..end];
        match commit {
            Commit::Word(word) => {
                let end = token.iter().position(|b| *b == b':').unwrap_or(token.len());
                &token[..end] == word.as_bytes()
            }
            Commit::Integer => {
                let digits = token
                    .strip_prefix(b"-")
                    .or_else(|| token.strip_prefix(b"+"));
                let digits = digits.unwrap_or(token);
                !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
            }
        }
    }
    /// The arm whose label starts the trimmed `line`. An `after` label
    /// matches only the whole line, and then wins over an inline label.
    fn header<'s>(
        &mut self,
        sections: &'s Sections,
        line: Range<usize>,
    ) -> Result<Option<Header<'s>>, Failure> {
        let mut inline = None;
        for (index, arm) in sections.arms.iter().enumerate() {
            for label in &arm.labels {
                self.charge()?;
                let Some(end) = self.label_end(&label.text, line.clone()) else {
                    continue;
                };
                let header = Header {
                    arm: index,
                    label,
                    bytes: line.start..end,
                };
                if !arm.after {
                    inline.get_or_insert(header);
                } else if end == line.end {
                    return Ok(Some(header));
                }
            }
        }
        Ok(inline)
    }
    /// The end of the normalized `label` at the start of the trimmed
    /// `line`, matched with pattern padding and ending at a token boundary
    /// or a colon.
    fn label_end(&self, label: &str, line: Range<usize>) -> Option<usize> {
        let bytes = &self.cursor.bytes[..line.end];
        let blanks = |mut at: usize| {
            while at < line.end && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            at
        };
        let mut at = line.start;
        for (index, piece) in label.split(':').enumerate() {
            if index > 0 {
                at = blanks(at);
                if bytes.get(at) != Some(&b':') {
                    return None;
                }
                at += 1;
                if !piece.is_empty() {
                    at = blanks(at);
                }
            }
            for (position, word) in piece.split(' ').enumerate() {
                if position > 0 {
                    let next = blanks(at);
                    if next == at {
                        return None;
                    }
                    at = next;
                }
                if !bytes[at..].starts_with(word.as_bytes()) {
                    return None;
                }
                at += word.len();
            }
        }
        let boundary = label.ends_with(':')
            || self.cursor.boundary(at, line.end)
            || bytes.get(at) == Some(&b':');
        boundary.then_some(at)
    }
    /// Read the arm that `header` starts.
    fn arm(&mut self, reading: &mut Reading<'a>, header: &Header<'_>) -> Result<(), Failure> {
        let arm = &reading.sections.arms[header.arm];
        let progress = &reading.progress[header.arm];
        let repeated = match arm.occurrence {
            Occurrence::Required | Occurrence::Optional | Occurrence::RequiredWhen(_) => {
                progress.count > 0
            }
            Occurrence::Default(_) => progress.settled,
            Occurrence::Many | Occurrence::Keyed { .. } => false,
        };
        if repeated {
            return Err(self.arm_error(
                arm,
                "E-STRUCTURE-REPEATED",
                "this section occurs again",
                header,
            ));
        }
        for &earlier in &arm.prerequisites {
            let prerequisite = &reading.sections.arms[earlier];
            match &prerequisite.occurrence {
                Occurrence::Required if reading.progress[earlier].count == 0 => {
                    let message = format!(
                        "this section needs the section {:?} before it",
                        prerequisite.labels[0].text
                    );
                    return Err(self.arm_error(arm, "E-STRUCTURE-ORDER", &message, header));
                }
                Occurrence::Default(default) if !reading.progress[earlier].settled => {
                    self.settle(reading, earlier, default)?;
                }
                _ => {}
            }
        }
        let field = arm
            .target
            .as_ref()
            .map(|target| self.record_field(reading.column, target.field));
        if let Some(target) = &arm.target {
            self.path.push(PathPart::Field(&target.name));
        }
        if arm.after {
            self.cursor.skip_line()?;
        } else {
            self.cursor.enter_line()?;
            self.cursor.offset = header.bytes.end;
        }
        let count = reading.progress[header.arm].count;
        match (&arm.occurrence, field) {
            (Occurrence::Keyed { .. }, _) => self.keyed(reading, header.arm)?,
            (_, None) => self.discard(&arm.reader)?,
            (Occurrence::Required | Occurrence::Default(_), Some(field)) => {
                let selected = self.reader(&arm.reader, field)?;
                let slot = reading.bindings[header.arm].expect("bound arm");
                self.bindings[slot] = self.resolve(selected);
            }
            (Occurrence::Optional | Occurrence::RequiredWhen(_), Some(field)) => {
                let element = self.inner_column(field);
                self.reader(&arm.reader, element)?;
            }
            (Occurrence::Many, Some(field)) => {
                let element = self.inner_column(field);
                self.path.push(PathPart::Index(count));
                self.reader(&arm.reader, element)?;
                self.path.pop();
            }
        }
        if !arm.after {
            self.end_line(header.label.span)?;
        }
        if arm.target.is_some() {
            self.path.pop();
        }
        let progress = &mut reading.progress[header.arm];
        progress.count += 1;
        progress.settled = true;
        Ok(())
    }
    /// A failure of `arm` at the label that `header` matched.
    fn arm_error(
        &mut self,
        arm: &'a Arm,
        code: &'static str,
        message: &str,
        header: &Header<'_>,
    ) -> Failure {
        if let Some(target) = &arm.target {
            self.path.push(PathPart::Field(&target.name));
        }
        let error = self.input_error(code, message, header.label.span, header.bytes.clone());
        if arm.target.is_some() {
            self.path.pop();
        }
        error
    }
    /// The column of the element of the optional or array column `column`.
    fn inner_column(&self, column: usize) -> usize {
        match &self.columns[column] {
            Column::Optional { element, .. } | Column::Array { element, .. } => *element,
            _ => unreachable!("optional or array column"),
        }
    }
    /// Give the unseen defaulted arm `index` its default.
    fn settle(
        &mut self,
        reading: &mut Reading<'a>,
        index: usize,
        default: &DefaultValue,
    ) -> Result<(), Failure> {
        let arm = &reading.sections.arms[index];
        if let Some(target) = &arm.target {
            self.path.push(PathPart::Field(&target.name));
        }
        let value = self.default_scalar(&arm.reader, default)?;
        if let Some(target) = &arm.target {
            self.path.pop();
            let field = self.record_field(reading.column, target.field);
            let row = self.columns[field].len();
            self.push_scalar(field, value, Origin::None);
            let slot = reading.bindings[index].expect("bound arm");
            self.bindings[slot] = self.resolve(Selection::new(field, row));
        }
        reading.progress[index].settled = true;
        Ok(())
    }
    /// The keys of the sparse keyed arm `index`, evaluated and given a
    /// temporary column tree for their payloads on first use.
    fn keys(&mut self, reading: &mut Reading<'a>, index: usize) -> Result<(), Failure> {
        if reading.progress[index].keys.is_some() {
            return Ok(());
        }
        let arm = &reading.sections.arms[index];
        let Occurrence::Keyed {
            keyword,
            lower,
            upper,
            ..
        } = &arm.occurrence
        else {
            unreachable!("keyed arm")
        };
        let (lower, len) = self.key_range(lower, upper, *keyword)?;
        let temporary = self.temporary(&arm.reader.schema);
        reading.progress[index].keys = Some(Keys {
            lower,
            len,
            temporary,
            rows: HashMap::new(),
        });
        Ok(())
    }
    /// The first key and the number of keys from `lower` to `upper`. A
    /// reversed range is empty.
    fn key_range(
        &mut self,
        lower: &Expression,
        upper: &Expression,
        keyword: TextRange,
    ) -> Result<(i64, usize), Failure> {
        let first = self.eval_int(lower)?;
        let last = self.eval_int(upper)?;
        let len = (i128::from(last) - i128::from(first) + 1).max(0);
        let len = usize::try_from(len).map_err(|_| {
            self.evaluation_error("E-EVAL-COUNT", "too many keys to represent", keyword)
        })?;
        Ok((first, len))
    }
    /// Read the key and payload of a header line of the sparse keyed arm
    /// `index`, after its label.
    fn keyed(&mut self, reading: &mut Reading<'a>, index: usize) -> Result<(), Failure> {
        self.keys(reading, index)?;
        let arm = &reading.sections.arms[index];
        let Occurrence::Keyed { keyword, .. } = &arm.occurrence else {
            unreachable!("keyed arm")
        };
        let Some(token) = self.cursor.next_token()? else {
            return Err(self.cursor_error("E-INPUT-MISSING", "expected a key", *keyword));
        };
        let key = self.parse_int(*keyword, token.clone())?;
        let keys = reading.progress[index].keys.as_ref().expect("keys");
        let slot = usize::try_from(i128::from(key) - i128::from(keys.lower))
            .ok()
            .filter(|slot| *slot < keys.len);
        let Some(slot) = slot.filter(|slot| !keys.rows.contains_key(slot)) else {
            let message = if slot.is_some() {
                "the key occurs again"
            } else {
                "the key is outside the declared range"
            };
            return Err(self.input_error("E-STRUCTURE-KEY", message, *keyword, token));
        };
        self.cursor.offset = token.end;
        let temporary = keys.temporary;
        let row = self.columns[temporary].len();
        self.path.push(PathPart::Index(slot));
        self.path.push(PathPart::Temporary(&arm.reader, temporary));
        self.reader(&arm.reader, temporary)?;
        self.path.pop();
        self.path.pop();
        let keys = reading.progress[index].keys.as_mut().expect("keys");
        keys.rows.insert(slot, row);
        Ok(())
    }
    /// Close the sections at the terminator line or end `input`. In source
    /// order, settle each default, check each obligation, then write and
    /// bind the value of each optional, repeated and keyed arm, so that a
    /// condition sees the arms before it.
    fn close(
        &mut self,
        reading: &mut Reading<'a>,
        input: Range<usize>,
        entry: usize,
    ) -> Result<(), Failure> {
        let sections = reading.sections;
        // Keyed payloads move out of temporaries from here on.
        let floor = reading
            .progress
            .iter()
            .filter_map(|progress| progress.keys.as_ref())
            .map(|keys| keys.temporary)
            .min()
            .unwrap_or(self.columns.len());
        for (index, arm) in sections.arms.iter().enumerate() {
            let missing = match &arm.occurrence {
                Occurrence::Default(default) if !reading.progress[index].settled => {
                    self.settle(reading, index, default)?;
                    false
                }
                Occurrence::Required => reading.progress[index].count == 0,
                Occurrence::RequiredWhen(condition) => {
                    reading.progress[index].count == 0 && self.condition(condition)?.0
                }
                _ => false,
            };
            if let Some(target) = &arm.target {
                self.path.push(PathPart::Field(&target.name));
            }
            if missing {
                return Err(self.input_error(
                    "E-STRUCTURE-MISSING",
                    "the section does not occur",
                    arm.labels[0].span,
                    input,
                ));
            }
            if matches!(arm.occurrence, Occurrence::Keyed { .. }) {
                self.keys(reading, index)?;
            }
            if arm.target.is_some() {
                self.path.pop();
            }
            self.finish_arm(reading, index, Mode::Move { floor }, entry)?;
        }
        self.release(floor);
        Ok(())
    }
    /// Write the value of the arm `index` that the close completes, if any,
    /// and bind the arm's value.
    fn finish_arm(
        &mut self,
        reading: &mut Reading<'a>,
        index: usize,
        mode: Mode,
        entry: usize,
    ) -> Result<(), Failure> {
        let arm = &reading.sections.arms[index];
        let Some(target) = &arm.target else {
            return Ok(());
        };
        let field = self.record_field(reading.column, target.field);
        match &arm.occurrence {
            Occurrence::Required | Occurrence::Default(_) => {}
            Occurrence::Optional | Occurrence::RequiredWhen(_) => {
                let len = self.columns[self.inner_column(field)].len();
                let Column::Optional { offsets, .. } = &mut self.columns[field] else {
                    unreachable!("optional column")
                };
                offsets.push(len);
                self.origins[field].push(Origin::None);
            }
            Occurrence::Many => {
                let len = self.columns[self.inner_column(field)].len();
                let Column::Array { offsets, .. } = &mut self.columns[field] else {
                    unreachable!("array column")
                };
                offsets.push(len);
                self.finish_collection(field, entry);
            }
            Occurrence::Keyed {
                keyword, default, ..
            } => {
                self.path.push(PathPart::Field(&target.name));
                let default = match default {
                    Some(default) => Some(self.default_scalar(&arm.reader, default)?),
                    None => None,
                };
                let keys = reading.progress[index].keys.take().expect("keys");
                self.place(field, &keys, default, mode, *keyword)?;
                self.path.pop();
                self.finish_collection(field, entry);
            }
        }
        let row = self.columns[field].len() - 1;
        let slot = reading.bindings[index].expect("bound arm");
        self.bindings[slot] = self.resolve(Selection::new(field, row));
        Ok(())
    }
    /// Append the array of the keyed payloads to `field`, in key order,
    /// with `default` or absence in the slots no line supplied.
    fn place(
        &mut self,
        field: usize,
        keys: &Keys,
        default: Option<Scalar>,
        mode: Mode,
        keyword: TextRange,
    ) -> Result<(), Failure> {
        let element = self.inner_column(field);
        for slot in 0..keys.len {
            self.charge()?;
            match (keys.rows.get(&slot), &default) {
                (Some(row), _) => {
                    let value = self.resolve(Selection::new(keys.temporary, *row));
                    self.copy(&value, element, mode, keyword)?;
                }
                (None, Some(default)) => self.push_scalar(element, default.clone(), Origin::None),
                (None, None) => {
                    let len = self.columns[self.inner_column(element)].len();
                    let Column::Optional { offsets, .. } = &mut self.columns[element] else {
                        unreachable!("optional slot")
                    };
                    offsets.push(len);
                    self.origins[element].push(Origin::None);
                }
            }
        }
        let len = self.columns[element].len();
        let Column::Array { offsets, .. } = &mut self.columns[field] else {
            unreachable!("keyed array")
        };
        offsets.push(len);
        Ok(())
    }
}
