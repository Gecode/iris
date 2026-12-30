//! Repetition: evaluated and read counts, open repetition, blank-line
//! delimiters and sentinels. Elements are appended as they are read; a count
//! sets aside no more room than the rest of the input could fill.
use super::{
    Evaluated, Execution, PathPart,
    scalar::{Limits, Scalar},
};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{Constant, Count, Expression, InputStart, Reader};
use gecode_iris_syntax::TextRange;

impl<'a> Execution<'a> {
    /// Read the elements of the array `column`.
    pub(super) fn repeat(
        &mut self,
        count: &'a Count,
        index: bool,
        element: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Array { element: child, .. } = self.columns[column] else {
            unreachable!("array column")
        };
        let entry = self.cursor.offset;
        let scalar = element.base();
        // An element that names its index can have other bounds each time.
        let read = if index || !scalar.kind.is_token() {
            self.elements(count, index, element, child)
        } else {
            self.scalar_elements(count, scalar, child)
        };
        read.map(|()| self.close_repetition(column, child, entry))
    }
    /// The elements of a repetition, each in its own function, so that only
    /// the form being read sits on the stack while elements nest.
    fn elements(
        &mut self,
        count: &'a Count,
        index: bool,
        element: &'a Reader,
        child: usize,
    ) -> Result<(), Failure> {
        match count {
            Count::Evaluated(expression) => {
                self.evaluated_elements(expression, index, element, child)
            }
            Count::Read(reader) => self.read_elements(reader, index, element, child),
            Count::Open { start, brackets } => {
                self.open_elements(*start, *brackets, index, element, child)
            }
            Count::UntilBlank { or_eof, keyword } => {
                self.blank_elements(*or_eof, *keyword, index, element, child)
            }
            Count::Sentinel { .. } => unreachable!("the elements before a sentinel are scalars"),
        }
    }
    /// The elements of a repetition of the scalar `reader`, whose bounds hold
    /// for all of them. The first element evaluates them.
    #[inline(never)]
    fn scalar_elements(
        &mut self,
        count: &'a Count,
        reader: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        let counted = match count {
            Count::Evaluated(expression) => self.evaluated_count(expression)?,
            Count::Read(reader) => self.read_count(reader)?,
            Count::Open { .. } | Count::UntilBlank { .. } => usize::MAX,
            Count::Sentinel { value, keyword } => {
                return self.sentinel_elements(value, *keyword, reader, column);
            }
        };
        if !matches!(count, Count::Open { .. } | Count::UntilBlank { .. }) {
            self.set_aside(column, counted);
        }
        let mut limits = None;
        for at in 0..counted {
            let more = match count {
                Count::Open { start, .. } => self.has_next(*start)?,
                Count::UntilBlank { or_eof, keyword } => {
                    !self.blank_delimiter(*or_eof, *keyword)?
                }
                _ => true,
            };
            if !more {
                break;
            }
            self.charge()?;
            self.path.push(PathPart::Index(at));
            self.repeated_scalar(reader, &mut limits, column)?;
            self.path.pop();
        }
        Ok(())
    }
    /// Set aside room for `count` more values in `column`, or for the fields
    /// of as many records, but only for as many as the rest of the input
    /// could hold, at two bytes for each value or field. Short arrays grow their
    /// column as they fill it.
    fn set_aside(&mut self, column: usize, count: usize) {
        if count < 64 {
            return;
        }
        let input = self.cursor.bytes.len() - self.cursor.offset;
        let (fields, values) = match &self.columns[column] {
            Column::Record { fields, .. } => (fields.clone(), fields.len().max(1)),
            _ => (Vec::new(), 1),
        };
        let rows = count.min(input / (2 * values) + 1);
        for column in fields.into_iter().chain([column]) {
            self.columns[column].reserve(rows);
            self.origins[column].reserve(rows);
        }
    }
    fn evaluated_elements(
        &mut self,
        expression: &Expression,
        index: bool,
        element: &'a Reader,
        child: usize,
    ) -> Result<(), Failure> {
        let count = self.evaluated_count(expression)?;
        self.set_aside(child, count);
        for at in 0..count {
            self.element(at, index, element, child)?;
        }
        Ok(())
    }
    /// The value of the count `expression`, which must not be negative.
    #[inline(never)]
    fn evaluated_count(&mut self, expression: &Expression) -> Result<usize, Failure> {
        let count = self.eval_int(expression)?;
        u64::try_from(count)
            .map(|count| count as usize)
            .map_err(|_| {
                self.evaluation_error("E-EVAL-COUNT", "count is negative", expression.span)
            })
    }
    fn read_elements(
        &mut self,
        reader: &'a Reader,
        index: bool,
        element: &'a Reader,
        child: usize,
    ) -> Result<(), Failure> {
        let count = self.read_count(reader)?;
        self.set_aside(child, count);
        for at in 0..count {
            self.element(at, index, element, child)?;
        }
        Ok(())
    }
    fn open_elements(
        &mut self,
        start: InputStart,
        brackets: TextRange,
        index: bool,
        element: &'a Reader,
        child: usize,
    ) -> Result<(), Failure> {
        let mut at = 0;
        while self.has_next(start)? {
            let entry = self.cursor.offset;
            self.element(at, index, element, child)?;
            if self.cursor.offset == entry {
                self.path.push(PathPart::Index(at));
                return Err(self.cursor_error(
                    "E-NO-PROGRESS",
                    "an element of an open repetition read no input",
                    brackets,
                ));
            }
            at += 1;
        }
        Ok(())
    }
    fn blank_elements(
        &mut self,
        or_eof: bool,
        keyword: TextRange,
        index: bool,
        element: &'a Reader,
        child: usize,
    ) -> Result<(), Failure> {
        let mut at = 0;
        while !self.blank_delimiter(or_eof, keyword)? {
            self.element(at, index, element, child)?;
            at += 1;
        }
        Ok(())
    }
    /// The elements of `reader` before the sentinel `value`.
    fn sentinel_elements(
        &mut self,
        value: &'a Constant,
        keyword: TextRange,
        reader: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        let mut limits = None;
        let mut at = 0;
        while !self.sentinel(at, value, keyword, reader, &mut limits, column)? {
            at += 1;
        }
        Ok(())
    }
    /// End the repetition in `column`, whose elements are in `child`.
    #[inline(never)]
    fn close_repetition(&mut self, column: usize, child: usize, entry: usize) {
        let end = self.columns[child].len();
        let Column::Array { offsets, .. } = &mut self.columns[column] else {
            unreachable!("array column")
        };
        offsets.push(end);
        self.finish_collection(column, entry);
    }
    /// Read element `at` into `column`, binding the index when `index`.
    fn element(
        &mut self,
        at: usize,
        index: bool,
        element: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        self.charge()?;
        self.path.push(PathPart::Index(at));
        let read = if index {
            self.frame(|this| {
                this.bindings.push(Evaluated::Int(at as i64));
                this.reader(element, column)
            })
        } else {
            self.reader(element, column)
        };
        read.map(|_| {
            self.path.pop();
        })
    }
    /// Whether the input has a next item for an element starting at `start`.
    pub(super) fn has_next(&mut self, start: InputStart) -> Result<bool, Failure> {
        self.charge()?;
        match start {
            InputStart::Token => Ok(self.cursor.next_token()?.is_some()),
            InputStart::Line { keyword } => {
                self.finish_line(keyword)?;
                self.cursor.settle()?;
                Ok(!self.cursor.at_end())
            }
        }
    }
    /// At a line boundary, consume a blank line and return true, or return
    /// whether the logical end ends the repetition.
    fn blank_delimiter(&mut self, or_eof: bool, keyword: TextRange) -> Result<bool, Failure> {
        self.charge()?;
        self.finish_line(keyword)?;
        self.cursor.settle()?;
        if self.cursor.at_end() {
            if or_eof {
                return Ok(true);
            }
            return Err(self.cursor_error(
                "E-STRUCTURE-TERMINATOR",
                "expected a blank line",
                keyword,
            ));
        }
        if self.cursor.blank_line()? {
            self.cursor.skip_line()?;
            return Ok(true);
        }
        Ok(false)
    }
    /// Read element `at` of a sentinel list, or consume the sentinel and
    /// return true.
    fn sentinel(
        &mut self,
        at: usize,
        sentinel: &Constant,
        keyword: TextRange,
        reader: &'a Reader,
        limits: &mut Option<Limits>,
        column: usize,
    ) -> Result<bool, Failure> {
        self.charge()?;
        let Some(bytes) = self.cursor.next_token()? else {
            return Err(self.cursor_error(
                "E-INPUT-SENTINEL",
                "input ended before the sentinel",
                keyword,
            ));
        };
        self.path.push(PathPart::Index(at));
        let limits = match limits {
            Some(limits) => limits,
            None => limits.insert(self.limits(reader)?),
        };
        let ended = match (&*limits, sentinel) {
            (Limits::Int(limits), Constant::Int(sentinel)) => {
                let value = self.parse_int(reader.span, bytes.clone())?;
                if value == *sentinel {
                    true
                } else {
                    let value = self.check_int(limits, value, reader.span, bytes.clone())?;
                    self.store_int(column, value, bytes.clone());
                    false
                }
            }
            // The sentinel is compared before the bounds, which it may lie
            // outside.
            (_, Constant::BigInt(sentinel)) => {
                let value = self.parse_bigint(reader.span, bytes.clone())?;
                if value == *sentinel {
                    true
                } else {
                    let value = Scalar::BigInt(value);
                    self.check_bounds(limits, &value, reader.span, bytes.clone())?;
                    self.store(column, value, bytes.clone());
                    false
                }
            }
            (_, Constant::String(sentinel)) => {
                let text = super::scalar::text(&self.cursor, bytes.clone());
                if text == *sentinel {
                    true
                } else {
                    self.store(column, Scalar::String(text), bytes.clone());
                    false
                }
            }
            _ => unreachable!("prepared sentinel matches its element"),
        };
        self.path.pop();
        self.cursor.offset = bytes.end;
        Ok(ended)
    }
}
